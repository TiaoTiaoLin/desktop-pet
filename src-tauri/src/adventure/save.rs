//! What Mochi has and has done: gear, finds, the journal, the trip under way.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[allow(unused_imports)]
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum TripKind {
    /// Away for a focus session.
    Focus,
    /// A short walk you sent Mochi on.
    Explore,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Trip {
    pub kind: TripKind,
    pub started_at: i64,
    pub ends_at: i64,
    pub(super) place: usize,
    /// A critter Mochi runs into, or a friend along for the walk.
    #[serde(default)]
    pub(super) critter: Option<String>,
    #[serde(default)]
    pub(super) companion: bool,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Loot {
    Treasure { id: String },
    /// `level` 0 is a new item; higher is a duplicate that made it stronger.
    Gear { id: String, level: u32 },
    Berries { count: u32 },
    Seed { seed: Kind },
}

impl Loot {
    pub(super) fn describe(&self) -> String {
        match self {
            Loot::Treasure { id } => treasure_by_id(id).map_or_else(String::new, |t| format!("{} {}", t.icon, t.name)),
            Loot::Gear { id, level: 0 } => item_by_id(id).map_or_else(String::new, |i| format!("{} {} (new!)", i.icon, i.name)),
            Loot::Gear { id, level } => item_by_id(id).map_or_else(String::new, |i| format!("{} {} +{level}", i.icon, i.name)),
            Loot::Berries { count } => format!("🍓 ×{count}"),
            Loot::Seed { seed } => format!("{} {} seed", seed_info(*seed).icon, seed_info(*seed).name),
        }
    }

    /// Plain words for the story prompt.
    pub(super) fn words(&self) -> String {
        match self {
            Loot::Treasure { id } => treasure_by_id(id).map_or_else(String::new, |t| a(&t.name.to_lowercase())),
            Loot::Gear { id, level: 0 } => item_by_id(id).map_or_else(String::new, |i| a(&i.name.to_lowercase())),
            Loot::Gear { id, .. } => item_by_id(id).map_or_else(String::new, |i| format!("a shinier {}", i.name.to_lowercase())),
            Loot::Berries { count: 1 } => "a wild strawberry".into(),
            Loot::Berries { count } => format!("{count} wild strawberries"),
            Loot::Seed { seed } => a(&format!("{} seed", seed_info(*seed).name.to_lowercase())),
        }
    }
}

/// "a pebble", "an acorn".
pub(super) fn a(noun: &str) -> String {
    let article = if noun.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
    format!("{article} {noun}")
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Entry {
    /// Unix seconds when Mochi got back; also the entry's id.
    pub at: i64,
    pub minutes: u32,
    pub place: String,
    pub story: String,
    pub loot: Vec<Loot>,
    pub power: u32,
    /// What helped from the garden: packed things and blooming sunflowers.
    #[serde(default)]
    pub boosts: Vec<Kind>,
    /// Rewards the finds completed, as lines for the journal.
    #[serde(default)]
    pub unlocks: Vec<String>,
    /// A wish for luck that helped this trip.
    #[serde(default)]
    pub lucky: bool,
    /// Home-cooked treats Mochi took along.
    #[serde(default)]
    pub treats: Vec<Recipe>,
    /// How many finds were rare.
    #[serde(default)]
    pub rare: u32,
    /// A critter met on the way.
    #[serde(default)]
    pub meeting: Option<Meeting>,
    /// A traveller met on the road.
    #[serde(default)]
    pub traveller: Option<Encounter>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Save {
    /// Gear Mochi has, by id, with how many times it was found again.
    #[serde(default)]
    pub(super) owned: BTreeMap<String, u32>,
    pub(super) weapon: Option<String>,
    pub(super) charm: Option<String>,
    #[serde(default)]
    pub(super) hat: Option<String>,
    #[serde(default)]
    pub(super) finds: BTreeMap<String, u32>,
    /// Oldest first.
    #[serde(default)]
    pub(super) journal: Vec<Entry>,
    pub(super) trip: Option<Trip>,
    /// Mint, moonflower petals and pumpkin feasts for the next trip.
    #[serde(default)]
    pub(super) pack: Vec<Kind>,
    /// Collection rewards earned: "satchel", "badge" and "place:<treasure>".
    #[serde(default)]
    pub(super) unlocked: BTreeSet<String>,
    /// The wish waiting for the next trip, and the treasure tossed for it
    /// (given back if the wish is taken back).
    #[serde(default)]
    pub(super) wish: Option<(Wish, String)>,
    /// Harvests Mochi kept for cooking.
    #[serde(default)]
    pub(super) pantry: BTreeMap<Kind, u32>,
    /// Cooked treats waiting for the next trip.
    #[serde(default)]
    pub(super) treats: Vec<Recipe>,
    /// Critters befriended, and seen but still shy.
    #[serde(default)]
    pub(super) friends: BTreeSet<String>,
    #[serde(default)]
    pub(super) seen: BTreeSet<String>,
    /// What was bought from Shelby, on the day of its latest visit.
    #[serde(default)]
    pub(super) shop: ShopVisit,
    /// Which friend visits the garden today, if any.
    #[serde(default)]
    pub(super) visit: FriendVisit,
    /// Mochi's room.
    #[serde(default)]
    pub(super) home: Home,
    /// Travellers Mochi knows from the road.
    #[serde(default)]
    pub(super) travellers: Travellers,
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct ShopVisit {
    /// The visit's day, as YYYY-MM-DD.
    pub(super) day: String,
    pub(super) bought: Vec<String>,
    /// Mochi already told you Shelby is here.
    #[serde(default)]
    pub(super) announced: bool,
}

impl Default for Save {
    /// Every adventurer starts with a stick and a paper hat.
    fn default() -> Self {
        Save {
            owned: BTreeMap::from([("twig_sword".to_string(), 0), (PAPER_HAT.to_string(), 0)]),
            weapon: Some("twig_sword".into()),
            charm: None,
            hat: Some(PAPER_HAT.into()),
            finds: BTreeMap::new(),
            journal: Vec::new(),
            trip: None,
            pack: Vec::new(),
            unlocked: BTreeSet::new(),
            wish: None,
            pantry: BTreeMap::new(),
            treats: Vec::new(),
            friends: BTreeSet::new(),
            seen: BTreeSet::new(),
            shop: ShopVisit::default(),
            visit: FriendVisit::default(),
            home: Home::default(),
            travellers: Travellers::default(),
        }
    }
}

impl Save {
    pub(super) fn equipped(&self) -> impl Iterator<Item = (&'static Item, u32)> + '_ {
        [&self.weapon, &self.charm, &self.hat]
            .into_iter()
            .flatten()
            .filter_map(|id| Some((item_by_id(id)?, *self.owned.get(id)?)))
    }

    pub(super) fn gear_power(&self) -> u32 {
        self.equipped().map(|(item, level)| item.power + level).sum()
    }

    pub(super) fn found(&self, id: &str) -> bool {
        self.finds.get(id).is_some_and(|n| *n > 0)
    }

    /// Grants any rewards the finds so far, and `power` now, have earned,
    /// and returns a line about each new one.
    pub(super) fn unlock(&mut self, power: u32) -> Vec<String> {
        let mut new = Vec::new();
        for p in SPECIAL_PLACES {
            let earned = match p.needs {
                Needs::Treasure(id) => self.found(id),
                Needs::Power(need) => power >= need,
            };
            if earned && self.unlocked.insert(format!("place:{}", p.key)) {
                new.push(p.opened.to_string());
            }
        }
        if TREASURES.iter().filter(|t| t.everyday() && !t.rare).all(|t| self.found(t.id)) && self.unlocked.insert("satchel".into()) {
            self.owned.entry(SATCHEL.into()).or_insert(0);
            if self.charm.is_none() {
                self.charm = Some(SATCHEL.into());
            }
            new.push("🎒 Every common treasure! Mochi earned the Explorer's satchel.".into());
        }
        if TREASURES.iter().filter(|t| t.everyday()).all(|t| self.found(t.id)) && self.unlocked.insert("badge".into()) {
            new.push("🏅 Every treasure found! Mochi wears its explorer's badge now.".into());
        }
        new
    }

    pub(super) fn special_places(&self) -> Vec<usize> {
        SPECIAL_PLACES
            .iter()
            .enumerate()
            .filter(|(_, p)| self.unlocked.contains(&format!("place:{}", p.key)))
            .map(|(i, _)| PLACES.len() + i)
            .collect()
    }

    /// Extra treasures beyond the one of each the collection keeps:
    /// (common, rare). Keepsakes are never spent.
    pub(super) fn spares(&self) -> (u32, u32) {
        TREASURES.iter().filter(|t| t.everyday()).fold((0, 0), |(c, r), t| {
            let spare = self.finds.get(t.id).map_or(0, |n| n.saturating_sub(1));
            if t.rare { (c, r + spare) } else { (c + spare, r) }
        })
    }

    /// Takes one spare treasure of this rarity, from whichever Mochi has the
    /// most of; never the last of a kind.
    pub(super) fn take_spare(&mut self, rare: bool) -> Option<String> {
        let id = TREASURES
            .iter()
            .filter(|t| t.everyday() && t.rare == rare)
            .map(|t| (t.id, self.finds.get(t.id).copied().unwrap_or(0)))
            .filter(|(_, n)| *n > 1)
            .max_by_key(|(_, n)| *n)?
            .0;
        *self.finds.get_mut(id)? -= 1;
        Some(id.to_string())
    }

    /// Spends spare common treasures to make gear one level stronger.
    pub(super) fn polish(&mut self, id: &str) -> Result<u32, String> {
        let level = *self.owned.get(id).ok_or("Mochi doesn't have that")?;
        let cost = *POLISH_COST.get(level as usize).ok_or("It's as shiny as it gets")?;
        if self.spares().0 < cost {
            return Err(format!("Polishing takes {cost} spare common treasures"));
        }
        for _ in 0..cost {
            self.take_spare(false);
        }
        self.owned.insert(id.to_string(), level + 1);
        Ok(level + 1)
    }

    /// Tosses a spare treasure (a common one if there is one) into the well.
    pub(super) fn make_wish(&mut self, wish: Wish) -> Result<(), String> {
        if self.wish.is_some() {
            return Err("Mochi already made a wish for the next trip".into());
        }
        if let Wish::Place { treasure } = &wish {
            if !self.unlocked.contains(&format!("place:{treasure}")) {
                return Err("Mochi doesn't know that place yet".into());
            }
        }
        let tossed = self.take_spare(false).or_else(|| self.take_spare(true)).ok_or("Wishes take a spare treasure")?;
        self.wish = Some((wish, tossed));
        Ok(())
    }

    pub(super) fn take_back_wish(&mut self) {
        if let Some((_, tossed)) = self.wish.take() {
            *self.finds.entry(tossed).or_default() += 1;
        }
    }

    /// Mochi's treasures, for the chat: "acorn ×3, crystal".
    pub(super) fn collection(&self) -> Option<String> {
        let items: Vec<String> = TREASURES
            .iter()
            .filter_map(|t| match self.finds.get(t.id) {
                Some(1) => Some(t.name.to_lowercase()),
                Some(&n) if n > 1 => Some(format!("{} ×{n}", t.name.to_lowercase())),
                _ => None,
            })
            .collect();
        (!items.is_empty()).then(|| items.join(", "))
    }

    pub(super) fn spare(&self, id: &str) -> u32 {
        self.finds.get(id).map_or(0, |n| n.saturating_sub(1))
    }

    /// Whether the recipe's treasure has been found, so it shows in the kitchen.
    pub(super) fn knows(&self, recipe: &RecipeInfo) -> bool {
        recipe.treasures.iter().any(|(id, _)| self.found(id))
    }

    pub(super) fn can_cook(&self, recipe: &RecipeInfo) -> Result<(), String> {
        if recipe.for_trip && self.treats.len() >= TREAT_LIMIT {
            return Err(format!("Mochi's backpack has room for {TREAT_LIMIT} treats; take a trip first"));
        }
        let short_treasure = recipe.treasures.iter().any(|(id, n)| self.spare(id) < *n);
        let short_produce = recipe.produce.iter().any(|(k, n)| self.pantry.get(k).copied().unwrap_or(0) < *n);
        if short_treasure || short_produce {
            return Err("Not enough ingredients yet".into());
        }
        Ok(())
    }

    /// Uses up the ingredients; trip treats go in the backpack.
    pub(super) fn cook(&mut self, recipe: &RecipeInfo) -> Result<(), String> {
        self.can_cook(recipe)?;
        for (id, n) in recipe.treasures {
            if let Some(count) = self.finds.get_mut(*id) {
                *count -= n;
            }
        }
        for (k, n) in recipe.produce {
            if let Some(count) = self.pantry.get_mut(k) {
                *count -= n;
            }
        }
        if recipe.for_trip {
            self.treats.push(recipe.recipe);
        }
        Ok(())
    }

    pub(super) fn slot_mut(&mut self, slot: Slot) -> &mut Option<String> {
        match slot {
            Slot::Weapon => &mut self.weapon,
            Slot::Charm => &mut self.charm,
            Slot::Hat => &mut self.hat,
        }
    }

    /// Saves from before hats get the paper hat everyone starts with, once.
    pub(super) fn give_paper_hat(&mut self) {
        if self.unlocked.insert("paper_hat".into()) && !self.owned.contains_key(PAPER_HAT) {
            self.owned.insert(PAPER_HAT.into(), 0);
            if self.hat.is_none() {
                self.hat = Some(PAPER_HAT.into());
            }
        }
    }

    pub(super) fn perks(&self) -> Vec<Perk> {
        self.equipped().map(|(item, _)| item.perk).collect()
    }

    /// Adds what was found to the collection and gear. New gear goes straight
    /// into an empty slot.
    pub(super) fn keep(&mut self, loot: &[Loot]) {
        for l in loot {
            match l {
                Loot::Treasure { id } => *self.finds.entry(id.clone()).or_default() += 1,
                Loot::Gear { id, level } => {
                    self.owned.insert(id.clone(), *level);
                    if let Some(item) = item_by_id(id) {
                        let slot = self.slot_mut(item.slot);
                        if slot.is_none() {
                            *slot = Some(id.clone());
                        }
                    }
                }
                Loot::Berries { .. } | Loot::Seed { .. } => {}
            }
        }
    }
}

/// A bit of power for a happy Mochi.
pub(super) fn mood_power(happiness: f64) -> u32 {
    match happiness {
        h if h >= 75.0 => 3,
        h if h >= 50.0 => 2,
        h if h >= 25.0 => 1,
        _ => 0,
    }
}

