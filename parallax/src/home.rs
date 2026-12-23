//! Mochi's own window: `App.tsx`.
use std::cell::Cell;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use parallax::gpui::{App, Context, IntoElement, MouseButton, Render, Window, div, prelude::*, px};
use serde_json::{Value, json};
use tauri::ui::{invoke, listen};

use crate::art::{Art, FpsClock, Scene, Sheet, reduced_motion};
use crate::pet::{Look, RESTING, Turn, Turning};

/// The web app's own rules, for looks and motion alike.
pub fn sheet(still: bool) -> &'static Sheet {
    static MOVING: OnceLock<Sheet> = OnceLock::new();
    static STILL: OnceLock<Sheet> = OnceLock::new();
    (if still { &STILL } else { &MOVING }).get_or_init(|| {
        Sheet::read(
            &[
                include_str!("../../src/App.css"),
                include_str!("../../src/HeldItem.css"),
                include_str!("../../src/Strawberry.css"),
                include_str!("../../src/Moments.css"),
                include_str!("../../src/Icons.css"),
            ],
            still,
        )
    })
}

/// Quick moments that need more frames than Mochi's usual sleepy pace.
const LIVELY: [&str; 22] = [
    "drag", "fall", "jump", "loved", "dizzy", "chase", "kick", "zoomies", "spin", "roll", "sneeze", "stretch", "hide", "peekaboo", "cake", "bubblegum", "juggle", "hula", "tea", "plane", "headstand", "float",
];

pub struct Stage {
    look: Look,
    /// What's drawn now.
    drawn: Option<(Look, Turn)>,
    turning: Turning,
    art: Art,
    clock: FpsClock,
    size: f32,
    hover: bool,
    reported: Rc<Cell<[f32; 4]>>,
}

fn go(name: &str, args: Value) {
    drop(invoke(name, args));
}

impl Stage {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let me = cx.weak_entity();
        // Hears an event for as long as the window is there.
        let on = |event: &'static str, f: fn(&mut Self, &Value, &mut Context<Self>)| {
            let me = me.clone();
            listen("main", event, move |v, cx: &mut App| {
                me.update(cx, |s, cx| {
                    f(s, v, cx);
                    cx.notify();
                })
                .is_ok()
            });
        };
        on("pet-state", |s, v, _| s.look.state(v));
        on("pet-hover", |s, v, _| s.hover = v.as_bool().unwrap_or(false));
        on("pet-gaze", |s, v, _| s.look.gaze = (v[0].as_f64().unwrap_or(0.) as f32, v[1].as_f64().unwrap_or(0.) as f32));
        on("pet-word", |s, v, _| s.look.word = v["text"].as_str().map(|t| (t.into(), v["zh"].as_str().unwrap_or("").into())));
        on("outfit", |s, v, _| s.look.outfit = v.as_str().map(String::from));
        on("adventure-changed", Self::gear);
        on("settings-changed", |s, v, _| s.set_size(v));
        on("wake-state", |s, v, _| s.look.listening = v["on"] == true && v["listening"] == true);
        on("wake-word", |s, _, cx| {
            s.look.heard = true;
            cx.spawn(async move |me, cx| {
                cx.background_executor().timer(Duration::from_millis(700)).await;
                let _ = me.update(cx, |s, cx| {
                    s.look.heard = false;
                    cx.notify();
                });
            })
            .detach();
        });
        go("pet_ready", json!({}));
        let ask = |name: &'static str, f: fn(&mut Self, &Value, &mut Context<Self>), cx: &mut Context<Self>| {
            let answer = invoke(name, json!({}));
            cx.spawn(async move |me, cx| {
                if let Ok(v) = answer.await {
                    let _ = me.update(cx, |s, cx| {
                        f(s, &v, cx);
                        cx.notify();
                    });
                }
            })
            .detach();
        };
        ask("settings_get", |s, v, _| s.set_size(v), cx);
        ask("weather_outfit", |s, v, _| s.look.outfit = v.as_str().map(String::from), cx);
        ask("adventure_view", Self::gear, cx);
        ask("wake_state", |s, v, _| s.look.listening = v["on"] == true && v["listening"] == true, cx);
        Self {
            look: Look::default(),
            drawn: None,
            turning: Turning::new(),
            art: Art::new(Scene { items: vec![], endless: false, ends: 0. }),
            clock: FpsClock::new(),
            size: 1.,
            hover: false,
            reported: Rc::default(),
        }
    }

    fn gear(&mut self, v: &Value, _: &mut Context<Self>) {
        self.look.weapon = v["weapon"].as_str().map(String::from);
        self.look.hat = v["hat"].as_str().map(String::from);
        self.look.badge = v["badge"] == true;
    }

    fn set_size(&mut self, settings: &Value) {
        self.size = match settings["pet_size"].as_str() {
            Some("small") => 0.8,
            Some("large") => 1.25,
            _ => 1.,
        };
    }
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let still = reduced_motion(cx);
        let (turn, turning) = self.turning.at(&self.look.anim, self.look.facing, still);
        let turn = if self.look.anim == "away" { RESTING } else { turn };
        if self.drawn.as_ref() != Some(&(self.look.clone(), turn)) {
            let classes = self.look.classes();
            self.art.show(Scene::new(&self.look.markup(turn), sheet(still), &["stage", "hitbox", &classes], self.look.vars()));
            self.drawn = Some((self.look.clone(), turn));
        }
        let anim = self.look.anim.as_str();
        let fps = if turning || LIVELY.contains(&anim) || self.hover {
            30
        } else if matches!(anim, "sleep" | "away" | "tucked") {
            6
        } else if matches!(anim, "idle" | "sit") {
            10
        } else {
            15
        };
        self.clock.set(if turning || self.art.moving() { fps } else { 0 }, cx);

        let view = window.viewport_size();
        let (w, h) = (120. * self.size, 100. * self.size);
        let (x, y) = ((f32::from(view.width) - w) / 2., f32::from(view.height) - h);
        if self.reported.replace([x, y, w, h]) != [x, y, w, h] {
            go("set_hit_regions", json!({ "regions": [{ "x": x, "y": y, "w": w, "h": h }] }));
        }
        div().size_full().relative().child(self.art.element((x, y), self.size).absolute().size_full()).child(
            div()
                .id("mochi")
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(w))
                .h(px(h))
                .cursor_grab()
                .on_mouse_down(MouseButton::Left, |_, _, _| go("pointer_down", json!({})))
                .on_mouse_up(MouseButton::Left, |_, _, _| go("pointer_up", json!({})))
                .on_mouse_up_out(MouseButton::Left, |_, _, _| go("pointer_up", json!({}))),
        )
    }
}
