//! Pastel Cake's bigger controls: the cherry slider, the picker, the toast and
//! the sprinkles (`ui.tsx`, `sprinkles.ts`).
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use parallax::gpui::{App, Bounds, Context, DispatchPhase, Div, Entity, EventEmitter, FontWeight, Hsla, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, Rgba, ScrollHandle, SharedString, Styled, Window, accesskit::Role, canvas, div, prelude::*, px, relative, transparent_black};
use parallax::widgets::{Scrollbar, ScrollbarMode, ScrollbarPart, SelectPart};
use parallax::widgets::select::{Select, SelectState};

use super::{Skin, colours, fill, is_dark, pop_in};
use crate::art::{Art, Scene, Sheet, Vars};

/// A cherry, whole and still: `cherry` or `cherry/big`.
fn cherry(name: &'static str, scale: f32, cx: &App) -> impl IntoElement + Styled + use<> {
    thread_local!(static MADE: RefCell<HashMap<(&'static str, bool), Rc<Art>>> = RefCell::default());
    let c = *colours(cx);
    let art = MADE.with(|m| {
        m.borrow_mut()
            .entry((name, is_dark(cx)))
            .or_insert_with(|| {
                let mut markup = crate::pet::art(name).to_owned();
                for (var, colour) in [("--ink", c.ink), ("--stem", c.stem), ("--cherry", c.cherry)] {
                    markup = markup.replace(&format!("var({var})"), &css(colour));
                }
                Rc::new(Art::new(Scene::new(&markup, &Sheet::read(&[], true), &[], Vars::new())))
            })
            .clone()
    });
    art.element((0., 0.), scale)
}

fn css(c: Hsla) -> String {
    let c = Rgba::from(c);
    let byte = |v: f32| (v * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b))
}

pub enum SliderEvent {
    /// It moved.
    Change(f32),
    /// Let go: time to save.
    Done(f32),
}

/// A baked track with a cherry to drag. Past its ends the cherry pulls back.
pub struct Slider {
    id: &'static str,
    label: &'static str,
    value: f32,
    min: f32,
    max: f32,
    step: f32,
    format: fn(f32) -> String,
    drag: bool,
    /// Where the cherry is, 0 to 1, and how far past an end it's pulled.
    at: f32,
    offset: f32,
    track: Rc<Cell<Bounds<Pixels>>>,
}
impl EventEmitter<SliderEvent> for Slider {}

impl Slider {
    pub fn new(id: &'static str, label: &'static str, value: f32, (min, max, step): (f32, f32, f32), format: fn(f32) -> String) -> Self {
        Self { id, label, value, min, max, step, format, drag: false, at: 0., offset: 0., track: Rc::default() }
    }

    /// The setting changed somewhere else.
    pub fn show(&mut self, value: f32, cx: &mut Context<Self>) {
        if !self.drag && self.value != value {
            self.value = value;
            cx.notify();
        }
    }

    fn snap(&self, at: f32) -> f32 {
        (self.min + (at * (self.max - self.min) / self.step).round() * self.step).clamp(self.min, self.max)
    }

    fn drag_to(&mut self, x: f32, cx: &mut Context<Self>) {
        let b = self.track.get();
        let wide = f32::from(b.size.width).max(1.);
        let x = x - f32::from(b.origin.x);
        let past = if x < 0. { x } else { (x - wide).max(0.) };
        // Pulled past an end, it follows less and less.
        self.offset = past.signum() * (1. - 1. / (past.abs() * 0.55 / 24. + 1.)) * 24.;
        self.at = (x / wide).clamp(0., 1.);
        let value = self.snap(self.at);
        if value != self.value {
            self.value = value;
            cx.emit(SliderEvent::Change(value));
        }
        cx.notify();
    }

    fn drop_it(&mut self, cx: &mut Context<Self>) {
        self.drag = false;
        cx.emit(SliderEvent::Done(self.value));
        cx.notify();
    }

    fn key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let to = match e.keystroke.key.as_str() {
            "right" | "up" => self.value + self.step,
            "left" | "down" => self.value - self.step,
            "pageup" => self.value + self.step * 4.,
            "pagedown" => self.value - self.step * 4.,
            "home" => self.min,
            "end" => self.max,
            _ => return,
        };
        cx.stop_propagation();
        self.value = self.snap((to - self.min) / (self.max - self.min));
        cx.emit(SliderEvent::Change(self.value));
        cx.emit(SliderEvent::Done(self.value));
        cx.notify();
    }
}

