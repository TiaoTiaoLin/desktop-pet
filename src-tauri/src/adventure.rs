//! Adventures: Mochi goes exploring while you focus (or when you send it out
//! for a short walk) and comes back with treasures, gear and wild strawberries.
//!
//! Deliberately light. Power is the equipped weapon, charm and hat plus a little for
//! a happy Mochi, and it only improves what Mochi finds: trips never fail, and
//! nothing is lost for being away.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rand::Rng;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::brain::Brain;
use crate::db::{self, Db};
use crate::garden::{Kind, PlantView, Stage};
use crate::mood::SharedMood;
use crate::notice::{self, Notice};
use crate::pet::{Cmd, PetHandle};
use crate::settings::{Language, SettingsStore};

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

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    Weapon,
    Charm,
    /// Lighter than the others (power 1 to 3), worn on the trail.
    Hat,
}

/// A gear item's one small extra.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Perk {
    None,
    /// One more find per trip.
    ExtraFind,
    /// Wild strawberries turn up more often.
    MoreBerries,
    /// Rare finds turn up more often.
    Rarer,
}

#[derive(Serialize, Debug)]
pub struct Item {
    pub id: &'static str,
    pub slot: Slot,
    pub name: &'static str,
    pub icon: &'static str,
    pub power: u32,
    pub perk: Perk,
    pub note: &'static str,
}

const fn item(id: &'static str, slot: Slot, name: &'static str, icon: &'static str, power: u32, perk: Perk, note: &'static str) -> Item {
    Item { id, slot, name, icon, power, perk, note }
}

pub const ITEMS: &[Item] = &[
    item("twig_sword", Slot::Weapon, "Twig sword", "🪵", 1, Perk::None, "A very serious stick."),
    item("wooden_spoon", Slot::Weapon, "Wooden spoon", "🥄", 2, Perk::None, "For stirring soup and bonking mushrooms."),
    item("bubble_wand", Slot::Weapon, "Bubble wand", "🫧", 2, Perk::Rarer, "Bubbles drift toward shiny things."),
    item("leaf_shield", Slot::Weapon, "Leaf shield", "🍃", 3, Perk::MoreBerries, "Doubles as a berry basket."),
    item("toy_hammer", Slot::Weapon, "Toy hammer", "🔨", 4, Perk::None, "Squeaks on every swing."),
    item("dandelion_staff", Slot::Weapon, "Dandelion staff", "🌼", 5, Perk::ExtraFind, "Every wish turns up one more thing."),
    item("lucky_clover", Slot::Charm, "Lucky clover", "🍀", 1, Perk::Rarer, "Four leaves, one very lucky Mochi."),
    item("tiny_bell", Slot::Charm, "Tiny bell", "🔔", 2, Perk::None, "Rings when treasure is near. Probably."),
    item("berry_basket", Slot::Charm, "Berry basket", "🧺", 2, Perk::MoreBerries, "Never comes home empty."),
    item("compass", Slot::Charm, "Compass", "🧭", 3, Perk::ExtraFind, "Always points toward snacks."),
    item("paper_lantern", Slot::Charm, "Paper lantern", "🏮", 4, Perk::None, "For the cave bits."),
    item("star_pin", Slot::Charm, "Star pin", "🌟", 5, Perk::Rarer, "A little piece of the night sky."),
    item("paper_hat", Slot::Hat, "Paper hat", "📄", 1, Perk::None, "Folded from an old map. Every explorer starts somewhere."),
    item("straw_hat", Slot::Hat, "Straw hat", "👒", 1, Perk::MoreBerries, "Shady, and good for carrying berries."),
    item("acorn_cap", Slot::Hat, "Acorn cap", "🌰", 2, Perk::ExtraFind, "Squirrels share their secret spots with whoever wears it."),
    item("explorers_hat", Slot::Hat, "Explorer's hat", "🤠", 2, Perk::None, "Makes every trail feel like a real expedition."),
    item("miners_helmet", Slot::Hat, "Miner's helmet", "⛑️", 3, Perk::Rarer, "Its little lamp spots what glitters in the dark."),
    item("explorers_satchel", Slot::Charm, "Explorer's satchel", "🎒", 3, Perk::ExtraFind, "Earned by collecting every common treasure."),
];

/// Earned by collecting, never found lying around.
const SATCHEL: &str = "explorers_satchel";
/// Everyone starts with it, existing saves included.
const PAPER_HAT: &str = "paper_hat";

