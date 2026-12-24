//! Small things every tab of the English window is made of.
use std::sync::LazyLock;

use parallax::gpui::{App, ClickEvent, Context, Div, ElementId, Entity, FontWeight, HighlightStyle, Hsla, IntoElement, Render, Rgba, SharedString, Stateful, StrikethroughStyle, StyledText, UnderlineStyle, Window, accesskit::Role, div, prelude::*, px};
use parallax::widgets::select::{Select, SelectState};
use parallax::widgets::select_list::SelectPart;
use serde_json::{Value, json};
use tauri::ui::{invoke, listen};

use crate::art::{Art, FpsClock, Scene, Sheet, Vars, reduced_motion};
use crate::cake::{Colours, Skin, Tone, colours, icon, plain, tip};
use crate::voice::Speaker;

/// For developers: MOCHI_LEARN names a JSON file with an answer for each
/// command (nothing real is asked then), and what to "do" in the window.
pub static REHEARSAL: LazyLock<Option<Value>> = LazyLock::new(|| serde_json::from_slice(&std::fs::read(std::env::var_os("MOCHI_LEARN")?).ok()?).ok());

pub fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_owned()
}
pub fn n(v: &Value, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}
/// The texts in a list.
pub fn list(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}
pub fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_secs_f64())
}

/// Calls a command, then `then` with its answer, while the view is still there.
pub fn ask<T: 'static>(cx: &mut Context<T>, name: &str, args: Value, then: impl FnOnce(&mut T, Result<Value, Value>, &mut Context<T>) + 'static) {
    let acted = REHEARSAL.as_ref().map(|r| r[name].clone());
    if acted.as_ref().is_some_and(|a| a["$wait"] == true) {
        return;
    }
    let answer = acted.is_none().then(|| invoke(name, args));
    cx.spawn(async move |me, cx| {
        let v = match (answer, acted) {
            (Some(a), _) => a.await,
            (_, Some(a)) if a["$error"].is_string() => Err(a["$error"].clone()),
            (_, a) => Ok(a.unwrap_or_default()),
        };
        let _ = me.update(cx, |t, cx| {
            then(t, v, cx);
            cx.notify();
        });
    })
    .detach();
}

/// Calls a command and forgets about it.
pub fn go(name: &str, args: Value) {
    if REHEARSAL.is_none() {
        drop(invoke(name, args));
    }
}

/// Hears an event in this window for as long as the view is there.
pub fn hear<T: 'static>(cx: &mut Context<T>, event: &'static str, f: impl Fn(&mut T, &Value, &mut Context<T>) + 'static) {
    let me = cx.weak_entity();
    listen("learn", event, move |v, cx: &mut App| {
        me.update(cx, |t, cx| {
            f(t, v, cx);
            cx.notify();
        })
        .is_ok()
    });
}

/// Reads English words aloud in the voice picked in Settings → Learning, if
/// voice is installed.
#[derive(Default)]
pub struct Reader {
    pub can: bool,
    speaker: Speaker,
}

impl Reader {
    pub fn check(&mut self, cx: &mut Context<Self>) {
        ask(cx, "voice_status", json!({}), |r, v, _| r.can = v.is_ok_and(|v| v["speak"] == true));
    }

    pub fn say(&mut self, text: String, slow: bool, cx: &mut Context<Self>) {
        if !self.can || REHEARSAL.is_some() {
            return;
        }
        // Read the settings each time, so a voice just picked in Settings applies at once.
        ask(cx, "settings_get", json!({}), move |r, v, cx| {
            let Ok(mut set) = v else { return };
            if n(&set, "word_voice") >= 0 {
                set["voice_en"] = set["word_voice"].clone();
            }
            // A natural pitch and normal speed (or a little slower), whatever Mochi's own voice is set to.
            set["language"] = "en".into();
            set["pitch"] = json!(1.0);
            set["speed"] = json!(if slow { 0.75 } else { 1. });
            r.speaker.say(&text, Some(set), cx, |_, _| {});
        });
    }

    pub fn hush(&mut self) {
        self.speaker.stop();
    }
}

