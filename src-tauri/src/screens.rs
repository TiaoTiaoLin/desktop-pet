//! The screens you have, and how Mochi gets between them: which one a point
//! is on, what lies beyond a screen's edge, and whether that's a step, a hop
//! up or a drop down.
//!
//! Everything is in the pet loop's own pixels: the desktop's physical ones on
//! Windows. Elsewhere desktops are laid out in logical pixels, and each
//! screen's "physical" position is multiplied by its own scale, so two
//! screens with different scales would overlap; there it's logical pixels
//! times one fixed scale.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Area {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
    fn distance(&self, x: f64, y: f64) -> f64 {
        let dx = (self.left - x).max(x - self.right).max(0.0);
        let dy = (self.top - y).max(y - self.bottom).max(0.0);
        dx.hypot(dy)
    }
    pub fn middle(&self) -> f64 {
        (self.left + self.right) / 2.0
    }
    /// How much of the two overlaps, in square pixels.
    fn shared(&self, o: &Area) -> f64 {
        (self.right.min(o.right) - self.left.max(o.left)).max(0.0) * (self.bottom.min(o.bottom) - self.top.max(o.top)).max(0.0)
    }
    fn covers(&self, o: &Area) -> bool {
        self.left <= o.left + 1.0 && self.top <= o.top + 1.0 && self.right >= o.right - 1.0 && self.bottom >= o.bottom - 1.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// What the system calls it, to find it again next time.
    pub name: String,
    pub full: Area,
    /// Without the taskbar, dock or menu bar: Mochi's floor is its bottom.
    pub work: Area,
    /// Pixels per logical pixel.
    pub scale: f64,
}

/// Getting onto the screen next door.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// The floors are level, near enough.
    Step,
    /// Its floor is this much higher.
    Hop(f64),
    /// Its floor is lower.
    Drop,
}

/// Screens that touch can be a pixel or two apart after rounding.
const TOUCH: f64 = 3.0;

/// The screen with this point on it. In a gap, or off the desktop, the
/// nearest one, staying on `current` when it's as near as any.
pub fn at(screens: &[Screen], x: f64, y: f64, current: usize) -> usize {
    let far = |i: usize| screens[i].full.distance(x, y);
    let mut best = current.min(screens.len().saturating_sub(1));
    if screens.is_empty() || screens[best].full.contains(x, y) {
        return best;
    }
    for i in 0..screens.len() {
        if screens[i].full.contains(x, y) {
            return i;
        }
        if far(i) < far(best) - 0.5 {
            best = i;
        }
    }
    best
}

/// The screen right beyond one side of `from` (-1 left, 1 right) at height `y`.
pub fn beside(screens: &[Screen], from: usize, side: i8, y: f64) -> Option<usize> {
    let a = screens.get(from)?.full;
    screens.iter().enumerate().position(|(i, s)| {
        let gap = if side < 0 { a.left - s.full.right } else { s.full.left - a.right };
        i != from && gap.abs() <= TOUCH && y >= s.full.top && y < s.full.bottom
    })
}

/// From the floor of `from`, the screen beyond a side and how to get there.
/// `body` is Mochi's height, `step` what it can walk over, `hop` how high it jumps.
pub fn way(screens: &[Screen], from: usize, side: i8, body: f64, step: f64, hop: f64) -> Option<(usize, Way)> {
    let a = screens.get(from)?;
    let floor = a.work.bottom;
    screens.iter().enumerate().find_map(|(i, s)| {
        let gap = if side < 0 { a.full.left - s.full.right } else { s.full.left - a.full.right };
        if i == from || gap.abs() > TOUCH {
            return None;
        }
        let rise = floor - s.work.bottom;
        // Both screens have to be there at the height where Mochi crosses.
        let crossing = floor.min(s.work.bottom);
        if crossing - body < s.full.top || crossing - body < a.full.top {
            return None;
        }
        let way = if rise.abs() <= step {
            Way::Step
        } else if rise < 0.0 {
            Way::Drop
        } else if rise <= hop {
            Way::Hop(rise)
        } else {
            return None;
        };
        Some((i, way))
    })
}

/// After screens were plugged in, unplugged or moved: which of `new` this one
/// is now. By name, else the one lying where it was.
pub fn same(old: &Screen, new: &[Screen]) -> usize {
    let named = new.iter().position(|s| s.name == old.name && !s.name.is_empty());
    named.unwrap_or_else(|| {
        let mut best = 0;
        for i in 1..new.len() {
            if new[i].full.shared(&old.full) > new[best].full.shared(&old.full) {
                best = i;
            }
        }
        best
    })
}

