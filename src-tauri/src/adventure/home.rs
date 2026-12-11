//! Mochi's home: a little room with fixed spots (a bed, a lamp, a rug, a
//! table, the wall, the window and a corner), each holding one piece of
//! furniture you pick. Pieces are crafted from spare treasures, traded from
//! Shelby, or made with a season's or holiday's keepsake (which is only an
//! inspiration: it stays in the collection). Purely cozy: no power, no stats.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[allow(unused_imports)]
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Spot {
    Bed,
    Lamp,
    Rug,
    Table,
    Wall,
    Window,
    Corner,
}

pub const SPOTS: [Spot; 7] = [Spot::Bed, Spot::Lamp, Spot::Rug, Spot::Table, Spot::Wall, Spot::Window, Spot::Corner];

impl Spot {
    /// The wall, window and corner can be left bare; the rest always hold something.
    pub fn optional(self) -> bool {
        matches!(self, Spot::Wall | Spot::Window | Spot::Corner)
    }
}

/// How a piece is had.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Source {
    /// Every home starts with it.
    Start,
    /// Made from these spare treasures.
    Craft(&'static [(&'static str, u32)]),
    /// Traded from Shelby (see shop.rs for the price).
    Shelby,
    /// Made once this keepsake has been found (it isn't used up), with a
    /// few spare common treasures.
    Keepsake(&'static str, u32),
}

#[derive(Serialize, Debug)]
pub struct Furniture {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub spot: Spot,
    pub note: &'static str,
    #[serde(skip)]
    pub(super) source: Source,
}

const fn piece(id: &'static str, name: &'static str, icon: &'static str, spot: Spot, note: &'static str, source: Source) -> Furniture {
    Furniture { id, name, icon, spot, note, source }
}

pub const FURNITURE: &[Furniture] = &[
    // The bed.
    piece("straw_bed", "Straw bed", "🛏️", Spot::Bed, "Scratchy, but it smells like summer.", Source::Start),
    piece("feather_quilt", "Feather quilt bed", "🪶", Spot::Bed, "Stuffed with blue feathers. Like sleeping on a cloud.", Source::Craft(&[("feather", 3), ("button", 2)])),
    piece("shell_bed", "Shell bed", "🐚", Spot::Bed, "Shelby's own design: curls around you like a shell.", Source::Shelby),
    // The lamp.
    piece("candle", "Candle", "🕯️", Spot::Lamp, "A little light for bedtime stories.", Source::Start),
    piece("acorn_lamp", "Acorn lamp", "🌰", Spot::Lamp, "A warm glow under an acorn cap.", Source::Craft(&[("acorn", 3)])),
    piece("crystal_lamp", "Crystal lamp", "💎", Spot::Lamp, "Throws little rainbows on the wall.", Source::Craft(&[("crystal", 1), ("pebble", 2)])),
    piece("pumpkin_lamp", "Pumpkin lamp", "🎃", Spot::Lamp, "Grins all night. Made with the Halloween candy in mind.", Source::Keepsake("candy", 2)),
    // The rug.
    piece("woven_mat", "Woven mat", "🧶", Spot::Rug, "Plain and cozy.", Source::Start),
    piece("button_rug", "Button rug", "🔘", Spot::Rug, "Every lost button found a home.", Source::Craft(&[("button", 4)])),
    piece("patchwork_rug", "Patchwork rug", "🟪", Spot::Rug, "Stitched from Shelby's travel bags.", Source::Shelby),
    piece("maple_rug", "Maple leaf rug", "🍁", Spot::Rug, "Crunchy autumn colours, made after the maple leaf.", Source::Keepsake("maple_leaf", 2)),
    // The table.
    piece("crate_table", "Crate table", "📦", Spot::Table, "It used to hold strawberries.", Source::Start),
    piece("mushroom_table", "Mushroom table", "🍄", Spot::Table, "Spotty, sturdy and just the right height.", Source::Craft(&[("mushroom", 3)])),
    // The wall.
    piece("feather_painting", "Feather painting", "🖼️", Spot::Wall, "Mochi painted it with a feather.", Source::Craft(&[("feather", 2), ("pebble", 1)])),
    piece("golden_wreath", "Golden leaf wreath", "🍂", Spot::Wall, "Shines when the sun comes in.", Source::Craft(&[("golden_leaf", 1), ("acorn", 2)])),
    piece("star_chart", "Star chart", "🌌", Spot::Wall, "Shelby's map of the night sky.", Source::Shelby),
    piece("firework_painting", "Firework painting", "🎇", Spot::Wall, "New Year's sparkles, painted from memory.", Source::Keepsake("sparkler", 2)),
    // The window.
    piece("shell_mobile", "Shell mobile", "🐚", Spot::Window, "Clinks softly in the breeze.", Source::Craft(&[("shell", 3)])),
    piece("lace_curtains", "Lace curtains", "🪟", Spot::Window, "Shelby's grandmother made them.", Source::Shelby),
    piece("paper_lanterns", "Paper lanterns", "🏮", Spot::Window, "Red for good luck, after the Spring Festival envelope.", Source::Keepsake("red_envelope", 2)),
    piece("seaside_garland", "Seaside garland", "⭐", Spot::Window, "Starfish and shells, a little summer all year.", Source::Keepsake("starfish", 2)),
    // The corner.
    piece("pebble_pot", "Mossy pebble pot", "🪴", Spot::Corner, "Moss loves pebbles.", Source::Craft(&[("pebble", 3)])),
    piece("armchair", "Armchair", "🛋️", Spot::Corner, "Shelby carried it here very, very slowly.", Source::Shelby),
    piece("blossom_branch", "Blossom branch", "🌸", Spot::Corner, "A vase of spring, after the cherry blossom.", Source::Keepsake("cherry_blossom", 2)),
    piece("little_tree", "Little Christmas tree", "🎄", Spot::Corner, "With the tiny present underneath.", Source::Keepsake("tiny_present", 2)),
    piece("snow_globe", "Snow globe", "❄️", Spot::Corner, "The snowflake that won't melt, inside a globe.", Source::Keepsake("snowflake", 2)),
];

