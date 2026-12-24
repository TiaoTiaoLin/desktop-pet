//! The slice of cake a focus session bakes, in 3D: `cake3d.ts`.
use std::f32::consts::{PI, TAU};

use parallax::gpui::{Hsla, IntoElement, Styled, Window, canvas, px, rgb};

use super::ink::{Ink, P, ellipse, hash, inked, rng, squiggle};
use super::{Colours, colours, fill};

const A: f32 = 0.5;
const PITCH: f32 = 0.36;
const CX: f32 = 0.62;
const LAYERS: [f32; 4] = [0.27, 0.07, 0.27, 0.17];
const TOP: f32 = 0.78;
const YAW: (f32, f32) = (1.2, 3.32);
const RISE: [(f32, f32); 4] = [(-1., 0.), (0.03, 0.13), (0.11, 0.24), (0.24, 0.35)];

/// What's going on the slice at this point (0 to 1).
pub fn baking_step(p: f32) -> &'static str {
    let steps = [
        (0., "Baking the sponge"),
        (0.06, "Spreading the filling"),
        (0.15, "Another layer of sponge"),
        (0.27, "Frosting it"),
        (0.5, "Whipping the cream"),
        (0.58, "A cherry on top"),
        (0.7, "Nearly ready to serve"),
    ];
    steps.iter().rfind(|s| p >= s.0).map_or(steps[0].1, |s| s.1)
}

fn win(p: f32, (a, b): (f32, f32)) -> f32 {
    ((p - a) / (b - a)).clamp(0., 1.)
}
fn ease_out(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}
fn ease_io(t: f32) -> f32 {
    if t < 0.5 { 4. * t * t * t } else { 1. - (-2. * t + 2.).powi(3) / 2. }
}
/// A soft squash right after landing.
fn squash(t: f32) -> f32 {
    if t <= 0. || t >= 1. { 0. } else { (PI * t).sin() * (1. - t) }
}

type V3 = (f32, f32, f32);

struct Brush<'a> {
    yaw: f32,
    s: f32,
    o: P,
    lw: f32,
    ink: Hsla,
    inks: Vec<Vec<P>>,
    window: &'a mut Window,
}

fn proj(yaw: f32, s: f32, o: P, (x, y, z): V3) -> P {
    let (sin, cos) = yaw.sin_cos();
    let x = x - CX;
    let (xr, zr) = (x * cos - z * sin, x * sin + z * cos);
    (o.0 + s * xr, o.1 - s * (y * PITCH.cos() - zr * PITCH.sin()))
}
fn arc(phi: f32, y: f32) -> V3 {
    (phi.cos(), y, phi.sin())
}

/// Fits the whole turn into a square this big: its scale and origin.
fn fit(size: f32) -> (f32, P) {
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for i in 0..=8 {
        let yaw = YAW.0 + (YAW.1 - YAW.0) * i as f32 / 8.;
        let mut pts = vec![(0., 0., 0.), (0., TOP + 0.62, 0.)];
        pts.extend((0..=10).map(|i| -A + i as f32 * 0.1).flat_map(|a| [arc(a, 0.), arc(a, TOP)]));
        pts.extend((0..21).map(|i| i as f32 * 0.3).map(|a| (CX + 0.86 * a.cos(), 0., 0.86 * a.sin())));
        for p in pts {
            let (x, y) = proj(yaw, 1., (0., 0.), p);
            lo = (lo.0.min(x), lo.1.min(y));
            hi = (hi.0.max(x), hi.1.max(y));
        }
    }
    let s = (size / (hi.0 - lo.0)).min(size / (hi.1 - lo.1));
    (s, (size / 2. - s * (lo.0 + hi.0) / 2., size / 2. - s * (lo.1 + hi.1) / 2.))
}