/// Play and Slower, if Mochi can speak.
pub fn play_row(id: &str, text: &str, again: bool, reader: &Entity<Reader>, cx: &App) -> Vec<Stateful<Div>> {
    if !reader.read(cx).can {
        return vec![];
    }
    let press = |slow: bool| {
        let (reader, text) = (reader.clone(), text.to_owned());
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| reader.update(cx, |r, cx| r.say(text.clone(), slow, cx))
    };
    let name = if again { "Play again" } else { "Play" };
    let key = |k: &str| SharedString::from(format!("{id}-{k}"));
    vec![btn(key("play"), Tone::Sponge, name, Some("speaker"), cx).on_click(press(false)), btn(key("slow"), Tone::Sponge, "Slower", None, cx).on_click(press(true))]
}

/// The window's ordinary button, with an icon or without.
pub fn btn(id: impl Into<ElementId>, t: Tone, label: impl Into<SharedString>, mark: Option<&'static str>, cx: &App) -> Stateful<Div> {
    let label = label.into();
    let content = div().flex().items_center().gap(px(5.)).children(mark.map(|m| icon(m, 16.1, cx))).child(label.clone());
    plain(id, t, label, content, (14., 6.), 14., cx)
}

/// A button that's only there for the look of it unless `on`.
pub fn when_on(b: Stateful<Div>, on: bool, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    if on { b.on_click(f) } else { b.opacity(0.5).cursor_default().tab_stop(false) }
}

/// Words you can press.
pub fn link(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let (c, label) = (colours(cx), label.into());
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .tab_index(0)
        .cursor_pointer()
        .rounded(px(4.))
        .text_color(c.muted)
        .font_weight(FontWeight::SEMIBOLD)
        .underline()
        .text_decoration_color(c.muted)
        .focus_visible(|s| s.bg(c.tint))
        .child(label)
}

/// A frame of card; give it padding and what goes on it.
pub fn boxed(size: char, cx: &App) -> Div {
    div().relative().child(Skin::piped(size, colours(cx).card).layer())
}

/// The small round labels: words to press, or just to read.
pub fn pill(id: impl Into<ElementId>, label: impl Into<SharedString>, small: bool, cx: &App) -> Stateful<Div> {
    let c = colours(cx);
    let (x, y, size) = if small { (8., 0., 12.) } else { (10., 2., 14.) };
    div()
        .id(id)
        .flex_none()
        .px(px(x))
        .py(px(y))
        .border_1()
        .border_color(c.line)
        .rounded_full()
        .bg(c.card)
        .text_size(px(size))
        .line_height(px(size * 1.5))
        .child(label.into())
}

/// The same, to press.
pub fn press_pill(id: impl Into<ElementId>, label: impl Into<SharedString>, small: bool, cx: &App, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    let (cherry, label) = (colours(cx).cherry, label.into());
    pill(id, label.clone(), small, cx).role(Role::Button).aria_label(label).tab_index(0).cursor_pointer().focus_visible(move |s| s.border_color(cherry)).on_click(f)
}

pub fn tag(text: impl Into<SharedString>, back: Hsla, ink: Hsla) -> Div {
    div().flex_none().px(px(8.)).rounded_full().bg(back).text_color(ink).text_size(px(11.)).line_height(px(20.)).child(text.into())
}

/// CSS's `color-mix(in srgb, a k%, b)`.
pub fn mix(a: impl Into<Rgba>, k: f32, b: impl Into<Rgba>) -> Hsla {
    let (a, b) = (a.into(), b.into());
    let m = |a: f32, b: f32| a * k + b * (1. - k);
    Rgba { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: 1. }.into()
}
pub fn yellow(c: &Colours) -> Hsla {
    mix(parallax::gpui::rgb(0xf6c945), 0.32, c.card)
}
pub fn pink(c: &Colours) -> Hsla {
    mix(c.cherry, 0.16, c.card)
}

/// Quieter, smaller words.
pub fn meta(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_size(px(12.5)).line_height(px(18.75)).text_color(colours(cx).muted).child(text.into())
}
pub fn error(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_color(colours(cx).bad).child(text.into())
}
pub fn h2(text: impl Into<SharedString>) -> Div {
    div().text_size(px(15.)).line_height(px(22.5)).font_weight(FontWeight::SEMIBOLD).child(text.into())
}
pub fn h3(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_size(px(12.)).line_height(px(18.)).font_weight(FontWeight::SEMIBOLD).text_color(colours(cx).muted).child(text.into())
}
pub fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(8.))
}
/// The dashed line between parts of a card.
pub fn ruled(cx: &App) -> Div {
    div().pt(px(8.)).border_t_1().border_dashed().border_color(colours(cx).line)
}