#[derive(Serialize, Debug)]
pub struct Treasure {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub rare: bool,
}

const fn treasure(id: &'static str, name: &'static str, icon: &'static str, rare: bool) -> Treasure {
    Treasure { id, name, icon, rare }
}

pub const TREASURES: &[Treasure] = &[
    treasure("pebble", "Shiny pebble", "🪨", false),
    treasure("acorn", "Acorn", "🌰", false),
    treasure("feather", "Blue feather", "🪶", false),
    treasure("shell", "Snail shell", "🐚", false),
    treasure("button", "Lost button", "🔘", false),
    treasure("mushroom", "Spotty mushroom", "🍄", false),
    treasure("crystal", "Crystal", "💎", true),
    treasure("golden_leaf", "Golden leaf", "🍂", true),
    treasure("moonstone", "Moonstone", "🔮", true),
    treasure("tiny_key", "Tiny key", "🗝️", true),
];

#[derive(Serialize, Debug)]
pub struct SeedInfo {
    pub kind: Kind,
    pub name: &'static str,
    pub icon: &'static str,
    /// Found on adventures (strawberries spread on their own).
    pub found: bool,
    pub rare: bool,
    pub benefit: &'static str,
}

const fn seed(kind: Kind, name: &'static str, icon: &'static str, found: bool, rare: bool, benefit: &'static str) -> SeedInfo {
    SeedInfo { kind, name, icon, found, rare, benefit }
}

pub const SEEDS: &[SeedInfo] = &[
    seed(Kind::Strawberry, "Strawberry", "🍓", false, false, "Eaten for energy: more walking and playing, fewer naps."),
    seed(Kind::Blueberry, "Blueberry", "🫐", true, false, "Eaten for happiness, which adds to Mochi's power."),
    seed(Kind::Mint, "Mint", "🌿", true, false, "A sprig packed for the next trip: +1 find."),
    seed(Kind::Sunflower, "Sunflower", "🌻", true, false, "In full bloom: +1 power on the next trip, then it withers."),
    seed(Kind::Moonflower, "Moonflower", "🌙", true, true, "Opens after dark. A petal packed for the next trip: rare finds more likely."),
    seed(Kind::Pumpkin, "Pumpkin", "🎃", true, true, "Ripens in about an hour: a feast (full energy and happiness) and +2 finds on the next trip."),
];

pub fn seed_info(kind: Kind) -> &'static SeedInfo {
    SEEDS.iter().find(|s| s.kind == kind).unwrap_or(&SEEDS[0])
}

/// Where Mochi goes, in English and Chinese.
const PLACES: &[(&str, &str)] = &[
    ("the mossy woods", "长满青苔的树林"),
    ("a puddle as big as a lake", "一个像湖一样大的水坑"),
    ("the windowsill jungle", "窗台丛林"),
    ("a sleepy meadow", "一片懒洋洋的草地"),
    ("the far end of the garden", "花园的尽头"),
    ("a hill shaped like a cloud", "一座像云朵的小山"),
    ("the old teapot cave", "旧茶壶山洞"),
    ("the dandelion fields", "蒲公英田野"),
    ("a mushroom village", "蘑菇村"),
    ("the creek of lost socks", "丢袜子的小溪"),
];

/// What a special place is good for.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Favour {
    None,
    /// Rare finds more likely.
    Rare,
    /// Gear more likely.
    Gear,
    /// More seeds, mostly of this kind.
    Seed(Kind),
    /// Two more finds.
    Summit,
    /// Rare finds much more likely, and gear a bit more.
    Clouds,
}

/// What opens a special place, for good.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Needs {
    /// Finding this rare treasure.
    Treasure(&'static str),
    /// Reaching this much power once.
    Power(u32),
}

struct SpecialPlace {
    /// Saved as "place:<key>" once open; a treasure place's key is its treasure.
    key: &'static str,
    en: &'static str,
    zh: &'static str,
    favour: Favour,
    /// How the journal describes what it's good for.
    good_for: &'static str,
    needs: Needs,
    /// The line when it opens.
    opened: &'static str,
}

