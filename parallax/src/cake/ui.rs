//! Pastel Cake's controls: `ui.tsx`.
use std::time::Duration;

use parallax::gpui::{Animation, AnimationExt as _, AnyElement, AnyView, App, BoxShadow, Context, Div, ElementId, Entity, FontWeight, Hsla, IntoElement, Render, SharedString, Stateful, Window, accesskit::Role, div, prelude::*, px, transparent_black};
use parallax::widgets::text_field::{Chord, TextField, TextFieldPart};
use parallax::widgets::{State, StateStyle};

use super::{Face, Skin, colours};

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Cherry,
    Sponge,
    Sweet,
    Card,
    Frost,
    Good,
}

/// A tone's fill, and the colour of the words on it.
pub fn tone(t: Tone, cx: &App) -> (Hsla, Hsla) {
    let c = colours(cx);
    match t {
        Tone::Good => (c.good_fill, c.text),
        Tone::Cherry => (c.cherry, c.on_cherry),
        Tone::Sponge => (c.sponge, c.text),
        Tone::Sweet => (c.sweet, c.on_sweet),
        Tone::Card => (c.card, c.text),
        Tone::Frost => (c.frost, c.on_frost),
    }
}

/// A surface that sinks when it's pressed, and lifts a little under the
/// pointer. `body` holds what's on it.
fn press(id: ElementId, label: SharedString, skin: Skin, body: Div) -> Stateful<Div> {
    let group: SharedString = format!("press-{id}").into();
    let down = skin.depth * 0.7;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .tab_index(0)
        .group(group.clone())
        .relative()
        .flex_none()
        .pb(px(skin.depth))
        .cursor_pointer()
        .child(skin.face(Face::Base))
        .child(
            div()
                .id("top")
                .absolute()
                .left_0()
                .top_0()
                .size_full()
                .group_hover(group.clone(), |s| s.top(px(-1.5)))
                .group_active(group.clone(), move |s| s.top(px(down)))
                .child(skin.face(Face::Top)),
        )
        .child(
            body.id("body")
                .relative()
                .group_hover(group.clone(), |s| s.top(px(-1.5)))
                .group_active(group, move |s| s.top(px(down))),
        )
}

/// A button with words on it.
pub fn button(id: &'static str, t: Tone, small: bool, label: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let (fill, ink) = tone(t, cx);
    let label = label.into();
    let skin = Skin::new(id, fill).depth(if small { 3. } else { 4. }).radius(if small { 10. } else { 13. }).line(if small { 2. } else { 2.4 });
    let body = div()
        .h(px(if small { 27. } else { 34. }))
        .px(px(if small { 12. } else { 16. }))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .text_size(px(if small { 13. } else { 14. }))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink)
        .whitespace_nowrap()
        .child(label.clone());
    press(id.into(), label, skin, body)
}

/// The small buttons on bubbles, with whatever you put on them.
pub fn chip(id: impl Into<ElementId>, t: Tone, label: impl Into<SharedString>, content: impl IntoElement, high: f32, cx: &App) -> Stateful<Div> {
    let (fill, ink) = tone(t, cx);
    let skin = Skin::piped('b', fill);
    let body = div()
        .min_h(px(high - 3.))
        .px(px(11.))
        .py(px(1.))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.5))
        .line_height(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink)
        .child(content);
    press(id.into(), label.into(), skin, body)
}

/// A baked bar: how far along, or how full.
pub fn meter(seed: &'static str, label: &'static str, value: f32, cx: &App) -> impl IntoElement + Styled + use<> {
    let c = colours(cx);
    let skin = |fill| Skin::new(seed, fill).depth(3.).radius(8.).line(2.1);
    div().id(seed).role(Role::ProgressIndicator).aria_label(label).relative().h(px(14.)).child(skin(c.sponge).layer()).child(skin(c.sweet).part(value.clamp(0., 1.)).layer())
}

