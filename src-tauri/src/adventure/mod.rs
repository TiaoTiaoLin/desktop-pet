//! Adventures: Mochi goes exploring while you focus (or when you send it out
//! for a short walk) and comes back with treasures, gear and wild strawberries.
//!
//! Deliberately light. Power is the equipped weapon, charm and hat plus a little for
//! a happy Mochi, and it only improves what Mochi finds: trips never fail, and
//! nothing is lost for being away.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rand::Rng;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::brain::Brain;
use crate::db::{self, Db};
use crate::garden::{Kind, PlantView, Stage};
use crate::mood::SharedMood;
use crate::notice::{self, Notice};
use crate::pet::{Cmd, PetHandle};
use crate::settings::{Language, SettingsStore};

mod catalog;
mod critters;
mod home;
mod loot;
mod save;
mod shop;
mod travellers;
mod visits;

pub use catalog::*;
pub use critters::*;
pub use home::*;
use loot::*;
pub use save::*;
pub use shop::*;
pub use travellers::*;
pub use visits::*;

const STATE_KEY: &str = "adventure";
/// One find per this many minutes away.
const MINUTES_PER_FIND: u32 = 5;
const MAX_FINDS: u32 = 12;
/// How long a walk you send Mochi on lasts.
pub const EXPLORE_MINUTES: u32 = 10;
/// Gear can be found again this many times, each adding 1 power.
pub const MAX_LEVEL: u32 = 3;
const JOURNAL_LIMIT: usize = 60;
/// Mochi carries home at most this many wild strawberries.
const MAX_BERRIES: u32 = 3;
/// Things from the garden packed for the next trip, at most.
pub const PACK_LIMIT: usize = 3;
/// Blooming sunflowers that can cheer on one trip.
const MAX_SUNFLOWERS: usize = 2;

// ---- what the windows see ----

#[derive(Clone, Serialize)]
pub struct OwnedItem {
    #[serde(flatten)]
    item: &'static Item,
    level: u32,
}

#[derive(Clone, Serialize)]
pub struct Find {
    #[serde(flatten)]
    treasure: &'static Treasure,
    count: u32,
}

#[derive(Clone, Serialize)]
pub struct TripView {
    kind: TripKind,
    started_at: i64,
    ends_at: i64,
    place: &'static str,
    /// A critter met on the way, or a friend along for the walk.
    critter: Option<TripCritter>,
}

#[derive(Clone, Serialize)]
pub struct TripCritter {
    id: &'static str,
    name: &'static str,
    icon: &'static str,
    companion: bool,
}

#[derive(Clone, Serialize)]
pub struct CritterView {
    #[serde(flatten)]
    critter: &'static Critter,
    friend: bool,
    /// Met, but still shy: its hint shows.
    seen: bool,
    /// Mochi has been to its place (special places stay hidden until open).
    place_known: bool,
    /// Visiting the garden today.
    visiting: bool,
}

#[derive(Clone, Serialize)]
pub struct View {
    power: u32,
    gear_power: u32,
    mood_power: u32,
    weapon: Option<String>,
    charm: Option<String>,
    hat: Option<String>,
    owned: Vec<OwnedItem>,
    items_total: usize,
    finds: Vec<Find>,
    /// Newest first.
    journal: Vec<Entry>,
    trip: Option<TripView>,
    explore_minutes: u32,
    minutes_per_find: u32,
    max_finds: u32,
    max_level: u32,
    /// Blooming sunflowers cheering on the next trip (already in `power`).
    sunflower_power: u32,
    /// Packed from the garden for the next trip.
    pack: Vec<Kind>,
    pack_limit: usize,
    garden: Vec<PlantView>,
    /// Seeds waiting to be planted.
    pouch: Vec<Kind>,
    seeds: &'static [SeedInfo],
    /// Special places: which treasure opens each, and whether it has.
    places: Vec<PlaceView>,
    /// Every treasure found: Mochi wears its explorer's badge.
    badge: bool,
    /// Whether the Explorer's satchel has been earned.
    satchel: bool,
    spare_common: u32,
    spare_rare: u32,
    polish_cost: [u32; MAX_LEVEL as usize],
    wish: Option<Wish>,
    pantry: Vec<(Kind, u32, u32)>,
    treats: Vec<Recipe>,
    treat_limit: usize,
    recipes: Vec<RecipeView>,
    odds: Odds,
    critters: Vec<CritterView>,
    /// Shelby the traveling snail's wares.
    shop: ShopView,
    /// Mochi's room.
    home: HomeView,
    /// Travellers from the road.
    travellers: TravellersView,
}

/// What power does right now, for the journal.
#[derive(Clone, Serialize)]
pub struct Odds {
    /// Percent of finds that are rare, at an ordinary place.
    rare: u32,
    /// Percent of finds that are gear, about.
    gear: u32,
    /// The strongest gear Mochi can find now.
    gear_cap: u32,
    /// (power needed, gear strength it opens), if there's more to open.
    next_gear: Option<(u32, u32)>,
}

