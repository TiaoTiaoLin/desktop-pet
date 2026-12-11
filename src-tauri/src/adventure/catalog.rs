//! Everything there is to find, wear, visit and cook.

use serde::{Deserialize, Serialize};

#[allow(unused_imports)]
use super::*;
use crate::season::{Holiday, Season};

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

pub(super) const fn item(id: &'static str, slot: Slot, name: &'static str, icon: &'static str, power: u32, perk: Perk, note: &'static str) -> Item {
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
    item("shell_helmet", Slot::Hat, "Shell helmet", "🐚", 3, Perk::ExtraFind, "Shelby's spare shell. Slow and steady finds more."),
    item("spiral_charm", Slot::Charm, "Spiral charm", "🌀", 4, Perk::MoreBerries, "Swirls like a snail shell. Berries can't resist it."),
];

/// Gear only Shelby the traveling snail sells, never found lying around.
pub(super) const SNAIL_ONLY: &[&str] = &["shell_helmet", "spiral_charm"];

/// Earned by collecting, never found lying around.
pub(super) const SATCHEL: &str = "explorers_satchel";
/// Everyone starts with it, existing saves included.
pub(super) const PAPER_HAT: &str = "paper_hat";

#[derive(Serialize, Debug)]
pub struct Treasure {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub rare: bool,
    /// Keepsakes turn up only in their season, or as a holiday gift.
    pub when: When,
}

/// When a treasure can be had.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Debug)]
#[serde(tag = "kind", content = "of", rename_all = "snake_case")]
pub enum When {
    Always,
    Season(Season),
    Holiday(Holiday),
}

impl Treasure {
    /// An ordinary treasure: counts toward the satchel and badge, and its
    /// extras can be spent. Keepsakes are only kept.
    pub fn everyday(&self) -> bool {
        self.when == When::Always
    }
}

pub(super) const fn treasure(id: &'static str, name: &'static str, icon: &'static str, rare: bool) -> Treasure {
    Treasure { id, name, icon, rare, when: When::Always }
}

const fn keepsake(id: &'static str, name: &'static str, icon: &'static str, when: When) -> Treasure {
    Treasure { id, name, icon, rare: false, when }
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
    keepsake("cherry_blossom", "Cherry blossom", "🌸", When::Season(Season::Spring)),
    keepsake("starfish", "Starfish", "⭐", When::Season(Season::Summer)),
    keepsake("maple_leaf", "Maple leaf", "🍁", When::Season(Season::Autumn)),
    keepsake("snowflake", "Snowflake that won't melt", "❄️", When::Season(Season::Winter)),
    keepsake("sparkler", "New Year sparkler", "🎇", When::Holiday(Holiday::NewYear)),
    keepsake("red_envelope", "Red envelope", "🧧", When::Holiday(Holiday::SpringFestival)),
    keepsake("candy", "Halloween candy", "🍬", When::Holiday(Holiday::Halloween)),
    keepsake("tiny_present", "Tiny present", "🎁", When::Holiday(Holiday::Christmas)),
];

/// The keepsake Mochi can find this season.
pub(super) fn season_keepsake(season: Season) -> Option<&'static Treasure> {
    TREASURES.iter().find(|t| t.when == When::Season(season))
}

pub(super) fn holiday_keepsake(holiday: Holiday) -> Option<&'static Treasure> {
    TREASURES.iter().find(|t| t.when == When::Holiday(holiday))
}

/// How often a common treasure is the season's keepsake instead.
pub(super) const KEEPSAKE_CHANCE: f64 = 0.15;

#[derive(Serialize, Debug)]
pub struct SeedInfo {
    pub kind: Kind,
    pub name: &'static str,
    pub icon: &'static str,
    /// Found on adventures (strawberries spread on their own).
    pub found: bool,
    pub rare: bool,
    pub benefit: &'static str,
    /// Season-only: found only then, and gives only then.
    pub season: Option<Season>,
}

pub(super) const fn seed(kind: Kind, name: &'static str, icon: &'static str, found: bool, rare: bool, benefit: &'static str) -> SeedInfo {
    SeedInfo { kind, name, icon, found, rare, benefit, season: None }
}

