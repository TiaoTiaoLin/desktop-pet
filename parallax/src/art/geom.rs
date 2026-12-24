//! Transforms, and SVG path data as lines and curves.

/// A 2D affine transform (a c e / b d f), as in SVG.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine(pub [f32; 6]);

impl Affine {
    pub const ID: Self = Self([1., 0., 0., 1., 0., 0.]);
    pub fn translate(x: f32, y: f32) -> Self {
        Self([1., 0., 0., 1., x, y])
    }
    pub fn scale(x: f32, y: f32) -> Self {
        Self([x, 0., 0., y, 0., 0.])
    }
    pub fn rotate(degrees: f32) -> Self {
        let (s, c) = degrees.to_radians().sin_cos();
        Self([c, s, -s, c, 0., 0.])
    }
    /// This, and inside it `m`.
    pub fn then(self, m: Self) -> Self {
        let ([a, b, c, d, e, f], m) = (self.0, m.0);
        Self([a * m[0] + c * m[1], b * m[0] + d * m[1], a * m[2] + c * m[3], b * m[2] + d * m[3], a * m[4] + c * m[5] + e, b * m[4] + d * m[5] + f])
    }
    pub fn about(self, (x, y): (f32, f32)) -> Self {
        Self::translate(x, y).then(self).then(Self::translate(-x, -y))
    }
    pub fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }
    /// How much bigger it makes things: for line widths.
    pub fn size(&self) -> f32 {
        let [a, b, c, d, ..] = self.0;
        (a * d - b * c).abs().sqrt()
    }
}

pub type P = (f32, f32);

#[derive(Clone, Copy, Debug)]
pub enum Seg {
    Move(P),
    Line(P),
    Cubic(P, P, P),
    Close,
}

/// A box: left, top, right, bottom.
#[derive(Clone, Copy, Debug)]
pub struct Bbox(pub f32, pub f32, pub f32, pub f32);

