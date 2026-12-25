//! Mochi's own window: `App.tsx`.
mod chat;
mod menu;
mod notice;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use parallax::gpui::{Animation, AnimationExt as _, App, Bounds, Context, Entity, FocusHandle, FontWeight, IntoElement, MouseButton, Pixels, Render, ScrollHandle, Task, Window, canvas, div, prelude::*, px, rgb};
use serde_json::{Value, json};
use tauri::ui::{invoke, listen};

use crate::art::{Art, FpsClock, Scene, Sheet, reduced_motion};
use crate::cake::{self, FONT, baking_cake, colours};
use crate::voice::Speaker;
use crate::pet::{Look, RESTING, Turn, Turning};
use chat::Chat;
use menu::{Focus, Status};
use notice::Notice;

/// The web app's own rules, for looks and motion alike.
pub fn sheet(still: bool) -> &'static Sheet {
    static MOVING: OnceLock<Sheet> = OnceLock::new();
    static STILL: OnceLock<Sheet> = OnceLock::new();
    (if still { &STILL } else { &MOVING }).get_or_init(|| {
        Sheet::read(
            &[
                include_str!("../../../src/App.css"),
                include_str!("../../../src/HeldItem.css"),
                include_str!("../../../src/Strawberry.css"),
                include_str!("../../../src/Moments.css"),
                include_str!("../../../src/Icons.css"),
            ],
            still,
        )
    })
}

/// Quick moments that need more frames than Mochi's usual sleepy pace.
const LIVELY: [&str; 22] = [
    "drag", "fall", "jump", "loved", "dizzy", "chase", "kick", "zoomies", "spin", "roll", "sneeze", "stretch", "hide", "peekaboo", "cake", "bubblegum", "juggle", "hula", "tea", "plane", "headstand", "float",
];

/// Rest the cursor this long on Mochi to show the tray; it hides this long after you leave.
const BAR_SHOW: Duration = Duration::from_millis(400);
const BAR_HIDE: Duration = Duration::from_millis(600);
/// Times the tray and bubbles wait for.
const MENU_CLOSE: Duration = Duration::from_millis(2500);

/// Seconds since 1970.
fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0., |d| d.as_secs_f64())
}

fn go(name: &str, args: Value) {
    drop(invoke(name, args));
}

/// Where Mochi, the tray and the panel are: clicks elsewhere pass through.
#[derive(Default)]
struct Places {
    now: Vec<Bounds<Pixels>>,
    told: Vec<Bounds<Pixels>>,
}

pub struct Stage {
    look: Look,
    /// What's drawn now.
    drawn: Option<(Look, Turn)>,
    turning: Turning,
    art: Art,
    clock: FpsClock,
    size: f32,
    /// Being dragged past this outer screen edge: let go to tuck in.
    edge: i64,
    /// Near the top of the screen: the tray and bubbles open under its feet.
    below: bool,
    hover: bool,
    /// It has the keyboard. (`App::active_window` doesn't count panels like this one.)
    active: bool,
    bar_open: bool,
    menu_open: bool,
    chat: Option<Entity<Chat>>,
    /// The chat was asked for: how. It opens at the next drawing, which has the window.
    chat_wanted: Option<String>,
    notices: Vec<Notice>,
    /// Notices that came while Mochi was tucked away.
    later: Vec<Notice>,
    focus: Option<Focus>,
    focus_minutes: i64,
    status: Option<Status>,
    can_talk: bool,
    can_look: bool,
    can_speak: bool,
    /// Reads a help notice's English.
    speaker: Speaker,
    /// "Hi Mochi": None if it's off, else whether it's paused.
    wake_paused: Option<bool>,
    playing: Option<(String, String, bool)>,
    /// What Rust was last told about the panel and the tray.
    told: ((bool, bool), bool),
    focus_handle: FocusHandle,
    scroll: ScrollHandle,
    places: Rc<RefCell<Places>>,
    /// The tray's and the menu's timers, and the clock that ticks each second.
    bar_timer: Task<()>,
    menu_timer: Task<()>,
    ticking: Option<Task<()>>,
}

type Heard = fn(&mut Stage, &Value, &mut Context<Stage>);

