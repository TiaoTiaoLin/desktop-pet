//! Pastel Cake: every surface is a piece of fondant, flat colour traced in
//! piped ink. `src/cake/` in the web app.
pub mod controls;
mod ink;
mod slice;
mod ui;

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use parallax::gpui::{App, Bounds, ContentMask, FillOptions, FillRule, Global, Hsla, IntoElement, PathBuilder, PathStyle, Pixels, Styled, Window, WindowAppearance, canvas, point, px, rgb, size};
use parallax::platform::behaviour::device_behaviour;
use parallax::widgets::theme::{Appearance, Theme};
use serde_json::Value;

use crate::art::{Art, Scene, Sheet, Vars};
use ink::{Ink, P, Traced, frost_edge, hash, inked, round_rect};
pub use slice::{baking_cake, baking_step};
pub use controls::*;
pub use ui::*;

macro_rules! colours {
    ($($name:ident: $light:literal, $dark:literal;)*) => {
        #[derive(Clone, Copy)]
        pub struct Colours { $(pub $name: Hsla,)* }
        fn strawberry() -> Colours { Colours { $($name: rgb($light).into(),)* } }
        fn chocolate() -> Colours { Colours { $($name: rgb($dark).into(),)* } }
    };
}
// The same values as cake.css.
colours! {
    bg: 0xfbf5e3, 0x2c1b14;
    card: 0xfffdf7, 0x3d271c;
    sponge: 0xf6eac2, 0x7c4d35;
    cake_sponge: 0xf6eac2, 0x8a5a3c;
    frost: 0xf4a7c3, 0x4e2d20;
    filling: 0xf9d5e1, 0xf0d9b8;
    cream: 0xffffff, 0xfff4e2;
    plate: 0xffffff, 0xf3e3cc;
    cherry: 0xd9262f, 0xd9262f;
    stem: 0x2f9a4c, 0x3ba35a;
    ink: 0x1a1212, 0x120a07;
    text: 0x1a1212, 0xf7e8d3;
    muted: 0x75594f, 0xd2b79d;
    line: 0xe6d7ad, 0x5f3f2e;
    tint: 0xfbe4ec, 0x553526;
    on_frost: 0x1a1212, 0xf7e8d3;
    on_cherry: 0xffffff, 0xffffff;
    sweet: 0xf4a7c3, 0xf0d9b8;
    on_sweet: 0x1a1212, 0x2c1b14;
    bad: 0xb3161f, 0xff9c92;
    good: 0x1f7038, 0x92dba0;
    good_fill: 0xcfebcf, 0x2f5e3c;
    bad_fill: 0xf9cfd1, 0x74302f;
}

/// The flavour in use, and the one chosen in Settings.
struct Flavour {
    dark: bool,
    choice: String,
    light: Colours,
    night: Colours,
}
impl Global for Flavour {}

pub const FONT: &str = "Fredoka";

pub fn init(cx: &mut App) {
    parallax::app_launch(cx);
    let fonts: Vec<Cow<'static, [u8]>> = vec![include_bytes!("../../fonts/Fredoka-Regular.ttf").as_slice().into(), include_bytes!("../../fonts/Fredoka-Medium.ttf").as_slice().into(), include_bytes!("../../fonts/Fredoka-SemiBold.ttf").as_slice().into()];
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        eprintln!("[cake] fonts: {e}");
    }
    cx.set_global(Flavour { dark: false, choice: "auto".into(), light: strawberry(), night: chocolate() });
    follow_system(cx);
    dress(cx);
}

/// Takes the flavour from the settings.
pub fn set_flavour(settings: &Value, cx: &mut App) {
    cx.global_mut::<Flavour>().choice = settings["flavour"].as_str().unwrap_or("auto").into();
    follow_system(cx);
}

/// The system changed between light and dark, or the choice did.
pub fn follow_system(cx: &mut App) {
    let night = matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
    let f = cx.global_mut::<Flavour>();
    let dark = match f.choice.as_str() {
        "chocolate" => true,
        "strawberry" => false,
        _ => night,
    };
    if dark != f.dark {
        f.dark = dark;
        dress(cx);
        cx.refresh_windows();
    }
}

