//! The place going by while Mochi walks a trip on the taskbar: `TrailView.tsx`.
//!
//! The web app fades the whole strip into the desktop with a mask. There's no
//! such thing here, so each band is painted only where it shows, in thin
//! slices that fade toward the ends: nothing shines through anything.
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::rc::Rc;
use std::time::Instant;

use parallax::gpui::{
    App, Background, Bounds, Context, Div, FontWeight, Hsla, IntoElement, PathBuilder, Pixels, Render, Rgba, SharedString, Window, canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px, rgb, rgba,
};
use serde_json::Value;

use super::{Hears, follow, is_night, size_of};
use crate::art::{Art, FpsClock, Scene, Sheet, Vars, colour, stamp};
use crate::cake::pop_in;
use crate::pet::{ART, art};

/// The strip's size (pet::TRAIL_SIZE); one tile of scenery is this wide.
const W: f32 = 640.;
const H: f32 = 170.;
/// Where the ground starts; Mochi stands near the bottom.
const GROUND: f32 = 150.;
/// How wide the fade at each end is, and how deep the one at the top.
/// (0.16 and 0.38 of it, to whole pixels, so the slices meet without a seam.)
const FADE_X: f32 = 102.;
const FADE_Y: f32 = 65.;
const INK: u32 = 0x3b2f4a;

struct Prop {
    drawing: Rc<Scene>,
    x: f32,
}

/// A place, ready to paint: at night every colour is a little darker and bluer.
struct Place {
    sky: [Hsla; 2],
    far: Hsla,
    mid: Hsla,
    ground: Hsla,
    path: Hsla,
    ink: Hsla,
    back: Vec<Prop>,
    props: Vec<Prop>,
    cloud: Rc<Scene>,
    fx: String,
    cave: bool,
    peaks: bool,
    night: bool,
    seed: i64,
    lines: Vec<SharedString>,
}

fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b) = (Rgba::from(a), Rgba::from(b));
    let m = |a: f32, b: f32| a + (b - a) * t;
    Rgba { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: a.a }.into()
}

fn dusk(c: Hsla) -> Hsla {
    mix(c, rgb(0x181c46).into(), 0.32)
}

/// Spreads a row of props across one tile, a little unevenly.
fn spread(props: &Value, seed: i64, night: bool) -> Vec<Prop> {
    let list = props.as_array().map_or(&[][..], Vec::as_slice);
    let step = W / list.len().max(1) as f32;
    list.iter()
        .enumerate()
        .map(|(i, p)| {
            let (kind, own) = p.as_str().map_or_else(|| (p[0].as_str().unwrap_or(""), p[1].as_str()), |k| (k, None));
            Prop { drawing: sprite(kind, own, night), x: step * (i as f32 + 0.5) + ((seed + i as i64 * 41) % 21 - 10) as f32 }
        })
        .collect()
}

fn sprite(kind: &str, own: Option<&str>, night: bool) -> Rc<Scene> {
    let name = if own.is_some() { format!("sprite/{kind}/own") } else { format!("sprite/{kind}") };
    let vars: Vars = own.map(|c| ("--own".to_owned(), c.to_owned())).into_iter().collect();
    let mut scene = Scene::new(art(&name), &Sheet::read(&[], false), &[], vars);
    if night {
        scene.recolour(dusk);
    }
    Rc::new(scene)
}