/// For each screen, whether a fullscreen game or video fills it: the
/// front-most window on it covers all of it. `windows` is front to back.
pub fn filled(screens: &[Screen], windows: &[Area]) -> Vec<bool> {
    screens
        .iter()
        .map(|s| {
            // A window from next door that hangs over the edge isn't on this one.
            let enough = (s.full.right - s.full.left) * (s.full.bottom - s.full.top) * 0.02;
            windows.iter().find(|w| w.shared(&s.full) > enough).is_some_and(|w| w.covers(&s.full))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(name: &str, left: f64, top: f64, w: f64, h: f64) -> Screen {
        let full = Area { left, top, right: left + w, bottom: top + h };
        Screen { name: name.into(), full, work: Area { bottom: full.bottom - 40.0, ..full }, scale: 1.0 }
    }

    /// A laptop, a taller monitor on its right whose floor is higher, and one above.
    fn desk() -> Vec<Screen> {
        vec![screen("laptop", 0.0, 0.0, 1440.0, 900.0), screen("tall", 1440.0, -700.0, 2560.0, 1440.0), screen("above", 0.0, -1080.0, 1440.0, 1080.0)]
    }

    #[test]
    fn a_point_belongs_to_the_screen_under_it_or_the_nearest() {
        let d = desk();
        assert_eq!(at(&d, 100.0, 100.0, 1), 0);
        assert_eq!(at(&d, 1500.0, 100.0, 0), 1);
        assert_eq!(at(&d, 100.0, -500.0, 0), 2);
        // Below the tall one: nothing there, so back up to it.
        assert_eq!(at(&d, 3000.0, 1200.0, 0), 1);
        // A screen that went away.
        assert_eq!(at(&d[..1], 3000.0, 100.0, 2), 0);
    }

    #[test]
    fn a_shared_edge_is_open_only_where_the_other_screen_is() {
        let d = desk();
        assert_eq!(beside(&d, 0, 1, 500.0), Some(1));
        // The tall screen ends at 740: below that the laptop's edge is a wall.
        assert_eq!(beside(&d, 0, 1, 800.0), None);
        assert_eq!(beside(&d, 0, -1, 500.0), None);
        assert_eq!(beside(&d, 1, -1, -300.0), Some(2));
    }

    #[test]
    fn walking_over_is_a_step_a_hop_or_a_drop() {
        let d = desk();
        // 860 up to 700.
        assert_eq!(way(&d, 0, 1, 100.0, 30.0, 230.0), Some((1, Way::Hop(160.0))));
        assert_eq!(way(&d, 0, 1, 100.0, 30.0, 100.0), None);
        assert_eq!(way(&d, 1, -1, 100.0, 30.0, 230.0), Some((0, Way::Drop)));
        assert_eq!(way(&d, 0, -1, 100.0, 30.0, 230.0), None);
        let level = [screen("a", 0.0, 0.0, 1920.0, 1080.0), screen("b", 1921.0, 10.0, 1920.0, 1080.0)];
        assert_eq!(way(&level, 0, 1, 100.0, 30.0, 230.0), Some((1, Way::Step)));
    }

    #[test]
    fn screens_that_only_touch_at_a_corner_have_no_way_across() {
        let d = [screen("a", 0.0, 0.0, 1000.0, 800.0), screen("b", 1000.0, 800.0, 1000.0, 800.0)];
        assert_eq!(way(&d, 0, 1, 100.0, 30.0, 230.0), None);
    }

    #[test]
    fn a_screen_is_found_again_after_the_others_changed() {
        let d = desk();
        assert_eq!(same(&d[1], &[d[2].clone(), d[1].clone()]), 1);
        let renamed = Screen { name: "other".into(), ..d[1].clone() };
        assert_eq!(same(&d[1], &[d[0].clone(), renamed]), 1);
        // Gone altogether.
        assert_eq!(same(&d[1], &d[..1]), 0);
    }

    #[test]
    fn a_film_on_one_screen_leaves_the_other_free() {
        let d = desk();
        let film = d[1].full;
        let note = Area { left: 100.0, top: 100.0, right: 700.0, bottom: 600.0 };
        assert_eq!(filled(&d, &[note, film]), [false, true, false]);
        // A maximized window leaves the taskbar.
        assert_eq!(filled(&d, &[d[0].work]), [false, false, false]);
        // An app in front of the film: you're not watching.
        let app = Area { left: 1600.0, top: 0.0, right: 2600.0, bottom: 600.0 };
        assert_eq!(filled(&d, &[app, film]), [false, false, false]);
        // A neighbour's window hanging over the edge doesn't count as in front.
        let over = Area { left: 900.0, top: 0.0, right: 1450.0, bottom: 600.0 };
        assert_eq!(filled(&d, &[over, film]), [false, true, false]);
    }
}
