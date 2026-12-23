//! The small things the journal's pages are made of.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

use parallax::gpui::{AnyElement, App, Context, Div, FontWeight, Hsla, IntoElement, Rgba, SharedString, Stateful, canvas, div, prelude::*, px};
use serde_json::Value;

use super::Journal;
use super::words::*;
use crate::art::{Art, Scene, Sheet, Vars};
use crate::cake::{Skin, Tone, colours, fill, sized_chip, tip};
use crate::pet::{ART, art};

pub fn sheet(still: bool) -> &'static Sheet {
    static SHEETS: [OnceLock<Sheet>; 2] = [OnceLock::new(), OnceLock::new()];
    SHEETS[usize::from(still)].get_or_init(|| {
        Sheet::read(
            &[include_str!("../../../src/Home.css"), include_str!("../../../src/Critters.css"), include_str!("../../../src/MochiPortrait.css")],
            still,
        )
    })
}

/// `color-mix(in srgb, a k, b)`.
pub fn mix(a: Hsla, k: f32, b: Hsla) -> Hsla {
    let (a, b) = (Rgba::from(a), Rgba::from(b));
    let m = |a: f32, b: f32| a * k + b * (1. - k);
    Rgba { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: 1. }.into()
}

#[derive(Clone, Copy, PartialEq)]
pub enum Hue {
    Plain,
    /// Rare finds, treats and helpers.
    Gold,
    /// Seeds and what grows.
    Leaf,
    /// Not enough of it.
    Short,
}

pub fn hue(h: Hue, cx: &App) -> Hsla {
    let c = colours(cx);
    match h {
        Hue::Gold => mix(parallax::gpui::rgb(0xf6c945).into(), 0.32, c.card),
        Hue::Leaf => mix(c.stem, 0.22, c.card),
        Hue::Plain | Hue::Short => c.tint,
    }
}

/// A little pill.
pub fn pill(h: Hue, words: impl IntoElement, cx: &App) -> Div {
    let short = h == Hue::Short;
    div().flex_none().flex().items_center().gap(px(3.)).px(px(8.)).py(px(1.)).rounded_full().bg(hue(h, cx)).text_size(px(12.)).line_height(px(18.)).when(short, |d| d.text_color(colours(cx).muted)).child(words)
}

/// Pills in rows.
pub fn pills() -> Div {
    div().flex().flex_wrap().items_center().gap(px(4.)).mt(px(6.))
}

/// Words that lean a little, `each` being about how wide a letter is: every
/// letter stands a bit lower or higher than the one before.
pub fn leaning(words: &str, degrees: f32, each: f32) -> Div {
    let (slope, middle) = (degrees.to_radians().tan() * each, (words.chars().count() as f32 - 1.) / 2.);
    let letter = |(i, c): (usize, char)| div().flex_none().relative().top(px((i as f32 - middle) * slope)).child(if c == ' ' { "\u{a0}".into() } else { c.to_string() });
    div().relative().flex().whitespace_nowrap().children(words.chars().enumerate().map(letter))
}

/// The leaning outline of a story's stamp.
pub fn slip(line: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, (), window, _| {
            let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
            let (sin, cos) = (-2f32).to_radians().sin_cos();
            let ring = |inset: f32| {
                let (hw, hh, r) = (w / 2. - inset, h / 2. - inset, 6. - inset);
                (0..36).map(move |i| {
                    let a = (i as f32 + 0.5) * std::f32::consts::TAU / 36.;
                    let (x, y) = ((hw - r) * a.cos().signum() + r * a.cos(), (hh - r) * a.sin().signum() + r * a.sin());
                    (f32::from(b.origin.x) + w / 2. + x * cos - y * sin, f32::from(b.origin.y) + h / 2. + x * sin + y * cos)
                })
            };
            fill(window, &[ring(0.).collect(), ring(1.5).collect()], line);
        },
    )
    .absolute()
    .left_0()
    .top_0()
    .size_full()
}

/// A drawing that doesn't move, from the middle of the web app's own SVG:
/// `at` is its viewBox's corner and `scale` its size.
fn still(name: String, at: (f32, f32), size: (f32, f32), scale: f32) -> AnyElement {
    thread_local!(static MADE: RefCell<HashMap<String, Rc<Art>>> = RefCell::default());
    let drawn = MADE.with(|m| m.borrow_mut().entry(name).or_insert_with_key(|n| Rc::new(Art::new(Scene::new(art(n), sheet(true), &[], Vars::new())))).clone());
    drawn.held((-at.0 * scale, -at.1 * scale), scale, 10.).flex_none().w(px(size.0 * scale)).h(px(size.1 * scale)).into_any_element()
}