impl Place {
    fn new(name: &str, season: &str, holiday: &str) -> Self {
        let v: Value = [format!("place/{name}/{season}"), format!("place/a sleepy meadow/{season}")]
            .iter()
            .find_map(|k| serde_json::from_str(ART.get(k)?).ok())
            .unwrap_or_default();
        let night = v["night"] == true || is_night();
        let c = |v: &Value| {
            let c = v.as_str().and_then(colour).unwrap_or_default();
            if night { dusk(c) } else { c }
        };
        let seed = name.encode_utf16().fold(7i64, |n, c| (n * 31 + i64::from(c)) % 997);
        let ink: Hsla = rgb(INK).into();
        let sky = [c(&v["sky"][0]), c(&v["sky"][1])];
        let mut lines: Vec<SharedString> = v["lines"].as_array().into_iter().flatten().filter_map(|l| Some(l.as_str()?.to_owned().into())).collect();
        if let Some(l) = ART.get(&format!("words/{holiday}")) {
            lines.push(l.clone().into());
        }
        let (cave, peaks) = (v["cave"] == true, v["peaks"] == true);
        let fx = v["fx"].as_str().unwrap_or("none");
        Self {
            sky,
            // The far hills let a little of the sky through.
            far: mix(sky[1], c(&v["far"]), if peaks { 0.85 } else { 0.75 }),
            mid: c(&v["mid"]),
            ground: c(&v["ground"]),
            path: mix(c(&v["ground"]), c(&v["path"]), 0.85),
            ink: if night { dusk(ink) } else { ink },
            back: spread(&v["back"], seed, night),
            props: spread(&v["props"], seed + 3, night),
            cloud: sprite("cloud", None, night),
            fx: if night && fx == "none" && !cave { "fireflies" } else { fx }.into(),
            cave,
            peaks,
            night,
            seed,
            lines,
        }
    }

    fn far_y(&self, x: f32) -> f32 {
        if self.peaks { peak_y(122., x) } else { hill_y(self.seed, 112., 14., x) }
    }
    fn mid_y(&self, x: f32) -> f32 {
        hill_y(self.seed + 1, 128., 9., x)
    }
}

/// The height of a rolling skyline that repeats every tile, at x.
fn hill_y(seed: i64, base: f32, amp: f32, x: f32) -> f32 {
    let s = seed as f32;
    let waves = [((1 + seed % 2) as f32, amp, s * 1.7), ((3 + seed % 3) as f32, amp * 0.45, s * 2.9), (7., amp * 0.15, s * 0.6)];
    base - waves.iter().map(|(k, a, p)| a * (TAU * k * x / W + p).sin()).sum::<f32>()
}

const PEAKS: [(f32, f32); 5] = [(60., 48.), (170., 70.), (280., 40.), (400., 62.), (520., 52.)];

/// The height of the jagged mountains at x.
fn peak_y(base: f32, x: f32) -> f32 {
    let x = x.rem_euclid(W);
    base - PEAKS.iter().map(|(at, h)| h * (1. - (x - at).abs() / 50.).max(0.)).fold(0., f32::max)
}

/// How much shows at x: the strip fades into the desktop at both ends.
fn shown(x: f32) -> f32 {
    (x.min(W - x) / FADE_X).clamp(0., 1.)
}
fn shown_y(y: f32) -> f32 {
    (y / FADE_Y).clamp(0., 1.)
}

fn see(c: Hsla, a: f32) -> Hsla {
    Hsla { a: c.a * a, ..c }
}

/// Paints in the strip's own units.
struct Brush<'a> {
    window: &'a mut Window,
    at: (f32, f32),
    size: f32,
}

impl Brush<'_> {
    fn p(&self, (x, y): (f32, f32)) -> parallax::gpui::Point<Pixels> {
        point(px(self.at.0 + x * self.size), px(self.at.1 + y * self.size))
    }
    fn area(&mut self, points: &[(f32, f32)], fill: impl Into<Background>) {
        let points: Vec<_> = points.iter().map(|p| self.p(*p)).collect();
        let mut b = PathBuilder::fill();
        b.add_polygon(&points, true);
        if let Ok(path) = b.build() {
            self.window.paint_path(path, fill);
        }
    }
    fn line(&mut self, points: &[(f32, f32)], width: f32, c: Hsla) {
        let points: Vec<_> = points.iter().map(|p| self.p(*p)).collect();
        let mut b = PathBuilder::stroke(px(width * self.size));
        b.add_polygon(&points, false);
        if let Ok(path) = b.build() {
            self.window.paint_path(path, c);
        }
    }
    fn dot(&mut self, (x, y): (f32, f32), (rx, ry): (f32, f32), c: Hsla) {
        let n = if rx > 8. { 36 } else { 14 };
        let ring: Vec<_> = (0..n).map(|i| (i as f32 / n as f32 * TAU).sin_cos()).map(|(s, k)| (x + k * rx, y + s * ry)).collect();
        self.area(&ring, c);
    }
}