impl Brush<'_> {
    fn at(&self, p: V3) -> P {
        proj(self.yaw, self.s, self.o, p)
    }
    fn fill(&mut self, pts: Vec<P>, c: Hsla) {
        fill(self.window, &[pts], c);
    }
    fn flush(&mut self) {
        for ink in std::mem::take(&mut self.inks) {
            fill(self.window, &[ink], self.ink);
        }
    }
    fn ring(&mut self, pts: &[P], width: f32, seed: u32) {
        let t = inked(pts, &Ink::ring(width, seed, self.lw * 0.3), None);
        self.flush();
        fill(self.window, &t.ink, self.ink);
    }
    /// An ink edge through 3D; `key` seeds its wobble, so a shared edge always draws alike.
    fn edge(&mut self, key: &str, (t0, t1): (f32, f32), f: impl Fn(f32) -> V3) {
        let n = (((t1 - t0).abs() * self.s) / 4.).ceil().max(2.) as usize;
        let (mut pts, mut along) = (Vec::new(), Vec::new());
        for i in 0..=n {
            let t = t0 + (t1 - t0) * i as f32 / n as f32;
            pts.push(self.at(f(t)));
            along.push(t * self.s);
        }
        let t = inked(&pts, &Ink { vary: 0.35, ..Ink::line(self.lw, hash(key), self.lw * 0.3) }, Some(&along));
        self.inks.extend(t.ink);
    }
    /// The part of the outer wall that can be seen.
    fn wall(&self) -> Option<(f32, f32)> {
        [-1., 0., 1.].into_iter().map(|k| ((-A).max(-self.yaw + TAU * k), A.min(PI - self.yaw + TAU * k))).find(|(lo, hi)| hi - lo > 0.002)
    }
    fn faces(&self, nx: f32, nz: f32) -> bool {
        (nx * self.yaw.sin() + nz * self.yaw.cos()) * PITCH.cos() > 0.001
    }

    fn cake(&mut self, p: f32, c: &Colours) {
        // The plate, a flat disc: circles look the same however it turns.
        let (s, o) = (self.s, self.o);
        let ring = |y: f32, a0: f32, a1: f32| {
            (0..=40).map(move |i| a0 + (a1 - a0) * i as f32 / 40.).map(move |a| (o.0 + s * 0.86 * a.cos(), o.1 - s * (y * PITCH.cos() - 0.86 * a.sin() * PITCH.sin()))).collect::<Vec<P>>()
        };
        let mut rim = ring(-0.06, 0., PI);
        rim.extend(ring(0., PI, TAU));
        self.fill(rim.clone(), c.plate);
        self.ring(&rim, self.lw, 11);
        self.ring(&ring(0., 0., TAU), self.lw * 0.85, 12);

        let mut base = 0.;
        let mut r = rng(5);
        for (li, h) in LAYERS.into_iter().enumerate() {
            let t = win(p, RISE[li]);
            let y_base = base;
            base += h;
            if t <= 0. {
                continue;
            }
            let fall = 0.82;
            let drop = if t < fall { (1. - (t / fall).powi(3)) * 2.6 } else { 0. };
            let high = h * (1. - 0.28 * squash((t - fall) / (1. - fall)));
            let (y0, y1) = (y_base + drop, y_base + drop + high);
            let col = [c.cake_sponge, c.filling, c.cake_sponge, c.frost][li];
            let bubbles: Vec<_> = (0..8).map(|_| (r(), r(), r())).collect();
            let wall = self.wall();
            if let Some((lo, hi)) = wall {
                let along = |i: i32| lo + (hi - lo) * i as f32 / 20.;
                let pts = (0..=20).map(|i| self.at(arc(along(i), y1))).chain((0..=20).rev().map(|i| self.at(arc(along(i), y0)))).collect();
                self.fill(pts, col);
            }
            // Frosting hangs over the edge in waves.
            let wave = |u: f32| if li == 3 { -0.07 * (0.5 - 0.5 * (TAU * 2.5 * u).cos()) * (u * 6.).min((1. - u) * 6.).min(1.) } else { 0. };
            for side in [-1., 1.] {
                if !self.faces(-A.sin(), side * A.cos()) {
                    continue;
                }
                let dir = |u: f32, y: f32| (u * A.cos(), y, side * u * A.sin());
                let mut pts: Vec<P> = (0..=24).map(|i| i as f32 / 24.).map(|u| self.at(dir(u, y0 + wave(u)))).collect();
                pts.extend([self.at(dir(1., y1)), self.at(dir(0., y1))]);
                self.fill(pts, col);
                self.edge(&format!("r{side}:{y_base:.2}"), (0., 1.), |u| dir(u, y0 + wave(u)));
                self.edge("v0", (y0, y1), |y| dir(0., y));
                self.edge(&format!("v{side}"), (y0, y1), |y| dir(1., y));
                if li == 0 || li == 2 {
                    for (i, (a, b, k)) in bubbles.iter().enumerate().filter(|(i, _)| (*i < 4) == (side < 0.)) {
                        let (u, v) = (0.12 + (i % 4) as f32 * 0.2 + a * 0.12, 0.2 + b * 0.42);
                        let pts = squiggle((k * 3.) as usize, 1., k * 4., |(x, y)| self.at(dir(u + x * 0.034, y0 + v * high - y * 0.034)));
                        let t = inked(&pts, &Ink { vary: 0.2, ..Ink::line(self.lw * 0.85, hash(&format!("sq{li}{i}")), 0.3) }, None);
                        self.inks.extend(t.ink);
                    }
                }
            }
            if let Some((lo, hi)) = wall {
                self.edge(&format!("ar:{y_base:.2}"), (lo + A, hi + A), |t| arc(t - A, y0));
                for ph in [lo, hi] {
                    let corner = (ph.abs() - A).abs() <= 0.003;
                    self.edge(&if corner { format!("v{}", ph.signum()) } else { "sv".into() }, (y0, y1), |y| arc(ph, y));
                }
            }
            let mut top = vec![self.at((0., y1, 0.))];
            top.extend((0..=24).map(|i| self.at(arc(-A + 2. * A * i as f32 / 24., y1))));
            self.fill(top, col);
            let key = y_base + h;
            self.edge(&format!("ar:{key:.2}"), (0., 2. * A), |t| arc(t - A, y1));
            for side in [-1., 1.] {
                self.edge(&format!("r{side}:{key:.2}"), (0., 1.), |u| (u * A.cos(), y1, side * u * A.sin()));
            }
            self.flush();
        }

        // Frosting pours down the outer wall.
        let coat = ease_out(win(p, (0.34, 0.5)));
        if let Some((lo, hi)) = self.wall().filter(|_| coat > 0.) {
            let mut dr = rng(9);
            let drips: Vec<_> = (0..4).map(|_| (-A + 2. * A * dr(), 0.05 + dr() * 0.05, 0.06 + dr() * 0.07)).collect();
            let low = |ph: f32| {
                let hang: f32 = drips.iter().map(|(c, w, d)| d * (-((ph - c) / w).powi(4)).exp()).sum();
                (TOP - coat * (TOP + 0.05) + 0.02 * (ph * 17.).sin() - hang * (coat * 3.).min(1.)).max(0.)
            };
            let along = |i: i32| lo + (hi - lo) * i as f32 / 40.;
            let pts = (0..=40).map(|i| self.at(arc(along(i), TOP))).chain((0..=40).rev().map(|i| self.at(arc(along(i), low(along(i)))))).collect();
            self.fill(pts, c.frost);
            self.edge(if coat >= 1. { "ar:0.00" } else { "coat" }, (lo + A, hi + A), |t| arc(t - A, low(t - A)));
            for ph in [lo, hi] {
                let corner = (ph.abs() - A).abs() <= 0.003;
                self.edge(&if corner { format!("v{}", ph.signum()) } else { "sv".into() }, (low(ph), TOP), |y| arc(ph, y));
            }
            self.edge(&format!("ar:{TOP:.2}"), (0., 2. * A), |t| arc(t - A, TOP));
            self.flush();
        }

        // Cream and a cherry, facing you.
        let (ax, ay) = self.at((0.74, TOP, 0.));
        let k = self.s;
        let ct = ease_out(win(p, (0.49, 0.58)));
        for (i, (dx, dy, rx, ry)) in [(0., -0.06, 0.17, 0.085), (0.005, -0.165, 0.12, 0.07)].into_iter().enumerate() {
            let t = (ct * 1.6 - i as f32 * 0.6).clamp(0., 1.);
            if t <= 0. {
                continue;
            }
            let sc = ease_out(t);
            let (cx, cy) = (ax + dx * k, ay + dy * k * sc);
            let pts: Vec<P> = ellipse(cx, cy, rx * k * (0.6 + 0.4 * sc), ry * k * sc, 3.).into_iter().map(|(x, y)| (x, y.min(cy + ry * k * 0.8))).collect();
            self.fill(pts.clone(), c.cream);
            self.ring(&pts, self.lw, 40 + i as u32);
        }
        let cht = win(p, (0.57, 0.68));
        if cht > 0. {
            let ft = ease_io((cht / 0.8).min(1.));
            let sq = squash((cht - 0.8) / 0.2);
            let end = (ax, ay - 0.32 * k);
            let (start, ctl) = ((end.0 - 0.9 * k, end.1 - 1.4 * k), (end.0 - 0.25 * k, end.1 - 1.9 * k));
            let u = 1. - ft;
            let cx = u * u * start.0 + 2. * u * ft * ctl.0 + ft * ft * end.0;
            let cy = u * u * start.1 + 2. * u * ft * ctl.1 + ft * ft * end.1;
            let r = 0.1 * k;
            let bottom = cy + r;
            let put = |x: f32, y: f32| (cx + x * (1. + 0.12 * sq), bottom - (bottom - y) * (1. - 0.22 * sq));
            let stem: Vec<P> = (0..16).map(|i| i as f32 / 15.).map(|t| put(-r * 0.05 + (t * 1.6).sin() * r * 0.35, cy - r * 0.8 - t * r * 1.5)).collect();
            for (width, seed, col) in [(3.2, 50, self.ink), (1.3, 51, c.stem)] {
                let t = inked(&stem, &Ink { vary: 0.1, ..Ink::line(self.lw * width, seed, 0.3) }, None);
                fill(self.window, &t.ink, col);
            }
            let round = |x: f32, y: f32, rx: f32, ry: f32, step: f32| ellipse(x, y, rx, ry, step).into_iter().map(|(x, y)| put(x - cx, y)).collect::<Vec<P>>();
            let body = round(cx, cy, r * 1.06, r, 2.5);
            self.fill(body.clone(), c.cherry);
            self.fill(round(cx + r * 0.42, cy - r * 0.42, r * 0.2, r * 0.13, 2.), rgb(0xffffff).into());
            self.ring(&body, self.lw, 52);
        }
    }
}

/// A slice, baked as far as `progress`.
pub fn baking_cake(progress: f32, size: f32) -> impl IntoElement + Styled {
    canvas(
        |_, _, _| (),
        move |b, (), window, cx| {
            let c = colours(cx);
            let (s, o) = fit(size - 6.);
            let yaw = YAW.0 + (YAW.1 - YAW.0) * ease_io(win(progress, (0.64, 0.92)));
            let o = (o.0 + 3. + f32::from(b.origin.x), o.1 + 3. + f32::from(b.origin.y));
            let lw = (s * 0.016).max(if size < 80. { 1.5 } else { 2.2 });
            Brush { yaw, s, o, lw, ink: c.ink, inks: vec![], window }.cake(progress, c);
        },
    )
    .w(px(size))
    .h(px(size))
}