/// A critter's drawing, or its emoji when it isn't drawn yet.
pub fn critter(id: &str, emoji: &str, size: f32) -> AnyElement {
    let name = format!("critter/{id}");
    if ART.contains_key(&name) { still(name, (0., 0.), (100., 100.), size / 100.) } else { div().flex_none().child(emoji.to_owned()).into_any_element() }
}

pub fn item_icon(item: &Value, size: f32) -> AnyElement {
    let id = s(&item["id"]);
    match s(&item["slot"]) {
        "weapon" => still(format!("weapon/{id}"), (-16., -46.), (32., 54.), size / 54.),
        "hat" => still(format!("hat/{id}"), (16., 0.), (88., 44.), size * 0.75 / 55.),
        "charm" => still(format!("charm/{id}"), (-13., -24.), (26., 32.), size / 32.),
        _ => emoji(s(&item["icon"]), size * 0.8).into_any_element(),
    }
}

pub fn emoji(icon: &str, size: f32) -> Div {
    div().flex_none().text_size(px(size)).line_height(px(size * 1.2)).text_center().child(icon.to_owned())
}

/// The words of a sentence, each to be laid out on its own beside pictures.
pub fn words_of(text: &str) -> Vec<AnyElement> {
    text.split_whitespace().map(|w| div().flex_none().mr(px(3.6)).child(w.to_owned()).into_any_element()).collect()
}

pub fn h2(words: impl Into<SharedString>) -> Div {
    div().mt(px(20.)).mb(px(8.)).text_size(px(15.)).line_height(px(19.5)).font_weight(FontWeight::SEMIBOLD).child(words.into())
}
/// Small and quiet.
pub fn meta(words: impl Into<SharedString>, cx: &App) -> Div {
    div().text_size(px(12.5)).line_height(px(18.75)).text_color(colours(cx).muted).child(words.into())
}
pub fn hint(words: impl Into<SharedString>, cx: &App) -> Div {
    meta(words, cx).mt(px(4.))
}
pub fn empty(words: impl Into<SharedString>, cx: &App) -> Div {
    meta(words, cx).my(px(12.5))
}
pub fn strong(words: impl Into<SharedString>) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(words.into())
}

/// A piped card, for rows (`s`) and boxes (`m`).
pub fn framed(size: char, fill: Hsla) -> Div {
    div().relative().child(Skin::piped(size, fill).layer())
}
/// One row of a list.
pub fn row(cx: &App) -> Div {
    framed('s', colours(cx).card).flex().items_center().gap(px(10.)).px(px(12.)).pt(px(10.)).pb(px(13.)).mb(px(7.))
}
/// The words of a row.
pub fn body() -> Div {
    div().relative().flex_1().min_w_0().flex().flex_col()
}
/// An emoji at the start of a row.
pub fn mark(icon: &str) -> Div {
    emoji(icon, 18.).relative().w(px(22.))
}
/// An emoji in the lists of gear.
pub fn sign(icon: &str) -> Div {
    emoji(icon, 22.).relative().w(px(28.))
}

/// How big a button is: its words, the space beside them, its height.
pub type Size = (f32, f32, f32);
/// On its own, in a list's row, and small.
pub const FULL: Size = (14., 12., 33.);
pub const LISTED: Size = (13., 12., 28.);
pub const SMALL: Size = (12., 10., 24.);

pub struct Push {
    pub id: SharedString,
    pub tone: Tone,
    pub words: String,
    pub size: Size,
    pub title: Option<String>,
    pub off: bool,
}

impl Push {
    pub fn new(id: impl Into<SharedString>, words: impl Into<String>, size: Size) -> Self {
        Self { id: id.into(), tone: Tone::Sponge, words: words.into(), size, title: None, off: false }
    }
    pub fn off(self, off: bool) -> Self {
        Self { off, ..self }
    }
    pub fn title(self, title: impl Into<String>) -> Self {
        Self { title: Some(title.into()), ..self }
    }
    pub fn tone(self, tone: Tone) -> Self {
        Self { tone, ..self }
    }
    pub fn go(self, cx: &mut Context<Journal>, f: impl Fn(&mut Journal, &mut Context<Journal>) + 'static) -> Stateful<Div> {
        let b = sized_chip(self.id, self.tone, self.words, self.size, cx).when_some(self.title, |b, t| b.tooltip(tip(t)));
        if self.off {
            return b.opacity(0.45).cursor_default();
        }
        b.on_click(cx.listener(move |s, _, _, cx| {
            cx.stop_propagation();
            f(s, cx);
            cx.notify();
        }))
    }
}