impl Bbox {
    pub const NONE: Self = Self(f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    pub fn add(&mut self, (x, y): P) {
        *self = Self(self.0.min(x), self.1.min(y), self.2.max(x), self.3.max(y));
    }
    pub fn size(&self) -> P {
        ((self.2 - self.0).max(0.), (self.3 - self.1).max(0.))
    }
}

fn cubic_at(a: P, b: P, c: P, d: P, t: f32) -> P {
    let u = 1. - t;
    let (k0, k1, k2, k3) = (u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t);
    (k0 * a.0 + k1 * b.0 + k2 * c.0 + k3 * d.0, k0 * a.1 + k1 * b.1 + k2 * c.1 + k3 * d.1)
}

pub fn bbox(path: &[Seg]) -> Bbox {
    let mut b = Bbox::NONE;
    for line in flatten(path, 12) {
        line.0.into_iter().for_each(|p| b.add(p));
    }
    b
}

/// The path as polylines, each with whether it's closed.
pub fn flatten(path: &[Seg], steps: usize) -> Vec<(Vec<P>, bool)> {
    let mut out: Vec<(Vec<P>, bool)> = Vec::new();
    for s in path {
        match *s {
            Seg::Move(p) => out.push((vec![p], false)),
            Seg::Close => {
                if let Some(l) = out.last_mut() {
                    l.1 = true;
                }
            }
            Seg::Line(p) => {
                if let Some(l) = out.last_mut() {
                    l.0.push(p);
                }
            }
            Seg::Cubic(b, c, d) => {
                if let Some(l) = out.last_mut() {
                    let a = *l.0.last().expect("starts with a point");
                    l.0.extend((1..=steps).map(|i| cubic_at(a, b, c, d, i as f32 / steps as f32)));
                }
            }
        }
    }
    out
}

const K: f32 = 0.5523;

pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Vec<Seg> {
    let at = |x: f32, y: f32| (cx + x * rx, cy + y * ry);
    vec![
        Seg::Move(at(1., 0.)),
        Seg::Cubic(at(1., K), at(K, 1.), at(0., 1.)),
        Seg::Cubic(at(-K, 1.), at(-1., K), at(-1., 0.)),
        Seg::Cubic(at(-1., -K), at(-K, -1.), at(0., -1.)),
        Seg::Cubic(at(K, -1.), at(1., -K), at(1., 0.)),
        Seg::Close,
    ]
}

pub fn rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<Seg> {
    let r = r.min(w / 2.).min(h / 2.).max(0.);
    if r == 0. {
        return vec![Seg::Move((x, y)), Seg::Line((x + w, y)), Seg::Line((x + w, y + h)), Seg::Line((x, y + h)), Seg::Close];
    }
    let (q, s, t) = (r * (1. - K), x + w, y + h);
    vec![
        Seg::Move((x + r, y)),
        Seg::Line((s - r, y)),
        Seg::Cubic((s - q, y), (s, y + q), (s, y + r)),
        Seg::Line((s, t - r)),
        Seg::Cubic((s, t - q), (s - q, t), (s - r, t)),
        Seg::Line((x + r, t)),
        Seg::Cubic((x + q, t), (x, t - q), (x, t - r)),
        Seg::Line((x, y + r)),
        Seg::Cubic((x, y + q), (x + q, y), (x + r, y)),
        Seg::Close,
    ]
}

/// An SVG elliptical arc as curves (the spec's endpoint-to-centre method).
fn arc(out: &mut Vec<Seg>, from: P, (mut rx, mut ry): P, turn: f32, large: bool, sweep: bool, to: P) {
    if rx == 0. || ry == 0. || from == to {
        return out.push(Seg::Line(to));
    }
    (rx, ry) = (rx.abs(), ry.abs());
    let (s, c) = turn.to_radians().sin_cos();
    let (dx, dy) = ((from.0 - to.0) / 2., (from.1 - to.1) / 2.);
    let (x1, y1) = (c * dx + s * dy, -s * dx + c * dy);
    let over = (x1 / rx).powi(2) + (y1 / ry).powi(2);
    if over > 1. {
        rx *= over.sqrt();
        ry *= over.sqrt();
    }
    let den = (rx * y1).powi(2) + (ry * x1).powi(2);
    let k = (((rx * ry).powi(2) - den) / den).max(0.).sqrt() * if large == sweep { -1. } else { 1. };
    let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx);
    let centre = (c * cx1 - s * cy1 + (from.0 + to.0) / 2., s * cx1 + c * cy1 + (from.1 + to.1) / 2.);
    let angle = |x: f32, y: f32| y.atan2(x);
    let a0 = angle((x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut da = angle((-x1 - cx1) / rx, (-y1 - cy1) / ry) - a0;
    let round = std::f32::consts::TAU;
    if sweep && da < 0. {
        da += round;
    } else if !sweep && da > 0. {
        da -= round;
    }
    let n = (da.abs() / (round / 4.) - 0.001).ceil().max(1.);
    let step = da / n;
    let h = 4. / 3. * (step / 4.).tan();
    let put = |x: f32, y: f32| (centre.0 + c * rx * x - s * ry * y, centre.1 + s * rx * x + c * ry * y);
    for i in 0..n as i32 {
        let (a, b) = (a0 + step * i as f32, a0 + step * (i + 1) as f32);
        let ((sa, ca), (sb, cb)) = (a.sin_cos(), b.sin_cos());
        out.push(Seg::Cubic(put(ca - h * sa, sa + h * ca), put(cb + h * sb, sb - h * cb), put(cb, sb)));
    }
}

/// Reads path data, every command.
pub fn path(d: &str) -> Vec<Seg> {
    let b = d.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    let (mut at, mut start, mut ctrl): (P, P, Option<(u8, P)>) = ((0., 0.), (0., 0.), None);
    let mut op = b'M';
    let skip = |i: &mut usize| {
        while *i < b.len() && (b[*i].is_ascii_whitespace() || b[*i] == b',') {
            *i += 1;
        }
    };
    let num = |i: &mut usize| -> Option<f32> {
        skip(i);
        let s = *i;
        let mut dot = false;
        if *i < b.len() && (b[*i] == b'-' || b[*i] == b'+') {
            *i += 1;
        }
        while *i < b.len() {
            match b[*i] {
                b'0'..=b'9' => {}
                b'.' if !dot => dot = true,
                b'e' | b'E' => {
                    if b.get(*i + 1).is_some_and(|c| *c == b'-' || *c == b'+') {
                        *i += 1;
                    }
                }
                _ => break,
            }
            *i += 1;
        }
        d[s..*i].parse().ok()
    };
    loop {
        skip(&mut i);
        if i >= b.len() {
            return out;
        }
        if b[i].is_ascii_alphabetic() {
            op = b[i];
            i += 1;
        }
        let rel = op.is_ascii_lowercase();
        let base = if rel { at } else { (0., 0.) };
        macro_rules! n {
            () => {
                match num(&mut i) {
                    Some(v) => v,
                    None => return out,
                }
            };
        }
        macro_rules! p {
            () => {{
                let x = n!();
                (base.0 + x, base.1 + n!())
            }};
        }
        let was = ctrl.take();
        match op.to_ascii_uppercase() {
            b'M' => {
                at = p!();
                start = at;
                out.push(Seg::Move(at));
                op = if rel { b'l' } else { b'L' };
            }
            b'L' => {
                at = p!();
                out.push(Seg::Line(at));
            }
            b'H' => {
                at.0 = base.0 + n!();
                out.push(Seg::Line(at));
            }
            b'V' => {
                at.1 = base.1 + n!();
                out.push(Seg::Line(at));
            }
            b'C' => {
                let (c1, c2) = (p!(), p!());
                at = p!();
                ctrl = Some((b'C', c2));
                out.push(Seg::Cubic(c1, c2, at));
            }
            b'S' => {
                let c1 = was.filter(|c| c.0 == b'C').map_or(at, |c| (2. * at.0 - c.1.0, 2. * at.1 - c.1.1));
                let c2 = p!();
                at = p!();
                ctrl = Some((b'C', c2));
                out.push(Seg::Cubic(c1, c2, at));
            }
            o @ (b'Q' | b'T') => {
                let c = if o == b'Q' { p!() } else { was.filter(|c| c.0 == b'Q').map_or(at, |c| (2. * at.0 - c.1.0, 2. * at.1 - c.1.1)) };
                let to = p!();
                let near = |e: P| (e.0 + (c.0 - e.0) * 2. / 3., e.1 + (c.1 - e.1) * 2. / 3.);
                out.push(Seg::Cubic(near(at), near(to), to));
                ctrl = Some((b'Q', c));
                at = to;
            }
            b'A' => {
                let (rx, ry, turn) = (n!(), n!(), n!());
                // Flags may be written together: "01".
                let mut flag = || {
                    skip(&mut i);
                    i += 1;
                    b.get(i - 1) == Some(&b'1')
                };
                let (large, sweep) = (flag(), flag());
                let to = p!();
                arc(&mut out, at, (rx, ry), turn, large, sweep, to);
                at = to;
            }
            b'Z' => {
                out.push(Seg::Close);
                at = start;
            }
            _ => return out,
        }
    }
}

/// What's left of a filled shape inside a convex one.
pub fn clip_fill(shape: &[P], to: &[P]) -> Vec<P> {
    let area: f32 = (0..to.len()).map(|i| cross(to[i], to[(i + 1) % to.len()])).sum();
    let mut out = shape.to_vec();
    for i in 0..to.len() {
        let (a, b) = (to[i], to[(i + 1) % to.len()]);
        let side = |p: P| ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)) * area.signum();
        let from = std::mem::take(&mut out);
        for j in 0..from.len() {
            let (p, q) = (from[j], from[(j + 1) % from.len()]);
            let (sp, sq) = (side(p), side(q));
            if sp >= 0. {
                out.push(p);
            }
            if (sp >= 0.) != (sq >= 0.) {
                let t = sp / (sp - sq);
                out.push((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t));
            }
        }
    }
    out
}

