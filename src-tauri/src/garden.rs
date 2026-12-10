//! Mochi's garden: seeds Mochi plants grow (in real time, even while the app
//! is closed) into plants that each give something different. Strawberries
//! spread on their own; the other seeds come home from adventures. Plants sit
//! along the bottom of the screen and are saved in the database.

use chrono::Timelike;
use serde::{Deserialize, Serialize};

use crate::db::{self, Db};

pub const MAX_PLANTS: usize = 7;
/// Plants keep at least this far apart (logical px).
pub const SPACING: f64 = 70.0;
const STATE_KEY: &str = "garden";
const MIN: i64 = 60;

/// What a plant is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Strawberry,
    Blueberry,
    Mint,
    Sunflower,
    Moonflower,
    Pumpkin,
}

/// How a kind of plant grows, in seconds after planting.
struct Growth {
    sprout: i64,
    bush: i64,
    flower: i64,
    /// Fruit (or full bloom) from this age.
    fruit: i64,
    /// After the first, another grows this often, up to `max`.
    regrow: i64,
    max: u8,
}

impl Kind {
    fn growth(self) -> Growth {
        let g = |sprout, bush, flower, fruit, regrow, max| Growth {
            sprout: sprout * MIN,
            bush: bush * MIN,
            flower: flower * MIN,
            fruit: fruit * MIN,
            regrow: regrow * MIN,
            max,
        };
        match self {
            Kind::Strawberry => g(2, 6, 10, 15, 8, 3),
            Kind::Blueberry => g(2, 6, 10, 16, 9, 3),
            Kind::Mint => g(1, 4, 8, 12, 10, 2),
            Kind::Sunflower => g(2, 6, 12, 18, 0, 0),
            Kind::Moonflower => g(3, 8, 14, 20, 30, 1),
            Kind::Pumpkin => g(3, 10, 25, 60, 0, 1),
        }
    }

    /// Gives one thing and is gone.
    fn once(self) -> bool {
        self == Kind::Pumpkin
    }
}