impl Render for Slider {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.drag {
            self.at = (self.value - self.min) / (self.max - self.min);
            if self.offset.abs() > 0.2 && !cx.reduce_motion() {
                self.offset *= 0.78;
                window.request_animation_frame();
            } else {
                self.offset = 0.;
            }
        }
        let c = *colours(cx);
        let wide = f32::from(self.track.get().size.width).max(1.);
        let skin = |colour| Skin::new("track", colour).depth(3.).radius(8.).line(2.1);
        let said = SharedString::from((self.format)(self.value));
        let (track, me) = (self.track.clone(), cx.weak_entity());
        // Followed all over the window while it's held.
        let follow = canvas(
            move |b, _, _| track.set(b),
            move |_, (), window, _| {
                let moved = me.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ = moved.update(cx, |s, cx| if s.drag { s.drag_to(e.position.x.into(), cx) });
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ = me.update(cx, |s, cx| if s.drag { s.drop_it(cx) });
                    }
                });
            },
        );
        let knob = cherry("cherry/big", 32. / 44., cx).absolute().top(px(-3.)).left(relative(self.at)).ml(px(self.offset - 16.)).w(px(32.)).h(px(41.));
        div()
            .flex()
            .items_center()
            .gap(px(18.))
            .px(px(4.))
            .child(div().w(px(84.)).flex_none().text_size(px(14.5)).child(self.label))
            .child(
                div()
                    .id(self.id)
                    .role(Role::Slider)
                    .aria_label(self.label)
                    .aria_value(said.clone())
                    .aria_numeric_value(self.value.into())
                    .aria_numeric_value_step(self.step.into())
                    .tab_index(0)
                    .rounded(px(12.))
                    .border_2()
                    .border_color(transparent_black())
                    .focus_visible(|s| s.border_color(c.cherry))
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h(px(46.))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(|s, e: &MouseDownEvent, _, cx| {
                        s.drag = true;
                        s.drag_to(e.position.x.into(), cx);
                    }))
                    .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| s.key(e, cx)))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(14.))
                            .h(px(14.))
                            .child(skin(c.sponge).layer())
                            .child(skin(c.sweet).part(self.at + self.offset / wide).layer())
                            .child(follow.absolute().size_full()),
                    )
                    .child(knob),
            )
            .child(div().w(px(72.)).flex_none().text_right().text_size(px(13.)).text_color(c.muted).whitespace_nowrap().child(said))
    }
}

/// Pick one of many, on a fondant face.
pub fn picker(id: &'static str, label: &'static str, state: &Entity<SelectState>, cx: &App) -> Div {
    let c = *colours(cx);
    div().relative().flex_1().min_w_0().h(px(33.)).child(Skin::new(id, c.card).depth(3.).radius(11.).line(2.1).layer()).child(
        Select::new(id, state)
            .label(label)
            .w_full()
            .part(SelectPart::Trigger, |s| s.border_0().bg(transparent_black()).rounded(px(11.)).min_h(px(0.)).h(px(30.)).pl(px(12.)).pr(px(11.)))
            .part(SelectPart::Value, |s| s.text_size(px(13.5)).font_weight(FontWeight::MEDIUM))
            .part(SelectPart::Option, |s| s.text_size(px(13.5)))
            .part(SelectPart::Surface, move |s| s.bg(c.card).border_2().border_color(c.ink).rounded(px(12.))),
    )
}

/// Comes up from below and says one thing. Take it away when it's been read.
pub fn toast(text: SharedString, cx: &App) -> Div {
    let c = colours(cx);
    let said = div()
        .relative()
        .pb(px(5.))
        .child(Skin::new("toast", c.frost).depth(5.).layer())
        .child(
            div()
                .relative()
                .px(px(16.))
                .py(px(10.))
                .flex()
                .items_center()
                .gap(px(10.))
                .text_size(px(13.5))
                .line_height(px(18.))
                .text_color(c.on_frost)
                .child(cherry("cherry", 18. / 24., cx).flex_none().w(px(18.)).h(px(18.)))
                .child(div().min_w_0().child(text.clone())),
        );
    div().absolute().left_0().right_0().bottom(px(18.)).px(px(16.)).flex().justify_center().child(pop_in(text, 24., 240, said, cx))
}