/// The slices from left to right: this wide where the strip fades, one across the middle.
fn slices(wide: f32) -> impl Iterator<Item = (f32, f32)> {
    let n = (FADE_X / wide).ceil() as i32;
    let step = FADE_X / n as f32;
    let left = (0..n).map(move |i| (i as f32 * step, (i + 1) as f32 * step));
    let right = (0..n).map(move |i| (W - FADE_X + i as f32 * step, W - FADE_X + (i + 1) as f32 * step));
    left.chain([(FADE_X, W - FADE_X)]).chain(right)
}

/// A colour that fades across a slice.
fn across(c: Hsla, x0: f32, x1: f32) -> Background {
    linear_gradient(90., linear_color_stop(see(c, shown(x0)), 0.), linear_color_stop(see(c, shown(x1)), 1.))
}

/// Points along a skyline from a to b.
fn skyline(a: f32, b: f32, y: impl Fn(f32) -> f32) -> Vec<(f32, f32)> {
    let n = ((b - a) / 4.).ceil().max(1.) as usize;
    (0..=n).map(|i| a + (b - a) * i as f32 / n as f32).map(|x| (x, y(x))).collect()
}

/// `walked` seconds of walking have gone by, and `now` seconds in all.
fn paint(p: &Place, walked: f32, now: f32, b: &mut Brush, cx: &mut App) {
    let slide = |secs: f32| W * (walked / secs).fract();
    let (far, mid, near) = (slide(80.), slide(34.), slide(11.));
    let far_y = |x: f32| p.far_y(x + far);
    let mid_y = |x: f32| p.mid_y(x + mid);
    let sky_at = |y: f32| mix(p.sky[0], p.sky[1], (y / (H * 0.7)).min(1.));
    for (x0, x1) in slices(3.) {
        let a = shown((x0 + x1) / 2.);
        let fall = |y0: f32, y1: f32| linear_gradient(180., linear_color_stop(see(sky_at(y0), a * shown_y(y0)), 0.), linear_color_stop(see(sky_at(y1), a * shown_y(y1)), 1.));
        b.area(&[(x0, 0.), (x1, 0.), (x1, FADE_Y), (x0, FADE_Y)], fall(0., FADE_Y));
        let mut below = skyline(x0, x1, |x| far_y(x).max(FADE_Y));
        let deepest = below.iter().fold(FADE_Y, |m, q| m.max(q.1));
        below.extend([(x1, FADE_Y), (x0, FADE_Y)]);
        b.area(&below, fall(FADE_Y, deepest));
    }
    if p.cave {
        // A rocky ceiling with hanging stalactites instead of the sky.
        let gone = slide(60.);
        for i in 0..=60 {
            let x = i as f32 * 32.;
            let left = x - gone;
            if !(0. ..W + 32.).contains(&left) {
                continue;
            }
            let tip = 20. + 16. + ((i * 32 * 7) % 23) as f32;
            let a = shown(left - 16.) * 0.9;
            let rock = [(left - 32., 0.), (left, 0.), (left, 18.), (left - 10., 20.), (left - 16., tip), (left - 22., 20.), (left - 32., 18.)];
            b.area(&rock, linear_gradient(180., linear_color_stop(see(p.far, 0.), 0.), linear_color_stop(see(p.far, a * shown_y(tip)), 1.)));
            b.line(&rock[2..], 1.8, see(p.ink, a * shown_y(24.)));
        }
    } else {
        if p.night {
            for i in 0..18 {
                let (x, y) = (((i * 137) % 640) as f32, (14 + (i * 53) % 60) as f32);
                let t = ((now + ((i as f32 * 0.7) % 3.)) / 3.).fract();
                let glow = 1. - 0.7 * (1. - (t * 2. - 1.).abs());
                let r = if i % 3 == 0 { 1.4 } else { 0.9 };
                b.dot((x, y), (r, r), see(dusk(rgb(0xffffff).into()), glow * shown(x) * shown_y(y)));
            }
        }
        let (x, y) = (150., 74.);
        let c = |v: u32| if p.night { dusk(rgb(v).into()) } else { rgb(v).into() };
        if p.night {
            b.dot((x, y), (18., 18.), see(c(0xfff8d6), 0.25));
            let moon = r##"<path d="M6 -12 A 13 13 0 1 0 6 12 A 10 10 0 1 1 6 -12 Z" fill="#fff4c2" stroke="#3b2f4a" stroke-width="1.6"/>"##;
            let mut moon = Scene::new(moon, &Sheet::read(&[], false), &[], Vars::new());
            moon.recolour(dusk);
            let o = b.p((x, y));
            stamp(&moon, (o.x.into(), o.y.into()), b.size, 1., b.window, cx);
        } else {
            b.dot((x, y), (20., 20.), see(c(0xffe9a3), 0.35));
            b.dot((x, y), (12.8, 12.8), p.ink);
            b.dot((x, y), (11.2, 11.2), c(0xffd25a));
        }
        for (secs, late, top, wide, big) in [(70., 0., 58., 70., 1.1538), (110., 55., 78., 50., 0.8333)] {
            let x = 660. - 740. * ((walked + late) / secs).fract() + wide / 2.;
            let o = b.p((x, top + 24. * big));
            stamp(&p.cloud, (o.x.into(), o.y.into()), big * b.size, shown(x) * shown_y(top + 12.), b.window, cx);
        }
    }
    let band = |b: &mut Brush, y: &dyn Fn(f32) -> f32, bottom: &dyn Fn(f32) -> f32, fill: Hsla, ink: Hsla| {
        for (x0, x1) in slices(FADE_X) {
            let mut points = skyline(x0, x1, y);
            points.extend(skyline(x0, x1, bottom).into_iter().rev());
            b.area(&points, across(fill, x0, x1));
        }
        for (x0, x1) in slices(8.) {
            b.line(&skyline(x0, x1, y), 1.8, see(ink, shown((x0 + x1) / 2.)));
        }
    };
    let row = |b: &mut Brush, props: &[Prop], gone: f32, y: &dyn Fn(f32) -> f32, scale: f32, cx: &mut App| {
        for tile in [0., W] {
            for q in props {
                let x = tile + q.x - gone;
                if (-60. ..W + 60.).contains(&x) {
                    let o = b.p((x, y(x)));
                    stamp(&q.drawing, (o.x.into(), o.y.into()), scale * b.size, shown(x), b.window, cx);
                }
            }
        }
    };
    band(b, &far_y, &mid_y, p.far, see(p.ink, if p.peaks { 0.85 } else { 0.75 }));
    if p.peaks {
        for tile in [0., W] {
            for (at, h) in PEAKS {
                let (x, t, s) = (tile + at - far, 122. - h, h * 0.28);
                if !(-60. ..W + 60.).contains(&x) {
                    continue;
                }
                let w = 50. * s / h;
                let cap = [(x, t), (x + w, t + s), (x + w * 0.3, t + s * 0.75), (x - w * 0.2, t + s), (x - w, t + s), (x, t)];
                b.area(&cap, see(if p.night { dusk(rgb(0xffffff).into()) } else { rgb(0xffffff).into() }, shown(x)));
                b.line(&cap, 1.2, see(p.ink, shown(x)));
            }
        }
    }
    row(b, &p.back, mid, &|x| mid_y(x) + 3., 0.62, cx);
    band(b, &mid_y, &|_| GROUND, p.mid, p.ink);
    band(b, &|_| GROUND, &|_| H, p.ground, p.ink);
    for (x0, x1) in slices(FADE_X) {
        b.area(&[(x0, GROUND + 7.), (x1, GROUND + 7.), (x1, GROUND + 16.), (x0, GROUND + 16.)], across(p.path, x0, x1));
    }
    for tile in [0., W] {
        for i in 0..10i64 {
            let x = tile + (i * 64 + (p.seed * (i + 3)) % 40) as f32 - near;
            if (0. ..W).contains(&x) {
                b.dot((x, GROUND + 11. + (i % 3) as f32), (2.4, 1.4), see(p.ink, 0.25 * shown(x)));
            }
        }
    }
    row(b, &p.props, near, &|_| GROUND + 2., 1.25, cx);
    floating(p, walked, b);
}