const fn season_seed(kind: Kind, name: &'static str, icon: &'static str, season: Season, benefit: &'static str) -> SeedInfo {
    SeedInfo { kind, name, icon, found: true, rare: false, benefit, season: Some(season) }
}

pub const SEEDS: &[SeedInfo] = &[
    seed(Kind::Strawberry, "Strawberry", "🍓", false, false, "Eaten for energy: more walking and playing, fewer naps."),
    seed(Kind::Blueberry, "Blueberry", "🫐", true, false, "Eaten for happiness, which adds to Mochi's power."),
    seed(Kind::Mint, "Mint", "🌿", true, false, "A sprig packed for the next trip: +1 find."),
    seed(Kind::Sunflower, "Sunflower", "🌻", true, false, "In full bloom: +1 power on the next trip, then it withers."),
    seed(Kind::Moonflower, "Moonflower", "🌙", true, true, "Opens after dark. A petal packed for the next trip: rare finds more likely."),
    seed(Kind::Pumpkin, "Pumpkin", "🎃", true, true, "Ripens in about an hour: a feast (full energy and happiness) and +2 finds on the next trip."),
    season_seed(Kind::Tulip, "Tulip", "🌷", Season::Spring, "A petal packed for the next trip: a friend always comes along."),
    season_seed(Kind::Watermelon, "Watermelon", "🍉", Season::Summer, "Ripens in about 45 minutes: a picnic (full energy, and happier)."),
    season_seed(Kind::Grapes, "Grapes", "🍇", Season::Autumn, "A bunch packed for the next trip: any shy critter Mochi meets becomes a friend."),
    season_seed(Kind::Fir, "Little fir", "🌲", Season::Winter, "Now and then a treasure turns up under it: more extras to trade."),
];

/// How often a common seed find is the season's own seed.
pub(super) const SEASON_SEED_CHANCE: f64 = 0.25;

pub fn seed_info(kind: Kind) -> &'static SeedInfo {
    SEEDS.iter().find(|s| s.kind == kind).unwrap_or(&SEEDS[0])
}

/// Where Mochi goes, in English and Chinese.
pub(super) const PLACES: &[(&str, &str)] = &[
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
pub(super) enum Favour {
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
pub(super) enum Needs {
    /// Finding this rare treasure.
    Treasure(&'static str),
    /// Reaching this much power once.
    Power(u32),
}

pub(super) struct SpecialPlace {
    /// Saved as "place:<key>" once open; a treasure place's key is its treasure.
    pub(super) key: &'static str,
    pub(super) en: &'static str,
    pub(super) zh: &'static str,
    pub(super) favour: Favour,
    /// How the journal describes what it's good for.
    pub(super) good_for: &'static str,
    pub(super) needs: Needs,
    /// The line when it opens.
    pub(super) opened: &'static str,
}

/// Places Mochi can't go at first. New ones go at the end: trips in
/// progress remember their place by position.
pub(super) const SPECIAL_PLACES: &[SpecialPlace] = &[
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
pub(super) fn gear_cap(power: u32) -> u32 {
    match power {
        0..5 => 2,
        5..9 => 3,
        9..13 => 4,
        _ => 5,
    }
}

/// The power that lets Mochi find stronger gear next, and how strong.
pub(super) fn next_gear(power: u32) -> Option<(u32, u32)> {
    [(5, 3), (9, 4), (13, 5)].into_iter().find(|&(need, _)| power < need)
}

/// A find that counts as rare: a rare treasure or seed, or strong gear.
pub(super) fn is_rare(loot: &Loot) -> bool {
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
pub(super) const SPECIAL_PLACE_CHANCE: f64 = 0.4;

/// A trip's place: the common places first, then the special ones.
pub(super) fn place_at(i: usize) -> (&'static str, &'static str, Favour) {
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

pub(super) fn treasure_by_id(id: &str) -> Option<&'static Treasure> {
    TREASURES.iter().find(|t| t.id == id)
}
