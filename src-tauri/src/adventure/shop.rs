//! Shelby the traveling snail: visits the garden every few days and trades
//! rare seeds and snail-made gear for Mochi's spare treasures. Only extras are
//! ever spent; the collection keeps the first of each kind.

use chrono::{Datelike, NaiveDate};
use serde::Serialize;

#[allow(unused_imports)]
use super::*;
use crate::season::Season;

/// Shelby comes by every this many days, and stays the whole day.
pub const VISIT_EVERY: i32 = 3;

/// Whether Shelby is in the garden on this day (a day runs from 5 am).
pub fn snail_visits(date: NaiveDate) -> bool {
    date.num_days_from_ce() % VISIT_EVERY == 0
}

/// Days until Shelby's next visit after this one.
pub fn days_to_next_visit(date: NaiveDate) -> u32 {
    (1..=VISIT_EVERY as u32)
        .find(|&k| date.checked_add_days(chrono::Days::new(k as u64)).is_some_and(snail_visits))
        .unwrap_or(VISIT_EVERY as u32)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Goods {
    Seed(Kind),
    Gear(&'static str),
    /// Opens the next hidden place a rare treasure would have opened.
    Map,
    /// A piece for Mochi's home.
    Furniture(&'static str),
}

const fn furniture_ware(id: &'static str, name: &'static str, icon: &'static str, note: &'static str, common: u32, rare: u32) -> Ware {
    Ware { id, name, icon, note, common, rare, goods: Goods::Furniture(id), season: None }
}

#[derive(Serialize, Debug)]
pub struct Ware {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub note: &'static str,
    /// Extra common and rare treasures it costs.
    pub common: u32,
    pub rare: u32,
    #[serde(skip)]
    pub(super) goods: Goods,
    /// Brought only in this season.
    #[serde(skip)]
    pub(super) season: Option<Season>,
}

const fn season_ware(id: &'static str, name: &'static str, icon: &'static str, kind: Kind, season: Season) -> Ware {
    Ware { id, name, icon, note: "This season's own seed. One per visit.", common: 3, rare: 0, goods: Goods::Seed(kind), season: Some(season) }
}

pub const WARES: &[Ware] = &[
    Ware {
        id: "moonflower_seed",
        name: "Moonflower seed",
        icon: "🌙",
        note: "A rare seed. One per visit.",
        common: 4,
        rare: 0,
        goods: Goods::Seed(Kind::Moonflower),
        season: None,
    },
    Ware {
        id: "pumpkin_seed",
        name: "Pumpkin seed",
        icon: "🎃",
        note: "A rare seed. One per visit.",
        common: 4,
        rare: 0,
        goods: Goods::Seed(Kind::Pumpkin),
        season: None,
    },
    Ware {
        id: "shell_helmet",
        name: "Shell helmet",
        icon: "🐚",
        note: "A hat, power 3: +1 find every trip. Only Shelby has one.",
        common: 8,
        rare: 0,
        goods: Goods::Gear("shell_helmet"),
        season: None,
    },
    Ware {
        id: "spiral_charm",
        name: "Spiral charm",
        icon: "🌀",
        note: "A charm, power 4: more wild strawberries. Only Shelby has one.",
        common: 6,
        rare: 1,
        goods: Goods::Gear("spiral_charm"),
        season: None,
    },
    Ware {
        id: "old_map",
        name: "Old snail map",
        icon: "🗺️",
        note: "Shows the way to a hidden place, without its rare treasure.",
        common: 5,
        rare: 1,
        goods: Goods::Map,
        season: None,
    },
    furniture_ware("shell_bed", "Shell bed", "🐚", "For Mochi's room: a bed that curls around you. Only Shelby makes them.", 6, 0),
    furniture_ware("patchwork_rug", "Patchwork rug", "🟪", "For Mochi's room: stitched from Shelby's travel bags.", 4, 0),
    furniture_ware("armchair", "Armchair", "🛋️", "For Mochi's room: a comfy chair for the corner.", 5, 0),
    furniture_ware("lace_curtains", "Lace curtains", "🪟", "For Mochi's room: soft curtains for the window.", 4, 0),
    furniture_ware("star_chart", "Star chart", "🌌", "For Mochi's room: Shelby's map of the night sky, for the wall.", 3, 1),
    season_ware("tulip_seed", "Tulip seed", "🌷", Kind::Tulip, Season::Spring),
    season_ware("watermelon_seed", "Watermelon seed", "🍉", Kind::Watermelon, Season::Summer),
    season_ware("grape_seed", "Grape seed", "🍇", Kind::Grapes, Season::Autumn),
    season_ware("fir_seed", "Little fir seed", "🌲", Kind::Fir, Season::Winter),
];

pub(super) fn ware_by_id(id: &str) -> Option<&'static Ware> {
    WARES.iter().find(|w| w.id == id)
}

#[derive(Clone, Serialize)]
pub struct WareView {
    #[serde(flatten)]
    ware: &'static Ware,
    /// Why it can't be had right now (sold out, already owned, nothing left
    /// to show), if it can't.
    gone: Option<&'static str>,
}

#[derive(Clone, Serialize)]
pub struct ShopView {
    /// Shelby is in the garden today.
    here: bool,
    /// Days until the next visit, when Shelby isn't here.
    back_in: u32,
    wares: Vec<WareView>,
}

/// What a purchase gave.
pub(super) enum Bought {
    Seed(Kind),
    Gear(&'static Item),
    Place(&'static str),
    Furniture(&'static Furniture),
}

impl Save {
    /// Purchases count per visit: a new day is a new visit.
    fn shop_day(&mut self, day: &str) {
        if self.shop.day != day {
            self.shop = ShopVisit { day: day.into(), bought: Vec::new(), announced: false };
        }
    }

    /// The next hidden place a rare treasure would open, if any.
    fn hidden_place(&self) -> Option<&'static SpecialPlace> {
        SPECIAL_PLACES
            .iter()
            .find(|p| matches!(p.needs, Needs::Treasure(_)) && !self.unlocked.contains(&format!("place:{}", p.key)))
    }

    fn gone(&self, ware: &Ware, day: &str) -> Option<&'static str> {
        match ware.goods {
            Goods::Gear(id) if self.owned.contains_key(id) => Some("Mochi has it"),
            Goods::Furniture(id) if self.home.owned.contains(id) => Some("It's in Mochi's room"),
            Goods::Map if self.hidden_place().is_none() => Some("Mochi knows every place"),
            _ if self.shop.day == day && self.shop.bought.iter().any(|b| b == ware.id) => Some("Sold out until next visit"),
            _ => None,
        }
    }

    pub(super) fn shop_view(&self, today: NaiveDate, here: bool, season: Season) -> ShopView {
        let day = today.format("%Y-%m-%d").to_string();
        ShopView {
            here,
            back_in: days_to_next_visit(today),
            // The season's own seed first.
            wares: WARES
                .iter()
                .filter(|w| w.season == Some(season))
                .chain(WARES.iter().filter(|w| w.season.is_none()))
                .map(|ware| WareView { ware, gone: self.gone(ware, &day) })
                .collect(),
        }
    }

    /// Trades extra treasures for a ware.
    pub(super) fn buy(&mut self, id: &str, today: NaiveDate, season: Season) -> Result<Bought, String> {
        let ware = ware_by_id(id).filter(|w| w.season.is_none_or(|s| s == season)).ok_or("Shelby doesn't have that right now")?;
        let day = today.format("%Y-%m-%d").to_string();
        self.shop_day(&day);
        if let Some(why) = self.gone(ware, &day) {
            return Err(why.into());
        }
        let (common, rare) = self.spares();
        if common < ware.common || rare < ware.rare {
            return Err(match ware.rare {
                0 => format!("That takes {} extra common treasures", ware.common),
                n => format!("That takes {} extra common treasures and {n} extra rare one", ware.common),
            });
        }
        for _ in 0..ware.common {
            self.take_spare(false);
        }
        for _ in 0..ware.rare {
            self.take_spare(true);
        }
        self.shop.bought.push(ware.id.into());
        Ok(match ware.goods {
            Goods::Seed(kind) => Bought::Seed(kind),
            Goods::Gear(id) => {
                let item = item_by_id(id).ok_or("no such item")?;
                self.keep(&[Loot::Gear { id: id.into(), level: 0 }]);
                Bought::Gear(item)
            }
            Goods::Map => {
                let place = self.hidden_place().ok_or("Mochi knows every place")?;
                self.unlocked.insert(format!("place:{}", place.key));
                Bought::Place(place.en)
            }
            Goods::Furniture(id) => {
                let f = furniture_by_id(id).ok_or("no such furniture")?;
                self.add_furniture(f);
                Bought::Furniture(f)
            }
        })
    }

    /// Marks Shelby's arrival today; true the first time, so Mochi tells you once.
    pub(super) fn announce_shop(&mut self, today: NaiveDate) -> bool {
        self.shop_day(&today.format("%Y-%m-%d").to_string());
        !std::mem::replace(&mut self.shop.announced, true)
    }

    /// Shelby's first visit is the day Mochi first meets it; after that,
    /// every few days.
    pub(super) fn snail_here(&self, today: NaiveDate) -> bool {
        snail_visits(today) || self.shop.day.is_empty() || self.shop.day == today.format("%Y-%m-%d").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn rich() -> Save {
        let mut save = Save::default();
        for t in TREASURES.iter().filter(|t| t.everyday()) {
            save.finds.insert(t.id.into(), 10);
        }
        save
    }

    #[test]
    fn shelby_visits_every_few_days() {
        let start = day(2026, 12, 1);
        let visits: Vec<bool> = (0..9).map(|k| snail_visits(start + chrono::Days::new(k))).collect();
        assert_eq!(visits.iter().filter(|v| **v).count(), 3);
        for k in 0..9 {
            let d = start + chrono::Days::new(k);
            let next = days_to_next_visit(d);
            assert!((1..=3).contains(&next));
            assert!(snail_visits(d + chrono::Days::new(next as u64)));
        }
    }

    #[test]
    fn buying_spends_only_extras() {
        let mut save = Save::default();
        save.finds.insert("acorn".into(), 3);
        let today = day(2026, 12, 10);
        assert!(save.buy("pumpkin_seed", today, Season::Winter).is_err(), "2 extras aren't enough");
        assert_eq!(save.finds["acorn"], 3, "nothing taken on a failed trade");

        save.finds.insert("pebble".into(), 3);
        assert!(matches!(save.buy("pumpkin_seed", today, Season::Winter), Ok(Bought::Seed(Kind::Pumpkin))));
        assert_eq!((save.finds["acorn"], save.finds["pebble"]), (1, 1), "the first of each is kept");
    }

    #[test]
    fn seeds_sell_out_until_the_next_visit() {
        let mut save = rich();
        let today = day(2026, 12, 10);
        assert!(save.buy("moonflower_seed", today, Season::Winter).is_ok());
        assert!(save.buy("moonflower_seed", today, Season::Winter).is_err());
        assert!(save.buy("moonflower_seed", today + chrono::Days::new(3), Season::Winter).is_ok(), "a new visit, new stock");
    }

    #[test]
    fn snail_gear_is_bought_once_and_never_found() {
        let mut save = rich();
        let today = day(2026, 12, 10);
        save.hat = None;
        assert!(matches!(save.buy("shell_helmet", today, Season::Winter), Ok(Bought::Gear(_))));
        assert_eq!(save.hat.as_deref(), Some("shell_helmet"), "goes straight into an empty slot");
        assert!(save.buy("shell_helmet", today + chrono::Days::new(3), Season::Winter).is_err());

        let mut rng = rand::rng();
        let mut owned = BTreeMap::new();
        for _ in 0..500 {
            if let Some(Loot::Gear { id, .. }) = pick_gear(&mut rng, &mut owned, 0, 30) {
                assert!(!SNAIL_ONLY.contains(&id.as_str()));
            }
        }
    }

    #[test]
    fn the_map_opens_hidden_places_in_turn() {
        let mut save = rich();
        let mut opened = Vec::new();
        for k in 0..6 {
            match save.buy("old_map", day(2026, 12, 1) + chrono::Days::new(k * 3), Season::Winter) {
                Ok(Bought::Place(p)) => opened.push(p),
                _ => break,
            }
        }
        assert_eq!(opened.len(), 4, "the four treasure places, then nothing left to show");
        assert!(save.special_places().len() >= 4);
    }

    #[test]
    fn season_seeds_come_only_in_their_season() {
        let mut save = rich();
        let today = day(2026, 12, 10);
        assert!(save.buy("tulip_seed", today, Season::Winter).is_err());
        assert!(matches!(save.buy("fir_seed", today, Season::Winter), Ok(Bought::Seed(Kind::Fir))));
        let view = save.shop_view(today, true, Season::Winter);
        assert_eq!(view.wares[0].ware.id, "fir_seed", "the season's seed comes first");
        assert!(view.wares.iter().all(|w| w.ware.season.is_none_or(|s| s == Season::Winter)));
    }

    #[test]
    fn keepsakes_are_never_spent() {
        let mut save = Save::default();
        save.finds.insert("snowflake".into(), 9);
        assert_eq!(save.spares(), (0, 0));
        assert!(save.take_spare(false).is_none());
    }

    #[test]
    fn shelby_comes_the_first_day_and_stays_all_day() {
        let mut save = Save::default();
        let odd = (0..3).map(|k| day(2026, 12, 10) + chrono::Days::new(k)).find(|d| !snail_visits(*d)).unwrap();
        assert!(save.snail_here(odd), "first meeting");
        assert!(save.announce_shop(odd));
        assert!(!save.announce_shop(odd), "told once");
        assert!(save.snail_here(odd), "stays the whole day");
        assert!(!save.snail_here(odd + chrono::Days::new(3)) || snail_visits(odd + chrono::Days::new(3)));
    }
}