/// Keyframes: at each part of the way, across, down, turned and how clear.
fn along(k: f32, stops: &[[f32; 5]]) -> [f32; 4] {
    let i = stops.partition_point(|s| s[0] <= k).clamp(1, stops.len() - 1);
    let (a, b) = (stops[i - 1], stops[i]);
    let t = ((k - a[0]) / (b[0] - a[0])).clamp(0., 1.);
    [1, 2, 3, 4].map(|j| a[j] + (b[j] - a[j]) * t)
}

/// Little things floating about.
fn floating(p: &Place, walked: f32, b: &mut Brush) {
    let fx = p.fx.as_str();
    if fx == "none" {
        return;
    }
    // Falling and floating things also drift left, as if Mochi walks past them.
    let fall = [[0., 40., -90., 0., 0.], [0.15, 22., -63., 81., 1.], [0.85, -62., 63., 459., 1.], [1., -80., 90., 540., 0.]];
    let float = [[0., 30., 20., 0., 0.], [0.2, 10., 6.4, 0., 1.], [0.5, -20., -14., 0., 1.], [0.8, -50., -23.6, 0., 1.], [1., -70., -30., 0., 0.]];
    let glow = [[0., 0., 0., 0., 0.], [0.3, -7.2, -6., 0., 1.], [0.5, -12., -10., 0., 0.3], [0.7, -7.2, -6., 0., 1.], [1., 0., 0., 0., 0.]];
    let rise = [[0., 0., 0., 0., 0.], [0.2, -6., -22., 0., 1.], [1., -30., -110., 0., 0.]];
    let dim = |v: u32| if p.night { dusk(rgb(v).into()) } else { Hsla::from(rgb(v)) };
    for i in 0..12i32 {
        let secs = 7. + (i % 4) as f32 * 1.5;
        let k = ((walked + (i as f32 * 1.3) % 9.) / secs).fract();
        let (x, y) = (((i * 37 + 11) % 100) as f32 / 100. * W, (20 + (i * 23) % 60) as f32 / 100. * H);
        let stops: &[[f32; 5]] = match fx {
            "seeds" => &float,
            "fireflies" | "sparkles" => &glow,
            "bubbles" => &rise,
            _ => &fall,
        };
        let [dx, dy, turn, a] = along(k, stops);
        let y = if fx == "bubbles" { H - 11. } else { y + 2. } + dy;
        let at = (x + 2.5 + dx, y);
        let a = a * shown(at.0) * shown_y(at.1);
        if a <= 0.01 {
            continue;
        }
        let nth = i + 1;
        match fx {
            "leaves" | "petals" => {
                let c = if fx == "petals" { dim(0xf7c1d4) } else if nth % 3 == 0 { dim(0x8cc084) } else { dim(0xc98a3c) };
                let (s, k) = turn.to_radians().sin_cos();
                let (w, h) = if fx == "petals" { (2.5, 2.) } else { (3.5, 2.) };
                let leaf = [(-w, h), (-w, -h * 0.1), (-w * 0.3, -h), (w, -h), (w, h * 0.1), (w * 0.3, h)];
                b.area(&leaf.map(|(x, y)| (at.0 + x * k - y * s, at.1 + x * s + y * k)), see(c, a));
            }
            "fireflies" | "sparkles" => {
                let (c, r) = if fx == "sparkles" { (dim(0xffffff), 1.5) } else { (dim(0xfff3a0), 2.) };
                for (more, part) in [(5., 0.12), (3., 0.2), (1.4, 0.35)] {
                    b.dot(at, (r + more, r + more), see(c, a * part));
                }
                b.dot(at, (r, r), see(c, a));
            }
            "bubbles" => {
                b.dot(at, (3.6, 3.6), see(dim(0xffffff), a * 0.7));
                b.dot(at, (2.4, 2.4), see(mix(sky_low(p), dim(0xffffff), 0.3), a));
            }
            "snow" => {
                let r = if nth % 2 == 0 { 1.5 } else { 2. };
                b.dot(at, (r + 0.8, r + 0.8), see(dim(0x96afc8), a * 0.7));
                b.dot(at, (r, r), see(dim(0xffffff), a));
            }
            _ => {
                b.dot(at, (3.5, 3.5), see(dim(0xc8beaa), a * 0.8));
                b.dot(at, (2.5, 2.5), see(dim(0xfffdf4), a));
            }
        }
    }
}