#[derive(Clone, Serialize)]
pub struct RecipeView {
    #[serde(flatten)]
    info: &'static RecipeInfo,
    /// Its treasure has been found, so it shows in the kitchen.
    known: bool,
    /// Why it can't be cooked right now, if it can't.
    blocked: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct PlaceView {
    key: &'static str,
    name: &'static str,
    /// The treasure that opens it, if one does.
    treasure: Option<&'static str>,
    /// The power that opens it, if that's what does.
    needs_power: Option<u32>,
    unlocked: bool,
    good_for: &'static str,
}

/// The garden as the pet loop last reported it.
#[derive(Default)]
struct GardenReport {
    plants: Vec<PlantView>,
    pouch: Vec<Kind>,
}

impl GardenReport {
    /// Blooming sunflowers that will cheer on the next trip.
    fn sunflowers(&self) -> Vec<i64> {
        self.plants
            .iter()
            .filter(|p| p.kind == Kind::Sunflower && p.stage == Stage::Fruit)
            .map(|p| p.id)
            .take(MAX_SUNFLOWERS)
            .collect()
    }
}

pub struct Adventure {
    save: Mutex<Save>,
    db: Arc<Db>,
    mood: SharedMood,
    garden: Mutex<GardenReport>,
    /// The story deleted last, with where it was, for undo.
    deleted: Mutex<Option<(usize, Entry)>>,
    /// Your weather city's latitude (the season flips below the equator).
    lat: Mutex<f64>,
}

impl Adventure {
    pub fn load(db: Arc<Db>, mood: SharedMood) -> Adventure {
        let mut save: Save = db.get_state(STATE_KEY).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        // Rewards a collection earned before they existed.
        save.give_paper_hat();
        save.unlock(save.gear_power() + mood_power(mood.lock().map(|m| m.happiness).unwrap_or(50.0)));
        Adventure { save: Mutex::new(save), db, mood, garden: Mutex::new(GardenReport::default()), deleted: Mutex::new(None), lat: Mutex::new(1.0) }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Save> {
        self.save.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn store(&self, save: &Save) {
        if let Ok(json) = serde_json::to_string(save) {
            let _ = self.db.set_state(STATE_KEY, &json);
        }
    }

    /// Remembered from the app, for the season in the view.
    fn latitude(&self) -> f64 {
        *self.lat.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_latitude(&self, lat: f64) {
        *self.lat.lock().unwrap_or_else(|e| e.into_inner()) = lat;
    }

    fn mood_power(&self) -> u32 {
        mood_power(self.mood.lock().map(|m| m.happiness).unwrap_or(50.0))
    }

    fn garden(&self) -> std::sync::MutexGuard<'_, GardenReport> {
        self.garden.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn view(&self) -> View {
        let s = self.lock();
        let garden = self.garden();
        let gear_power = s.gear_power();
        let mood_power = self.mood_power();
        let sunflower_power = garden.sunflowers().len() as u32;
        let power = gear_power + mood_power + sunflower_power;
        let chances = Chances::new(power, &s.perks(), Favour::None, &FriendBonus::of(&s.friends));
        View {
            power,
            gear_power,
            mood_power,
            weapon: s.weapon.clone(),
            charm: s.charm.clone(),
            hat: s.hat.clone(),
            owned: ITEMS
                .iter()
                .filter_map(|item| s.owned.get(item.id).map(|&level| OwnedItem { item, level }))
                .collect(),
            items_total: ITEMS.len(),
            finds: TREASURES.iter().map(|treasure| Find { treasure, count: s.finds.get(treasure.id).copied().unwrap_or(0) }).collect(),
            journal: s.journal.iter().rev().cloned().collect(),
            trip: s.trip.as_ref().map(|t| TripView {
                kind: t.kind,
                started_at: t.started_at,
                ends_at: t.ends_at,
                place: place_at(t.place).0,
                critter: t.critter.as_deref().and_then(critter_by_id).map(|c| TripCritter {
                    id: c.id,
                    name: c.name,
                    icon: c.icon,
                    companion: t.companion,
                }),
            }),
            explore_minutes: EXPLORE_MINUTES,
            minutes_per_find: MINUTES_PER_FIND,
            max_finds: MAX_FINDS,
            max_level: MAX_LEVEL,
            sunflower_power,
            pack: s.pack.clone(),
            pack_limit: PACK_LIMIT,
            garden: garden.plants.clone(),
            pouch: garden.pouch.clone(),
            seeds: SEEDS,
            places: SPECIAL_PLACES
                .iter()
                .map(|p| PlaceView {
                    key: p.key,
                    name: p.en,
                    treasure: if let Needs::Treasure(t) = p.needs { Some(t) } else { None },
                    needs_power: if let Needs::Power(n) = p.needs { Some(n) } else { None },
                    unlocked: s.unlocked.contains(&format!("place:{}", p.key)),
                    good_for: p.good_for,
                })
                .collect(),
            badge: s.unlocked.contains("badge"),
            satchel: s.unlocked.contains("satchel"),
            spare_common: s.spares().0,
            spare_rare: s.spares().1,
            polish_cost: POLISH_COST,
            wish: s.wish.as_ref().map(|(w, _)| w.clone()),
            pantry: [Kind::Strawberry, Kind::Blueberry, Kind::Pumpkin]
                .into_iter()
                .map(|k| (k, s.pantry.get(&k).copied().unwrap_or(0), pantry_cap(k)))
                .collect(),
            treats: s.treats.clone(),
            treat_limit: TREAT_LIMIT,
            recipes: RECIPES
                .iter()
                .map(|info| RecipeView { info, known: s.knows(info), blocked: s.can_cook(info).err() })
                .collect(),
            odds: Odds {
                rare: (chances.rare * 100.0).round() as u32,
                gear: (chances.gear_share() * 100.0).round() as u32,
                gear_cap: gear_cap(power),
                next_gear: next_gear(power),
            },
            critters: CRITTERS
                .iter()
                .map(|critter| CritterView {
                    critter,
                    friend: s.friends.contains(critter.id),
                    seen: s.seen.contains(critter.id),
                    place_known: match SPECIAL_PLACES.iter().find(|p| p.en == critter.place) {
                        Some(p) => s.unlocked.contains(&format!("place:{}", p.key)),
                        None => true,
                    },
                    visiting: s.visit.day == crate::season::date(chrono::Local::now()).to_string()
                        && s.visit.id.as_deref() == Some(critter.id),
                })
                .collect(),
            shop: {
                let today = crate::season::date(chrono::Local::now());
                s.shop_view(today, s.snail_here(today), crate::season::Season::of(today, self.latitude()))
            },
            home: s.home_view(),
            travellers: s.travellers_view(),
        }
    }

    /// Something turned up under the little fir: a common treasure.
    pub fn under_the_fir(&self, app: &AppHandle) {
        let pool: Vec<&Treasure> = TREASURES.iter().filter(|t| t.everyday() && !t.rare).collect();
        let t = pool[rand::rng().random_range(0..pool.len())];
        {
            let mut s = self.lock();
            *s.finds.entry(t.id.into()).or_default() += 1;
            self.store(&s);
        }
        notice::show(app, Notice::new("fir", "🌲", format!("Look what was under the little fir: {} {}!", t.icon, a(&t.name.to_lowercase()))).button("dismiss", "Ooh!"));
        self.changed(app);
    }

    /// Whether Shelby is in the garden on this day.
    pub fn snail_here(&self, date: chrono::NaiveDate) -> bool {
        self.lock().snail_here(date)
    }

    /// Shelby is here: Mochi tells you, once a visit.
    pub fn snail_arrived(&self, app: &AppHandle) {
        let today = crate::season::date(chrono::Local::now());
        let first = {
            let mut s = self.lock();
            if !s.snail_here(today) {
                return;
            }
            let first_ever = s.shop.day.is_empty();
            if !s.announce_shop(today) {
                return;
            }
            self.store(&s);
            first_ever
        };
        let text = if first {
            "A traveling snail named Shelby just crawled into the garden! It trades rare seeds and snail-made gear for our extra treasures. It'll stay until the end of the day, and comes back every few days."
        } else {
            "Shelby the traveling snail is visiting the garden today! Want to see what it brought?"
        };
        notice::show(app, Notice::new("shelby", "🐌", text).button("journal:shop", "See wares").button("dismiss", "Later"));
        self.changed(app);
    }

    /// The friend visiting the garden on this day, if any.
    pub fn visitor(&self, date: chrono::NaiveDate) -> Option<&'static Critter> {
        let mut s = self.lock();
        let (critter, changed) = s.visitor(date, &mut rand::rng());
        if changed {
            self.store(&s);
        }
        critter
    }

    /// A friend is visiting: it gives its gift and Mochi tells you, once a visit.
    pub fn friend_arrived(&self, app: &AppHandle) {
        let today = crate::season::date(chrono::Local::now());
        let (critter, gift, first) = {
            let mut s = self.lock();
            let (Some(critter), _) = s.visitor(today, &mut rand::rng()) else { return };
            if s.visit.announced {
                return;
            }
            s.visit.announced = true;
            let gift = gift(critter, &mut rand::rng(), Some(crate::season::current(app)));
            if let Loot::Treasure { id } = &gift {
                *s.finds.entry(id.clone()).or_default() += 1;
            }
            let first = s.unlocked.insert("friend-visit".into());
            self.store(&s);
            (critter, gift, first)
        };
        let pet = app.state::<PetHandle>();
        match &gift {
            Loot::Seed { seed } => {
                let _ = pet.tx.send(Cmd::Seeds(vec![*seed]));
            }
            Loot::Berries { count } => {
                let _ = pet.tx.send(Cmd::Berries(*count));
            }
            _ => {}
        }
        let name = critter.name.to_lowercase();
        let mut text = format!("{} My friend the {name} came to visit the garden! It brought us {}.", critter.icon, gift.words());
        if first {
            text.push_str(" Friends from our trips drop by now and then, and stay for the day.");
        }
        notice::show(app, Notice::new("friend-visit", critter.icon, text).button("journal:friends", "See friends").button("dismiss", "Hi!"));
        self.changed(app);
    }

    /// Trades extra treasures with Shelby.
    pub fn buy(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let today = crate::season::date(chrono::Local::now());
        let bought = {
            let mut s = self.lock();
            if !s.snail_here(today) {
                return Err("Shelby has moved on for now".into());
            }
            let bought = s.buy(id, today, crate::season::current(app))?;
            self.store(&s);
            bought
        };
        let text = match bought {
            Bought::Seed(kind) => {
                let _ = app.state::<PetHandle>().tx.send(Cmd::Seeds(vec![kind]));
                format!("{} A {} seed from Shelby! I'll plant it right away.", seed_info(kind).icon, seed_info(kind).name.to_lowercase())
            }
            Bought::Gear(item) => format!("{} Shelby gave me its {}! Thank you, Shelby~", item.icon, item.name.to_lowercase()),
            Bought::Place(place) => format!("Shelby's old map shows the way to {place}! I can go there now."),
            Bought::Furniture(f) => format!("{} Shelby helped me carry the {} home! It's in my room now.", f.icon, f.name.to_lowercase()),
        };
        notice::show(app, Notice::new("shelby", "🐌", text).button("dismiss", "Yay!"));
        self.check_power(app);
        self.changed(app);
        Ok(())
    }

    /// On a holiday, Mochi gives you its keepsake, once a year. Returns a
    /// line about it for the greeting.
    pub fn holiday_gift(&self, app: &AppHandle, holiday: crate::season::Holiday, chinese: bool) -> Option<String> {
        let t = holiday_keepsake(holiday)?;
        let year = crate::season::date(chrono::Local::now()).format("%Y").to_string();
        {
            let mut s = self.lock();
            if !s.unlocked.insert(format!("gift:{}:{year}", t.id)) {
                return None;
            }
            *s.finds.entry(t.id.into()).or_default() += 1;
            self.store(&s);
        }
        self.changed(app);
        Some(if chinese {
            format!("{} 我给你准备了一份小礼物：{}！放在我的宝贝里啦。", t.icon, t.name)
        } else {
            format!("{} I found something for you: {}! It's with my treasures now.", t.icon, a(&t.name.to_lowercase()))
        })
    }

    /// The pet loop tells us what's growing, for the journal and for sunflowers.
    pub fn garden_report(&self, app: &AppHandle, plants: Vec<PlantView>, pouch: Vec<Kind>) {
        {
            let mut g = self.garden();
            if g.plants == plants && g.pouch == pouch {
                return;
            }
            *g = GardenReport { plants, pouch };
        }
        self.changed(app);
    }

    /// What Mochi plays with in a gear moment at home for this slot: usually
    /// what it has on, sometimes something else it owns (see pick_moment_gear).
    pub fn moment_gear(&self, slot: Slot) -> Option<&'static str> {
        let s = self.lock();
        let equipped = match slot {
            Slot::Weapon => &s.weapon,
            Slot::Charm => &s.charm,
            Slot::Hat => &s.hat,
        };
        pick_moment_gear(slot, equipped.as_deref(), &s.owned, &mut rand::rng())
    }

    pub fn pack_room(&self) -> bool {
        self.lock().pack.len() < PACK_LIMIT
    }

    /// Packs something from the garden for the next trip; false if the pack is full.
    pub fn pack(&self, app: &AppHandle, kind: Kind) -> bool {
        {
            let mut s = self.lock();
            if s.pack.len() >= PACK_LIMIT {
                return false;
            }
            s.pack.push(kind);
            self.store(&s);
        }
        self.changed(app);
        true
    }

    /// Crafts a piece of furniture from spare treasures.
    pub fn make_furniture(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        {
            let mut s = self.lock();
            s.make_furniture(id)?;
            self.store(&s);
        }
        self.changed(app);
        Ok(())
    }

    /// Puts a piece in its spot, or clears an optional one.
    pub fn place_furniture(&self, app: &AppHandle, spot: Spot, id: Option<&str>) -> Result<(), String> {
        {
            let mut s = self.lock();
            s.place_furniture(spot, id)?;
            self.store(&s);
        }
        self.changed(app);
        Ok(())
    }

    /// Gives a traveller the spare treasures it asked for.
    pub fn give_traveller(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        {
            let mut s = self.lock();
            s.give_traveller(id)?;
            self.store(&s);
        }
        self.changed(app);
        Ok(())
    }

    /// What the room looks like, for the garden's cottage.
    pub fn home_look(&self) -> HomeLook {
        self.lock().home_look()
    }

    fn changed(&self, app: &AppHandle) {
        let _ = app.emit("home", self.home_look());
        let _ = app.emit("adventure-changed", self.view());
    }

    pub fn trip(&self) -> Option<Trip> {
        self.lock().trip.clone()
    }

    /// Puts an owned item in its slot, or empties the slot with `None`.
    pub fn equip(&self, app: &AppHandle, slot: Slot, id: Option<String>) -> Result<(), String> {
        {
            let mut s = self.lock();
            if let Some(id) = &id {
                let item = item_by_id(id).ok_or("no such item")?;
                if item.slot != slot || !s.owned.contains_key(id) {
                    return Err("Mochi doesn't have that".into());
                }
            }
            *s.slot_mut(slot) = id;
            self.store(&s);
        }
        self.check_power(app);
        self.changed(app);
        Ok(())
    }

    /// Keeps a harvest in the pantry for cooking; false if there's no room.
    pub fn stash(&self, app: &AppHandle, kind: Kind) -> bool {
        {
            let mut s = self.lock();
            let have = s.pantry.get(&kind).copied().unwrap_or(0);
            if have >= pantry_cap(kind) {
                return false;
            }
            s.pantry.insert(kind, have + 1);
            self.store(&s);
        }
        self.changed(app);
        true
    }

    /// Mochi cooks something: the ingredients are used up, and the dish is
    /// eaten now or packed for the next trip.
    pub fn cook(&self, app: &AppHandle, recipe: Recipe) -> Result<(), String> {
        let info = recipe_info(recipe);
        {
            let mut s = self.lock();
            if s.trip.is_some() {
                return Err("Mochi is out exploring; it can cook when it's home".into());
            }
            s.cook(info)?;
            self.store(&s);
        }
        if let Ok(mut mood) = self.mood.lock() {
            match recipe {
                Recipe::ForestSoup => {
                    mood.feed(100.0);
                    mood.cheer(10.0);
                }
                Recipe::Cookies => mood.cheer(30.0),
                _ => mood.cheer(5.0),
            }
        }
        let _ = app.state::<PetHandle>().tx.send(Cmd::Cook);
        let text = match recipe {
            Recipe::Cookies => format!("{} I baked pebble cookies! One for me, and this one's for you~", info.icon),
            Recipe::ForestSoup => format!("{} Forest soup, all gone! I feel full of beans now.", info.icon),
            _ => format!("{} I made {}! It's packed for our next adventure.", info.icon, info.name.to_lowercase()),
        };
        notice::show(app, Notice::new("cooking", "🍳", text).button("dismiss", "Yum!"));
        self.changed(app);
        Ok(())
    }

    pub fn polish(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        {
            let mut s = self.lock();
            s.polish(id)?;
            self.store(&s);
        }
        self.check_power(app);
        self.changed(app);
        Ok(())
    }

    /// Opens places Mochi's power now reaches, with a notice. Waits while
    /// Mochi is away: the trip home checks too, and tells about it then.
    pub fn check_power(&self, app: &AppHandle) {
        let lines = {
            let mut s = self.lock();
            if s.trip.is_some() {
                return;
            }
            let power = s.gear_power() + self.mood_power() + self.garden().sunflowers().len() as u32;
            let lines = s.unlock(power);
            if lines.is_empty() {
                return;
            }
            self.store(&s);
            lines
        };
        notice::show(
            app,
            Notice::new("adventure", "🗺", lines.join("\n")).button("journal:open", "Journal").button("dismiss", "Yay!"),
        );
        self.changed(app);
    }

    /// Deletes a story from the journal. Only the record goes: what the trip
    /// found and unlocked is kept.
    pub fn delete_story(&self, app: &AppHandle, at: i64) -> Result<(), String> {
        {
            let mut s = self.lock();
            let i = s.journal.iter().position(|e| e.at == at).ok_or("That story is already gone")?;
            let entry = s.journal.remove(i);
            self.store(&s);
            *self.deleted.lock().unwrap_or_else(|e| e.into_inner()) = Some((i, entry));
        }
        self.changed(app);
        Ok(())
    }

    /// Puts the story deleted last back where it was.
    pub fn undo_delete(&self, app: &AppHandle) -> Result<(), String> {
        {
            let mut s = self.lock();
            let (i, entry) = self.deleted.lock().unwrap_or_else(|e| e.into_inner()).take().ok_or("Nothing to undo")?;
            if !s.journal.iter().any(|e| e.at == entry.at) {
                let i = i.min(s.journal.len());
                s.journal.insert(i, entry);
                self.store(&s);
            }
        }
        self.changed(app);
        Ok(())
    }

    /// Makes a wish for the next trip, or takes it back (and the treasure) with None.
    pub fn wish(&self, app: &AppHandle, wish: Option<Wish>) -> Result<(), String> {
        {
            let mut s = self.lock();
            match wish {
                Some(w) => s.make_wish(w)?,
                None => s.take_back_wish(),
            }
            self.store(&s);
        }
        self.changed(app);
        Ok(())
    }

    /// Sends Mochi out. A walk already under way ends first (it still counts).
    pub fn start(&self, app: &AppHandle, kind: TripKind, minutes: u32) {
        if self.trip().is_some_and(|t| t.kind == TripKind::Explore) {
            self.finish(app, TripKind::Explore);
        }
        {
            let mut s = self.lock();
            if s.trip.is_some() {
                return;
            }
            let now = db::now();
            let mut rng = rand::rng();
            let special = s.special_places();
            let wished = match &s.wish {
                Some((Wish::Place { treasure }, _)) => SPECIAL_PLACES.iter().position(|p| p.key == treasure).map(|i| PLACES.len() + i),
                _ => None,
            };
            if wished.is_some() {
                s.wish = None;
            }
            let place = if let Some(place) = wished {
                place
            } else if !special.is_empty() && rng.random_bool(SPECIAL_PLACE_CHANCE) {
                special[rng.random_range(0..special.len())]
            } else {
                rng.random_range(0..PLACES.len())
            };
            // The place's critter may be out, if it isn't a friend yet;
            // otherwise a friend sometimes comes along.
            let (mut critter, mut companion) = (None, false);
            // A tulip in the pack: a friend always comes along.
            let tulip = s.pack.contains(&Kind::Tulip);
            match critter_at(place_at(place).0) {
                Some(c) if !s.friends.contains(c.id) && rng.random_bool(MEET_CHANCE) => critter = Some(c.id.to_string()),
                _ if !s.friends.is_empty() && (tulip || rng.random_bool(COMPANION_CHANCE)) => {
                    let friends: Vec<&String> = s.friends.iter().collect();
                    critter = Some(friends[rng.random_range(0..friends.len())].clone());
                    companion = true;
                }
                _ => {}
            }
            s.trip = Some(Trip { kind, started_at: now, ends_at: now + minutes as i64 * 60, place, critter, companion });
            self.store(&s);
        }
        let _ = app.state::<PetHandle>().tx.send(Cmd::Explore(true));
        self.changed(app);
    }

    /// Brings Mochi home from a trip of this kind, with whatever it found
    /// in the time it was away.
    pub fn finish(&self, app: &AppHandle, kind: TripKind) {
        let settings = app.state::<SettingsStore>().get();
        let chinese = settings.language == Language::Zh;
        let (entry, weapon, keepsake, won_with) = {
            let mut s = self.lock();
            let Some(trip) = s.trip.take_if(|t| t.kind == kind) else {
                return;
            };
            let now = db::now();
            let minutes = ((now.min(trip.ends_at) - trip.started_at).max(0) / 60) as u32;
            let mut finds = (minutes / MINUTES_PER_FIND).min(MAX_FINDS);
            let mut power = s.gear_power() + self.mood_power();
            let mut perks = s.perks();
            // The garden's help is used up only by a trip long enough to find something.
            let mut boosts = Vec::new();
            let mut lucky = false;
            let mut treats = Vec::new();
            if finds > 0 {
                for treat in std::mem::take(&mut s.treats) {
                    match treat {
                        Recipe::AcornCake => finds += 2,
                        Recipe::BlueberryPie => perks.push(Perk::Rarer),
                        Recipe::PumpkinFeast => {
                            finds += 3;
                            perks.push(Perk::Rarer);
                        }
                        _ => {}
                    }
                    treats.push(treat);
                }
                if let Some((Wish::Luck, _)) = s.wish {
                    s.wish = None;
                    perks.push(Perk::Rarer);
                    lucky = true;
                }
                let sunflowers = self.garden().sunflowers();
                power += sunflowers.len() as u32;
                boosts.extend(sunflowers.iter().map(|_| Kind::Sunflower));
                if !sunflowers.is_empty() {
                    let _ = app.state::<PetHandle>().tx.send(Cmd::Wither(sunflowers));
                }
                for packed in std::mem::take(&mut s.pack) {
                    match packed {
                        Kind::Mint => finds += 1,
                        Kind::Pumpkin => finds += 2,
                        Kind::Moonflower => perks.push(Perk::Rarer),
                        _ => {}
                    }
                    boosts.push(packed);
                }
            }
            let (place, place_zh, favour) = place_at(trip.place);
            let season = crate::season::Season::of(crate::season::date(chrono::Local::now()), crate::season::latitude(app));
            let mut loot = roll_loot(&mut rand::rng(), finds, power, &perks, &s.owned, favour, &FriendBonus::of(&s.friends), Some(season));
            // A critter only counts on a trip long enough to find something.
            let mut won_with = None;
            let meeting = trip.critter.as_deref().and_then(critter_by_id).filter(|_| finds > 0).map(|c| {
                if trip.companion {
                    return Meeting { id: c.id.into(), befriended: false, companion: true };
                }
                let along = Along {
                    gear: [&s.weapon, &s.charm, &s.hat].into_iter().flatten().map(String::as_str).collect(),
                    treats: &treats,
                    boosts: &boosts,
                    night: crate::garden::is_night(),
                };
                won_with = won_over(c, &along);
                Meeting { id: c.id.into(), befriended: won_with.is_some(), companion: false }
            });
            if let Some(m) = &meeting {
                if m.befriended {
                    s.friends.insert(m.id.clone());
                    s.seen.remove(&m.id);
                } else if !m.companion {
                    s.seen.insert(m.id.clone());
                }
            }
            // A traveller on the road, now and then; its gift joins the finds.
            let traveller = if finds > 0 { s.meet_traveller(&mut rand::rng(), &mut loot, Some(season), now) } else { None };
            s.keep(&loot);
            let unlocks = s.unlock(power);
            let rare = loot.iter().filter(|l| is_rare(l)).count() as u32;
            let weapon = s.weapon.as_deref().and_then(item_by_id);
            let story = plain_story(place, place_zh, weapon, &loot, chinese);
            let entry = Entry { at: now, minutes, place: place.into(), story, loot, power, boosts, unlocks, lucky, treats, rare, meeting, traveller };
            // Now and then the story mentions something from the collection.
            let keepsake = rand::rng().random_bool(0.35).then(|| s.collection()).flatten();
            s.journal.push(entry.clone());
            let excess = s.journal.len().saturating_sub(JOURNAL_LIMIT);
            s.journal.drain(..excess);
            self.store(&s);
            (entry, weapon, keepsake, won_with)
        };

        let found: Vec<String> = entry.loot.iter().map(Loot::describe).collect();
        let mut found_line = if found.is_empty() { String::new() } else { format!("\nFound: {}", found.join(", ")) };
        match entry.rare {
            0 => {}
            1 => found_line.push_str("\nA rare find!"),
            n => found_line.push_str(&format!("\n{n} rare finds!")),
        }
        if let Some(m) = &entry.meeting {
            found_line.push_str(&format!("\n{}", m.line(won_with.as_deref())));
        }
        let mut unlock_lines = String::new();
        for line in &entry.unlocks {
            unlock_lines.push_str(&format!("\n{line}"));
        }
        let notice = move |text: &str, traveller: Option<&str>| {
            let traveller = traveller.map_or_else(String::new, |t| format!("\n{t}"));
            Notice::new("adventure", "🗺", format!("{text}{found_line}{traveller}{unlock_lines}"))
                .button("journal:open", "Journal")
                .button("dismiss", "Yay!")
        };
        let hello = if chinese { "我回来啦！".to_string() } else { format!("I'm back from {}!", entry.place) };
        // A real trip gets a story from the AI (it replaces this notice);
        // a short one, or no AI installed, keeps the plain line.
        let telling = entry.minutes >= MINUTES_PER_FIND && crate::llm::chat_ready(app);
        // While the model is still naming a newcomer, its name stays out.
        let first_line = entry.traveller.as_ref().map(|t| if telling { t.teaser() } else { t.line.clone() });
        notice::show(app, notice(if telling { &hello } else { &entry.story }, first_line.as_deref()));
        let pet = app.state::<PetHandle>();
        let _ = pet.tx.send(Cmd::Explore(false));
        let berries: u32 = entry.loot.iter().map(|l| if let Loot::Berries { count } = l { *count } else { 0 }).sum();
        if berries > 0 {
            let _ = pet.tx.send(Cmd::Berries(berries));
        }
        let seeds: Vec<Kind> = entry.loot.iter().filter_map(|l| if let Loot::Seed { seed } = l { Some(*seed) } else { None }).collect();
        if !seeds.is_empty() {
            let _ = pet.tx.send(Cmd::Seeds(seeds));
        }
        self.changed(app);

        if !telling {
            return;
        }
        let app = app.clone();
        let words: Vec<String> = entry.loot.iter().map(Loot::words).collect();
        let weapon = weapon.map(|w| w.name.to_lowercase());
        let meeting = entry.meeting.as_ref().map(Meeting::story);
        tauri::async_runtime::spawn(async move {
            let adventure = app.state::<Adventure>();
            let brain = app.state::<Brain>();
            // The model tells the traveller's part first, so the story can use it.
            let mut traveller = entry.traveller.clone();
            if let Some(enc) = traveller.as_mut() {
                let (about, taken) = {
                    let s = adventure.lock();
                    let about = s.travellers.roster.iter().find(|t| t.id == enc.id).map(Traveller::about);
                    (about, s.traveller_names())
                };
                let told = brain.traveller_told(&app, enc, about.as_deref(), &taken, chinese).await;
                let mut s = adventure.lock();
                s.apply_told(enc, told);
                if let Some(e) = s.journal.iter_mut().find(|e| e.at == entry.at) {
                    e.traveller = Some(enc.clone());
                }
                adventure.store(&s);
            }
            let met = traveller.as_ref().map(Encounter::story);
            let story = brain
                .trip_story(&app, &entry.place, entry.minutes, entry.power, weapon.as_deref(), &words, keepsake.as_deref(), meeting.as_deref(), met.as_deref())
                .await;
            let story = story.unwrap_or(entry.story.clone());
            {
                let mut s = adventure.lock();
                if let Some(e) = s.journal.iter_mut().find(|e| e.at == entry.at) {
                    e.story = story.clone();
                }
                adventure.store(&s);
            }
            notice::show(&app, notice(&story, traveller.as_ref().map(|t| t.line.as_str())));
            adventure.changed(&app);
        });
    }

    /// A line for the chat, so Mochi knows where it is or where it's been.
    pub fn chat_line(&self) -> Option<String> {
        let s = self.lock();
        let now = db::now();
        if let Some(t) = &s.trip {
            let left = ((t.ends_at - now).max(0) + 59) / 60;
            return Some(format!(
                "Right now you're out exploring {} (back in about {left} min), chatting with your human from the trail.",
                place_at(t.place).0
            ));
        }
        let mut parts = Vec::new();
        if let Some(last) = s.journal.last().filter(|e| now - e.at < 3 * 3600) {
            parts.push(format!("Your latest adventure, {} min ago: {}", (now - last.at) / 60, last.story));
        }
        let today = crate::season::date(chrono::Local::now()).to_string();
        if let Some(c) = s.visit.id.as_deref().filter(|_| s.visit.day == today).and_then(critter_by_id) {
            parts.push(format!("Your friend the {} is visiting your garden today.", c.name.to_lowercase()));
        }
        if let Some(line) = s.travellers_line() {
            parts.push(line);
        }
        if let Some(collection) = s.collection() {
            parts.push(format!(
                "Treasures you've found on adventures and keep at home: {collection}. Mention them only when it fits."
            ));
        }
        (!parts.is_empty()).then(|| parts.join(" "))
    }
}

/// Picks up a trip left over from the last run, then watches walks so Mochi
/// comes home on time.
pub fn spawn(app: AppHandle) {
    let adventure = app.state::<Adventure>();
    match adventure.trip() {
        // Focus sessions don't survive a restart, so Mochi comes home now.
        Some(t) if t.kind == TripKind::Focus => adventure.finish(&app, TripKind::Focus),
        Some(t) if db::now() < t.ends_at => {
            let _ = app.state::<PetHandle>().tx.send(Cmd::Explore(true));
        }
        Some(_) => adventure.finish(&app, TripKind::Explore),
        None => {}
    }
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let adventure = app.state::<Adventure>();
            if adventure.trip().is_some_and(|t| t.kind == TripKind::Explore && db::now() >= t.ends_at) {
                adventure.finish(&app, TripKind::Explore);
            }
            // Happiness and sunflowers change power too.
            adventure.check_power(&app);
        }
    });
}

