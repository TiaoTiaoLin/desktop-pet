//! Rolling what Mochi finds on a trip, and the plain story of it.

use std::collections::BTreeMap;

use rand::Rng;

#[allow(unused_imports)]
use super::*;
use crate::season::Season;

/// Rolls what Mochi finds. `finds` is how many things (before perks); power
/// makes rare finds and gear more likely, never less of anything.
pub(super) fn roll_loot(
    rng: &mut impl Rng,
    finds: u32,
    power: u32,
    perks: &[Perk],
    owned: &BTreeMap<String, u32>,
    favour: Favour,
    friends: &FriendBonus,
    season: Option<Season>,
) -> Vec<Loot> {
    if finds == 0 {
        return Vec::new();
    }
    let count = |p: Perk| perks.iter().filter(|x| **x == p).count() as u32;
    // Lucky friends: a chance of one more find.
    let lucky = rng.random_bool((LUCKY_CHANCE * friends.lucky as f64).min(1.0)) as u32;
    let finds = finds + count(Perk::ExtraFind) + if favour == Favour::Summit { 2 } else { 0 } + lucky;
    let c = Chances::new(power, perks, favour, friends);
    let fav = &friends.treasures;
    let favoured_seed = if let Favour::Seed(k) = favour { Some(k) } else { None };

    let mut owned = owned.clone();
    let mut loot = Vec::new();
    let mut berries = 0;
    for _ in 0..finds {
        let rare = rng.random_bool(c.rare);
        let roll = rng.random_range(0.0..c.total());
        let found = if rare {
            match rng.random_range(0..3) {
                0 => pick_gear(rng, &mut owned, 4, power).or_else(|| pick_treasure(rng, true, fav)),
                1 => Some(pick_seed(rng, true, season)),
                _ => pick_treasure(rng, true, fav),
            }
        } else if roll < c.gear {
            pick_gear(rng, &mut owned, 0, power).or_else(|| pick_treasure(rng, false, fav))
        } else if roll < c.gear + c.berry {
            berries += rng.random_range(1..=2);
            None
        } else if roll < c.gear + c.berry + c.seed {
            match favoured_seed {
                Some(seed) if rng.random_bool(0.5) => Some(Loot::Seed { seed }),
                _ => Some(pick_seed(rng, false, season)),
            }
        } else {
            // Now and then, the season's keepsake instead.
            match season.and_then(season_keepsake) {
                Some(t) if rng.random_bool(KEEPSAKE_CHANCE) => Some(Loot::Treasure { id: t.id.into() }),
                _ => pick_treasure(rng, false, fav),
            }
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
pub(super) struct Chances {
    pub(super) rare: f64,
    pub(super) gear: f64,
    pub(super) berry: f64,
    pub(super) seed: f64,
    pub(super) treasure: f64,
}

impl Chances {
    pub(super) fn new(power: u32, perks: &[Perk], favour: Favour, friends: &FriendBonus) -> Chances {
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
            rare: (0.04 + 0.008 * power as f64 + 0.05 * count(Perk::Rarer) + rare_bonus + 0.015 * friends.rarer as f64).min(0.5),
            gear: (10.0 + power as f64 * 0.4) * gear_boost,
            berry: 22.0 + 15.0 * count(Perk::MoreBerries) + 6.0 * friends.berries as f64,
            seed: if matches!(favour, Favour::Seed(_)) { 26.0 } else { 14.0 } + 4.0 * friends.seeds as f64,
            treasure: 50.0,
        }
    }

    pub(super) fn total(&self) -> f64 {
        self.gear + self.berry + self.seed + self.treasure
    }

    /// Roughly how often a find is gear (a third of rare finds are).
    pub(super) fn gear_share(&self) -> f64 {
        (1.0 - self.rare) * self.gear / self.total() + self.rare / 3.0
    }
}

/// A piece of gear that's new or can still get stronger, at least
/// `min_power` and no stronger than `power` allows; stronger gear is rarer.
pub(super) fn pick_gear(rng: &mut impl Rng, owned: &mut BTreeMap<String, u32>, min_power: u32, power: u32) -> Option<Loot> {
    let cap = gear_cap(power);
    let open: Vec<&Item> = ITEMS
        .iter()
        .filter(|i| i.id != SATCHEL && !SNAIL_ONLY.contains(&i.id) && (min_power..=cap).contains(&i.power) && owned.get(i.id).is_none_or(|l| *l < MAX_LEVEL))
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

/// Common seeds: blueberry and mint more often than sunflower. Rare:
/// moonflower or pumpkin. The season tilts it: sunflowers in summer,
/// pumpkins in autumn (even among common finds), moonflowers in the long
/// winter nights.
pub(super) fn pick_seed(rng: &mut impl Rng, rare: bool, season: Option<Season>) -> Loot {
    let seed = if rare {
        let moon = match season {
            Some(Season::Winter) => 0.75,
            Some(Season::Autumn) => 0.25,
            _ => 0.5,
        };
        if rng.random_bool(moon) { Kind::Moonflower } else { Kind::Pumpkin }
    } else {
        if let Some(season) = season.filter(|_| rng.random_bool(SEASON_SEED_CHANCE)) {
            return Loot::Seed { seed: Kind::of_season(season) };
        }
        // (blueberry, mint, sunflower) out of 100; the rest are pumpkins.
        let (blue, mint, sun) = match season {
            Some(Season::Spring) => (45, 40, 15),
            Some(Season::Summer) => (30, 30, 40),
            Some(Season::Autumn) => (35, 30, 25),
            _ => (40, 35, 25),
        };
        match rng.random_range(0..100) {
            r if r < blue => Kind::Blueberry,
            r if r < blue + mint => Kind::Mint,
            r if r < blue + mint + sun => Kind::Sunflower,
            _ => Kind::Pumpkin,
        }
    };
    Loot::Seed { seed }
}

/// A treasure; `favoured` ones (friends' doing) turn up twice as often.
pub(super) fn pick_treasure(rng: &mut impl Rng, rare: bool, favoured: &[&str]) -> Option<Loot> {
    let pool: Vec<&Treasure> = TREASURES.iter().filter(|t| t.everyday() && t.rare == rare).collect();
    let weight = |t: &Treasure| if favoured.contains(&t.id) { 2 } else { 1 };
    let mut roll = rng.random_range(0..pool.iter().map(|t| weight(t)).sum::<u32>().max(1));
    let t = pool.into_iter().find(|t| {
        if roll < weight(t) {
            return true;
        }
        roll -= weight(t);
        false
    })?;
    Some(Loot::Treasure { id: t.id.into() })
}

/// Mochi's own words when the AI can't tell the story.
pub(super) fn plain_story(place: &str, place_zh: &str, weapon: Option<&Item>, loot: &[Loot], chinese: bool) -> String {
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

pub(super) fn join_words(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