pub fn furniture_by_id(id: &str) -> Option<&'static Furniture> {
    FURNITURE.iter().find(|f| f.id == id)
}

/// What Mochi's home has: pieces made or traded, and what's in each spot.
#[derive(Clone, Serialize, Deserialize, Default, Debug, PartialEq)]
pub struct Home {
    /// Pieces beyond the ones every home starts with.
    #[serde(default)]
    pub owned: BTreeSet<String>,
    /// What's in each spot: a piece, or None for a bare wall, window or
    /// corner. A spot not listed has its starting piece (or nothing).
    #[serde(default)]
    pub placed: BTreeMap<Spot, Option<String>>,
}

// ---- what the journal and the garden see ----

#[derive(Clone, Serialize)]
pub struct Need {
    icon: &'static str,
    name: &'static str,
    need: u32,
    /// Spare ones Mochi has (or 1/0 for a keepsake: found or not).
    have: u32,
}

/// How to get a piece Mochi doesn't have yet.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum How {
    Start,
    Craft { needs: Vec<Need>, ready: bool },
    Shelby { common: u32, rare: u32 },
    Keepsake { needs: Vec<Need>, ready: bool },
}

#[derive(Clone, Serialize)]
pub struct FurnitureView {
    #[serde(flatten)]
    info: &'static Furniture,
    owned: bool,
    how: How,
}

#[derive(Clone, Serialize)]
pub struct SpotView {
    spot: Spot,
    /// The piece there, if any.
    placed: Option<&'static str>,
    optional: bool,
}

#[derive(Clone, Serialize, PartialEq)]
pub struct HomeLook {
    /// The piece in each spot, by spot name, for drawing the room and the cottage.
    pub placed: BTreeMap<Spot, Option<&'static str>>,
    /// Keepsakes found, for the shelf.
    pub keepsakes: Vec<&'static str>,
}

#[derive(Clone, Serialize)]
pub struct HomeView {
    spots: Vec<SpotView>,
    furniture: Vec<FurnitureView>,
    look: HomeLook,
}

