//! Mochi's strawberry garden: strawberries Mochi plants grow (in real time,
//! even while the app is closed) into bushes that bear more strawberries,
//! which Mochi harvests, eating some and planting others. Plants sit along
//! the bottom of the screen and are saved in the database.

use serde::{Deserialize, Serialize};

use crate::db::{self, Db};

/// Seconds after planting for each stage.
const SPROUT_AT: i64 = 2 * 60;
const BUSH_AT: i64 = 6 * 60;
const FLOWER_AT: i64 = 10 * 60;
const FRUIT_AT: i64 = 15 * 60;
/// After the first strawberry, another grows this often, up to MAX_FRUITS.
const REGROW: i64 = 8 * 60;
pub const MAX_FRUITS: u8 = 3;
pub const MAX_PLANTS: usize = 5;
/// Plants keep at least this far apart (logical px).
pub const SPACING: f64 = 70.0;
const STATE_KEY: &str = "garden";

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
    /// Strawberries picked from this plant so far.
    #[serde(default)]
    picked: u32,
}

impl Plant {
    pub fn stage(&self, now: i64) -> Stage {
        match now - self.planted_at {
            t if t >= FRUIT_AT => Stage::Fruit,
            t if t >= FLOWER_AT => Stage::Flower,
            t if t >= BUSH_AT => Stage::Bush,
            t if t >= SPROUT_AT => Stage::Sprout,
            _ => Stage::Seed,
        }
    }

    /// Ripe strawberries on the plant right now.
    pub fn fruits(&self, now: i64) -> u8 {
        let age = now - self.planted_at;
        if age < FRUIT_AT {
            return 0;
        }
        let grown = 1 + (age - FRUIT_AT) / REGROW;
        // Picking makes room for more; a full plant waits until picked.
        let picked = self.picked as i64;
        (grown - picked).clamp(0, MAX_FRUITS as i64) as u8
    }

    fn pick(&mut self, now: i64) {
        // If the plant was full, the regrow clock restarts from now.
        let age = now - self.planted_at;
        let grown = 1 + (age - FRUIT_AT) / REGROW;
        let excess = (grown - self.picked as i64 - MAX_FRUITS as i64).max(0);
        self.picked += 1 + excess as u32;
    }
}

/// What the garden window draws for one plant.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlantView {
    pub id: i64,
    pub x: f64,
    pub stage: Stage,
    pub fruits: u8,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Garden {
    pub plants: Vec<Plant>,
    next_id: i64,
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

    pub fn view(&self, now: i64) -> Vec<PlantView> {
        self.plants.iter().map(|p| PlantView { id: p.id, x: p.x, stage: p.stage(now), fruits: p.fruits(now) }).collect()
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

    pub fn plant(&mut self, x: f64, now: i64) -> i64 {
        self.next_id += 1;
        self.plants.push(Plant { id: self.next_id, x, planted_at: now, picked: 0 });
        self.next_id
    }

    /// The nearest plant with a ripe strawberry.
    pub fn nearest_ripe(&self, x: f64, now: i64) -> Option<&Plant> {
        self.plants.iter().filter(|p| p.fruits(now) > 0).min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
    }

    /// Picks one strawberry; false if there was none.
    pub fn pick(&mut self, id: i64, now: i64) -> bool {
        match self.plants.iter_mut().find(|p| p.id == id && p.fruits(now) > 0) {
            Some(p) => {
                p.pick(now);
                true
            }
            None => false,
        }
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
        let p = Plant { id: 1, x: 100.0, planted_at: 0, picked: 0 };
        assert_eq!(p.stage(0), Stage::Seed);
        assert_eq!(p.stage(SPROUT_AT), Stage::Sprout);
        assert_eq!(p.stage(BUSH_AT + 1), Stage::Bush);
        assert_eq!(p.stage(FLOWER_AT), Stage::Flower);
        assert_eq!((p.stage(FRUIT_AT), p.fruits(FRUIT_AT)), (Stage::Fruit, 1));
        assert_eq!(p.fruits(FRUIT_AT + REGROW), 2);
        assert_eq!(p.fruits(FRUIT_AT + 10 * REGROW), MAX_FRUITS, "a full plant stops growing more");
    }

    #[test]
    fn picking_takes_one_and_a_full_plant_regrows_from_then() {
        let mut g = Garden::default();
        let id = g.plant(100.0, 0);
        let late = FRUIT_AT + 10 * REGROW;
        assert!(g.pick(id, late));
        assert_eq!(g.plants[0].fruits(late), MAX_FRUITS - 1);
        assert_eq!(g.plants[0].fruits(late + REGROW), MAX_FRUITS);
        assert!(!g.pick(id, 0), "nothing ripe yet");
    }

    #[test]
    fn free_spots_keep_plants_apart_and_on_screen() {
        let mut g = Garden::default();
        g.plant(500.0, 0);
        let spot = g.free_spot(510.0, 1000.0).unwrap();
        assert!((spot - 500.0).abs() >= SPACING);
        assert!(g.free_spot(0.0, 1000.0).unwrap() >= SPACING / 2.0);
        for i in 0..4 {
            g.plant(100.0 + i as f64 * 200.0, 0);
        }
        assert!(g.full() && g.free_spot(300.0, 1000.0).is_none());
    }
}