fn sky_low(p: &Place) -> Hsla {
    p.sky[1]
}

pub struct Trail {
    view: Value,
    today: Value,
    walking: bool,
    mochi_x: f32,
    size: f32,
    /// The place drawn, and what it was made for.
    place: Option<(String, Rc<Place>)>,
    since: Instant,
    /// Seconds walked, and when that was last added up.
    walked: f32,
    last: Instant,
    /// Words said so far, and those showing now, since when.
    said: usize,
    line: Option<(SharedString, Instant)>,
    finds: Option<i64>,
    gift: Option<(i64, Instant)>,
    greeted: bool,
    critters: HashMap<String, Art>,
    clock: FpsClock,
}

impl Hears for Trail {
    fn hear(&mut self, event: &str, v: &Value) {
        match event {
            "adventure-changed" => self.view = v.clone(),
            "season" => self.today = v.clone(),
            "trail" => {
                self.tick();
                self.walking = v["walking"] == true;
                self.mochi_x = v["mochi_x"].as_f64().unwrap_or(320.) as f32;
            }
            _ => self.size = size_of(v),
        }
    }
}

impl Trail {
    pub fn new(cx: &mut Context<Self>) -> Self {
        follow(
            "trail",
            &["trail", "adventure-changed", "season", "settings-changed"],
            &[("adventure-changed", "adventure_view"), ("season", "season_today"), ("settings-changed", "settings_get")],
            cx,
        );
        let now = Instant::now();
        Self {
            view: Value::Null,
            today: Value::Null,
            walking: true,
            mochi_x: 320.,
            size: 1.,
            place: None,
            since: now,
            walked: 0.,
            last: now,
            said: 0,
            line: None,
            finds: None,
            gift: None,
            greeted: false,
            critters: HashMap::new(),
            clock: FpsClock::new(),
        }
    }