/// Pick one of a few, on a tray.
pub fn tabs(seed: &'static str, label: &'static str, items: &[(SharedString, SharedString)], value: &str, cx: &App, pick: impl Fn(&str, &mut Window, &mut App) + Clone + 'static) -> Stateful<Div> {
    let c = colours(cx);
    let at = items.iter().position(|i| i.0 == value).unwrap_or(0);
    let mut row = div().relative().flex().p(px(4.));
    for (i, (key, name)) in items.iter().enumerate() {
        let (key, pick) = (key.clone(), pick.clone());
        let mut tab = div()
            .id((seed, i))
            .role(Role::RadioButton)
            .aria_label(name.clone())
            .tab_index(0)
            .relative()
            .flex_1()
            .h(px(30.))
            .px(px(6.))
            .border_2()
            .border_color(transparent_black())
            .rounded(px(10.))
            .focus_visible(|s| s.border_color(c.cherry))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(13.5))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .cursor_pointer()
            .on_click(move |_, window, cx| pick(&key, window, cx));
        if i == at {
            tab = tab.child(Skin::new(seed, c.sweet).depth(0.).radius(10.).line(2.).layer().size_auto().left(px(-2.)).right(px(-2.)).top(px(-2.)).bottom(px(-2.))).font_weight(FontWeight::SEMIBOLD).text_color(c.on_sweet);
        } else {
            tab = tab.text_color(c.text);
        }
        row = row.child(tab.child(div().relative().child(name.clone())));
    }
    div().id(seed).role(Role::RadioGroup).aria_label(label).relative().pb(px(4.)).child(Skin::new(seed, c.sponge).depth(4.).layer()).child(row)
}

struct Tip(SharedString);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colours(cx);
        div().px(px(8.)).py(px(3.)).rounded(px(8.)).bg(c.text).text_color(c.bg).font_family(super::FONT).text_size(px(12.)).child(self.0.clone())
    }
}

/// A few words about a thing, when the pointer rests on it.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}

/// Pops up from `from` below its place, as menus and bubbles do.
pub fn pop_in(id: impl Into<ElementId>, from: f32, ms: u64, el: Div, cx: &App) -> AnyElement {
    if cx.reduce_motion() {
        return el.into_any_element();
    }
    el.relative()
        .with_animation(id, Animation::new(Duration::from_millis(ms)).with_easing(|t| 1. - (1. - t).powi(4)), move |el, k| el.opacity(k).top(px(from * (1. - k))))
        .into_any_element()
}

/// A switch: its name and a note on the left, the switch on the right.
pub fn toggle_row(id: &'static str, on: bool, label: impl Into<SharedString>, note: Option<SharedString>, disabled: bool, sub: bool, cx: &App, change: impl Fn(bool, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    toggle_row_with(id, on, label, None, note, disabled, sub, cx, change)
}

/// The same, with a word or two in small type after its name.
#[allow(clippy::too_many_arguments)]
pub fn toggle_row_with(id: &'static str, on: bool, label: impl Into<SharedString>, extra: Option<SharedString>, note: Option<SharedString>, disabled: bool, sub: bool, cx: &App, change: impl Fn(bool, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    let c = colours(cx);
    let label = label.into();
    let skin = |fill| Skin::new("tg", fill).depth(3.).radius(14.).line(2.1);
    let knob = div().relative().w(px(19.)).h(px(19.)).child(Skin::new("knob", c.cream).depth(2.).radius(10.).line(2.).layer());
    let switch = div()
        .relative()
        .flex_none()
        .w(px(50.))
        .h(px(28.))
        .child(skin(if on { c.sweet } else { c.sponge }).layer())
        .child(knob.absolute().top(px(3.)).left(px(if on { 27. } else { 4. })));
    let row = div()
        .id(id)
        .role(Role::Switch)
        .aria_label(label.clone())
        .aria_toggled(on.into())
        .flex()
        .items_center()
        .gap(px(16.))
        .w_full()
        .py(px(8.))
        .pr(px(2.))
        .pl(px(if sub { 22. } else { 2. }))
        .border_2()
        .border_color(transparent_black())
        .rounded(px(12.))
        .focus_visible(|s| s.border_color(c.cherry))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(div().text_size(px(14.5)).line_height(px(19.6)).font_weight(FontWeight::MEDIUM).when(disabled, |s| s.opacity(0.5)).flex().flex_wrap().items_baseline().gap_x(px(5.)).child(label).children(extra.map(|e| div().text_size(px(12.5)).font_weight(FontWeight::NORMAL).text_color(c.muted).child(e))))
                .when_some(note, |s, n| s.child(div().text_size(px(12.5)).line_height(px(17.5)).text_color(c.muted).child(n))),
        )
        .child(switch.when(disabled, |s| s.opacity(0.5)));
    if disabled { row } else { row.tab_index(0).cursor_pointer().on_click(move |_, window, cx| change(!on, window, cx)) }
}

