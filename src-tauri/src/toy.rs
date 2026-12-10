//! Toys: a bouncy ball Mochi chases and kicks, and strawberries it eats or
//! plants (see garden.rs). A toy
//! lives in its own small transparent window; the pet loop runs its physics
//! (in physical pixels, like the pet) and moves that window.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::platforms::Platform;

/// The toy window's size and the toy's radius (logical px).
pub const TOY_WINDOW: f64 = 40.0;
pub const TOY_R: f64 = 14.0;
const GRAVITY: f64 = 2600.0;
const MAX_THROW: f64 = 3500.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToyKind {
    Ball,
    /// Not kicked: Mochi picks it up to eat or plant.
    Strawberry,
}

impl ToyKind {
    /// How much speed survives a bounce.
    fn bounce(self) -> f64 {
        match self {
            ToyKind::Ball => 0.62,
            ToyKind::Strawberry => 0.25,
        }
    }

    /// How quickly rolling slows down (per second).
    fn friction(self) -> f64 {
        match self {
            ToyKind::Ball => 0.7,
            ToyKind::Strawberry => 4.0,
        }
    }
}

/// The screen area the toy moves in (physical px).
#[derive(Clone, Copy)]
pub struct Bounds {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

struct Drag {
    offset: (f64, f64),
    trail: VecDeque<(Instant, f64, f64)>,
}

pub struct Toy {
    pub kind: ToyKind,
    /// Centre, physical px.
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    /// Rolling angle in degrees, for drawing.
    pub angle: f64,
    /// Resting on the floor or a window top.
    pub grounded: bool,
    drag: Option<Drag>,
}

impl Toy {
    pub fn new(kind: ToyKind, x: f64, y: f64, vx: f64, vy: f64) -> Toy {
        Toy { kind, x, y, vx, vy, angle: 0.0, grounded: false, drag: None }
    }

    pub fn radius(&self, scale: f64) -> f64 {
        TOY_R * scale
    }