    fn tick(&mut self) {
        if self.walking {
            self.walked += self.last.elapsed().as_secs_f32();
        }
        self.last = Instant::now();
    }

    fn say(&mut self, line: impl Into<SharedString>) {
        self.line = Some((line.into(), Instant::now()));
    }

    /// The bubble, the sign, the find and the critter, over the scene.
    fn words(&mut self, trip: &Value, place: &Place, cx: &mut Context<Self>) -> Div {
        let n = |k: &str| trip[k].as_f64().unwrap_or(0.);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_secs_f64());
        let away = (now.min(n("ends_at")) - n("started_at")).max(0.);
        // One find every few minutes; what it is stays a surprise until Mochi is home.
        let finds = ((away / 60. / self.view["minutes_per_find"].as_f64().unwrap_or(5.).max(0.1)) as i64).min(self.view["max_finds"].as_i64().unwrap_or(0));
        if self.finds.is_some_and(|f| finds > f) {
            self.gift = Some((finds, Instant::now()));
            self.say("Ooh, I found something! I'll show you when I'm home.");
        }
        self.finds = Some(finds);
        // A line now and then: after four seconds, then every thirty.
        let here = self.since.elapsed().as_secs_f32();
        let due = if here < 4. { 0 } else { 1 + (here / 30.) as usize };
        if due > self.said && !place.lines.is_empty() {
            self.said = due;
            self.say(place.lines[(due - 1) % place.lines.len()].clone());
        }
        let critter = &trip["critter"];
        let along = critter["companion"] == true;
        // A critter Mochi hasn't befriended turns up a while into the trip; a friend is there from the start.
        let met = critter.is_object() && (along || away >= (n("ends_at") - n("started_at")) * 0.35);
        if met && !along && !self.greeted {
            self.greeted = true;
            self.say(format!("Oh! A {}! Hello there~", critter["name"].as_str().unwrap_or("friend").to_lowercase()));
        }
        // Each line and gift shows for a while, then goes away.
        self.line.take_if(|l| l.1.elapsed().as_secs() >= 7);
        self.gift.take_if(|g| g.1.elapsed().as_secs() >= 3);