impl Stage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let on = |event: &'static str, f: Heard, cx: &mut Context<Self>| {
            let me = cx.weak_entity();
            listen("main", event, move |v, cx: &mut App| {
                me.update(cx, |s, cx| {
                    f(s, v, cx);
                    cx.notify();
                })
                .is_ok()
            });
        };
        let ask = |name: &'static str, f: Heard, cx: &mut Context<Self>| {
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
        on("pet-state", Self::state, cx);
        on("pet-hover", |s, v, cx| s.set_hover(v == true, cx), cx);
        on("pet-gaze", |s, v, _| s.look.gaze = (v[0].as_f64().unwrap_or(0.) as f32, v[1].as_f64().unwrap_or(0.) as f32), cx);
        on("pet-word", |s, v, _| s.look.word = v["text"].as_str().map(|t| (t.into(), v["zh"].as_str().unwrap_or("").into())), cx);
        on("open-chat", |s, _, cx| s.act("chat", cx), cx);
        on("notice", |s, v, _| s.tell(Notice::read(v)), cx);
        on(
            "wake-word",
            |s, _, cx| {
                s.look.heard = true;
                cx.spawn(async move |me, cx| {
                    cx.background_executor().timer(Duration::from_millis(700)).await;
                    let _ = me.update(cx, |s, cx| {
                        s.look.heard = false;
                        cx.notify();
                    });
                })
                .detach();
                s.act("voice", cx);
            },
            cx,
        );
        // Things that are asked for once, and heard of when they change.
        let both: [(&'static str, &'static str, Heard); 6] = [
            ("settings-changed", "settings_get", Self::settings),
            ("outfit", "weather_outfit", |s, v, _| s.look.outfit = v.as_str().map(String::from)),
            ("adventure-changed", "adventure_view", |s, v, _| {
                s.look.weapon = v["weapon"].as_str().map(String::from);
                s.look.hat = v["hat"].as_str().map(String::from);
                s.look.badge = v["badge"] == true;
            }),
            ("now-playing", "media_now", |s, v, _| {
                let t = |k: &str| v[k].as_str().unwrap_or("").to_owned();
                s.playing = v.is_object().then(|| (t("title"), t("artist"), v["playing"] == true));
            }),
            ("focus-state", "focus_state", |s, v, _| s.focus = Focus::read(v)),
            ("wake-state", "wake_state", |s, v, _| {
                s.look.listening = v["on"] == true && v["paused"] != true && v["listening"] == true;
                s.wake_paused = (v["on"] == true).then(|| v["paused"] == true);
            }),
        ];
        for (event, command, f) in both {
            on(event, f, cx);
            ask(command, f, cx);
        }
        ask("voice_status", |s, v, _| (s.can_talk, s.can_speak) = (v["listen"] == true, v["speak"] == true), cx);
        ask("platform_info", |s, v, _| s.can_look = v["look"] != false, cx);
        go("pet_ready", json!({}));
        // For developers: MOCHI_SHOW=menu, bar, notice, quiz, help or open_journal (any such command) opens it at the start.
        if let Ok(what) = std::env::var("MOCHI_SHOW") {
            Self::after(Duration::from_secs(3), cx, move |s, cx| s.show_off(&what, cx)).detach();
        }

        cx.observe_window_appearance(window, |_, _, cx| cake::follow_system(cx)).detach();
        // The menu closes when you click elsewhere.
        cx.observe_window_activation(window, |s, window, cx| {
            s.active = window.is_window_active();
            if s.menu_open && !s.active {
                s.close_menu(cx);
            }
        })
        .detach();
        Self {
            look: Look::default(),
            drawn: None,
            turning: Turning::new(),
            art: Art::new(Scene { items: vec![], endless: false, ends: 0. }),
            clock: FpsClock::new(),
            size: 1.,
            edge: 0,
            below: false,
            hover: false,
            active: false,
            bar_open: false,
            menu_open: false,
            chat: None,
            chat_wanted: None,
            notices: vec![],
            later: vec![],
            focus: None,
            focus_minutes: 25,
            status: None,
            can_talk: false,
            can_look: true,
            can_speak: false,
            speaker: Speaker::default(),
            wake_paused: None,
            playing: None,
            told: ((false, false), false),
            focus_handle: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            places: Rc::default(),
            bar_timer: Task::ready(()),
            menu_timer: Task::ready(()),
            ticking: None,
        }
    }

    fn show_off(&mut self, what: &str, cx: &mut Context<Self>) {
        let buttons = |b: &[[&str; 2]]| b.iter().map(|[a, l]| json!({ "action": a, "label": l })).collect::<Vec<_>>();
        match what {
            "menu" => self.open_menu(cx),
            "chat" => self.act("chat", cx),
            what if what.starts_with("open_") => go(what, if what == "open_learn" { json!({ "word": null }) } else { json!({}) }),
            "bar" => {
                self.playing = Some(("Clair de lune".into(), "Debussy".into(), true));
                self.bar_open = true;
            }
            "quiz" => self.tell(Notice::read(&json!({ "id": "quiz", "icon": "📚", "text": "What does “curious” mean?", "style": "quiz",
                "buttons": buttons(&[["quiz:0", "好奇的"], ["quiz:1", "安静的"], ["quiz:2", "昂贵的"], ["quiz:3", "危险的"], ["dismiss", "Later"]]) }))),
            "word" => {
                self.look.anim = "hold_word".into();
                self.look.word = Some(("serendipity".into(), "意外发现美好事物的运气".into()));
            }
            "help" => self.tell(Notice::read(&json!({ "id": "check", "icon": "✏️", "text": "Two small fixes:", "buttons": buttons(&[["dismiss", "Thanks"]]),
                "help": { "kind": "check", "text": "He go to school yesterday and forget bag.", "corrected": "He went to school yesterday and forgot his bag.",
                    "rewrite": "He went to school yesterday but forgot his bag.", "translation": "", "english": "", "mistakes": [{ "wrong": "go", "right": "went", "why": "past tense" }, { "wrong": "", "right": "his", "why": "whose bag" }] } }))),
            _ => self.tell(Notice::read(&json!({ "id": "reminder-1", "icon": "⏰", "text": "Time to call the dentist!", "buttons": buttons(&[["dismiss", "Got it"], ["snooze:1", "In 10 minutes"]]) }))),
        }
    }

    fn state(&mut self, v: &Value, _: &mut Context<Self>) {
        self.look.state(v);
        self.edge = v["edge"].as_i64().unwrap_or(0);
        self.below = v["below"] == true;
        if !self.tucked() {
            for n in std::mem::take(&mut self.later) {
                self.tell(n);
            }
        }
    }

    fn settings(&mut self, v: &Value, cx: &mut Context<Self>) {
        self.size = match v["pet_size"].as_str() {
            Some("small") => 0.8,
            Some("large") => 1.25,
            _ => 1.,
        };
        self.focus_minutes = v["focus_minutes"].as_i64().unwrap_or(25);
        cake::set_flavour(v, cx);
    }

    fn tucked(&self) -> bool {
        matches!(self.look.anim.as_str(), "tucked" | "tuck_peek")
    }

    /// Shows a notice, in place of an older one with the same id.
    fn tell(&mut self, n: Notice) {
        let list = if self.tucked() && !n.shows_while_tucked() { &mut self.later } else { &mut self.notices };
        list.retain(|o| o.id != n.id);
        list.push(n);
        self.scroll.scroll_to_bottom();
    }

    fn answer(&mut self, id: &str, action: &str, cx: &mut Context<Self>) {
        self.notices.retain(|n| n.id != id);
        self.speaker.stop();
        match action {
            "reply" => self.act("chat", cx),
            "dismiss" => {}
            _ => go("notice_action", json!({ "action": action })),
        }
        cx.notify();
    }

    fn after(wait: Duration, cx: &mut Context<Self>, f: impl FnOnce(&mut Self, &mut Context<Self>) + 'static) -> Task<()> {
        cx.spawn(async move |me, cx| {
            cx.background_executor().timer(wait).await;
            let _ = me.update(cx, |s, cx| {
                f(s, cx);
                cx.notify();
            });
        })
    }

    fn set_hover(&mut self, on: bool, cx: &mut Context<Self>) {
        self.hover = on;
        self.bar_timer = Self::after(if on { BAR_SHOW } else { BAR_HIDE }, cx, move |s, _| s.bar_open = on);
        self.leave_menu(cx);
    }

    /// A menu that never had the keyboard closes a while after the pointer leaves.
    fn leave_menu(&mut self, cx: &mut Context<Self>) {
        self.menu_timer = Task::ready(());
        if self.menu_open && !self.hover {
            self.menu_timer = cx.spawn(async move |me, cx| {
                cx.background_executor().timer(MENU_CLOSE).await;
                let _ = me.update(cx, |s, cx| {
                    if !s.hover && !s.active {
                        s.close_menu(cx);
                    }
                });
            });
        }
    }

    fn open_menu(&mut self, cx: &mut Context<Self>) {
        if self.tucked() {
            return;
        }
        self.bar_open = false;
        self.chat = None;
        self.menu_open = true;
        go("tip_used", json!({ "key": "pin" }));
        self.ask_status(cx);
        self.leave_menu(cx);
        cx.notify();
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.menu_open = false;
        cx.notify();
    }

    fn ask_status(&self, cx: &mut Context<Self>) {
        let answer = invoke("pet_status", json!({}));
        cx.spawn(async move |me, cx| {
            if let Ok(v) = answer.await {
                let _ = me.update(cx, |s, cx| {
                    s.status = Some(Status::read(&v));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Remembers how long you like to focus, for next time.
    fn pick_minutes(&mut self, minutes: i64, cx: &mut Context<Self>) {
        self.focus_minutes = minutes;
        let settings = invoke("settings_get", json!({}));
        cx.spawn(async move |_, _| {
            if let Ok(mut s) = settings.await {
                s["focus_minutes"] = minutes.into();
                go("settings_set", json!({ "settings": s }));
            }
        })
        .detach();
        cx.notify();
    }

    /// Does what a button in the tray or the menu says.
    fn act(&mut self, action: &str, cx: &mut Context<Self>) {
        self.bar_open = false;
        self.menu_open = false;
        match action {
            "chat" | "voice" | "look" => self.open_chat(action, cx),
            "focus" => go("focus_start", json!({ "minutes": self.focus_minutes })),
            "focus-stop" => go("focus_stop", json!({})),
            "memories" => go("open_memories", json!({})),
            "learn" => go("open_learn", json!({ "word": null })),
            "journal" => go("open_journal", json!({})),
            "settings" => go("open_settings", json!({})),
            "wake-pause" => go("wake_pause", json!({ "paused": true })),
            "wake-resume" => go("wake_pause", json!({ "paused": false })),
            "check" => go("check_copied", json!({})),
            "menu" => self.open_menu(cx),
            "slice" => go("eat_slice", json!({})),
            _ => go("toy_toggle", json!({ "kind": action })),
        }
        cx.notify();
    }

    fn open_chat(&mut self, how: &str, cx: &mut Context<Self>) {
        go("warm_up", json!({}));
        self.chat_wanted = Some(how.to_owned());
        cx.notify();
    }

    /// Opens the chat, or listens again in the open one.
    fn bring_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(how) = self.chat_wanted.take() else { return };
        if let Some(chat) = &self.chat {
            if how == "voice" {
                chat.update(cx, |c, cx| c.wake(window, cx));
            }
            return;
        }
        let chat = cx.new(|cx| Chat::new(&how, window, cx));
        cx.subscribe(&chat, |s, _, _: &chat::Close, cx| {
            s.chat = None;
            cx.notify();
        })
        .detach();
        self.chat = Some(chat);
    }

    /// Keeps Rust, the timers and the frame rate in step with what shows.
    fn keep_step(&mut self, turning: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let expanded = self.menu_open || self.chat.is_some() || !self.notices.is_empty();
        let typing = self.chat.is_some() || self.menu_open;
        let bar = self.bar_open && !expanded;
        let (panel, was_bar) = std::mem::replace(&mut self.told, ((expanded, typing), bar));
        if panel != (expanded, typing) {
            go("set_panel", json!({ "open": expanded, "focus": typing }));
            if typing && self.chat.is_none() {
                self.focus_handle.focus(window, cx);
            }
        }
        if was_bar != bar {
            go("set_bar", json!({ "show": bar }));
        }
        // Once a second: the countdown, and how Mochi is.
        let ticks = self.menu_open || self.focus.is_some();
        if ticks != self.ticking.is_some() {
            self.ticking = ticks.then(|| {
                cx.spawn(async move |me, cx| {
                    loop {
                        cx.background_executor().timer(Duration::from_secs(1)).await;
                        let more = me.update(cx, |s, cx| {
                            if s.menu_open {
                                s.ask_status(cx);
                            }
                            cx.notify();
                        });
                        if more.is_err() {
                            return;
                        }
                    }
                })
            });
        }
        let anim = self.look.anim.as_str();
        let fps = if turning || LIVELY.contains(&anim) || self.hover || expanded || self.bar_open {
            30
        } else if matches!(anim, "sleep" | "away" | "tucked") {
            6
        } else if matches!(anim, "idle" | "sit") {
            10
        } else {
            15
        };
        self.clock.set(if turning || self.art.moving() { fps } else { 0 }, cx);
        bar && !["drag", "fall", "jump", "loved", "peek", "hold_word", "tuck_word", "tucked", "tuck_peek"].contains(&anim)
    }

    /// Notes where an element is, for the clicks.
    fn spot(&self) -> impl IntoElement + use<> {
        let places = self.places.clone();
        canvas(move |b, _, _| places.borrow_mut().now.push(b), |_, (), _, _| {}).absolute().left_0().top_0().size_full()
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
        self.bring_chat(window, cx);
        let bar_shown = self.keep_step(turning, window, cx);
        let expanded = self.told.0.0;

        let c = *colours(cx);
        let view = window.viewport_size();
        let (wide, high) = (f32::from(view.width), f32::from(view.height));
        let size = self.size;
        let (w, h) = (120. * size, 100. * size);
        let (x, y) = ((wide - w) / 2., if self.below { 24. } else { high - h });
        // Above its head, or below its feet: how far `gap` is from Mochi's box.
        let beside = |el: parallax::gpui::Div, gap: f32| if self.below { el.top(px(y + h + gap)) } else { el.bottom(px(h + gap)) };

        self.places.borrow_mut().now.clear();
        let mut stage = div()
            .size_full()
            .relative()
            .font_family(FONT)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(13.5))
            .line_height(px(19.5))
            .text_color(c.text)
            .child(self.art.element((x, y), size).absolute().size_full())
            .child(
                div()
                    .id("mochi")
                    .aria_label("Mochi")
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(w))
                    .h(px(h))
                    .cursor_grab()
                    .on_mouse_down(MouseButton::Left, |_, _, _| go("pointer_down", json!({})))
                    .on_mouse_up(MouseButton::Left, |_, _, _| go("pointer_up", json!({})))
                    .on_mouse_up_out(MouseButton::Left, |_, _, _| go("pointer_up", json!({})))
                    .on_click(cx.listener(|s, e: &parallax::gpui::ClickEvent, _, cx| {
                        if e.click_count() == 2 {
                            s.act("chat", cx);
                        }
                    }))
                    .on_mouse_down(MouseButton::Right, cx.listener(|s, _, _, cx| if s.menu_open { s.close_menu(cx) } else { s.open_menu(cx) }))
                    .child(self.spot()),
            );
        if let Some(f) = self.focus {
            stage = stage
                .child(div().absolute().left_0().w_full().bottom(px(high - y - h + 8. * size)).flex().justify_center().child(self.timer(&f, cx)))
                .child(div().absolute().left(px(x + w - 4. * size)).top(px(y + h - 52. * size)).child(baking_cake(f.progress(), 54. * size)));
        }
        if let (Some(word), "hold_word" | "tuck_word") = (&self.look.word, self.look.anim.as_str()) {
            stage = stage.child(div().absolute().left_0().w_full().bottom(px(high - y + 4.)).flex().justify_center().child(word_tag(word, self.look.anim == "tuck_word", cx)));
        }
        if bar_shown {
            let zone = beside(div().absolute().left_0().w_full().flex().justify_center(), if self.below { -6. } else { -8. });
            let pad = if self.below { div().pt(px(10.)).pb(px(4.)) } else { div().pt(px(4.)).pb(px(10.)) };
            stage = stage.child(zone.child(pad.relative().child(self.bar(cx)).child(self.spot())));
        }
        if expanded {
            // Tucked, half the window is past the edge: keep to the other half.
            let half = wide / 2. - 20. * size;
            let (left, right) = match (self.tucked(), self.look.facing < 0.) {
                (false, _) => (6., 6.),
                (true, true) => (24., half),
                (true, false) => (half, 24.),
            };
            let mut list = div().id("panel").relative().max_h(px((high - h - 4.).min(322.))).pt(px(if self.chat.is_some() { 12. } else { 2. })).px(px(4.)).pb(px(2.)).flex().flex_col().gap(px(6.)).overflow_y_scroll().track_scroll(&self.scroll);
            for n in self.notices.clone() {
                list = list.child(self.notice(&n, cx));
            }
            if self.menu_open {
                list = list.child(self.menu(cx));
            }
            if let Some(chat) = &self.chat {
                list = list.child(chat.clone());
            }
            stage = stage.child(beside(div().absolute().left(px(left)).right(px(right)), if self.below { 2. } else { 4. }).child(list).child(self.spot()));
        }
        if self.edge != 0 {
            let hint = div()
                .absolute()
                .px(px(9.))
                .py(px(3.))
                .rounded(px(10.))
                .bg(c.ink)
                .text_color(rgb(0xfffdfb))
                .text_size(px(12.))
                .line_height(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_nowrap()
                .child("Let go to tuck in");
            let hint = beside(hint, if self.below { 2. } else { -6. });
            stage = stage.child(if self.edge < 0 { hint.left(px(wide / 2. + 2.)) } else { hint.right(px(wide / 2. + 2.)) });
        }
        // Last, so everything has been measured.
        let places = self.places.clone();
        stage.child(
            canvas(
                move |_, _, _| {
                    let mut p = places.borrow_mut();
                    if p.now != p.told {
                        p.told = p.now.clone();
                        let regions: Vec<Value> = p.told.iter().map(|b| json!({ "x": f32::from(b.origin.x), "y": f32::from(b.origin.y), "w": f32::from(b.size.width), "h": f32::from(b.size.height) })).collect();
                        go("set_hit_regions", json!({ "regions": regions }));
                    }
                },
                |_, (), _, _| {},
            )
            .absolute()
            .size(px(1.)),
        )
    }
}

/// The word Mochi holds, big enough to read and above its head, where the
/// pointer never covers it.
fn word_tag((text, zh): &(String, String), leaving: bool, cx: &App) -> impl IntoElement + use<> {
    let (ink, paper) = (rgb(0x3b2f4a), rgb(0xfffdf6));
    let line = |words: &String| div().max_w(px(194.)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(words.clone());
    let tag = div()
        .relative()
        .flex()
        .flex_col()
        .items_center()
        .max_w(px(210.))
        .px(px(8.))
        .pt(px(4.))
        .pb(px(4.))
        .bg(paper)
        .border(px(1.5))
        .border_color(ink)
        .rounded(px(8.))
        .child(div().absolute().left(px(4.)).right(px(4.)).top_0().h(px(2.5)).rounded(px(2.)).bg(rgb(0xe0607e)))
        .child(line(text).text_size(px(13.)).line_height(px(15.)).font_weight(FontWeight::BOLD).text_color(ink))
        .child(line(zh).text_size(px(11.)).line_height(px(13.)).text_color(rgb(0x8a7d99)));
    // Its little point, down to Mochi's head.
    let tip = canvas(
        |_, _, _| (),
        move |b, (), window, _| {
            let (x, y) = (f32::from(b.center().x), f32::from(b.origin.y));
            cake::fill(window, &[vec![(x - 5.5, y - 1.5), (x + 5.5, y - 1.5), (x, y + 4.5)]], ink.into());
            cake::fill(window, &[vec![(x - 3.5, y - 2.), (x + 3.5, y - 2.), (x, y + 2.)]], paper.into());
        },
    );
    let whole = div().relative().child(tag).child(tip.absolute().left_0().bottom_0().w_full().h(px(0.)));
    if cx.reduce_motion() {
        return whole.into_any_element();
    }
    let way = if leaving { Animation::new(Duration::from_millis(400)) } else { Animation::new(Duration::from_millis(550)) };
    whole
        .with_animation(if leaving { "word-out" } else { "word-in" }, way, move |el, t| {
            // In after a breath, up from Mochi's head; out the same way.
            let k = if leaving { t * t } else { let t = ((t * 0.55 - 0.2) / 0.35).clamp(0., 1.); 1. - (1. - t) * (1. - t) };
            if leaving { el.opacity(1. - k).top(px(-6. * k)) } else { el.opacity(k).top(px(6. * (1. - k))) }
        })
        .into_any_element()
}