/// Moonflowers open after dark.
pub fn is_night() -> bool {
    let h = chrono::Local::now().hour();
    h >= 19 || h < 6
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Seed,
    Sprout,
    Bush,
    Flower,
    Fruit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plant {
    pub id: i64,
    /// Logical px from the screen's left edge.
    pub x: f64,
    pub planted_at: i64,
    /// Plants saved before there were kinds are strawberries.
    #[serde(default)]
    pub kind: Kind,
    /// Fruits picked from this plant so far.
    #[serde(default)]
    picked: u32,
}

impl Plant {
    pub fn stage(&self, now: i64) -> Stage {
        let g = self.kind.growth();
        match now - self.planted_at {
            t if t >= g.fruit => Stage::Fruit,
            t if t >= g.flower => Stage::Flower,
            t if t >= g.bush => Stage::Bush,
            t if t >= g.sprout => Stage::Sprout,
            _ => Stage::Seed,
        }
    }

    /// Fruit grown so far, ignoring what was picked.
    fn grown(&self, now: i64) -> i64 {
        let g = self.kind.growth();
        let age = now - self.planted_at;
        match age {
            _ if age < g.fruit || g.max == 0 => 0,
            _ if g.regrow == 0 => 1,
            _ => 1 + (age - g.fruit) / g.regrow,
        }
    }

    /// Ready to pick right now (moonflowers only at night).
    pub fn fruits(&self, now: i64, night: bool) -> u8 {
        if self.kind == Kind::Moonflower && !night {
            return 0;
        }
        // Picking makes room for more; a full plant waits until picked.
        (self.grown(now) - self.picked as i64).clamp(0, self.kind.growth().max as i64) as u8
    }

    fn pick(&mut self, now: i64) {
        // If the plant was full, the regrow clock restarts from now.
        let excess = (self.grown(now) - self.picked as i64 - self.kind.growth().max as i64).max(0);
        self.picked += 1 + excess as u32;
    }

    /// A sunflower in full bloom, ready to cheer on the next trip.
    pub fn blooming(&self, now: i64) -> bool {
        self.kind == Kind::Sunflower && self.stage(now) == Stage::Fruit
    }
}

/// What the garden window draws for one plant.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlantView {
    pub id: i64,
    pub x: f64,
    pub kind: Kind,
    pub stage: Stage,
    pub fruits: u8,
    /// A moonflower showing its bloom (after dark).
    pub open: bool,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Garden {
    pub plants: Vec<Plant>,
    next_id: i64,
    /// Seeds from adventures, waiting to be planted.
    #[serde(default)]
    pub pouch: Vec<Kind>,
}

impl Garden {
    pub fn load(db: &Db) -> Garden {
        db.get_state(STATE_KEY).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, db: &Db) {
        if let Ok(json) = serde_json::to_string(self) {
            let _ = db.set_state(STATE_KEY, &json);
        }
    }

    pub fn view(&self, now: i64, night: bool) -> Vec<PlantView> {
        self.plants
            .iter()
            .map(|p| PlantView {
                id: p.id,
                x: p.x,
                kind: p.kind,
                stage: p.stage(now),
                fruits: p.fruits(now, night),
                open: p.kind == Kind::Moonflower && night && p.stage(now) == Stage::Fruit,
            })
            .collect()
    }

    pub fn full(&self) -> bool {
        self.plants.len() >= MAX_PLANTS
    }

    /// The free spot nearest `x` within `0..width` (logical px), if any.
    pub fn free_spot(&self, x: f64, width: f64) -> Option<f64> {
        if self.full() {
            return None;
        }
        let margin = SPACING / 2.0;
        let free = |c: f64| c >= margin && c <= width - margin && self.plants.iter().all(|p| (p.x - c).abs() >= SPACING);
        // Search outward from x in small steps.
        (0..=(width / 10.0) as i32)
            .flat_map(|i| [x + i as f64 * 10.0, x - i as f64 * 10.0])
            .find(|&c| free(c))
    }

    /// Where a seed from an adventure can go: a free spot, or else the spot
    /// of the oldest strawberry plant, which gets pulled up to make room.
    pub fn room_for_seed(&self, x: f64, width: f64) -> Option<(f64, Option<i64>)> {
        if let Some(spot) = self.free_spot(x, width) {
            return Some((spot, None));
        }
        let oldest = self.plants.iter().filter(|p| p.kind == Kind::Strawberry).min_by_key(|p| p.planted_at)?;
        Some((oldest.x, Some(oldest.id)))
    }

    pub fn plant(&mut self, x: f64, kind: Kind, now: i64) -> i64 {
        self.next_id += 1;
        self.plants.push(Plant { id: self.next_id, x, planted_at: now, kind, picked: 0 });
        self.next_id
    }

    pub fn remove(&mut self, ids: &[i64]) {
        self.plants.retain(|p| !ids.contains(&p.id));
    }

    /// The nearest plant with something ripe that `wanted` accepts.
    pub fn nearest_ripe(&self, x: f64, now: i64, night: bool, wanted: impl Fn(Kind) -> bool) -> Option<&Plant> {
        self.plants
            .iter()
            .filter(|p| wanted(p.kind) && p.fruits(now, night) > 0)
            .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
    }

    /// Picks one thing; None if there was nothing ripe. A plant that gives
    /// only once (a pumpkin) is gone afterwards.
    pub fn pick(&mut self, id: i64, now: i64, night: bool) -> Option<Kind> {
        let i = self.plants.iter().position(|p| p.id == id && p.fruits(now, night) > 0)?;
        let kind = self.plants[i].kind;
        if kind.once() {
            self.plants.remove(i);
        } else {
            self.plants[i].pick(now);
        }
        Some(kind)
    }

    /// Sunflowers in full bloom.
    pub fn blooming_sunflowers(&self, now: i64) -> Vec<i64> {
        self.plants.iter().filter(|p| p.blooming(now)).map(|p| p.id).collect()
    }

    pub fn clear(&mut self) {
        self.plants.clear();
    }
}

pub fn now() -> i64 {
    db::now()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plants_grow_through_their_stages() {
        let p = Plant { id: 1, x: 100.0, planted_at: 0, kind: Kind::Strawberry, picked: 0 };
        let g = Kind::Strawberry.growth();
        assert_eq!(p.stage(0), Stage::Seed);
        assert_eq!(p.stage(g.sprout), Stage::Sprout);
        assert_eq!(p.stage(g.bush + 1), Stage::Bush);
        assert_eq!(p.stage(g.flower), Stage::Flower);
        assert_eq!((p.stage(g.fruit), p.fruits(g.fruit, false)), (Stage::Fruit, 1));
        assert_eq!(p.fruits(g.fruit + g.regrow, false), 2);
        assert_eq!(p.fruits(g.fruit + 10 * g.regrow, false), g.max, "a full plant stops growing more");
    }

    #[test]
    fn picking_takes_one_and_a_full_plant_regrows_from_then() {
        let mut g = Garden::default();
        let id = g.plant(100.0, Kind::Strawberry, 0);
        let growth = Kind::Strawberry.growth();
        let late = growth.fruit + 10 * growth.regrow;
        assert_eq!(g.pick(id, late, false), Some(Kind::Strawberry));
        assert_eq!(g.plants[0].fruits(late, false), growth.max - 1);
        assert_eq!(g.plants[0].fruits(late + growth.regrow, false), growth.max);
        assert_eq!(g.pick(id, 0, false), None, "nothing ripe yet");
    }

    #[test]
    fn free_spots_keep_plants_apart_and_on_screen() {
        let mut g = Garden::default();
        g.plant(500.0, Kind::Strawberry, 0);
        let spot = g.free_spot(510.0, 1000.0).unwrap();
        assert!((spot - 500.0).abs() >= SPACING);
        assert!(g.free_spot(0.0, 1000.0).unwrap() >= SPACING / 2.0);
        for i in 0..MAX_PLANTS - 1 {
            g.plant(100.0 + i as f64 * 140.0, Kind::Strawberry, 0);
        }
        assert!(g.full() && g.free_spot(300.0, 1000.0).is_none());
    }

    #[test]
    fn a_full_garden_makes_room_by_pulling_the_oldest_strawberry() {
        let mut g = Garden::default();
        g.plant(100.0, Kind::Mint, 0);
        g.plant(200.0, Kind::Strawberry, 50);
        let oldest = g.plant(300.0, Kind::Strawberry, 10);
        for i in 0..MAX_PLANTS - 3 {
            g.plant(400.0 + i as f64 * 100.0, Kind::Blueberry, 0);
        }
        assert_eq!(g.room_for_seed(0.0, 2000.0), Some((300.0, Some(oldest))));
        g.plants.retain(|p| p.kind != Kind::Strawberry);
        g.plant(200.0, Kind::Sunflower, 0);
        g.plant(300.0, Kind::Sunflower, 0);
        assert_eq!(g.room_for_seed(0.0, 2000.0), None, "only strawberries get pulled up");
    }

    #[test]
    fn moonflowers_give_petals_only_at_night() {
        let p = Plant { id: 1, x: 0.0, planted_at: 0, kind: Kind::Moonflower, picked: 0 };
        let ripe = Kind::Moonflower.growth().fruit;
        assert_eq!(p.fruits(ripe, false), 0);
        assert_eq!(p.fruits(ripe, true), 1);
    }

    #[test]
    fn a_pumpkin_is_picked_once_and_sunflowers_bloom_without_fruit() {
        let mut g = Garden::default();
        let pumpkin = g.plant(100.0, Kind::Pumpkin, 0);
        let sunflower = g.plant(300.0, Kind::Sunflower, 0);
        let late = 10 * 3600;
        assert_eq!(g.plants[1].fruits(late, true), 0);
        assert_eq!(g.blooming_sunflowers(late), vec![sunflower]);
        assert_eq!(g.blooming_sunflowers(60), Vec::<i64>::new());
        assert_eq!(g.pick(pumpkin, late, false), Some(Kind::Pumpkin));
        assert_eq!(g.plants.len(), 1, "the pumpkin is gone");
    }
}