fn cross(a: P, b: P) -> f32 {
    a.0 * b.1 - a.1 * b.0
}

/// The parts of a line inside a convex shape.
pub fn clip_line(line: &[P], to: &[P]) -> Vec<Vec<P>> {
    let area: f32 = (0..to.len()).map(|i| cross(to[i], to[(i + 1) % to.len()])).sum();
    let mut out: Vec<Vec<P>> = Vec::new();
    for w in line.windows(2) {
        let (p, q) = (w[0], w[1]);
        let (mut t0, mut t1) = (0f32, 1f32);
        for i in 0..to.len() {
            let (a, b) = (to[i], to[(i + 1) % to.len()]);
            let side = |p: P| ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)) * area.signum();
            let (sp, sq) = (side(p), side(q));
            if sp < 0. && sq < 0. {
                t1 = -1.;
            } else if sp < 0. {
                t0 = t0.max(sp / (sp - sq));
            } else if sq < 0. {
                t1 = t1.min(sp / (sp - sq));
            }
        }
        if t0 >= t1 {
            continue;
        }
        let at = |t: f32| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
        match out.last_mut() {
            Some(l) if t0 == 0. && l.last() == Some(&p) => l.push(at(t1)),
            _ => out.push(vec![at(t0), at(t1)]),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_kind_of_path_command() {
        let end = |d: &str| flatten(&path(d), 8).last().unwrap().0.last().copied().unwrap();
        assert_eq!(end("M1 2 L 3 4"), (3., 4.));
        assert_eq!(end("M1 2 l 3 4 5 6"), (9., 12.));
        assert_eq!(end("M0 0h5v-2H1"), (1., -2.));
        assert_eq!(end("M46 92 q 3.500-5.500 9-5"), (55., 87.));
        // A half circle, bulging to one side by its radius.
        let b = bbox(&path("M0 0 A5 5 0 0 1 10 0"));
        assert!((b.1 + 5.).abs() < 0.05 && (b.2 - 10.).abs() < 0.05, "{b:?}");
        // Flags written together.
        let (x, y) = end("M0 0a5 5 0 0110 0");
        assert!((x - 10.).abs() < 0.001 && y.abs() < 0.001);
    }

    #[test]
    fn clips_to_a_convex_shape() {
        let square = [(0., 0.), (10., 0.), (10., 10.), (0., 10.)];
        let b = clip_fill(&[(5., 5.), (15., 5.), (15., 6.), (5., 6.)], &square);
        assert!(b.iter().all(|p| p.0 <= 10.001) && b.len() == 4);
        assert_eq!(clip_line(&[(5., 5.), (15., 5.)], &square), vec![vec![(5., 5.), (10., 5.)]]);
    }
}
