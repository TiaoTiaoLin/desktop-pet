//! Mochi's garden: seeds Mochi plants grow (in real time, even while the app
//! is closed) into plants that each give something different. Strawberries
//! spread on their own; the other seeds come home from adventures. Plants sit
//! along the bottom of the screen and are saved in the database.

use chrono::Timelike;
use serde::{Deserialize, Serialize};

use crate::db::{self, Db};
use crate::season::Season;
use crate::settings::GardenSide;

pub const MAX_PLANTS: usize = 7;
/// Maximum number of plants shown on the desktop in compact mode.
pub const COMPACT_MAX_PLANTS: usize = 3;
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
    /// Season-only plants: they give only in their own season.
    Tulip,
    Watermelon,
    Grapes,
    Fir,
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
            Kind::Tulip => g(2, 5, 9, 14, 12, 2),
            Kind::Watermelon => g(3, 10, 20, 45, 0, 1),
            Kind::Grapes => g(2, 8, 14, 20, 15, 2),
            Kind::Fir => g(3, 10, 16, 25, 30, 1),
        }
    }

    /// Gives one thing and is gone.
    fn once(self) -> bool {
        matches!(self, Kind::Pumpkin | Kind::Watermelon)
    }

    /// The season a season-only plant gives in.
    pub fn season(self) -> Option<Season> {
        match self {
            Kind::Tulip => Some(Season::Spring),
            Kind::Watermelon => Some(Season::Summer),
            Kind::Grapes => Some(Season::Autumn),
            Kind::Fir => Some(Season::Winter),
            _ => None,
        }
    }

    /// The season-only plant of a season.
    pub fn of_season(season: Season) -> Kind {
        match season {
            Season::Spring => Kind::Tulip,
            Season::Summer => Kind::Watermelon,
            Season::Autumn => Kind::Grapes,
            Season::Winter => Kind::Fir,
        }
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

    /// Resting until its season comes back.
    pub fn dormant(&self, season: Season) -> bool {
        self.kind.season().is_some_and(|s| s != season)
    }

    /// Ready to pick right now (moonflowers only at night, season-only
    /// plants only in their season).
    pub fn fruits(&self, now: i64, night: bool, season: Season) -> u8 {
        if (self.kind == Kind::Moonflower && !night) || self.dormant(season) {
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
    /// A season-only plant resting out of its season.
    pub dormant: bool,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Garden {
    pub plants: Vec<Plant>,
    next_id: i64,
    /// Seeds from adventures, waiting to be planted.
    #[serde(default)]
    pub pouch: Vec<Kind>,
    /// New plants keep this far clear of Mochi's cottage (logical px).
    #[serde(skip)]
    pub keep_clear: f64,
    /// Which bottom corner new plants anchor to.
    #[serde(skip)]
    pub side: GardenSide,
    /// Compact desktop mode: caps desktop plants at COMPACT_MAX_PLANTS.
    #[serde(skip)]
    pub compact: bool,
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

    pub fn view(&self, now: i64, night: bool, season: Season) -> Vec<PlantView> {
        self.plants
            .iter()
            .map(|p| PlantView {
                id: p.id,
                x: p.x,
                kind: p.kind,
                stage: p.stage(now),
                fruits: p.fruits(now, night, season),
                open: p.kind == Kind::Moonflower && night && p.stage(now) == Stage::Fruit,
                dormant: p.dormant(season),
            })
            .collect()
    }

    pub fn full(&self) -> bool {
        let limit = if self.compact { COMPACT_MAX_PLANTS } else { MAX_PLANTS };
        self.plants.len() >= limit
    }

    /// Valid horizontal bounds for plants on a screen of `width` logical px.
    fn bounds(&self, width: f64) -> Option<(f64, f64)> {
        let margin = SPACING / 2.0;
        let clear = margin.max(self.keep_clear);
        let (min_x, max_x) = match self.side {
            GardenSide::Left => (clear, width - margin),
            GardenSide::Right => (margin, width - clear),
        };
        (min_x <= max_x).then_some((min_x, max_x))
    }

    /// The plants visible on the desktop (all of them normally, or the first
    /// COMPACT_MAX_PLANTS in compact mode).
    fn visible(&self) -> &[Plant] {
        if self.compact {
            &self.plants[..self.plants.len().min(COMPACT_MAX_PLANTS)]
        } else {
            &self.plants
        }
    }

    /// The free spot nearest the anchored corner within `0..width` (logical px), if any.
    pub fn free_spot(&self, _x: f64, width: f64) -> Option<f64> {
        if self.full() {
            return None;
        }
        let (min_x, max_x) = self.bounds(width)?;
        let free = |c: f64| c >= min_x && c <= max_x && self.plants.iter().all(|p| (p.x - c).abs() >= SPACING);
        let steps = ((max_x - min_x) / 10.0).ceil() as i32;
        match self.side {
            GardenSide::Left => (0..=steps).map(|i| min_x + i as f64 * 10.0).find(|&c| free(c)),
            GardenSide::Right => (0..=steps).map(|i| max_x - i as f64 * 10.0).find(|&c| free(c)),
        }
    }

    /// Re-packs existing plants neatly into the active bottom corner, respecting
    /// cottage clearance. Returns true if any plant moved.
    pub fn realign_to_side(&mut self, width: f64) -> bool {
        let Some((min_x, max_x)) = self.bounds(width) else { return false };
        let mut changed = false;
        for (i, plant) in self.plants.iter_mut().enumerate() {
            let target = match self.side {
                GardenSide::Left => (min_x + i as f64 * SPACING).min(max_x),
                GardenSide::Right => (max_x - i as f64 * SPACING).max(min_x),
            };
            if (plant.x - target).abs() > 0.5 {
                plant.x = target;
                changed = true;
            }
        }
        changed
    }

    /// Where a seed of `kind` can go: a free spot, or else the spot of a
    /// plant pulled up to make room. In turn: a season-only plant resting out
    /// of its season, the oldest strawberry plant, or the oldest plant of
    /// whatever kind there's most of. Never one of the seed's own kind, so a
    /// full garden still turns over instead of getting stuck.
    pub fn room_for_seed(&self, x: f64, width: f64, kind: Kind, season: Season) -> Option<(f64, Option<i64>)> {
        if let Some(spot) = self.free_spot(x, width) {
            return Some((spot, None));
        }
        let pool = self.visible();
        let oldest = |pick: &dyn Fn(&Plant) -> bool| {
            pool.iter().filter(|p| p.kind != kind && pick(p)).min_by_key(|p| p.planted_at)
        };
        let count = |k: Kind| pool.iter().filter(|p| p.kind == k).count();
        let most = pool.iter().filter(|p| p.kind != kind).map(|p| p.kind).max_by_key(|k| count(*k));
        let victim = oldest(&|p| p.dormant(season))
            .or_else(|| oldest(&|p| p.kind == Kind::Strawberry))
            .or_else(|| oldest(&|p| Some(p.kind) == most))?;
        Some((victim.x, Some(victim.id)))
    }

    /// Puts this kind of seed first in the pouch, so it's planted next.
    pub fn plant_next(&mut self, kind: Kind) -> bool {
        let Some(i) = self.pouch.iter().position(|k| *k == kind) else { return false };
        let k = self.pouch.remove(i);
        self.pouch.insert(0, k);
        true
    }

    pub fn plant(&mut self, x: f64, kind: Kind, now: i64) -> i64 {
        self.next_id += 1;
        self.plants.push(Plant { id: self.next_id, x, planted_at: now, kind, picked: 0 });
        self.next_id
    }

    pub fn remove(&mut self, ids: &[i64]) {
        self.plants.retain(|p| !ids.contains(&p.id));
    }

    /// The nearest visible plant with something ripe that `wanted` accepts.
    pub fn nearest_ripe(&self, x: f64, now: i64, night: bool, season: Season, wanted: impl Fn(Kind) -> bool) -> Option<&Plant> {
        self.visible()
            .iter()
            .filter(|p| wanted(p.kind) && p.fruits(now, night, season) > 0)
            .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
    }

    /// Picks one thing; None if there was nothing ripe. A plant that gives
    /// only once (a pumpkin) is gone afterwards.
    pub fn pick(&mut self, id: i64, now: i64, night: bool, season: Season) -> Option<Kind> {
        let i = self.plants.iter().position(|p| p.id == id && p.fruits(now, night, season) > 0)?;
        let kind = self.plants[i].kind;
        if kind.once() {
            self.plants.remove(i);
        } else {
            self.plants[i].pick(now);
        }
        Some(kind)
    }
}

pub fn now() -> i64 {
    db::now()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_plants_keep_clear_of_the_cottage() {
        let mut g = Garden::default();
        assert!(g.free_spot(0.0, 1000.0).unwrap() < 50.0);
        g.keep_clear = 100.0;
        assert_eq!(g.free_spot(0.0, 1000.0), Some(100.0));
        assert!(g.free_spot(600.0, 1000.0).unwrap() >= 100.0);
    }

    #[test]
    fn right_corner_and_realign_anchor_plants_to_the_right() {
        let mut g = Garden::default();
        g.side = GardenSide::Right;
        g.keep_clear = 120.0;
        assert_eq!(g.free_spot(100.0, 1000.0), Some(880.0));
        g.plant(120.0, Kind::Strawberry, 0);
        g.plant(190.0, Kind::Blueberry, 1);
        assert!(g.realign_to_side(1000.0));
        assert_eq!(g.plants[0].x, 880.0);
        assert_eq!(g.plants[1].x, 810.0);
        g.side = GardenSide::Left;
        assert!(g.realign_to_side(1000.0));
        assert_eq!(g.plants[0].x, 120.0);
        assert_eq!(g.plants[1].x, 190.0);
    }

    #[test]
    fn compact_mode_caps_desktop_spots_without_losing_plants() {
        let mut g = Garden::default();
        g.compact = true;
        for i in 0..COMPACT_MAX_PLANTS {
            g.plant(35.0 + i as f64 * SPACING, Kind::Strawberry, i as i64);
        }
        assert!(g.full());
        assert_eq!(g.free_spot(0.0, 1000.0), None);
        // Switching back to full mode reopens room for more plants.
        g.compact = false;
        assert!(!g.full());
        assert!(g.free_spot(0.0, 1000.0).is_some());
    }

    #[test]
    fn plants_grow_through_their_stages() {
        let p = Plant { id: 1, x: 100.0, planted_at: 0, kind: Kind::Strawberry, picked: 0 };
        let g = Kind::Strawberry.growth();
        assert_eq!(p.stage(0), Stage::Seed);
        assert_eq!(p.stage(g.sprout), Stage::Sprout);
        assert_eq!(p.stage(g.bush + 1), Stage::Bush);
        assert_eq!(p.stage(g.flower), Stage::Flower);
        assert_eq!((p.stage(g.fruit), p.fruits(g.fruit, false, Season::Winter)), (Stage::Fruit, 1));
        assert_eq!(p.fruits(g.fruit + g.regrow, false, Season::Winter), 2);
        assert_eq!(p.fruits(g.fruit + 10 * g.regrow, false, Season::Winter), g.max, "a full plant stops growing more");
    }

    #[test]
    fn picking_takes_one_and_a_full_plant_regrows_from_then() {
        let mut g = Garden::default();
        let id = g.plant(100.0, Kind::Strawberry, 0);
        let growth = Kind::Strawberry.growth();
        let late = growth.fruit + 10 * growth.regrow;
        assert_eq!(g.pick(id, late, false, Season::Winter), Some(Kind::Strawberry));
        assert_eq!(g.plants[0].fruits(late, false, Season::Winter), growth.max - 1);
        assert_eq!(g.plants[0].fruits(late + growth.regrow, false, Season::Winter), growth.max);
        assert_eq!(g.pick(id, 0, false, Season::Winter), None, "nothing ripe yet");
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
    fn a_full_garden_always_makes_room() {
        let w = Season::Winter;
        let mut g = Garden::default();
        g.plant(100.0, Kind::Mint, 0);
        g.plant(200.0, Kind::Strawberry, 50);
        let oldest = g.plant(300.0, Kind::Strawberry, 10);
        for i in 0..MAX_PLANTS - 3 {
            g.plant(400.0 + i as f64 * 100.0, Kind::Blueberry, i as i64);
        }
        assert_eq!(g.room_for_seed(0.0, 2000.0, Kind::Mint, w), Some((300.0, Some(oldest))), "the oldest strawberry first");

        // A resting season-only plant goes before anything else.
        let tulip = g.plant(150.0, Kind::Tulip, 99);
        g.remove(&[oldest]);
        assert_eq!(g.room_for_seed(0.0, 2000.0, Kind::Mint, w).and_then(|r| r.1), Some(tulip));
        assert_ne!(g.room_for_seed(0.0, 2000.0, Kind::Mint, Season::Spring).and_then(|r| r.1), Some(tulip), "not in its own season");

        // No strawberries: the oldest of the most common kind.
        g.plants.retain(|p| p.kind != Kind::Strawberry && p.kind != Kind::Tulip);
        g.plant(200.0, Kind::Sunflower, 0);
        g.plant(300.0, Kind::Sunflower, 0);
        let first_blueberry = g.plants.iter().find(|p| p.kind == Kind::Blueberry).map(|p| p.id);
        assert_eq!(g.room_for_seed(0.0, 2000.0, Kind::Pumpkin, w).and_then(|r| r.1), first_blueberry);
        // Never pulls up a plant just to plant the same kind.
        g.plants.iter_mut().for_each(|p| p.kind = Kind::Mint);
        assert_eq!(g.room_for_seed(0.0, 2000.0, Kind::Mint, w), None);
    }

    #[test]
    fn a_chosen_seed_is_planted_next() {
        let mut g = Garden { pouch: vec![Kind::Mint, Kind::Blueberry, Kind::Fir], ..Default::default() };
        assert!(g.plant_next(Kind::Fir));
        assert_eq!(g.pouch, vec![Kind::Fir, Kind::Mint, Kind::Blueberry]);
        assert!(!g.plant_next(Kind::Pumpkin));
    }

    #[test]
    fn moonflowers_give_petals_only_at_night() {
        let p = Plant { id: 1, x: 0.0, planted_at: 0, kind: Kind::Moonflower, picked: 0 };
        let ripe = Kind::Moonflower.growth().fruit;
        assert_eq!(p.fruits(ripe, false, Season::Winter), 0);
        assert_eq!(p.fruits(ripe, true, Season::Winter), 1);
    }

    #[test]
    fn a_pumpkin_is_picked_once_and_sunflowers_bloom_without_fruit() {
        let mut g = Garden::default();
        let pumpkin = g.plant(100.0, Kind::Pumpkin, 0);
        let sunflower = g.plant(300.0, Kind::Sunflower, 0);
        let late = 10 * 3600;
        assert_eq!(g.plants[1].fruits(late, true, Season::Winter), 0);
        // In full bloom (the Fruit stage), which is what cheers on a trip.
        assert_eq!(g.plants[1].id, sunflower);
        assert_eq!(g.plants[1].stage(late), Stage::Fruit);
        assert_ne!(g.plants[1].stage(60), Stage::Fruit);
        assert_eq!(g.pick(pumpkin, late, false, Season::Winter), Some(Kind::Pumpkin));
        assert_eq!(g.plants.len(), 1, "the pumpkin is gone");
    }
}

#[cfg(test)]
mod season_tests {
    use super::*;

    #[test]
    fn season_only_plants_rest_out_of_season() {
        let p = Plant { id: 1, x: 0.0, planted_at: 0, kind: Kind::Fir, picked: 0 };
        let ripe = Kind::Fir.growth().fruit;
        assert_eq!(p.fruits(ripe, false, Season::Winter), 1);
        assert_eq!(p.fruits(ripe, false, Season::Spring), 0, "resting until winter");
        assert!(p.dormant(Season::Summer) && !p.dormant(Season::Winter));
        for s in [Season::Spring, Season::Summer, Season::Autumn, Season::Winter] {
            assert_eq!(Kind::of_season(s).season(), Some(s));
        }
        let mut g = Garden::default();
        let melon = g.plant(100.0, Kind::Watermelon, 0);
        let late = Kind::Watermelon.growth().fruit;
        assert_eq!(g.pick(melon, late, false, Season::Winter), None);
        assert_eq!(g.pick(melon, late, false, Season::Summer), Some(Kind::Watermelon));
        assert!(g.plants.is_empty(), "a watermelon is picked once");
    }
}