/// A single-line text field with no box of its own, to lie on a piped frame.
pub fn field(id: &'static str, hint: impl Into<SharedString>, cx: &mut Context<TextField>) -> TextField {
    let bare = |s: StateStyle| s.border_0().bg(transparent_black()).rounded(px(0.)).px(px(0.)).py(px(0.)).min_h(px(0.)).h(px(24.));
    TextField::new(id, cx)
        .placeholder(hint)
        .part(TextFieldPart::Field, bare)
        .part_state(TextFieldPart::Field, State::Focused, |s| s.border_0())
        .part(TextFieldPart::Input, |s| s.text_size(px(13.5)))
}

/// A frame for a text field.
pub fn field_box(field: &Entity<TextField>, high: f32, cx: &App) -> Div {
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .h(px(high))
        .px(px(12.))
        .pb(px(3.))
        .flex()
        .items_center()
        .child(Skin::piped('s', colours(cx).card).layer())
        .child(div().relative().flex_1().min_w_0().child(field.clone()))
}

/// A piped button of any size, with whatever you put on it: `pad` is its
/// padding across and down, `text` the size of its words.
pub fn plain(id: impl Into<ElementId>, t: Tone, label: impl Into<SharedString>, content: impl IntoElement, pad: (f32, f32), text: f32, cx: &App) -> Stateful<Div> {
    let (fill, ink) = tone(t, cx);
    plain_on(id, fill, ink, label, content, pad, text, cx)
}

/// The same, in any colour.
#[allow(clippy::too_many_arguments)]
pub fn plain_on(id: impl Into<ElementId>, fill: Hsla, ink: Hsla, label: impl Into<SharedString>, content: impl IntoElement, pad: (f32, f32), text: f32, cx: &App) -> Stateful<Div> {
    let body = div()
        .px(px(pad.0))
        .pt(px(pad.1))
        .pb(px((pad.1 - 3.).max(0.)))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.))
        .text_size(px(text))
        .line_height(px(text * 1.5))
        .text_color(ink)
        .child(content);
    let ring = BoxShadow { color: colours(cx).cherry, offset: Default::default(), blur_radius: px(0.), spread_radius: px(2.), inset: false };
    press(id.into(), label.into(), Skin::piped('b', fill), body).rounded(px(11.)).focus_visible(move |s| s.shadow(vec![ring]))
}

/// A piped button of any size: `size` of the words, space beside them, and how tall it is.
pub fn sized_chip(id: impl Into<ElementId>, t: Tone, label: impl Into<SharedString>, (size, pad, high): (f32, f32, f32), cx: &App) -> Stateful<Div> {
    let (fill, ink) = tone(t, cx);
    let label = label.into();
    let weight = if t == Tone::Cherry { FontWeight::SEMIBOLD } else { FontWeight::NORMAL };
    let body = div().h(px(high - 3.)).px(px(pad)).flex().items_center().justify_center().text_size(px(size)).font_weight(weight).text_color(ink).whitespace_nowrap().child(label.clone());
    press(id.into(), label, Skin::piped('b', fill), body).focus_visible(ring(cx))
}

/// The outline of whatever the keyboard is on: `.focus_visible(ring(cx))`.
pub fn ring(cx: &App) -> impl Fn(parallax::gpui::StyleRefinement) -> parallax::gpui::StyleRefinement + 'static + use<> {
    let c = *colours(cx);
    let round = |color, spread_radius| parallax::gpui::BoxShadow { color, offset: parallax::gpui::point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(spread_radius), inset: false };
    move |s| s.rounded(px(10.)).shadow(vec![round(c.cherry, 4.5), round(c.card, 2.)])
}

/// A text area with no box of its own, from `rows` lines up; `submit` sends it.
pub fn area(id: &'static str, hint: impl Into<SharedString>, rows: usize, submit: Chord, text: f32, cx: &mut Context<TextField>) -> TextField {
    TextField::new(id, cx)
        .placeholder(hint)
        .multi_line(rows, None, Some(submit))
        .part(TextFieldPart::Field, |s| s.border_0().bg(transparent_black()).rounded(px(0.)).px(px(0.)).py(px(0.)).min_h(px(0.)))
        .part_state(TextFieldPart::Field, State::Focused, |s| s.border_0())
        .part(TextFieldPart::Input, move |s| s.text_size(px(text)))
}