        let (s, x) = (self.size, self.mochi_x);
        // Never smaller than this on screen, however small Mochi is.
        let font = px(13. * s.max(1.));
        let mut out = div().absolute().size_full().text_color(rgb(INK)).text_size(font).line_height(font * 1.3);
        if met {
            let id = critter["id"].as_str().unwrap_or("");
            let secs = self.since.elapsed().as_secs_f32();
            let hop = 4. * (1. - (std::f32::consts::TAU * secs / if along { 0.7 } else { 1.6 }).cos()) / 2.;
            let spot = div().absolute().left(px((x + if along { -78. } else { 40. }) * s)).bottom(px((2. + hop) * s)).size(px(34. * s));
            out = out.child(match ART.get(&format!("critter/{id}")) {
                Some(markup) => {
                    let art = self.critters.entry(id.into()).or_insert_with(|| Art::new(Scene::new(markup, &Sheet::read(&[include_str!("../../../src/Critters.css")], false), &[], Vars::new())));
                    spot.child(art.element((0., 0.), 0.34 * s).size_full())
                }
                None => spot.text_size(px(26. * s)).line_height(px(34. * s)).child(critter["icon"].as_str().unwrap_or("").to_owned()),
            });
        }
        if here < 8. {
            let name = trip["place"].as_str().unwrap_or("");
            let mut letters = name.chars();
            let name = letters.next().map_or(String::new(), |c| c.to_uppercase().chain(letters).collect());
            let sign = div()
                .px(px(10.))
                .py(px(4.))
                .rounded(px(8.))
                .bg(rgb(0xf6ead2))
                .border_2()
                .border_color(rgb(0xa9774a))
                .shadow_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_nowrap()
                .opacity(1. - ((here - 7.2) / 0.8).clamp(0., 1.))
                .child(name);
            let spot = div().absolute().bottom(px(62. * s));
            let spot = if x > 230. { spot.right(px((W - x + 58.) * s)) } else { spot.left(px((x + 58.) * s)) };
            out = out.child(spot.child(pop_in("sign", 6., 400, sign, cx)));
        }
        if let Some((line, _)) = &self.line {
            // Near the screen's right edge, the bubble goes on Mochi's other side.
            let left = x > W - 300.;
            let white = rgba(0xfffffff5);
            let tail = canvas(
                |_, _, _| (),
                move |b, (), window, _| {
                    let mut p = PathBuilder::fill();
                    p.add_polygon(&[b.origin, b.top_right(), point(b.center().x, b.bottom())], true);
                    if let Ok(p) = p.build() {
                        window.paint_path(p, white);
                    }
                },
            )
            .absolute()
            .bottom(px(-6.))
            .w(px(12.))
            .h(px(6.));
            let bubble = div().relative().max_w(px(260.)).px(px(10.)).py(px(6.)).rounded(px(12.)).bg(white).shadow_md().child(line.clone()).child(if left { tail.right(px(10.)) } else { tail.left(px(10.)) });
            let spot = div().absolute().bottom(px(96. * s)).flex();
            let spot = if left { spot.right(px((W - x + 34.) * s)) } else { spot.left(px((x + 34.) * s)) };
            out = out.child(spot.child(pop_in(line.clone(), 6., 300, bubble, cx)));
        }
        if let Some((n, at)) = self.gift {
            let k = at.elapsed().as_secs_f32() / 3.;
            let up = if k < 0.15 { -10. * (1. - k / 0.15) } else { 24. * ((k - 0.8) / 0.2).clamp(0., 1.) };
            let clear = (k / 0.15).min((1. - k) / 0.2).clamp(0., 1.);
            out = out.child(div().absolute().left(px((x - 14.) * s)).bottom(px((104. + up) * s)).text_size(px(18. * s)).font_weight(FontWeight::SEMIBOLD).opacity(clear).whitespace_nowrap().child(format!("🎁 ×{n}")));
        }
        out
    }
}