struct Bit {
    born: Instant,
    at: (f32, f32),
    speed: (f32, f32),
    turn: f32,
    spin: f32,
    secs: f32,
    hue: usize,
}

/// Sprinkles that fly in arcs and fall.
#[derive(Default)]
pub struct Sprinkles(Vec<Bit>);

impl Sprinkles {
    /// Shakes `n` out of a point in the window.
    pub fn shake(&mut self, at: Point<Pixels>, n: usize, cx: &App) {
        if cx.reduce_motion() {
            return;
        }
        let r = rand::random::<f32>;
        self.0.extend((0..n).map(|hue| {
            let a = -std::f32::consts::FRAC_PI_2 + (r() - 0.5) * 2.4;
            let v = 260. + r() * 260.;
            Bit { born: Instant::now(), at: (at.x.into(), at.y.into()), speed: (a.cos() * v, a.sin() * v), turn: r() * 6.3, spin: (r() - 0.5) * 15.7, secs: 0.75 + r() * 0.35, hue }
        }));
    }

    /// To lie over everything else in the window.
    pub fn layer(&mut self, window: &Window, cx: &App) -> Option<impl IntoElement + use<>> {
        self.0.retain(|b| b.born.elapsed().as_secs_f32() < b.secs);
        if self.0.is_empty() {
            return None;
        }
        window.request_animation_frame();
        let c = *colours(cx);
        let hues = [c.frost, c.cherry, c.stem, parallax::gpui::rgb(0xF6D24A).into(), parallax::gpui::rgb(0x8EC9F0).into(), c.cream];
        let bits: Vec<_> = self
            .0
            .iter()
            .map(|b| {
                let t = b.born.elapsed().as_secs_f32();
                let at = (b.at.0 + b.speed.0 * t, b.at.1 + b.speed.1 * t + 700. * t * t);
                (at, b.turn + b.spin * t, hues[b.hue % hues.len()], (1. - (t / b.secs - 0.7) / 0.3).min(1.))
            })
            .collect();
        let paint = move |_, (), window: &mut Window, _: &mut App| {
            for &((x, y), turn, hue, seen) in &bits {
                let (sin, cos) = turn.sin_cos();
                // A little capsule, `out` bigger all round.
                let shape = |out: f32| {
                    (0..16)
                        .map(|i| {
                            let a = i as f32 / 16. * std::f32::consts::TAU;
                            let p = (a.cos() * (2. + out) + 3. * a.cos().signum(), a.sin() * (2. + out));
                            (x + p.0 * cos - p.1 * sin, y + p.0 * sin + p.1 * cos)
                        })
                        .collect::<Vec<_>>()
                };
                fill(window, &[shape(1.4)], Hsla { a: seen, ..c.ink });
                fill(window, &[shape(0.)], Hsla { a: seen, ..hue });
            }
        };
        Some(canvas(|_, _, _| (), paint).absolute().left_0().top_0().size_full())
    }
}

/// Content that scrolls, with a bar whenever there's more of it than fits.
pub fn scroller(id: &'static str, scroll: &ScrollHandle, content: Div) -> Div {
    // For developers: MOCHI_SCROLL=300 opens every window scrolled that far.
    if let Some(far) = std::env::var("MOCHI_SCROLL").ok().and_then(|v| v.parse::<f32>().ok())
        && scroll.offset().y == px(0.)
    {
        scroll.set_offset(parallax::gpui::point(px(0.), px(-far).max(-scroll.max_offset().y)));
    }
    let area = div().id(id).size_full().overflow_y_scroll().track_scroll(scroll).child(content);
    // How much there is to scroll is only known once it's laid out: drawn again if that changed.
    let (now, drawn) = (scroll.clone(), scroll.max_offset());
    let check = canvas(
        move |_, window, _| {
            if now.max_offset() != drawn {
                window.on_next_frame(|window, _| window.refresh());
            }
        },
        |_, _, _, _| {},
    );
    let bar = Scrollbar::new((id, 1usize), scroll).mode(ScrollbarMode::Always).part(ScrollbarPart::Track, |s| s.bg(transparent_black()).border_0());
    div().relative().flex_1().min_w_0().min_h_0().child(area).child(check.absolute().size_0()).child(bar)
}