impl Save {
    pub(super) fn has_furniture(&self, f: &Furniture) -> bool {
        f.source == Source::Start || self.home.owned.contains(f.id)
    }

    /// The piece in a spot.
    pub(super) fn placed(&self, spot: Spot) -> Option<&'static Furniture> {
        match self.home.placed.get(&spot) {
            Some(Some(id)) => furniture_by_id(id),
            Some(None) => None,
            None => FURNITURE.iter().find(|f| f.spot == spot && f.source == Source::Start),
        }
    }

    fn needs(&self, f: &Furniture) -> Option<(Vec<Need>, bool)> {
        let treasure = |id: &str| treasure_by_id(id);
        let needs: Vec<Need> = match f.source {
            Source::Craft(list) => list
                .iter()
                .filter_map(|&(id, n)| treasure(id).map(|t| Need { icon: t.icon, name: t.name, need: n, have: self.spare(id) }))
                .collect(),
            Source::Keepsake(id, common) => {
                let t = treasure(id)?;
                vec![
                    Need { icon: t.icon, name: t.name, need: 1, have: u32::from(self.found(id)) },
                    Need { icon: "✦", name: "Extra common treasures", need: common, have: self.spares().0 },
                ]
            }
            _ => return None,
        };
        let ready = needs.iter().all(|n| n.have >= n.need);
        Some((needs, ready))
    }

    pub(super) fn home_look(&self) -> HomeLook {
        HomeLook {
            placed: SPOTS.iter().map(|&s| (s, self.placed(s).map(|f| f.id))).collect(),
            keepsakes: TREASURES.iter().filter(|t| !t.everyday() && self.found(t.id)).map(|t| t.icon).collect(),
        }
    }

    pub(super) fn home_view(&self) -> HomeView {
        HomeView {
            spots: SPOTS.iter().map(|&spot| SpotView { spot, placed: self.placed(spot).map(|f| f.id), optional: spot.optional() }).collect(),
            furniture: FURNITURE
                .iter()
                .map(|info| {
                    let how = match info.source {
                        Source::Start => How::Start,
                        Source::Shelby => {
                            let ware = WARES.iter().find(|w| w.goods == Goods::Furniture(info.id));
                            How::Shelby { common: ware.map_or(0, |w| w.common), rare: ware.map_or(0, |w| w.rare) }
                        }
                        Source::Craft(_) => {
                            let (needs, ready) = self.needs(info).unwrap_or_default();
                            How::Craft { needs, ready }
                        }
                        Source::Keepsake(..) => {
                            let (needs, ready) = self.needs(info).unwrap_or_default();
                            How::Keepsake { needs, ready }
                        }
                    };
                    FurnitureView { info, owned: self.has_furniture(info), how }
                })
                .collect(),
            look: self.home_look(),
        }
    }

    /// Crafts a piece from spare treasures and puts it in its spot.
    pub(super) fn make_furniture(&mut self, id: &str) -> Result<&'static Furniture, String> {
        let f = furniture_by_id(id).ok_or("No such furniture")?;
        if self.has_furniture(f) {
            return Err("Mochi already has it".into());
        }
        let (_, ready) = self.needs(f).ok_or("That one isn't made at home")?;
        if !ready {
            return Err("Not enough extra treasures yet".into());
        }
        match f.source {
            Source::Craft(list) => {
                for &(tid, n) in list {
                    if let Some(count) = self.finds.get_mut(tid) {
                        *count -= n;
                    }
                }
            }
            Source::Keepsake(_, common) => {
                for _ in 0..common {
                    self.take_spare(false);
                }
            }
            _ => {}
        }
        self.add_furniture(f);
        Ok(f)
    }

    /// A new piece goes straight into its spot (you can switch back).
    pub(super) fn add_furniture(&mut self, f: &'static Furniture) {
        self.home.owned.insert(f.id.into());
        self.home.placed.insert(f.spot, Some(f.id.into()));
    }

    /// Puts a piece Mochi has in its spot, or clears a wall, window or corner.
    pub(super) fn place_furniture(&mut self, spot: Spot, id: Option<&str>) -> Result<(), String> {
        match id {
            None if spot.optional() => {
                self.home.placed.insert(spot, None);
                Ok(())
            }
            None => Err("Mochi needs something there".into()),
            Some(id) => {
                let f = furniture_by_id(id).filter(|f| f.spot == spot).ok_or("That doesn't go there")?;
                if !self.has_furniture(f) {
                    return Err("Mochi doesn't have that yet".into());
                }
                self.home.placed.insert(spot, Some(f.id.into()));
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_is_real_and_has_a_way_to_get_it() {
        let mut ids = BTreeSet::new();
        for f in FURNITURE {
            assert!(ids.insert(f.id), "{} twice", f.id);
            match f.source {
                Source::Craft(list) => {
                    for (t, n) in list {
                        let t = treasure_by_id(t).unwrap_or_else(|| panic!("{}: no treasure {t}", f.id));
                        assert!(t.everyday() && *n > 0);
                    }
                }
                Source::Keepsake(k, _) => assert!(!treasure_by_id(k).unwrap().everyday(), "{k} isn't a keepsake"),
                Source::Shelby => assert!(WARES.iter().any(|w| w.goods == Goods::Furniture(f.id)), "Shelby doesn't sell {}", f.id),
                Source::Start => {}
            }
        }
        // Every keepsake inspires something, and every required spot starts filled.
        for t in TREASURES.iter().filter(|t| !t.everyday()) {
            assert!(FURNITURE.iter().any(|f| f.source == Source::Keepsake(t.id, 2)), "{}", t.id);
        }
        for spot in SPOTS.iter().filter(|s| !s.optional()) {
            assert!(Save::default().placed(*spot).is_some(), "{spot:?}");
        }
    }

    #[test]
    fn crafting_spends_only_extras_and_places_the_piece() {
        let mut s = Save::default();
        s.finds.insert("acorn".into(), 3);
        assert!(s.make_furniture("acorn_lamp").is_err(), "2 extras aren't enough");
        assert_eq!(s.finds["acorn"], 3);
        s.finds.insert("acorn".into(), 4);
        assert_eq!(s.make_furniture("acorn_lamp").unwrap().id, "acorn_lamp");
        assert_eq!(s.finds["acorn"], 1, "the first is kept");
        assert_eq!(s.placed(Spot::Lamp).unwrap().id, "acorn_lamp");
        assert!(s.make_furniture("acorn_lamp").is_err(), "made once");
        assert!(s.make_furniture("candle").is_err() && s.make_furniture("armchair").is_err());
    }

    #[test]
    fn keepsakes_inspire_but_are_never_used_up() {
        let mut s = Save::default();
        s.finds.insert("pebble".into(), 3);
        assert!(s.make_furniture("snow_globe").is_err(), "needs the snowflake");
        s.finds.insert("snowflake".into(), 1);
        assert!(s.make_furniture("snow_globe").is_ok());
        assert_eq!((s.finds["snowflake"], s.finds["pebble"]), (1, 1));
        assert_eq!(s.placed(Spot::Corner).unwrap().id, "snow_globe");
    }

    #[test]
    fn placing_and_clearing_spots() {
        let mut s = Save::default();
        assert!(s.place_furniture(Spot::Wall, None).is_ok());
        assert!(s.place_furniture(Spot::Bed, None).is_err(), "Mochi needs a bed");
        assert!(s.place_furniture(Spot::Lamp, Some("crystal_lamp")).is_err(), "not made yet");
        assert!(s.place_furniture(Spot::Rug, Some("candle")).is_err(), "wrong spot");
        s.finds.insert("acorn".into(), 4);
        s.make_furniture("acorn_lamp").unwrap();
        assert!(s.place_furniture(Spot::Lamp, Some("candle")).is_ok(), "back to the candle");
        assert_eq!(s.placed(Spot::Lamp).unwrap().id, "candle");
        // It all survives a save and load, old saves included.
        let back: Save = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.home, s.home);
        let old: Save = serde_json::from_str("{}").unwrap();
        assert_eq!(old.placed(Spot::Bed).unwrap().id, "straw_bed");
        assert!(old.placed(Spot::Wall).is_none());
    }
}