impl Render for Trail {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.tick();
        let trip = self.view["trip"].clone();
        self.clock.set(if !trip.is_object() { 0 } else if self.walking { 20 } else { 8 }, cx);
        let mut page = div().size_full().relative();
        if !trip.is_object() {
            self.place = None;
            return page;
        }
        let s = |v: &Value| v.as_str().unwrap_or("").to_owned();
        let name = s(&trip["place"]);
        let made_for = format!("{name}|{}|{}|{}|{}", s(&self.today["season"]), s(&self.today["holiday"]), trip["started_at"], is_night());
        if self.place.as_ref().is_none_or(|(k, _)| *k != made_for) {
            self.place = Some((made_for, Rc::new(Place::new(&name, &s(&self.today["season"]), &s(&self.today["holiday"])))));
            self.since = Instant::now();
            self.said = 0;
            self.greeted = false;
        }
        let place = self.place.as_ref().expect("just made").1.clone();
        let (size, walked, now) = (self.size, self.walked, self.since.elapsed().as_secs_f32());
        let seen = place.clone();
        page = page.child(
            canvas(
                |_, _, _| (),
                move |b: Bounds<Pixels>, (), window, cx| paint(&seen, walked, now, &mut Brush { window, at: (b.origin.x.into(), b.origin.y.into()), size }, cx),
            )
            .absolute()
            .size_full(),
        );
        page.child(self.words(&trip, &place, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hills_are_the_web_apps() {
        // From Scenery.tsx: hillY(seed, base, amp, 640, x).
        let want: Vec<[f32; 3]> = serde_json::from_str(art("test/hills")).unwrap();
        for [seed, x, y] in want {
            assert!((hill_y(seed as i64, 112., 14., x) - y).abs() < 0.05, "{seed} {x}: {y}");
        }
        // It repeats every tile, so the scenery never jumps.
        assert!((hill_y(5, 128., 9., 0.) - hill_y(5, 128., 9., W)).abs() < 0.01);
    }

    #[test]
    fn every_place_has_its_colours_and_words() {
        for (k, v) in ART.iter().filter(|(k, _)| k.starts_with("place/")) {
            let v: Value = serde_json::from_str(v).unwrap();
            assert!(colour(v["mid"].as_str().unwrap()).is_some() && v["lines"].as_array().unwrap().len() > 2, "{k}");
        }
    }
}
