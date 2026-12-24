//! Hand-piped ink: `ink.ts`. Outlines are filled ribbons whose width and
//! position drift along the edge; the same seed always draws the same way.
use std::f32::consts::{PI, TAU};

pub type P = (f32, f32);

pub fn rng(seed: u32) -> impl FnMut() -> f32 {
    let mut s = seed.max(1);
    move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (f64::from(s) / 4_294_967_296.) as f32
    }
}

pub fn hash(s: &str) -> u32 {
    s.encode_utf16().fold(2_166_136_261, |h, c| (h ^ u32::from(c)).wrapping_mul(16_777_619))
}

/// Smooth noise in [-1, 1]. With `period`, it loops exactly over that length.
pub fn noise(seed: u32, wavelength: f32, period: Option<f32>) -> impl Fn(f32) -> f32 {
    let mut r = rng(seed);
    let parts = [(1., 1.), (1.9, 0.4), (3.1, 0.15)].map(|(m, a)| {
        let mut f = TAU * m / wavelength;
        if let Some(p) = period {
            f = TAU * (p * f / TAU).round().max(1.) / p;
        }
        (f, r() * TAU, a)
    });
    move |s| parts.iter().map(|(f, ph, a)| a * (f * s + ph).sin()).sum::<f32>() / 1.55
}

pub struct Ink {
    pub width: f32,
    pub seed: u32,
    pub closed: bool,
    /// How far the line drifts off its path.
    pub jitter: f32,
    /// Width variation, 0 to 1.
    pub vary: f32,
}

impl Ink {
    pub fn line(width: f32, seed: u32, jitter: f32) -> Self {
        Self { width, seed, closed: false, jitter, vary: 0.32 }
    }
    pub fn ring(width: f32, seed: u32, jitter: f32) -> Self {
        Self { closed: true, ..Self::line(width, seed, jitter) }
    }
}

/// A traced shape: its wobbly middle (to fill), and the ribbon of ink, to fill
/// by the even-odd rule.
#[derive(Clone, Default)]
pub struct Traced {
    pub fill: Vec<P>,
    pub ink: Vec<Vec<P>>,
}

/// `along`: arc lengths of the points, to keep the wobble steady when only
/// part of an edge is drawn.
pub fn inked(pts: &[P], o: &Ink, along: Option<&[f32]>) -> Traced {
    let n = pts.len();
    if n < 2 {
        return Traced::default();
    }
    let gap = |a: P, b: P| (b.0 - a.0).hypot(b.1 - a.1);
    let mut own = vec![0.];
    for w in pts.windows(2) {
        own.push(own[own.len() - 1] + gap(w[0], w[1]));
    }
    let whole = own[n - 1] + if o.closed { gap(pts[n - 1], pts[0]) } else { 0. };
    let s = along.unwrap_or(&own);
    let period = o.closed.then_some(whole);
    let (drift, swell) = (noise(o.seed, 150., period), noise(o.seed.wrapping_add(7), 80., period));
    let (mut centre, mut outer, mut inner) = (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..n {
        let (a, b) = if o.closed { (pts[(i + n - 1) % n], pts[(i + 1) % n]) } else { (pts[i.saturating_sub(1)], pts[(i + 1).min(n - 1)]) };
        let l = gap(a, b).max(0.0001);
        let (nx, ny) = (-(b.1 - a.1) / l, (b.0 - a.0) / l);
        let off = o.jitter * drift(s[i]);
        let mut w = o.width * (1. + o.vary * swell(s[i]));
        if !o.closed {
            w *= 0.6 + 0.4 * (own[i].min(whole - own[i]) / (o.width * 2.5)).min(1.);
        }
        let put = |d: f32| (pts[i].0 + nx * d, pts[i].1 + ny * d);
        centre.push(put(off));
        outer.push(put(off + w / 2.));
        inner.push(put(off - w / 2.));
    }
    if o.closed {
        return Traced { fill: centre, ink: vec![outer, inner] };
    }
    // An open ribbon, with rounded ends.
    let cap = |i: usize, j: usize, from: P, to: P| {
        let l = gap(pts[j], pts[i]).max(0.0001);
        let hw = gap(outer[i], inner[i]) * 0.75;
        let c = (centre[i].0 + (pts[i].0 - pts[j].0) / l * hw, centre[i].1 + (pts[i].1 - pts[j].1) / l * hw);
        [0.25f32, 0.5, 0.75].map(|t| {
            let u = 1. - t;
            (u * u * from.0 + 2. * u * t * c.0 + t * t * to.0, u * u * from.1 + 2. * u * t * c.1 + t * t * to.1)
        })
    };
    let mut ring = outer.clone();
    ring.extend(cap(n - 1, n - 2, outer[n - 1], inner[n - 1]));
    ring.extend(inner.iter().rev());
    ring.extend(cap(0, 1, inner[0], outer[0]));
    Traced { fill: centre, ink: vec![ring] }
}

/// Points around a rounded rectangle, clockwise from the top left.
pub fn round_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<P> {
    let step = 3.;
    let r = r.min(w / 2.).min(h / 2.).max(0.);
    let mut out = Vec::new();
    let mut side = |out: &mut Vec<P>, a: P, b: P| {
        let n = ((b.0 - a.0).hypot(b.1 - a.1) / step).ceil().max(1.) as usize;
        out.extend((0..n).map(|i| i as f32 / n as f32).map(|k| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)));
    };
    let arc = |out: &mut Vec<P>, c: P, a0: f32| {
        let n = (r * PI / 2. / step).ceil().max(2.) as usize;
        out.extend((0..n).map(|i| a0 + PI / 2. * i as f32 / n as f32).map(|a| (c.0 + a.cos() * r, c.1 + a.sin() * r)));
    };
    side(&mut out, (x + r, y), (x + w - r, y));
    arc(&mut out, (x + w - r, y + r), -PI / 2.);
    side(&mut out, (x + w, y + r), (x + w, y + h - r));
    arc(&mut out, (x + w - r, y + h - r), 0.);
    side(&mut out, (x + w - r, y + h), (x + r, y + h));
    arc(&mut out, (x + r, y + h - r), PI / 2.);
    side(&mut out, (x, y + h - r), (x, y + r));
    arc(&mut out, (x + r, y + r), PI);
    out
}

pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32, step: f32) -> Vec<P> {
    let n = (PI * (rx + ry) / step).ceil().max(12.) as usize;
    (0..n).map(|i| i as f32 / n as f32 * TAU).map(|a| (cx + a.cos() * rx, cy + a.sin() * ry)).collect()
}

/// A frosting edge: a soft wave with a few rounded drips hanging off it.
pub fn frost_edge(x0: f32, x1: f32, y: f32, seed: u32, amp: f32, drips: usize, deep: f32) -> Vec<P> {
    let mut r = rng(seed);
    let wave = noise(seed.wrapping_add(3), 120., None);
    let drips: Vec<_> = (0..drips).map(|_| (x0 + (0.15 + 0.7 * r()) * (x1 - x0), 9. + r() * 8., deep * (0.6 + 0.5 * r()))).collect();
    let mut out = Vec::new();
    let mut x = x0;
    while x <= x1 + 0.01 {
        out.push((x, y + amp * wave(x) + drips.iter().map(|(c, w, d)| d * (-((x - c) / w).powi(4)).exp()).sum::<f32>()));
        x += 3.;
    }
    out
}

/// A sponge's air bubble: one of three small strokes.
pub fn squiggle(kind: usize, size: f32, turn: f32, map: impl Fn(P) -> P) -> Vec<P> {
    let (s, c) = turn.sin_cos();
    (0..14)
        .map(|i| i as f32 / 13.)
        .map(|t| match kind % 3 {
            0 => (-1. + 2. * t, -0.35 * (TAU * t).sin()),
            1 => {
                let (a, r) = (0.4 * PI + t * 1.5 * PI, 0.45 + 0.5 * t);
                (a.cos() * r, -a.sin() * r)
            }
            _ => (0.5 * (TAU * t).sin(), -1. + 2. * t),
        })
        .map(|(x, y)| map(((x * c - y * s) * size, (x * s + y * c) * size)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_like_the_web_app() {
        // Values from ink.ts.
        assert_eq!(hash("menu"), 2_581_912_890);
        let mut r = rng(71);
        assert!((r() - WEB[0]).abs() < 1e-5 && (r() - WEB[1]).abs() < 1e-5);
    }
    const WEB: [f32; 2] = [0.004_225_262, 0.117_309_77];
}
