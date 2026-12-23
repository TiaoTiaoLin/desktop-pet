//! Learning English: `LearnView.tsx`. Look words up in the offline
//! dictionary, keep the ones you want in your word book, and practise them.
mod kit;
mod lookup;
mod practice;
mod questions;
mod text;
mod words;

use parallax::gpui::{Context, Div, Entity, FontWeight, IntoElement, Pixels, Point, Render, ScrollHandle, Window, accesskit::Role, div, prelude::*, px};
use serde_json::{Value, json};

use crate::cake::{FONT, Skin, Tone, colours, icon};
use kit::*;
use lookup::LookUp;
use practice::{Practice, track};
use words::MyWords;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    LookUp,
    Words,
    Practice,
}

/// A tab asks for another one.
pub enum Go {
    LookUp(String),
    LookUpFromPractice(String),
    Practice,
}

pub struct Learn {
    tab: Tab,
    status: Option<Value>,
    /// Looked a word up in the middle of practice: the round waits behind the Look up tab.
    from_practice: bool,
    look_up: Option<Entity<LookUp>>,
    /// A word to open at the next drawing, which has the window.
    wanted: Option<String>,
    words: Option<Entity<MyWords>>,
    /// Kept while hidden, so a round survives a trip to Look up or My words.
    practice: Option<Entity<Practice>>,
    /// Kept here, not with the download panel, so it survives switching tabs.
    progress: Option<Value>,
    /// Pressed Download, and no word back from the download yet.
    starting: bool,
    reader: Entity<Reader>,
    portrait: Entity<Portrait>,
    scroll: ScrollHandle,
    practice_scroll: Point<Pixels>,
}

impl Learn {
    pub fn new(query: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::refresh(cx);
        ask(cx, "setup_progress", json!({}), |l, v, _| {
            if let Ok(v) = v
                && v.is_object()
                && l.progress.is_none()
            {
                l.progress = Some(v);
            }
        });
        hear(cx, "words-changed", |_, _, cx| Self::refresh(cx));
        hear(cx, "setup-progress", |l, v, cx| {
            l.starting = false;
            l.progress = Some(v.clone());
            if v["kind"] != "downloading" && v["kind"] != "preparing" {
                Self::refresh(cx);
            }
        });
        hear(cx, "learn-word", |l, v, cx| l.look_up(v.as_str().unwrap_or("").to_owned(), cx));
        #[cfg(debug_assertions)]
        Self::rehearse(window, cx);
        let _ = window;
        let word = query.split('&').find_map(|p| p.trim_start_matches('?').strip_prefix("word=")).map(|w| w.replace("%20", " "));
        Self {
            tab: Tab::LookUp,
            status: None,
            from_practice: false,
            look_up: None,
            wanted: word.filter(|w| !w.is_empty()),
            words: None,
            practice: None,
            progress: None,
            starting: false,
            reader: cx.new(|cx| {
                let mut r = Reader::default();
                r.check(cx);
                r
            }),
            portrait: cx.new(|cx| Portrait::new("study", 44., cx)),
            scroll: ScrollHandle::new(),
            practice_scroll: Point::default(),
        }
    }

    fn refresh(cx: &mut Context<Self>) {
        ask(cx, "words_status", json!({}), |l, v, cx| {
            let Ok(v) = v else { return };
            if let Some(p) = &l.practice {
                p.update(cx, |p, cx| p.set_status(v.clone(), cx));
            }
            l.status = Some(v);
        });
    }

    fn go(&mut self, next: Tab, cx: &mut Context<Self>) {
        self.from_practice = false;
        if next != self.tab {
            if self.tab == Tab::Practice {
                self.practice_scroll = self.scroll.offset();
            }
            if self.tab == Tab::LookUp {
                self.reader.update(cx, |r, _| r.hush());
            }
            // Back to the round where it was left, not the top of the page.
            self.scroll.set_offset(if next == Tab::Practice { self.practice_scroll } else { Point::default() });
            // The voice may have been installed meanwhile.
            self.reader.update(cx, |r, cx| r.check(cx));
            self.look_up = None;
            self.words = None;
            self.tab = next;
        }
        cx.notify();
    }

    fn look_up(&mut self, word: String, cx: &mut Context<Self>) {
        self.go(Tab::LookUp, cx);
        self.wanted = Some(word);
    }

    fn asked(&mut self, go: &Go, cx: &mut Context<Self>) {
        match go {
            Go::LookUp(w) => self.look_up(w.clone(), cx),
            Go::LookUpFromPractice(w) => {
                self.look_up(w.clone(), cx);
                self.from_practice = true;
            }
            Go::Practice => self.go(Tab::Practice, cx),
        }
    }