/// Places Mochi can't go at first. New ones go at the end: trips in
/// progress remember their place by position.
const SPECIAL_PLACES: &[SpecialPlace] = &[
    SpecialPlace {
        key: "crystal",
        en: "the crystal caves",
        zh: "水晶洞",
        favour: Favour::Rare,
        good_for: "Rare finds more likely.",
        needs: Needs::Treasure("crystal"),
        opened: "🗺 A new place to explore: the crystal caves!",
    },
    SpecialPlace {
        key: "golden_leaf",
        en: "the golden forest",
        zh: "金色森林",
        favour: Favour::Seed(Kind::Sunflower),
        good_for: "More seeds, mostly sunflowers.",
        needs: Needs::Treasure("golden_leaf"),
        opened: "🗺 A new place to explore: the golden forest!",
    },
    SpecialPlace {
        key: "moonstone",
        en: "the moonlit pond",
        zh: "月光池塘",
        favour: Favour::Seed(Kind::Moonflower),
        good_for: "More seeds, often moonflowers.",
        needs: Needs::Treasure("moonstone"),
        opened: "🗺 A new place to explore: the moonlit pond!",
    },
    SpecialPlace {
        key: "tiny_key",
        en: "the locked garden gate",
        zh: "上了锁的花园门",
        favour: Favour::Gear,
        good_for: "Gear more likely.",
        needs: Needs::Treasure("tiny_key"),
        opened: "🗺 A new place to explore: the locked garden gate!",
    },
    SpecialPlace {
        key: "summit",
        en: "the mountain top",
        zh: "山顶",
        favour: Favour::Summit,
        good_for: "Two extra finds every trip.",
        needs: Needs::Power(13),
        opened: "⛰ Mochi feels brave enough for the mountain top now!",
    },
    SpecialPlace {
        key: "clouds",
        en: "the cloud island",
        zh: "云朵岛",
        favour: Favour::Clouds,
        good_for: "Rare finds much more likely, and more gear.",
        needs: Needs::Power(20),
        opened: "☁ Mochi is strong enough to reach the cloud island!",
    },
];

/// The strongest gear Mochi can find at this power: power 3 gear needs
/// power 5, power 4 gear needs 9, and power 5 gear needs 13.
fn gear_cap(power: u32) -> u32 {
    match power {
        0..5 => 2,
        5..9 => 3,
        9..13 => 4,
        _ => 5,
    }
}

/// The power that lets Mochi find stronger gear next, and how strong.
fn next_gear(power: u32) -> Option<(u32, u32)> {
    [(5, 3), (9, 4), (13, 5)].into_iter().find(|&(need, _)| power < need)
}

/// A find that counts as rare: a rare treasure or seed, or strong gear.
fn is_rare(loot: &Loot) -> bool {
    match loot {
        Loot::Treasure { id } => treasure_by_id(id).is_some_and(|t| t.rare),
        Loot::Seed { seed } => seed_info(*seed).rare,
        Loot::Gear { id, .. } => item_by_id(id).is_some_and(|i| i.power >= 4),
        Loot::Berries { .. } => false,
    }
}

/// Spare common treasures it takes to polish gear to +1, +2 and +3.
pub const POLISH_COST: [u32; MAX_LEVEL as usize] = [3, 5, 7];

/// A wish at the wishing well, for the next trip.
#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Wish {
    /// Go to this special place (by the treasure that opened it).
    Place { treasure: String },
    /// Rare finds more likely.
    Luck,
}

/// Something Mochi can cook from garden harvests and extra treasures.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Recipe {
    AcornCake,
    ForestSoup,
    BlueberryPie,
    PumpkinFeast,
    Cookies,
}

#[derive(Serialize, Debug)]
pub struct RecipeInfo {
    pub recipe: Recipe,
    pub name: &'static str,
    pub icon: &'static str,
    /// Extra treasures it uses, by id.
    pub treasures: &'static [(&'static str, u32)],
    /// Harvests from the pantry it uses.
    pub produce: &'static [(Kind, u32)],
    pub effect: &'static str,
    /// Packed for the next trip (rather than eaten now).
    pub for_trip: bool,
}