/// Three times in four the equipped piece, else anything else owned in that
/// slot (so a big collection shows its variety). Never something not yet found.
fn pick_moment_gear(slot: Slot, equipped: Option<&str>, owned: &std::collections::BTreeMap<String, u32>, rng: &mut impl Rng) -> Option<&'static str> {
    let mine: Vec<&'static str> = ITEMS.iter().filter(|i| i.slot == slot && owned.contains_key(i.id)).map(|i| i.id).collect();
    let worn = equipped.and_then(|e| mine.iter().copied().find(|&id| id == e));
    match worn {
        Some(w) if mine.len() == 1 || rng.random_bool(0.75) => Some(w),
        _ if mine.is_empty() => None,
        _ => Some(mine[rng.random_range(0..mine.len())]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gear_moments_mostly_use_what_is_equipped() {
        let owned: BTreeMap<String, u32> = ["twig_sword", "bubble_wand", "toy_hammer", "paper_hat"].iter().map(|id| (id.to_string(), 0)).collect();
        let mut rng = rand::rng();
        let picks: Vec<_> = (0..2000).map(|_| pick_moment_gear(Slot::Weapon, Some("bubble_wand"), &owned, &mut rng).unwrap()).collect();
        let worn = picks.iter().filter(|&&p| p == "bubble_wand").count();
        // 75% plus its share of the other quarter: about 83%.
        assert!((1500..1800).contains(&worn), "{worn}");
        // Only gear Mochi owns, in the right slot.
        assert!(picks.iter().all(|p| ["twig_sword", "bubble_wand", "toy_hammer"].contains(p)));
        assert!(picks.contains(&"toy_hammer"));
        // Nothing owned in a slot: no moment for it. Nothing equipped: something owned.
        assert_eq!(pick_moment_gear(Slot::Charm, None, &owned, &mut rng), None);
        assert_eq!(pick_moment_gear(Slot::Hat, None, &owned, &mut rng), Some("paper_hat"));
    }
    use std::collections::BTreeMap;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    #[test]
    fn no_time_away_finds_nothing() {
        let mut rng = StdRng::seed_from_u64(1);
        assert!(roll_loot(&mut rng, 0, 10, &[Perk::ExtraFind], &BTreeMap::new(), Favour::None, &FriendBonus::default(), None).is_empty());
    }

    #[test]
    fn gear_never_goes_past_max_level() {
        let mut rng = StdRng::seed_from_u64(2);
        let mut save = Save::default();
        for _ in 0..400 {
            let loot = roll_loot(&mut rng, 12, 20, &[Perk::Rarer], &save.owned, Favour::Gear, &FriendBonus::default(), None);
            save.keep(&loot);
        }
        assert!(save.owned.values().all(|l| *l <= MAX_LEVEL));
        // After that many trips everything has been found, except the satchel,
        // which is only ever earned, and what only Shelby sells.
        assert_eq!(save.owned.len(), ITEMS.len() - 1 - SNAIL_ONLY.len());
        assert!(!save.owned.contains_key(SATCHEL));
    }

    #[test]
    fn one_trip_cant_upgrade_the_same_gear_past_the_cap() {
        let mut rng = StdRng::seed_from_u64(3);
        let owned: BTreeMap<String, u32> = ITEMS.iter().map(|i| (i.id.to_string(), MAX_LEVEL - 1)).collect();
        for _ in 0..50 {
            let loot = roll_loot(&mut rng, 12, 20, &[], &owned, Favour::None, &FriendBonus::default(), None);
            let mut seen = BTreeMap::new();
            for l in &loot {
                if let Loot::Gear { id, level } = l {
                    assert_eq!(*level, MAX_LEVEL);
                    *seen.entry(id.clone()).or_insert(0) += 1;
                }
            }
            assert!(seen.values().all(|n| *n == 1));
        }
    }

    #[test]
    fn power_counts_equipped_gear_and_levels() {
        let mut save = Save::default();
        // The twig sword and the paper hat.
        assert_eq!(save.gear_power(), 2);
        save.owned.insert("compass".into(), 2);
        save.charm = Some("compass".into());
        assert_eq!(save.gear_power(), 1 + 3 + 2 + 1);
        assert_eq!(save.perks(), vec![Perk::None, Perk::ExtraFind, Perk::None]);
    }

    #[test]
    fn old_saves_get_the_paper_hat_once() {
        let mut save: Save = serde_json::from_str(r#"{"owned":{"twig_sword":0},"weapon":"twig_sword","charm":null,"trip":null}"#).unwrap();
        assert_eq!(save.hat, None);
        save.give_paper_hat();
        assert_eq!(save.hat.as_deref(), Some(PAPER_HAT));
        // Taken off, it stays off.
        save.hat = None;
        save.give_paper_hat();
        assert_eq!(save.hat, None);
        assert!(save.owned.contains_key(PAPER_HAT));
    }

    #[test]
    fn hats_are_lighter_than_other_gear() {
        assert!(ITEMS.iter().filter(|i| i.slot == Slot::Hat).all(|i| (1..=3).contains(&i.power)));
    }

    #[test]
    fn new_gear_fills_an_empty_slot_only() {
        let mut save = Save::default();
        save.keep(&[Loot::Gear { id: "tiny_bell".into(), level: 0 }, Loot::Gear { id: "toy_hammer".into(), level: 0 }]);
        assert_eq!(save.charm.as_deref(), Some("tiny_bell"));
        assert_eq!(save.weapon.as_deref(), Some("twig_sword"));
    }

    #[test]
    fn berries_are_capped() {
        let mut rng = StdRng::seed_from_u64(4);
        for _ in 0..50 {
            let loot = roll_loot(&mut rng, 12, 0, &[Perk::MoreBerries, Perk::MoreBerries], &BTreeMap::new(), Favour::None, &FriendBonus::default(), None);
            let berries: Vec<_> = loot.iter().filter(|l| matches!(l, Loot::Berries { .. })).collect();
            assert!(berries.len() <= 1);
            if let Some(Loot::Berries { count }) = berries.first() {
                assert!(*count >= 1 && *count <= MAX_BERRIES);
            }
        }
    }

    #[test]
    fn collecting_unlocks_places_the_satchel_and_the_badge_once() {
        let mut save = Save::default();
        save.finds.insert("crystal".into(), 1);
        assert_eq!(save.unlock(0).len(), 1);
        assert_eq!(save.special_places(), vec![PLACES.len()]);
        assert_eq!(place_at(PLACES.len()).2, Favour::Rare);
        assert!(save.unlock(0).is_empty(), "each reward only once");

        for t in TREASURES.iter().filter(|t| !t.rare) {
            save.finds.insert(t.id.into(), 1);
        }
        assert_eq!(save.unlock(0).len(), 1);
        assert_eq!(save.charm.as_deref(), Some(SATCHEL));

        for t in TREASURES {
            save.finds.insert(t.id.into(), 1);
        }
        // Three more places and the badge.
        assert_eq!(save.unlock(0).len(), 4);
        assert!(save.unlocked.contains("badge"));
    }

    #[test]
    fn power_opens_the_mountain_and_the_clouds_for_good() {
        let mut save = Save::default();
        assert!(save.unlock(12).is_empty());
        assert_eq!(save.unlock(13).len(), 1);
        assert_eq!(save.unlock(19).len(), 0, "the mountain only once");
        assert_eq!(save.unlock(20).len(), 1);
        // Power dropping again doesn't close anything.
        assert!(save.unlock(0).is_empty());
        let places: Vec<Favour> = save.special_places().into_iter().map(|i| place_at(i).2).collect();
        assert_eq!(places, vec![Favour::Summit, Favour::Clouds]);
        save.finds.insert("pebble".into(), 2);
        assert!(save.make_wish(Wish::Place { treasure: "clouds".into() }).is_ok());
    }

    #[test]
    fn the_mountain_top_gives_two_more_finds() {
        let mut a = StdRng::seed_from_u64(7);
        let mut b = StdRng::seed_from_u64(7);
        let finds = |loot: &[Loot]| loot.iter().filter(|l| !matches!(l, Loot::Berries { .. })).count();
        let (mut plain, mut summit) = (0, 0);
        for _ in 0..200 {
            plain += finds(&roll_loot(&mut a, 3, 10, &[], &BTreeMap::new(), Favour::None, &FriendBonus::default(), None));
            summit += finds(&roll_loot(&mut b, 3, 10, &[], &BTreeMap::new(), Favour::Summit, &FriendBonus::default(), None));
        }
        assert!(summit > plain + 200, "{summit} vs {plain}");
    }

    #[test]
    fn weak_mochi_finds_only_weak_gear() {
        let mut rng = StdRng::seed_from_u64(8);
        for _ in 0..300 {
            for l in roll_loot(&mut rng, 12, 1, &[Perk::Rarer], &BTreeMap::new(), Favour::Gear, &FriendBonus::default(), None) {
                if let Loot::Gear { id, .. } = l {
                    assert!(item_by_id(&id).unwrap().power <= 2, "{id}");
                }
            }
        }
        assert_eq!((gear_cap(4), gear_cap(5), gear_cap(9), gear_cap(13)), (2, 3, 4, 5));
        assert_eq!(next_gear(10), Some((13, 5)));
        assert_eq!(next_gear(13), None);
    }

    #[test]
    fn rare_finds_are_rare_treasures_seeds_and_strong_gear() {
        assert!(is_rare(&Loot::Treasure { id: "crystal".into() }));
        assert!(!is_rare(&Loot::Treasure { id: "acorn".into() }));
        assert!(is_rare(&Loot::Gear { id: "star_pin".into(), level: 0 }));
        assert!(!is_rare(&Loot::Gear { id: "twig_sword".into(), level: 1 }));
        assert!(!is_rare(&Loot::Berries { count: 2 }));
    }

    #[test]
    fn polishing_spends_only_spare_common_treasures() {
        let mut save = Save::default();
        save.finds.insert("acorn".into(), 3);
        save.finds.insert("pebble".into(), 2);
        save.finds.insert("crystal".into(), 4);
        assert_eq!(save.spares(), (3, 3));
        assert_eq!(save.polish("twig_sword"), Ok(1));
        assert_eq!((save.finds["acorn"], save.finds["pebble"], save.finds["crystal"]), (1, 1, 4));
        assert!(save.polish("twig_sword").is_err(), "not enough spares for +2");
        assert!(save.polish("compass").is_err(), "not owned");
    }

    #[test]
    fn a_wish_costs_a_spare_and_taking_it_back_refunds_it() {
        let mut save = Save::default();
        assert!(save.make_wish(Wish::Luck).is_err(), "no spares");
        save.finds.insert("crystal".into(), 2);
        assert!(save.make_wish(Wish::Place { treasure: "moonstone".into() }).is_err(), "not unlocked");
        save.unlock(0);
        save.make_wish(Wish::Place { treasure: "crystal".into() }).unwrap();
        assert_eq!(save.finds["crystal"], 1);
        assert!(save.make_wish(Wish::Luck).is_err(), "one wish at a time");
        save.take_back_wish();
        assert_eq!((save.finds["crystal"], save.wish.is_none()), (2, true));
    }

    #[test]
    fn cooking_uses_extras_and_pantry_and_respects_the_treat_limit() {
        let mut save = Save::default();
        let cake = recipe_info(Recipe::AcornCake);
        assert!(!save.knows(cake));
        save.finds.insert("acorn".into(), 3);
        assert!(save.knows(cake));
        assert!(save.cook(cake).is_err(), "only 2 extra acorns, no strawberries");
        save.pantry.insert(Kind::Strawberry, 2);
        save.finds.insert("acorn".into(), 5);
        save.cook(cake).unwrap();
        assert_eq!((save.finds["acorn"], save.pantry[&Kind::Strawberry], save.treats.len()), (3, 0, 1));
        save.pantry.insert(Kind::Strawberry, 4);
        save.cook(cake).unwrap();
        assert!(save.cook(cake).is_err(), "backpack holds two treats");
    }

    #[test]
    fn every_critter_lives_somewhere_real_and_likes_real_things() {
        let places: Vec<&str> = PLACES.iter().map(|p| p.0).chain(SPECIAL_PLACES.iter().map(|p| p.en)).collect();
        assert_eq!(CRITTERS.len(), places.len(), "one critter per place");
        for c in CRITTERS {
            assert!(places.contains(&c.place), "{}", c.id);
            assert_eq!(critter_at(c.place).map(|x| x.id), Some(c.id), "one per place");
            for like in c.likes {
                if let Likes::Gear(id) = like {
                    assert!(item_by_id(id).is_some(), "{id}");
                }
            }
            if let Bonus::Treasure(t) = c.bonus {
                assert!(treasure_by_id(t).is_some_and(|t| !t.rare), "{t}");
            }
        }
    }

    #[test]
    fn the_right_thing_along_wins_a_critter_over() {
        let bat = critter_by_id("bat").unwrap();
        let mut along = Along { gear: vec!["twig_sword"], treats: &[], boosts: &[], night: false };
        assert_eq!(won_over(bat, &along), None);
        along.gear.push("paper_lantern");
        assert_eq!(won_over(bat, &along).as_deref(), Some("the paper lantern"));
        let owl = critter_by_id("owl").unwrap();
        assert!(won_over(owl, &along).is_none());
        along.night = true;
        assert!(won_over(owl, &along).is_some());
        let duck = critter_by_id("duckling").unwrap();
        let boosts = [Kind::Moonflower];
        assert!(won_over(duck, &Along { gear: vec![], treats: &[], boosts: &boosts, night: false }).is_some());
    }

    #[test]
    fn friends_add_up() {
        let friends: Vec<String> = ["squirrel", "bat", "goat", "bunny", "frog"].map(String::from).into();
        let b = FriendBonus::of(&friends);
        assert_eq!((b.treasures.clone(), b.rarer, b.lucky, b.seeds, b.berries), (vec!["acorn"], 2, 1, 1, 0));
        let plain = Chances::new(5, &[], Favour::None, &FriendBonus::default());
        let helped = Chances::new(5, &[], Favour::None, &b);
        assert!(helped.rare > plain.rare && helped.seed > plain.seed);
        // The squirrel makes acorns turn up more.
        let mut rng = StdRng::seed_from_u64(9);
        let acorns = |fav: &[&str], rng: &mut StdRng| {
            (0..2000).filter(|_| pick_treasure(rng, false, fav) == Some(Loot::Treasure { id: "acorn".into() })).count()
        };
        let (none, some) = (acorns(&[], &mut rng), acorns(&["acorn"], &mut rng));
        assert!(some > none + none / 2, "{some} vs {none}");
    }

    #[test]
    fn old_trips_and_entries_still_load() {
        let t: Trip = serde_json::from_str(r#"{"kind":"explore","started_at":0,"ends_at":60,"place":2}"#).unwrap();
        assert_eq!((t.critter, t.companion), (None, false));
        let s: Save = serde_json::from_str("{}").unwrap();
        assert!(s.friends.is_empty() && s.seen.is_empty());
    }

    #[test]
    fn plain_story_lists_what_was_found() {
        let loot = vec![Loot::Treasure { id: "acorn".into() }, Loot::Berries { count: 2 }];
        let story = plain_story("the mossy woods", "", item_by_id("twig_sword"), &loot, false);
        assert_eq!(story, "I went exploring the mossy woods with my twig sword! I brought back an acorn and 2 wild strawberries!");
    }
}
