//! Talking with Mochi: `ChatPanel.tsx`.
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use parallax::gpui::{ClipboardItem, Context, Div, Entity, EventEmitter, FontWeight, Image, ImageFormat, IntoElement, KeyDownEvent, Render, ScrollHandle, SharedString, Task, Window, div, img, prelude::*, px};
use parallax::widgets::text_field::{Editing, TextField, TextFieldEvent};
use serde_json::{Value, json};
use tauri::ui::{invoke, invoke_with, listen};

use super::go;
use crate::cake::{Skin, Tone, chip, colours, field, field_box, icon, tip};
use crate::voice::{Speaker, listen_once, new_id, stop_listening, words};

#[derive(Clone, Copy, PartialEq)]
enum Listening {
    Off,
    Waiting,
    Hearing,
    Transcribing,
}

struct LookInfo {
    title: SharedString,
    thumbnail: Option<Arc<Image>>,
    chars: i64,
}

pub struct Chat {
    input: Entity<TextField>,
    asked: String,
    asked_look: Option<SharedString>,
    reply: String,
    error: Option<String>,
    busy: bool,
    /// Its brain is still loading.
    starting: bool,
    look: Option<LookInfo>,
    screen: bool,
    looking: bool,
    copied: bool,
    can_listen: bool,
    can_speak: bool,
    listening: Listening,
    level: f32,
    heard_nothing: bool,
    /// The broom was pressed once: press again to forget the chat.
    forget_ask: bool,
    forgotten: bool,
    speaker: Speaker,
    /// The listen in progress (0 if none); results of older ones are ignored.
    listen_id: u64,
    scroll: ScrollHandle,
    forget_timer: Task<()>,
    /// The field gets the keyboard at the next drawing.
    refocus: bool,
}

/// The chat wants to close.
pub struct Close;
impl EventEmitter<Close> for Chat {}