pub const RECIPES: &[RecipeInfo] = &[
    RecipeInfo {
        recipe: Recipe::AcornCake,
        name: "Acorn cake",
        icon: "🍰",
        treasures: &[("acorn", 2)],
        produce: &[(Kind::Strawberry, 2)],
        effect: "Packed for the next trip: +2 finds.",
        for_trip: true,
    },
    RecipeInfo {
        recipe: Recipe::ForestSoup,
        name: "Forest soup",
        icon: "🥣",
        treasures: &[("mushroom", 2)],
        produce: &[(Kind::Blueberry, 1)],
        effect: "Eaten right away: full energy, and a little happier.",
        for_trip: false,
    },
    RecipeInfo {
        recipe: Recipe::BlueberryPie,
        name: "Blueberry pie",
        icon: "🥧",
        treasures: &[("shell", 1)],
        produce: &[(Kind::Blueberry, 3)],
        effect: "Packed for the next trip: rare finds more likely. (The snail shell is the pie tin.)",
        for_trip: true,
    },
    RecipeInfo {
        recipe: Recipe::PumpkinFeast,
        name: "Pumpkin feast",
        icon: "🎃",
        treasures: &[("feather", 1), ("button", 1)],
        produce: &[(Kind::Pumpkin, 1)],
        effect: "Packed for the next trip: +3 finds and rare finds more likely.",
        for_trip: true,
    },
    RecipeInfo {
        recipe: Recipe::Cookies,
        name: "Pebble-baked cookies",
        icon: "🍪",
        treasures: &[("pebble", 1)],
        produce: &[(Kind::Strawberry, 2), (Kind::Blueberry, 1)],
        effect: "Eaten right away: much happier, and Mochi shares one with you. (The pebble is the baking stone.)",
        for_trip: false,
    },
];

pub fn recipe_info(recipe: Recipe) -> &'static RecipeInfo {
    RECIPES.iter().find(|r| r.recipe == recipe).unwrap_or(&RECIPES[0])
}

/// Trip treats waiting at once, at most.
pub const TREAT_LIMIT: usize = 2;

/// How many of each harvest the pantry holds.
pub fn pantry_cap(kind: Kind) -> u32 {
    match kind {
        Kind::Strawberry | Kind::Blueberry => 4,
        Kind::Pumpkin => 1,
        _ => 0,
    }
}

/// How often Mochi heads for a special place once it knows some.
const SPECIAL_PLACE_CHANCE: f64 = 0.4;

/// A trip's place: the common places first, then the special ones.
fn place_at(i: usize) -> (&'static str, &'static str, Favour) {
    match i.checked_sub(PLACES.len()).and_then(|j| SPECIAL_PLACES.get(j)) {
        Some(p) => (p.en, p.zh, p.favour),
        None => {
            let (en, zh) = PLACES[i % PLACES.len()];
            (en, zh, Favour::None)
        }
    }
}

pub fn item_by_id(id: &str) -> Option<&'static Item> {
    ITEMS.iter().find(|i| i.id == id)
}

fn treasure_by_id(id: &str) -> Option<&'static Treasure> {
    TREASURES.iter().find(|t| t.id == id)
}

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
    place: usize,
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
    fn describe(&self) -> String {
        match self {
            Loot::Treasure { id } => treasure_by_id(id).map_or_else(String::new, |t| format!("{} {}", t.icon, t.name)),
            Loot::Gear { id, level: 0 } => item_by_id(id).map_or_else(String::new, |i| format!("{} {} (new!)", i.icon, i.name)),
            Loot::Gear { id, level } => item_by_id(id).map_or_else(String::new, |i| format!("{} {} +{level}", i.icon, i.name)),
            Loot::Berries { count } => format!("🍓 ×{count}"),
            Loot::Seed { seed } => format!("{} {} seed", seed_info(*seed).icon, seed_info(*seed).name),
        }
    }

    /// Plain words for the story prompt.
    fn words(&self) -> String {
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
fn a(noun: &str) -> String {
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
}

#[derive(Serialize, Deserialize)]
struct Save {
    /// Gear Mochi has, by id, with how many times it was found again.
    #[serde(default)]
    owned: BTreeMap<String, u32>,
    weapon: Option<String>,
    charm: Option<String>,
    #[serde(default)]
    hat: Option<String>,
    #[serde(default)]
    finds: BTreeMap<String, u32>,
    /// Oldest first.
    #[serde(default)]
    journal: Vec<Entry>,
    trip: Option<Trip>,
    /// Mint, moonflower petals and pumpkin feasts for the next trip.
    #[serde(default)]
    pack: Vec<Kind>,
    /// Collection rewards earned: "satchel", "badge" and "place:<treasure>".
    #[serde(default)]
    unlocked: BTreeSet<String>,
    /// The wish waiting for the next trip, and the treasure tossed for it
    /// (given back if the wish is taken back).
    #[serde(default)]
    wish: Option<(Wish, String)>,
    /// Harvests Mochi kept for cooking.
    #[serde(default)]
    pantry: BTreeMap<Kind, u32>,
    /// Cooked treats waiting for the next trip.
    #[serde(default)]
    treats: Vec<Recipe>,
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
        }
    }
}