/// Parallax's own widgets (text fields, pickers) in the cake's colours.
fn dress(cx: &mut App) {
    let c = *colours(cx);
    let appearance = if is_dark(cx) { Appearance::Dark } else { Appearance::Light };
    let mut theme = match device_behaviour() {
        Ok(b) => Theme::neutral(appearance, &b),
        Err(e) => return eprintln!("[cake] theme: {e}"),
    };
    let t = &mut theme.colors;
    (t.background, t.foreground) = (c.bg, c.text);
    (t.surface, t.surface_foreground) = (c.card, c.text);
    (t.primary, t.primary_foreground) = (c.cherry, c.on_cherry);
    (t.secondary, t.secondary_foreground) = (c.sponge, c.text);
    (t.muted, t.muted_foreground) = (c.tint, c.muted);
    (t.accent, t.accent_foreground) = (c.sweet, c.on_sweet);
    (t.border, t.input, t.ring) = (c.ink, c.ink, c.cherry);
    t.danger = c.bad;
    t.selection = Hsla { a: 0.45, ..c.sweet };
    theme.set(cx);
}

pub fn colours(cx: &App) -> &Colours {
    let f = cx.global::<Flavour>();
    if f.dark { &f.night } else { &f.light }
}

pub fn is_dark(cx: &App) -> bool {
    cx.global::<Flavour>().dark
}

/// Fills closed outlines, by the even-odd rule.
pub fn fill(window: &mut Window, rings: &[Vec<P>], colour: Hsla) {
    let mut b = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions { fill_rule: FillRule::EvenOdd }));
    for r in rings.iter().filter(|r| r.len() > 2) {
        b.add_polygon(&r.iter().map(|p| point(px(p.0), px(p.1))).collect::<Vec<_>>(), true);
    }
    if let Ok(p) = b.build() {
        window.paint_path(p, colour);
    }
}

/// A fondant surface: a flat top face over a side face of the same colour,
/// both traced in ink.
#[derive(Clone, Copy)]
pub struct Skin {
    pub fill: Hsla,
    seed: u32,
    /// How much of the side face shows.
    pub depth: f32,
    radius: f32,
    line: f32,
    jitter: f32,
    frost: f32,
    inset: f32,
    /// How much of it shows, from the left.
    part: f32,
    /// How far it leans, in degrees.
    tilt: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Face {
    Base,
    Top,
    Both,
}

struct Shape {
    base: Traced,
    top: Traced,
    frost: Vec<P>,
    drip: Vec<P>,
}

impl Skin {
    pub fn new(seed: &str, fill: Hsla) -> Self {
        Self { fill, seed: hash(seed), depth: 5., radius: 14., line: 2.4, jitter: 0., frost: 0., inset: 0., part: 1., tilt: 0. }.line(2.4)
    }
    pub fn depth(self, depth: f32) -> Self {
        Self { depth, ..self }
    }
    pub fn radius(self, radius: f32) -> Self {
        Self { radius, ..self }
    }
    pub fn line(self, line: f32) -> Self {
        Self { line, jitter: (line * 0.38).min(1.1), ..self }
    }
    pub fn tilt(self, tilt: f32) -> Self {
        Self { tilt, ..self }
    }
    /// A band of frosting with a drippy edge, this tall.
    pub fn frost(self, frost: f32) -> Self {
        Self { frost, ..self }
    }
    pub fn part(self, part: f32) -> Self {
        Self { part, ..self }
    }
    /// The piped frames of the small buttons (`b`), rows (`s`) and boxes (`m`).
    pub fn piped(size: char, fill: Hsla) -> Self {
        let (radius, depth, line) = match size {
            'm' => (14., 4., 2.3),
            's' => (10., 3., 2.),
            _ => (10., 3., 1.9),
        };
        Self { fill, seed: 71, depth, radius, line, jitter: 0.7, frost: 0., inset: 2., part: 1., tilt: 0. }
    }