    /// For developers: plays the steps in MOCHI_LEARN, one after another.
    #[cfg(debug_assertions)]
    fn rehearse(window: &mut Window, cx: &mut Context<Self>) {
        let Some(steps) = REHEARSAL.as_ref().and_then(|r| r["do"].as_array()) else { return };
        cx.spawn_in(window, async move |me, cx| {
            for step in steps {
                cx.background_executor().timer(std::time::Duration::from_millis(250)).await;
                if step[0] == "key" {
                    // A real key press, through everything that listens for one.
                    let key = parallax::gpui::Keystroke::parse(step[1].as_str().unwrap_or("")).expect("a key");
                    let _ = cx.update(|window, cx| window.dispatch_keystroke(key.clone(), cx));
                    cx.background_executor().timer(std::time::Duration::from_millis(80)).await;
                    let up = parallax::gpui::PlatformInput::KeyUp(parallax::gpui::KeyUpEvent { keystroke: key });
                    let _ = cx.update(|window, cx| window.dispatch_event(up, cx));
                    continue;
                }
                let _ = me.update_in(cx, |l, window, cx| {
                    let (name, v) = (step[0].as_str().unwrap_or(""), &step[1]);
                    match name {
                        "words" => l.go(Tab::Words, cx),
                        "practice" => l.go(Tab::Practice, cx),
                        "from-practice" => l.asked(&Go::LookUpFromPractice(v.as_str().unwrap_or("").into()), cx),
                        "scroll" => l.scroll.set_offset(parallax::gpui::point(px(0.), px(-v.as_f64().unwrap_or(0.) as f32))),
                        _ if l.tab == Tab::LookUp => {
                            if let Some(x) = l.look_up.clone() {
                                x.update(cx, |x, cx| x.rehearse(name, v.as_str().unwrap_or(""), window, cx));
                            }
                        }
                        _ => {
                            if let Some(x) = l.practice.clone() {
                                x.update(cx, |x, cx| x.rehearse(name, v, window, cx));
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// The dictionary isn't installed yet: offer to fetch it, and show how it's going.
    fn download(&self, status: &Value, cx: &mut Context<Self>) -> Div {
        let mb = |bytes: f64| format!("{} MB", (bytes / 1e6).round());
        let num = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.);
        let size = mb(num(status, "download_bytes"));
        let p = self.progress.clone().unwrap_or_default();
        let kind = p["kind"].as_str().unwrap_or("");
        let active = ["downloading", "preparing"].contains(&kind);
        let busy = status["busy"] == true;
        let running = self.starting || active || (busy && self.progress.is_none());
        let mut line = "Starting the download…".to_owned();
        let mut part = 0.;
        if active {
            let (file, done, total) = (s(&p, "file"), num(&p, "done"), num(&p, "total"));
            part = if total > 0. { done / total } else { 0. };
            line = if kind == "preparing" {
                part = 1.;
                format!("Building {file}…")
            } else if done == 0. {
                format!("Connecting to github.com for {file}…")
            } else {
                format!("Downloading {file} · {} of {}", mb(done), mb(total))
            };
        } else if busy && !self.starting {
            line = "Another download is running. The dictionary follows once it's done.".into();
        }
        let about = format!("Looking words up and quizzes use an offline English–Chinese dictionary, so nothing you look up leaves this computer. It's a one-time download of {size}: ECDICT and Open English WordNet.");
        let out = div().px(px(2.)).py(px(8.)).child(h2("Mochi's dictionary").mt(px(4.)).mb(px(14.))).child(div().mb(px(14.)).child(about));
        if running {
            return out
                .child(div().id("progress").role(Role::Status).my(px(12.)).flex().flex_col().gap(px(4.)).child(div().flex().child(track(part as f32, cx))).child(meta(line, cx)))
                .child(div().flex().child(btn("pause", Tone::Sponge, "Pause", None, cx).on_click(|_, _, _| go("setup_cancel", json!({})))))
                .child(meta("You can close this window: the download carries on, and the dictionary is ready next time you open it.", cx).mt(px(4.)));
        }
        let failed = kind == "failed";
        let paused = kind == "cancelled";
        let label = format!("{} ({size})", if failed || paused { "Resume" } else { "Download the dictionary" });
        out.when(failed, |d| d.child(error(s(&p, "message"), cx).my(px(14.))))
            .when(paused, |d| d.child(meta("Paused. Resume carries on where it stopped.", cx).my(px(12.5))))
            .child(div().flex().child(btn("download", Tone::Cherry, label, None, cx).on_click(cx.listener(|l, _, _, cx| {
                l.starting = true;
                l.progress = None;
                ask(cx, "setup_start", json!({ "parts": ["dict"] }), |l, v, _| {
                    if let Err(e) = v {
                        l.starting = false;
                        l.progress = Some(json!({ "kind": "failed", "message": crate::voice::words(&e) }));
                    }
                });
                cx.notify();
            }))))
    }

    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let ready = self.status.as_ref().is_none_or(|s| s["ready"] == true);
        if !ready {
            self.practice = None;
        }
        if let (false, Some(status), true) = (ready, &self.status, self.tab != Tab::Words) {
            self.look_up = None;
            return self.download(&status.clone(), cx);
        }
        if ready
            && self.practice.is_none()
            && let Some(status) = self.status.clone()
        {
            let p = cx.new(|cx| Practice::new(status, self.reader.clone(), self.scroll.clone(), cx));
            cx.subscribe(&p, |l, _, go: &Go, cx| l.asked(go, cx)).detach();
            self.practice = Some(p);
        }
        match self.tab {
            Tab::LookUp => {
                let wanted = self.wanted.take();
                match (&self.look_up, wanted) {
                    (None, wanted) => self.look_up = Some(cx.new(|cx| LookUp::new(wanted, self.reader.clone(), self.scroll.clone(), window, cx))),
                    (Some(l), Some(w)) => l.clone().update(cx, |l, cx| l.open(&w, cx)),
                    _ => {}
                }
                let back = self.from_practice.then(|| {
                    let label = div().font_weight(FontWeight::SEMIBOLD).child("← Back to practice");
                    let b = crate::cake::plain("back-to-practice", Tone::Sponge, "Back to practice", label, (12., 4.), 14., cx);
                    div().flex().mb(px(10.)).child(b.on_click(cx.listener(|l, _, _, cx| l.go(Tab::Practice, cx))))
                });
                div().children(back).children(self.look_up.clone())
            }
            Tab::Words => {
                if self.words.is_none() {
                    let w = cx.new(MyWords::new);
                    cx.subscribe(&w, |l, _, go: &Go, cx| l.asked(go, cx)).detach();
                    self.words = Some(w);
                }
                div().children(self.words.clone())
            }
            Tab::Practice => div().children(self.practice.clone()),
        }
    }
}

impl Render for Learn {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *colours(cx);
        let (saved, due) = self.status.as_ref().map_or((0, 0), |s| (n(s, "saved"), n(s, "due")));
        let mut line = if self.status.is_some() { format!("{saved} saved word{}", if saved == 1 { "" } else { "s" }) } else { String::new() };
        if due > 0 {
            line += &format!(" · {due} to review");
        }
        let title = div()
            .child(div().text_size(px(24.)).line_height(px(28.8)).font_weight(FontWeight::SEMIBOLD).child("Learn English"))
            .child(div().h(px(21.)).text_size(px(12.)).line_height(px(21.)).text_color(c.muted).child(line));
        let mut tabs = div().id("tabs").role(Role::TabList).flex().gap(px(6.)).px(px(22.)).pb(px(6.));
        for (tab, mark, label) in [(Tab::LookUp, "search", "Look up"), (Tab::Words, "bookmark", "My words"), (Tab::Practice, "pencil", "Practice")] {
            let on = tab == self.tab;
            let mut words = div().relative().flex().items_center().gap(px(6.)).child(icon(mark, 16.1, cx)).child(label);
            if tab == Tab::Practice && due > 0 {
                words = words.child(div().min_w(px(28.)).px(px(5.)).rounded_full().bg(c.cherry).text_color(c.on_cherry).text_size(px(11.)).line_height(px(18.)).font_weight(FontWeight::SEMIBOLD).text_center().child(due.to_string()));
            }
            tabs = tabs.child(
                div()
                    .id(label)
                    .role(Role::Tab)
                    .aria_label(label)
                    .aria_selected(on)
                    .tab_index(0)
                    .relative()
                    .flex()
                    .items_center()
                    .h(px(36.))
                    .px(px(13.))
                    .pb(px(3.))
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .rounded(px(11.))
                    .focus_visible(|s| s.bg(c.tint))
                    .map(|t| if on { t.child(Skin::piped('b', c.sweet).layer()).text_color(c.on_sweet).font_weight(FontWeight::SEMIBOLD) } else { t.hover(|s| s.text_color(c.bad)) })
                    .child(words)
                    .on_click(cx.listener(move |l, _, _, cx| l.go(tab, cx))),
            );
        }
        let body = self.body(window, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c.bg)
            .text_color(c.text)
            .font_family(FONT)
            .font_weight(FontWeight::NORMAL)
            .text_size(px(14.))
            .line_height(px(21.))
            .child(div().flex().items_center().gap(px(12.)).px(px(22.)).pt(px(14.)).pb(px(8.)).child(self.portrait.clone()).child(title))
            .child(tabs)
            .child(div().id("body").flex_1().min_h_0().px(px(22.)).pt(px(14.)).overflow_y_scroll().track_scroll(&self.scroll).child(body.pb(px(20.))))
    }
}