impl Save {
    fn equipped(&self) -> impl Iterator<Item = (&'static Item, u32)> + '_ {
        [&self.weapon, &self.charm, &self.hat]
            .into_iter()
            .flatten()
            .filter_map(|id| Some((item_by_id(id)?, *self.owned.get(id)?)))
    }

    fn gear_power(&self) -> u32 {
        self.equipped().map(|(item, level)| item.power + level).sum()
    }

    fn found(&self, id: &str) -> bool {
        self.finds.get(id).is_some_and(|n| *n > 0)
    }

    /// Grants any rewards the finds so far, and `power` now, have earned,
    /// and returns a line about each new one.
    fn unlock(&mut self, power: u32) -> Vec<String> {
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
        if TREASURES.iter().filter(|t| !t.rare).all(|t| self.found(t.id)) && self.unlocked.insert("satchel".into()) {
            self.owned.entry(SATCHEL.into()).or_insert(0);
            if self.charm.is_none() {
                self.charm = Some(SATCHEL.into());
            }
            new.push("🎒 Every common treasure! Mochi earned the Explorer's satchel.".into());
        }
        if TREASURES.iter().all(|t| self.found(t.id)) && self.unlocked.insert("badge".into()) {
            new.push("🏅 Every treasure found! Mochi wears its explorer's badge now.".into());
        }
        new
    }

    fn special_places(&self) -> Vec<usize> {
        SPECIAL_PLACES
            .iter()
            .enumerate()
            .filter(|(_, p)| self.unlocked.contains(&format!("place:{}", p.key)))
            .map(|(i, _)| PLACES.len() + i)
            .collect()
    }

    /// Extra treasures beyond the one of each the collection keeps:
    /// (common, rare).
    fn spares(&self) -> (u32, u32) {
        TREASURES.iter().fold((0, 0), |(c, r), t| {
            let spare = self.finds.get(t.id).map_or(0, |n| n.saturating_sub(1));
            if t.rare { (c, r + spare) } else { (c + spare, r) }
        })
    }

    /// Takes one spare treasure of this rarity, from whichever Mochi has the
    /// most of; never the last of a kind.
    fn take_spare(&mut self, rare: bool) -> Option<String> {
        let id = TREASURES
            .iter()
            .filter(|t| t.rare == rare)
            .map(|t| (t.id, self.finds.get(t.id).copied().unwrap_or(0)))
            .filter(|(_, n)| *n > 1)
            .max_by_key(|(_, n)| *n)?
            .0;
        *self.finds.get_mut(id)? -= 1;
        Some(id.to_string())
    }

    /// Spends spare common treasures to make gear one level stronger.
    fn polish(&mut self, id: &str) -> Result<u32, String> {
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
    fn make_wish(&mut self, wish: Wish) -> Result<(), String> {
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

    fn take_back_wish(&mut self) {
        if let Some((_, tossed)) = self.wish.take() {
            *self.finds.entry(tossed).or_default() += 1;
        }
    }

    /// Mochi's treasures, for the chat: "acorn ×3, crystal".
    fn collection(&self) -> Option<String> {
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

    fn spare(&self, id: &str) -> u32 {
        self.finds.get(id).map_or(0, |n| n.saturating_sub(1))
    }

    /// Whether the recipe's treasure has been found, so it shows in the kitchen.
    fn knows(&self, recipe: &RecipeInfo) -> bool {
        recipe.treasures.iter().any(|(id, _)| self.found(id))
    }

    fn can_cook(&self, recipe: &RecipeInfo) -> Result<(), String> {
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
    fn cook(&mut self, recipe: &RecipeInfo) -> Result<(), String> {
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

    fn slot_mut(&mut self, slot: Slot) -> &mut Option<String> {
        match slot {
            Slot::Weapon => &mut self.weapon,
            Slot::Charm => &mut self.charm,
            Slot::Hat => &mut self.hat,
        }
    }

    /// Saves from before hats get the paper hat everyone starts with, once.
    fn give_paper_hat(&mut self) {
        if self.unlocked.insert("paper_hat".into()) && !self.owned.contains_key(PAPER_HAT) {
            self.owned.insert(PAPER_HAT.into(), 0);
            if self.hat.is_none() {
                self.hat = Some(PAPER_HAT.into());
            }
        }
    }

    fn perks(&self) -> Vec<Perk> {
        self.equipped().map(|(item, _)| item.perk).collect()
    }

    /// Adds what was found to the collection and gear. New gear goes straight
    /// into an empty slot.
    fn keep(&mut self, loot: &[Loot]) {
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
fn mood_power(happiness: f64) -> u32 {
    match happiness {
        h if h >= 75.0 => 3,
        h if h >= 50.0 => 2,
        h if h >= 25.0 => 1,
        _ => 0,
    }
}

/// Rolls what Mochi finds. `finds` is how many things (before perks); power
/// makes rare finds and gear more likely, never less of anything.
fn roll_loot(rng: &mut impl Rng, finds: u32, power: u32, perks: &[Perk], owned: &BTreeMap<String, u32>, favour: Favour) -> Vec<Loot> {
    if finds == 0 {
        return Vec::new();
    }
    let count = |p: Perk| perks.iter().filter(|x| **x == p).count() as u32;
    let finds = finds + count(Perk::ExtraFind) + if favour == Favour::Summit { 2 } else { 0 };
    let c = Chances::new(power, perks, favour);
    let favoured_seed = if let Favour::Seed(k) = favour { Some(k) } else { None };

    let mut owned = owned.clone();
    let mut loot = Vec::new();
    let mut berries = 0;
    for _ in 0..finds {
        let rare = rng.random_bool(c.rare);
        let roll = rng.random_range(0.0..c.total());
        let found = if rare {
            match rng.random_range(0..3) {
                0 => pick_gear(rng, &mut owned, 4, power).or_else(|| pick_treasure(rng, true)),
                1 => Some(pick_seed(rng, true)),
                _ => pick_treasure(rng, true),
            }
        } else if roll < c.gear {
            pick_gear(rng, &mut owned, 0, power).or_else(|| pick_treasure(rng, false))
        } else if roll < c.gear + c.berry {
            berries += rng.random_range(1..=2);
            None
        } else if roll < c.gear + c.berry + c.seed {
            match favoured_seed {
                Some(seed) if rng.random_bool(0.5) => Some(Loot::Seed { seed }),
                _ => Some(pick_seed(rng, false)),
            }
        } else {
            pick_treasure(rng, false)
        };
        loot.extend(found);
    }
    if berries > 0 {
        loot.push(Loot::Berries { count: berries.min(MAX_BERRIES) });
    }
    loot
}

/// The odds for each find: the chance it's rare, and otherwise how the
/// kinds of find are weighted.
struct Chances {
    rare: f64,
    gear: f64,
    berry: f64,
    seed: f64,
    treasure: f64,
}

impl Chances {
    fn new(power: u32, perks: &[Perk], favour: Favour) -> Chances {
        let count = |p: Perk| perks.iter().filter(|x| **x == p).count() as f64;
        let rare_bonus = match favour {
            Favour::Rare => 0.06,
            Favour::Clouds => 0.12,
            _ => 0.0,
        };
        let gear_boost = match favour {
            Favour::Gear => 2.0,
            Favour::Clouds => 1.5,
            _ => 1.0,
        };
        Chances {
            rare: (0.04 + 0.008 * power as f64 + 0.05 * count(Perk::Rarer) + rare_bonus).min(0.5),
            gear: (10.0 + power as f64 * 0.4) * gear_boost,
            berry: 22.0 + 15.0 * count(Perk::MoreBerries),
            seed: if matches!(favour, Favour::Seed(_)) { 26.0 } else { 14.0 },
            treasure: 50.0,
        }
    }

    fn total(&self) -> f64 {
        self.gear + self.berry + self.seed + self.treasure
    }

    /// Roughly how often a find is gear (a third of rare finds are).
    fn gear_share(&self) -> f64 {
        (1.0 - self.rare) * self.gear / self.total() + self.rare / 3.0
    }
}

/// A piece of gear that's new or can still get stronger, at least
/// `min_power` and no stronger than `power` allows; stronger gear is rarer.
fn pick_gear(rng: &mut impl Rng, owned: &mut BTreeMap<String, u32>, min_power: u32, power: u32) -> Option<Loot> {
    let cap = gear_cap(power);
    let open: Vec<&Item> = ITEMS
        .iter()
        .filter(|i| i.id != SATCHEL && (min_power..=cap).contains(&i.power) && owned.get(i.id).is_none_or(|l| *l < MAX_LEVEL))
        .collect();
    let total: u32 = open.iter().map(|i| 6 - i.power).sum();
    if total == 0 {
        return None;
    }
    let mut roll = rng.random_range(0..total);
    let item = open.into_iter().find(|i| {
        let w = 6 - i.power;
        if roll < w {
            return true;
        }
        roll -= w;
        false
    })?;
    let level = owned.get(item.id).map_or(0, |l| l + 1);
    owned.insert(item.id.to_string(), level);
    Some(Loot::Gear { id: item.id.into(), level })
}

/// Common seeds: blueberry and mint more often than sunflower. Rare: moonflower or pumpkin.
fn pick_seed(rng: &mut impl Rng, rare: bool) -> Loot {
    let seed = if rare {
        if rng.random_bool(0.5) { Kind::Moonflower } else { Kind::Pumpkin }
    } else {
        match rng.random_range(0..100) {
            0..40 => Kind::Blueberry,
            40..75 => Kind::Mint,
            _ => Kind::Sunflower,
        }
    };
    Loot::Seed { seed }
}

fn pick_treasure(rng: &mut impl Rng, rare: bool) -> Option<Loot> {
    let pool: Vec<&Treasure> = TREASURES.iter().filter(|t| t.rare == rare).collect();
    let t = pool.get(rng.random_range(0..pool.len()))?;
    Some(Loot::Treasure { id: t.id.into() })
}

/// Mochi's own words when the AI can't tell the story.
fn plain_story(place: &str, place_zh: &str, weapon: Option<&Item>, loot: &[Loot], chinese: bool) -> String {
    if chinese {
        let found = if loot.is_empty() { "只是散了个步，空气很好～".to_string() } else { format!("带回了{}样宝贝～", loot.len()) };
        return format!("我去{place_zh}探险回来啦！{found}");
    }
    let with = weapon.map_or_else(String::new, |w| format!(" with my {}", w.name.to_lowercase()));
    let found = if loot.is_empty() {
        "It was a short walk, but the fresh air was nice.".to_string()
    } else {
        let words: Vec<String> = loot.iter().map(Loot::words).collect();
        format!("I brought back {}!", join_words(&words))
    };
    format!("I went exploring {place}{with}! {found}")
}

fn join_words(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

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
}

impl Adventure {
    pub fn load(db: Arc<Db>, mood: SharedMood) -> Adventure {
        let mut save: Save = db.get_state(STATE_KEY).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        // Rewards a collection earned before they existed.
        save.give_paper_hat();
        save.unlock(save.gear_power() + mood_power(mood.lock().map(|m| m.happiness).unwrap_or(50.0)));
        Adventure { save: Mutex::new(save), db, mood, garden: Mutex::new(GardenReport::default()), deleted: Mutex::new(None) }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Save> {
        self.save.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn store(&self, save: &Save) {
        if let Ok(json) = serde_json::to_string(save) {
            let _ = self.db.set_state(STATE_KEY, &json);
        }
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
        let chances = Chances::new(power, &s.perks(), Favour::None);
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
        }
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

    fn changed(&self, app: &AppHandle) {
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
            s.trip = Some(Trip { kind, started_at: now, ends_at: now + minutes as i64 * 60, place });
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
        let (entry, weapon, keepsake) = {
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
            let loot = roll_loot(&mut rand::rng(), finds, power, &perks, &s.owned, favour);
            s.keep(&loot);
            let unlocks = s.unlock(power);
            let rare = loot.iter().filter(|l| is_rare(l)).count() as u32;
            let weapon = s.weapon.as_deref().and_then(item_by_id);
            let story = plain_story(place, place_zh, weapon, &loot, chinese);
            let entry = Entry { at: now, minutes, place: place.into(), story, loot, power, boosts, unlocks, lucky, treats, rare };
            // Now and then the story mentions something from the collection.
            let keepsake = rand::rng().random_bool(0.35).then(|| s.collection()).flatten();
            s.journal.push(entry.clone());
            let excess = s.journal.len().saturating_sub(JOURNAL_LIMIT);
            s.journal.drain(..excess);
            self.store(&s);
            (entry, weapon, keepsake)
        };

        let found: Vec<String> = entry.loot.iter().map(Loot::describe).collect();
        let mut found_line = if found.is_empty() { String::new() } else { format!("\nFound: {}", found.join(", ")) };
        match entry.rare {
            0 => {}
            1 => found_line.push_str("\n✨ A rare find!"),
            n => found_line.push_str(&format!("\n✨ {n} rare finds!")),
        }
        for line in &entry.unlocks {
            found_line.push_str(&format!("\n{line}"));
        }
        let notice = move |text: &str| {
            Notice::new("adventure", "🗺", format!("{text}{found_line}"))
                .button("journal:open", "Journal")
                .button("dismiss", "Yay!")
        };
        let hello = if chinese { "我回来啦！".to_string() } else { format!("I'm back from {}!", entry.place) };
        // A real trip gets a story from the AI (it replaces this notice);
        // a short one, or no AI installed, keeps the plain line.
        let telling = entry.minutes >= MINUTES_PER_FIND && crate::llm::chat_ready(app);
        notice::show(app, notice(if telling { &hello } else { &entry.story }));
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
        tauri::async_runtime::spawn(async move {
            let story = app
                .state::<Brain>()
                .trip_story(&app, &entry.place, entry.minutes, entry.power, weapon.as_deref(), &words, keepsake.as_deref())
                .await;
            let story = story.unwrap_or(entry.story.clone());
            let adventure = app.state::<Adventure>();
            {
                let mut s = adventure.lock();
                if let Some(e) = s.journal.iter_mut().find(|e| e.at == entry.at) {
                    e.story = story.clone();
                }
                adventure.store(&s);
            }
            notice::show(&app, notice(&story));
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

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    #[test]
    fn no_time_away_finds_nothing() {
        let mut rng = StdRng::seed_from_u64(1);
        assert!(roll_loot(&mut rng, 0, 10, &[Perk::ExtraFind], &BTreeMap::new(), Favour::None).is_empty());
    }

    #[test]
    fn gear_never_goes_past_max_level() {
        let mut rng = StdRng::seed_from_u64(2);
        let mut save = Save::default();
        for _ in 0..400 {
            let loot = roll_loot(&mut rng, 12, 20, &[Perk::Rarer], &save.owned, Favour::Gear);
            save.keep(&loot);
        }
        assert!(save.owned.values().all(|l| *l <= MAX_LEVEL));
        // After that many trips everything has been found, except the satchel,
        // which is only ever earned.
        assert_eq!(save.owned.len(), ITEMS.len() - 1);
        assert!(!save.owned.contains_key(SATCHEL));
    }

    #[test]
    fn one_trip_cant_upgrade_the_same_gear_past_the_cap() {
        let mut rng = StdRng::seed_from_u64(3);
        let owned: BTreeMap<String, u32> = ITEMS.iter().map(|i| (i.id.to_string(), MAX_LEVEL - 1)).collect();
        for _ in 0..50 {
            let loot = roll_loot(&mut rng, 12, 20, &[], &owned, Favour::None);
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
            let loot = roll_loot(&mut rng, 12, 0, &[Perk::MoreBerries, Perk::MoreBerries], &BTreeMap::new(), Favour::None);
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
            plain += finds(&roll_loot(&mut a, 3, 10, &[], &BTreeMap::new(), Favour::None));
            summit += finds(&roll_loot(&mut b, 3, 10, &[], &BTreeMap::new(), Favour::Summit));
        }
        assert!(summit > plain + 200, "{summit} vs {plain}");
    }

    #[test]
    fn weak_mochi_finds_only_weak_gear() {
        let mut rng = StdRng::seed_from_u64(8);
        for _ in 0..300 {
            for l in roll_loot(&mut rng, 12, 1, &[Perk::Rarer], &BTreeMap::new(), Favour::Gear) {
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
    fn plain_story_lists_what_was_found() {
        let loot = vec![Loot::Treasure { id: "acorn".into() }, Loot::Berries { count: 2 }];
        let story = plain_story("the mossy woods", "", item_by_id("twig_sword"), &loot, false);
        assert_eq!(story, "I went exploring the mossy woods with my twig sword! I brought back an acorn and 2 wild strawberries!");
    }
}