    fn shape(&self, w: f32, h: f32) -> Rc<Shape> {
        thread_local!(static MADE: RefCell<HashMap<[u32; 9], Rc<Shape>>> = RefCell::default());
        let key = [w, h, self.depth, self.radius, self.line, self.jitter, self.frost, self.inset, self.seed as f32].map(f32::to_bits);
        if let Some(s) = MADE.with(|m| m.borrow().get(&key).cloned()) {
            return s;
        }
        let i = self.inset;
        let (w, h) = (w - 2. * i, h - 2. * i);
        let th = h - self.depth;
        let r = self.radius.min(th / 2.);
        let trace = |h: f32, seed: u32| inked(&round_rect(i, i, w, h, r), &Ink::ring(self.line, seed, self.jitter), None);
        let (mut frost, mut drip) = (vec![], vec![]);
        if self.frost > 0. {
            let edge = frost_edge(-6., w + 6., self.frost, self.seed.wrapping_add(2), (self.frost * 0.1).min(4.), if w > 200. { 3 } else { 1 }, (self.frost * 0.35).min(12.));
            let face = round_rect(0., 0., w, th, r);
            drip = crate::art::clip_fill(&inked(&edge, &Ink::line(self.line * 0.9, self.seed.wrapping_add(3), 0.6), None).ink.concat(), &face);
            frost = vec![(-6., -6.), (w + 6., -6.)];
            frost.extend(edge.into_iter().rev());
            frost = crate::art::clip_fill(&frost, &face);
        }
        let made = Rc::new(Shape { base: trace(h, self.seed), top: trace(th, self.seed.wrapping_add(1)), frost, drip });
        MADE.with(|m| {
            let mut m = m.borrow_mut();
            // Sizes come and go while windows are resized.
            if m.len() > 400 {
                m.clear();
            }
            m.insert(key, made.clone());
        });
        made
    }

    fn paint(&self, b: Bounds<Pixels>, face: Face, window: &mut Window, cx: &App) {
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        if w < 4. || h < self.depth + 4. {
            return;
        }
        let shape = self.shape(w, h);
        let c = colours(cx);
        let (x, y) = (f32::from(b.origin.x), f32::from(b.origin.y));
        let here = |r: &Vec<P>| {
            let (sin, cos) = self.tilt.to_radians().sin_cos();
            let lean = |p: &P| (p.0 - w / 2., p.1 - h / 2.);
            r.iter().map(lean).map(|(a, b)| (x + w / 2. + a * cos - b * sin, y + h / 2. + a * sin + b * cos)).collect::<Vec<P>>()
        };
        let trace = |t: &Traced, window: &mut Window| fill(window, &t.ink.iter().map(here).collect::<Vec<_>>(), c.ink);
        let mask = (self.part < 1.).then(|| ContentMask { bounds: Bounds::new(point(b.origin.x - px(6.), b.origin.y - px(6.)), size(px(w * self.part.max(0.) + 6.), px(h + 12.))), ..Default::default() });
        window.with_content_mask(mask, |window| {
            if face != Face::Top {
                fill(window, &[here(&shape.base.fill)], self.fill);
                trace(&shape.base, window);
            }
            if face != Face::Base {
                fill(window, &[here(&shape.top.fill)], self.fill);
                if self.frost > 0. {
                    fill(window, &[here(&shape.frost)], c.frost);
                    fill(window, &[here(&shape.drip)], c.ink);
                }
                trace(&shape.top, window);
            }
        });
    }

    fn face(self, face: Face) -> impl IntoElement + Styled {
        canvas(|_, _, _| (), move |b, (), window, cx| self.paint(b, face, window, cx)).absolute().left_0().top_0().size_full()
    }

    /// The surface, to lie behind an element's content.
    pub fn layer(self) -> impl IntoElement + Styled {
        self.face(Face::Both)
    }
}

/// One of Mochi's little icons.
pub fn icon(name: &'static str, side: f32, cx: &App) -> impl IntoElement + Styled + use<> {
    thread_local!(static MADE: RefCell<HashMap<(&'static str, bool), Rc<Art>>> = RefCell::default());
    let dark = is_dark(cx);
    let art = MADE.with(|m| {
        m.borrow_mut()
            .entry((name, dark))
            .or_insert_with(|| {
                static SHEET: std::sync::OnceLock<Sheet> = std::sync::OnceLock::new();
                let sheet = SHEET.get_or_init(|| Sheet::read(&[include_str!("../../../src/Icons.css")], true));
                let (ink, text) = if dark { ("#120a07", "#f7e8d3") } else { ("#1a1212", "#1a1212") };
                let vars = Vars::from([("--ink".into(), ink.into()), ("--text".into(), text.into())]);
                let flavour = if dark { "[data-flavour=chocolate]" } else { "[data-flavour=strawberry]" };
                Rc::new(Art::new(Scene::new(crate::pet::art(&format!("icon/{name}")), sheet, &[flavour], vars)))
            })
            .clone()
    });
    art.held((0., 0.), side / 24., 10.).w(px(side)).h(px(side)).flex_none()
}