impl Chat {
    /// `how` it was opened: "chat", "look" at the window you were using, or "voice" to listen right away.
    pub fn new(how: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| field("say", "Say something to Mochi", cx).max_length(500));
        cx.subscribe_in(&input, window, |s, _, e: &TextFieldEvent, window, cx| {
            if let TextFieldEvent::Submit = e {
                s.send(None, window, cx);
            }
        })
        .detach();
        let me = cx.weak_entity();
        listen("main", "brain-status", move |v, cx| {
            me.update(cx, |s, cx| {
                s.brain(v);
                cx.notify();
            })
            .is_ok()
        });
        let mut s = Self {
            input,
            asked: String::new(),
            asked_look: None,
            reply: String::new(),
            error: None,
            busy: false,
            starting: false,
            look: None,
            screen: false,
            looking: false,
            copied: false,
            can_listen: false,
            can_speak: false,
            listening: Listening::Off,
            level: 0.,
            heard_nothing: false,
            forget_ask: false,
            forgotten: false,
            speaker: Speaker::default(),
            listen_id: 0,
            scroll: ScrollHandle::new(),
            forget_timer: Task::ready(()),
            refocus: true,
        };
        s.ask("brain_status", json!({}), cx, |s, v, _| {
            if let Ok(v) = v {
                s.brain(&v);
            }
        });
        s.ask("voice_status", json!({}), cx, |s, v, _| {
            if let Ok(v) = v {
                (s.can_listen, s.can_speak) = (v["listen"] == true, v["speak"] == true);
            }
        });
        match how {
            "look" => s.take_look(false, cx),
            "voice" => s.start_listening(window, cx),
            _ => {}
        }
        s
    }

    fn brain(&mut self, v: &Value) {
        self.starting = v["state"] == "starting";
    }

    fn ask(&self, name: &str, args: Value, cx: &mut Context<Self>, then: impl FnOnce(&mut Self, Result<Value, Value>, &mut Context<Self>) + 'static) {
        let answer = invoke(name, args);
        cx.spawn(async move |me, cx| {
            let v = answer.await;
            let _ = me.update(cx, |s, cx| {
                then(s, v, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn take_look(&mut self, screen: bool, cx: &mut Context<Self>) {
        self.screen = screen;
        self.looking = true;
        self.error = None;
        self.ask("look", json!({ "scope": if screen { "screen" } else { "window" } }), cx, |s, v, _| {
            s.looking = false;
            s.refocus = true;
            match v {
                Ok(v) => {
                    let thumbnail = v["thumbnail"].as_str().and_then(|url| {
                        let (head, data) = url.split_once(',')?;
                        let format = if head.contains("png") { ImageFormat::Png } else { ImageFormat::Jpeg };
                        Some(Arc::new(Image::from_bytes(format, base64::engine::general_purpose::STANDARD.decode(data).ok()?)))
                    });
                    s.look = Some(LookInfo { title: v["title"].as_str().unwrap_or("").to_owned().into(), thumbnail, chars: v["text_chars"].as_i64().unwrap_or(0) });
                }
                Err(e) => s.error = Some(words(&e)),
            }
        });
        cx.notify();
    }

    fn drop_look(&mut self, cx: &mut Context<Self>) {
        self.look = None;
        self.refocus = true;
        go("discard_look", json!({}));
        cx.notify();
    }

    /// "Hi Mochi" while the chat is already open: listen again.
    pub fn wake(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.listen_id == 0 {
            self.start_listening(window, cx);
        }
    }

    fn start_listening(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.speaker.stop(); // Mochi shouldn't hear itself
        self.heard_nothing = false;
        self.error = None;
        self.listening = Listening::Waiting;
        self.level = 0.;
        let id = new_id();
        self.listen_id = id;
        // The microphone's thread tells us how it's going.
        let (tx, rx) = std::sync::mpsc::channel::<Value>();
        let tx = std::sync::Mutex::new(tx);
        let text = listen_once(id, None, move |v| {
            let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send(v);
        });
        cx.spawn(async move |me, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                let more = me.update(cx, |s, cx| {
                    if s.listen_id != id {
                        return false;
                    }
                    for v in rx.try_iter() {
                        match v["kind"].as_str() {
                            Some("level") => s.level = v["level"].as_f64().unwrap_or(0.) as f32,
                            Some("speaking") => s.listening = Listening::Hearing,
                            _ => s.listening = Listening::Transcribing,
                        }
                        cx.notify();
                    }
                    true
                });
                if !matches!(more, Ok(true)) {
                    return;
                }
            }
        })
        .detach();
        cx.spawn_in(window, async move |me, cx| {
            let text = text.await;
            let _ = me.update_in(cx, |s, window, cx| {
                if s.listen_id != id {
                    return; // replaced by a newer listen
                }
                s.listen_id = 0;
                s.listening = Listening::Off;
                s.refocus = true;
                match text {
                    Ok(t) if !t.is_empty() => s.send(Some(t), window, cx),
                    Ok(_) => s.heard_nothing = true,
                    Err(e) => s.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// `said` out loud, or typed.
    fn send(&mut self, said: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let spoken = said.is_some();
        let text = said.unwrap_or_else(|| self.input.read(cx).text().to_owned()).trim().to_owned();
        if text.is_empty() || self.busy {
            return;
        }
        self.speaker.stop();
        self.forgotten = false;
        self.heard_nothing = false;
        self.input.update(cx, |f, cx| f.set_text("", window, cx));
        self.asked = text.clone();
        self.asked_look = self.look.take().map(|l| l.title);
        self.reply.clear();
        self.error = None;
        self.copied = false;
        self.busy = true;

        let (tx, rx) = std::sync::mpsc::channel::<Value>();
        let tx = std::sync::Mutex::new(tx);
        let events: Arc<dyn Fn(Value) + Send + Sync> = Arc::new(move |v| {
            let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send(v);
        });
        let answer = invoke_with("chat_send", json!({ "text": text, "attachLook": self.asked_look.is_some(), "spoken": spoken }), Some(events));
        cx.spawn(async move |me, cx| {
            let mut answer = std::pin::pin!(answer);
            loop {
                let over = crate::voice::ready(answer.as_mut()).await;
                let more = me.update(cx, |s, cx| {
                    for v in rx.try_iter() {
                        match v["kind"].as_str() {
                            Some("delta") => s.reply.push_str(v["text"].as_str().unwrap_or("")),
                            Some("error") => s.error = Some(v["message"].as_str().unwrap_or("").to_owned()),
                            _ => continue,
                        }
                        s.scroll.scroll_to_bottom();
                        cx.notify();
                    }
                    let Some(over) = over else { return true };
                    if let Err(e) = over {
                        s.error = Some(words(&e));
                    }
                    s.busy = false;
                    s.refocus = true;
                    // You talked out loud, so Mochi answers out loud.
                    if spoken && s.error.is_none() && s.can_speak && !s.reply.trim().is_empty() {
                        s.say(cx);
                    }
                    cx.notify();
                    false
                });
                if !matches!(more, Ok(true)) {
                    return;
                }
                cx.background_executor().timer(Duration::from_millis(33)).await;
            }
        })
        .detach();
        cx.notify();
    }

    fn say(&mut self, cx: &mut Context<Self>) {
        let me = cx.weak_entity();
        self.speaker.say(&self.reply, None, cx, move |e, cx| {
            // Once the speaker's own task is over.
            let me = me.clone();
            cx.spawn(async move |cx| {
                let _ = me.update(cx, |s, cx| {
                    if e.is_some() {
                        s.error = e;
                    }
                    cx.notify();
                });
            })
            .detach();
        });
        cx.notify();
    }

    fn key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if e.keystroke.key != "escape" {
            return;
        }
        cx.stop_propagation();
        if self.listening != Listening::Off {
            stop_listening(self.listen_id, true);
        } else if self.speaker.speaking() {
            self.speaker.stop();
        } else {
            cx.emit(Close);
        }
        cx.notify();
    }

    fn forget(&mut self, cx: &mut Context<Self>) {
        self.forget_ask = !self.forget_ask;
        self.forget_timer = Task::ready(());
        if self.forget_ask {
            // It goes away on its own if you don't confirm.
            self.forget_timer = cx.spawn(async move |me, cx| {
                cx.background_executor().timer(Duration::from_secs(4)).await;
                let _ = me.update(cx, |s, cx| {
                    s.forget_ask = false;
                    cx.notify();
                });
            });
        } else {
            self.speaker.stop();
            self.ask("chat_forget", json!({}), cx, |s, v, _| {
                s.refocus = true;
                match v {
                    Ok(_) => {
                        s.asked.clear();
                        s.asked_look = None;
                        s.reply.clear();
                        s.error = None;
                        s.look = None;
                        s.forgotten = true;
                    }
                    Err(e) => s.error = Some(words(&e)),
                }
            });
        }
        cx.notify();
    }

    fn bubble(&self, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let shown = self.reply.trim().to_owned();
        let mut body = div().relative().px(px(14.)).pt(px(11.)).pb(px(15.));
        if !self.asked.is_empty() {
            let mut line = div().flex().flex_wrap().items_center().gap(px(3.)).mb(px(4.)).text_size(px(12.5)).text_color(c.muted);
            if let Some(l) = &self.asked_look {
                line = line.child(icon("eye", 14., cx)).child(div().text_color(c.text).child(format!("{l} ·")));
            }
            body = body.child(line.child(div().min_w_0().child(format!("You: {}", self.asked))));
        }
        body = body.child(if let Some(e) = &self.error {
            div().text_color(c.bad).text_size(px(12.5)).child(e.clone())
        } else if shown.is_empty() {
            let hint = if self.heard_nothing {
                "Hmm? I didn't hear anything. Click the microphone and try again?"
            } else if self.busy {
                if self.asked_look.is_some() { "Looking closely…" } else { "…" }
            } else if self.starting {
                "Waking up my brain… (first load takes a few seconds)"
            } else if self.forgotten {
                "All clear! A fresh start. What's up?"
            } else {
                "Mmm? I'm listening… (Esc to close)"
            };
            div().text_color(c.muted).child(hint)
        } else {
            div().child(shown.clone())
        });
        if !shown.is_empty() && !self.busy {
            let mut tools = div().flex().justify_end().gap(px(6.)).mt(px(7.));
            if self.can_speak {
                let on = self.speaker.speaking();
                let what = if on { "Stop".into_any_element() } else { icon("speaker", 14., cx).into_any_element() };
                tools = tools.child(chip("speak", Tone::Sponge, if on { "Stop talking" } else { "Read aloud" }, what, 26., cx).on_click(cx.listener(|s, _, _, cx| {
                    if s.speaker.speaking() {
                        s.speaker.stop();
                        cx.notify();
                    } else {
                        s.say(cx);
                    }
                })));
            }
            let label = if self.copied { "Copied ✓" } else { "Copy" };
            tools = tools.child(chip("copy", Tone::Sponge, label, label, 26., cx).on_click(cx.listener(|s, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(s.reply.trim().to_owned()));
                s.copied = true;
                cx.notify();
            })));
            body = body.child(tools);
        }
        div().relative().min_h_0().flex().flex_col().child(Skin::piped('m', c.card).layer()).child(
            div().id("speech").relative().min_h_0().max_h(px(230.)).my(px(3.)).overflow_y_scroll().track_scroll(&self.scroll).child(body),
        )
    }

    fn look_chip(&self, l: &LookInfo, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let mut scopes = div().flex().items_center().gap(px(5.)).mt(px(3.));
        for (name, screen) in [("Window", false), ("Screen", true)] {
            let t = if self.screen == screen { Tone::Sweet } else { Tone::Sponge };
            scopes = scopes.child(chip(name, t, name, name, 26., cx).on_click(cx.listener(move |s, _, _, cx| s.take_look(screen, cx))));
        }
        div()
            .relative()
            .flex()
            .items_center()
            .gap(px(9.))
            .px(px(11.))
            .pt(px(8.))
            .pb(px(11.))
            .text_size(px(12.))
            .child(Skin::piped('s', c.card).layer())
            .children(l.thumbnail.clone().map(|t| img(t).flex_none().max_w(px(64.)).max_h(px(44.)).rounded(px(5.))))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(format!("Mochi will see: {}", l.title)))
                    .child(scopes.child(div().text_color(c.muted).whitespace_nowrap().child(format!("{} chars of text", l.chars)))),
            )
            .child(
                div()
                    .id("drop-look")
                    .relative()
                    .flex_none()
                    .cursor_pointer()
                    .aria_label("Don't send the screenshot")
                    .child(icon("cross", 12., cx))
                    .on_click(cx.listener(|s, _, _, cx| s.drop_look(cx))),
            )
    }
}

impl Render for Chat {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let quiet = self.listening == Listening::Off;
        let hint = match self.listening {
            Listening::Waiting => "Listening… go ahead and talk",
            Listening::Hearing => "Listening… pause when you're done",
            Listening::Transcribing => "Got it, one moment…",
            Listening::Off if self.busy => "Mochi is thinking…",
            Listening::Off if self.look.is_some() => "Ask about it, e.g. 翻译 / summarize",
            Listening::Off => "Say something to Mochi",
        };
        let edits = !self.busy && quiet;
        let focus = std::mem::take(&mut self.refocus) && edits;
        self.input.update(cx, |f, cx| {
            f.set_placeholder(hint, cx);
            // Read-only, not disabled, so Esc still reaches the chat.
            f.set_editing(if edits { Editing::Editable } else { Editing::ReadOnly }, window, cx);
            if focus {
                f.focus(window, cx);
            }
        });

        let square = |b: parallax::gpui::Stateful<Div>, off: bool| b.w(px(36.)).when(off, |b| b.opacity(0.55));
        let eye = if self.looking { "…".into_any_element() } else { icon("eye", 18., cx).into_any_element() };
        let eye_off = self.busy || self.looking;
        let mut row = div().flex().items_center().gap(px(5.)).child(
            square(chip("look", if self.look.is_some() { Tone::Sweet } else { Tone::Sponge }, "Look at my screen", eye, 36., cx), eye_off)
                .tooltip(tip("Let Mochi look at the window you were using"))
                .when(!eye_off, |b| b.on_click(cx.listener(|s, _, _, cx| s.take_look(s.screen, cx)))),
        );
        if self.can_listen {
            let off = self.busy || self.listening == Listening::Transcribing;
            // While listening, the microphone swells with your voice.
            let mic = icon("mic", 18. * if quiet { 1. } else { 1. + self.level * 0.5 }, cx);
            row = row.child(
                square(chip("mic", if quiet { Tone::Sponge } else { Tone::Sweet }, if quiet { "Talk by voice" } else { "Done talking" }, mic, 36., cx), off)
                    .tooltip(tip(if quiet { "Talk to Mochi (pause when you're done)" } else { "Done talking" }))
                    .when(!off, |b| {
                        b.on_click(cx.listener(|s, _, window, cx| match s.listening {
                            Listening::Off => s.start_listening(window, cx),
                            _ => stop_listening(s.listen_id, false), // use what was said so far
                        }))
                    }),
            );
        }
        let broom = div().flex().items_center().gap(px(4.)).child(icon("broom", 14., cx)).when(self.forget_ask, |d| d.child("Forget chat?"));
        let asking = self.forget_ask;
        let corner = div()
            .absolute()
            .top(px(-11.))
            .right(px(-2.))
            .flex()
            .gap(px(4.))
            .child(
                chip("forget", if asking { Tone::Cherry } else { Tone::Sponge }, if asking { "Yes, forget this chat" } else { "Forget this chat" }, broom, 27., cx)
                    .when(!asking, |b| b.w(px(27.)))
                    .tooltip(tip("Forget this chat (what Mochi remembers about you stays)"))
                    .when(self.busy, |b| b.opacity(0.5))
                    .when(!self.busy, |b| b.on_click(cx.listener(|s, _, _, cx| s.forget(cx)))),
            )
            .child(chip("close", Tone::Frost, "Close chat", icon("cross", 10., cx), 27., cx).w(px(27.)).on_click(cx.listener(|_, _, _, cx| cx.emit(Close))));
        div()
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(6.))
            .on_key_down(cx.listener(Self::key))
            .child(self.bubble(cx))
            .children(self.look.as_ref().map(|l| self.look_chip(l, cx)))
            .child(row.child(field_box(&self.input, 36., cx)))
            .child(corner)
    }
}

impl Drop for Chat {
    fn drop(&mut self) {
        go("discard_look", json!({}));
        if self.listen_id != 0 {
            stop_listening(self.listen_id, true);
        }
    }
}