    pub fn bottom(&self, scale: f64) -> f64 {
        self.y + self.radius(scale)
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn contains(&self, px: f64, py: f64, scale: f64) -> bool {
        (px - self.x).hypot(py - self.y) <= self.radius(scale) * 1.3
    }

    /// A kick from Mochi.
    pub fn kick(&mut self, vx: f64, vy: f64) {
        self.vx = vx;
        self.vy = vy;
        self.grounded = false;
    }

    pub fn grab(&mut self, cursor: (f64, f64)) {
        self.drag = Some(Drag { offset: (cursor.0 - self.x, cursor.1 - self.y), trail: VecDeque::new() });
        self.grounded = false;
    }

    /// Lets go, throwing the toy with the cursor's recent speed.
    pub fn release(&mut self, scale: f64) {
        let Some(d) = self.drag.take() else { return };
        let (mut vx, mut vy) = (0.0, 0.0);
        if let (Some(first), Some(last)) = (d.trail.front(), d.trail.back()) {
            let span = last.0.duration_since(first.0).as_secs_f64();
            if span > 0.005 {
                vx = (last.1 - first.1) / span;
                vy = (last.2 - first.2) / span;
            }
        }
        let speed = vx.hypot(vy);
        let max = MAX_THROW * scale;
        if speed > max {
            vx *= max / speed;
            vy *= max / speed;
        }
        self.vx = vx;
        self.vy = vy;
    }

    /// Advances one frame. `held` says whether the mouse button is still down.
    pub fn step(&mut self, dt: f64, scale: f64, area: Bounds, platforms: &[Platform], cursor: Option<(f64, f64)>, held: bool) {
        let r = self.radius(scale);
        if let Some(d) = &mut self.drag {
            if let Some((cx, cy)) = cursor {
                self.x = cx - d.offset.0;
                self.y = cy - d.offset.1;
                let now = Instant::now();
                d.trail.push_back((now, cx, cy));
                while d.trail.len() > 2 && now.duration_since(d.trail[0].0) > Duration::from_millis(100) {
                    d.trail.pop_front();
                }
            }
            if !held {
                self.release(scale);
            }
            return;
        }

        if self.grounded && !self.supported(scale, area, platforms) {
            self.grounded = false;
        }
        let prev_bottom = self.y + r;
        if !self.grounded {
            self.vy += GRAVITY * scale * dt;
            self.y += self.vy * dt;
        }
        self.x += self.vx * dt;

        let bounce = self.kind.bounce();
        if self.x - r < area.left {
            self.x = area.left + r;
            self.vx = -self.vx * bounce;
        }
        if self.x + r > area.right {
            self.x = area.right - r;
            self.vx = -self.vx * bounce;
        }
        if self.y - r < area.top {
            self.y = area.top + r;
            self.vy = -self.vy * bounce;
        }

        if !self.grounded && self.vy > 0.0 {
            let bottom = self.y + r;
            let landing = platforms
                .iter()
                .filter(|p| p.y >= prev_bottom - 1.0 && p.y <= bottom && self.x >= p.left && self.x <= p.right)
                .map(|p| p.y)
                .fold(None, |best: Option<f64>, y| Some(best.map_or(y, |b| b.min(y))))
                .or((bottom >= area.bottom).then_some(area.bottom));
            if let Some(ground) = landing {
                self.y = ground - r;
                if self.vy > 160.0 * scale {
                    self.vy = -self.vy * bounce;
                    self.vx *= 0.9;
                } else {
                    self.vy = 0.0;
                    self.grounded = true;
                }
            }
        }

        if self.grounded {
            self.vx *= (-self.kind.friction() * dt).exp();
            if self.vx.abs() < 4.0 * scale {
                self.vx = 0.0;
            }
        }
        self.angle = (self.angle + (self.vx * dt / r).to_degrees()) % 360.0;
    }

    /// Something still under the toy: the floor or a window top.
    fn supported(&self, scale: f64, area: Bounds, platforms: &[Platform]) -> bool {
        let bottom = self.bottom(scale);
        (bottom - area.bottom).abs() < 3.0
            || platforms.iter().any(|p| (p.y - bottom).abs() < 3.0 && self.x >= p.left && self.x <= p.right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Bounds = Bounds { left: 0.0, top: 0.0, right: 1000.0, bottom: 800.0 };

    fn run(toy: &mut Toy, platforms: &[Platform], secs: f64) {
        for _ in 0..(secs * 60.0) as usize {
            toy.step(1.0 / 60.0, 1.0, AREA, platforms, None, false);
        }
    }

    #[test]
    fn a_dropped_ball_bounces_then_rests_on_the_floor() {
        let mut ball = Toy::new(ToyKind::Ball, 500.0, 100.0, 0.0, 0.0);
        run(&mut ball, &[], 5.0);
        assert!(ball.grounded);
        assert!((ball.bottom(1.0) - 800.0).abs() < 0.5);
    }

    #[test]
    fn toys_land_on_window_tops_and_roll_to_a_stop() {
        let top = [Platform { hwnd: 1, y: 400.0, left: 300.0, right: 700.0 }];
        let mut berry = Toy::new(ToyKind::Strawberry, 500.0, 100.0, 60.0, 0.0);
        run(&mut berry, &top, 5.0);
        assert!(berry.grounded && (berry.bottom(1.0) - 400.0).abs() < 0.5);
        assert_eq!(berry.vx, 0.0);
        // When the window goes away, it falls to the floor.
        run(&mut berry, &[], 3.0);
        assert!((berry.bottom(1.0) - 800.0).abs() < 0.5);
    }

    #[test]
    fn a_kicked_ball_rolls_further_than_a_strawberry() {
        let mut ball = Toy::new(ToyKind::Ball, 100.0, 786.0, 0.0, 0.0);
        let mut berry = Toy::new(ToyKind::Strawberry, 100.0, 786.0, 0.0, 0.0);
        run(&mut ball, &[], 1.0);
        run(&mut berry, &[], 1.0);
        ball.kick(600.0, -300.0);
        berry.kick(600.0, -300.0);
        run(&mut ball, &[], 3.0);
        run(&mut berry, &[], 3.0);
        assert!(ball.x > berry.x + 100.0, "ball {} berry {}", ball.x, berry.x);
    }
}