/// A line of text in several styles.
pub fn rich(parts: Vec<(String, HighlightStyle)>) -> StyledText {
    let mut all = String::new();
    let mut styles = vec![];
    for (t, style) in parts {
        let from = all.len();
        all.push_str(&t);
        styles.push((from..all.len(), style));
    }
    StyledText::new(all).with_highlights(styles)
}
pub fn ink(colour: Hsla) -> HighlightStyle {
    HighlightStyle { color: Some(colour), ..Default::default() }
}
pub fn bold(style: HighlightStyle) -> HighlightStyle {
    HighlightStyle { font_weight: Some(FontWeight::SEMIBOLD), ..style }
}
pub fn struck(colour: Hsla) -> HighlightStyle {
    HighlightStyle { strikethrough: Some(StrikethroughStyle { thickness: px(1.), color: Some(colour) }), ..ink(colour) }
}
#[allow(dead_code)]
pub fn underlined(colour: Hsla) -> HighlightStyle {
    HighlightStyle { underline: Some(UnderlineStyle { thickness: px(1.), color: Some(colour), wavy: false }), ..ink(colour) }
}
/// A word you missed.
pub fn missed(c: &Colours) -> HighlightStyle {
    HighlightStyle { background_color: Some(pink(c)), ..bold(ink(c.bad)) }
}

/// Real videos of Canadian speakers saying the word, in your browser.
pub fn youglish(id: impl Into<ElementId>, word: &str, cx: &App) -> Stateful<Div> {
    let c = *colours(cx);
    let word = word.to_owned();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(SharedString::from(format!("Hear “{word}” on YouGlish, in your web browser")))
        .tab_index(0)
        .flex_none()
        .px(px(8.))
        .py(px(1.))
        .border_1()
        .border_color(c.line)
        .rounded_full()
        .bg(c.card)
        .text_color(c.muted)
        .text_size(px(12.))
        .line_height(px(18.))
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(|s| s.bg(c.tint).text_color(c.text))
        .focus_visible(|s| s.border_color(c.cherry))
        .tooltip(tip("Hear it in real videos of Canadian English speakers on YouGlish. Opens your web browser."))
        .child("YouGlish ↗")
        .on_click(move |_, _, _| go("words_youglish", json!({ "word": word })))
}

/// A picker on a frame of card.
pub fn picker(id: &'static str, label: &'static str, state: &Entity<SelectState>, text: f32, cx: &App) -> Div {
    let bare = |s: parallax::widgets::StateStyle| s.border_0().bg(parallax::gpui::transparent_black()).shadow(vec![]).px(px(4.)).py(px(0.)).min_h(px(0.)).h(px(if text > 13. { 26. } else { 21. }));
    boxed('s', cx).flex().flex_col().justify_center().h(px(if text > 13. { 31. } else { 26. })).px(px(6.)).pb(px(3.)).child(Select::new(id, state).label(label).part(SelectPart::Trigger, bare).part(SelectPart::Value, move |s| s.text_size(px(text))))
}

/// Mochi's face for this window: `MochiPortrait.tsx`.
pub struct Portrait {
    art: Art,
    clock: FpsClock,
    size: f32,
}

impl Portrait {
    pub fn new(pose: &str, size: f32, cx: &mut Context<Self>) -> Self {
        let sheet = Sheet::read(&[include_str!("../../../src/MochiPortrait.css")], reduced_motion(cx));
        let art = Art::new(Scene::new(crate::pet::art(&format!("portrait/{pose}")), &sheet, &[], Vars::new()));
        Self { art, clock: FpsClock::new(), size }
    }
}

impl Render for Portrait {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.clock.set(if self.art.moving() { 12 } else { 0 }, cx);
        self.art.element((0., 0.), self.size / 120.).w(px(self.size)).h(px(self.size * 0.86)).flex_none()
    }
}
