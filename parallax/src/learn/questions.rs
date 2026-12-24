//! Questions you type, say or write the answer to.
use std::collections::HashMap;
use std::time::Duration;

use parallax::gpui::{App, Context, Div, Entity, EventEmitter, Focusable as _, FontWeight, HighlightStyle, IntoElement, Render, Window, div, prelude::*, px};
use parallax::widgets::text_field::{Chord, Editing, TextField, TextFieldEvent, TextFieldPart};
use serde_json::{Value, json};

use super::kit::*;
use super::text::{Compared, Mark, compare, marked, norm};
use crate::cake::{Colours, Tone, area, colours, field, tip};
use crate::voice::{listen_once, new_id, ready, stop_listening, words};

/// Answered: was it right?
pub struct Checked(pub bool);

pub fn prompt(text: String, top: f32) -> Div {
    div().mt(px(top)).mb(px(6.)).text_size(px(17.)).line_height(px(25.5)).font_weight(FontWeight::SEMIBOLD).child(text)
}
pub fn detail(text: String, cx: &App) -> Div {
    boxed('s', cx).mb(px(6.)).px(px(12.)).py(px(10.)).text_size(px(15.)).line_height(px(22.5)).child(div().relative().child(text))
}
pub fn scene(text: String, cx: &App) -> Div {
    let c = *colours(cx);
    div().flex().mt(px(14.)).child(tag(text, yellow(&c), c.muted))
}
/// Words with a style for the ones that were got, and for the others.
fn marks(lead: Option<String>, words: &[Mark], ok: HighlightStyle, not: HighlightStyle, c: &Colours) -> impl IntoElement + use<> {
    let mut parts: Vec<_> = lead.map(|l| (l, ink(c.muted))).into_iter().collect();
    for (i, m) in words.iter().enumerate() {
        if i > 0 {
            parts.push((" ".into(), Default::default()));
        }
        parts.push((m.word.clone(), if m.ok { ok } else { not }));
    }
    rich(parts)
}
/// The ring around the box you're typing in.
fn ring(field: &Entity<TextField>, open: bool, window: &Window, cx: &App) -> Option<Div> {
    (open && field.focus_handle(cx).is_focused(window)).then(|| div().absolute().inset(px(-3.5)).border(px(2.5)).border_color(colours(cx).cherry).rounded(px(12.5)))
}
/// The verdict on a typed answer, in a card of its own.
fn result(cx: &App) -> Div {
    boxed('m', cx).mt(px(12.)).px(px(14.)).pt(px(10.)).pb(px(12.)).flex().flex_col().gap(px(4.))
}
fn verdict(text: impl IntoElement, good: bool, cx: &App) -> Div {
    let c = colours(cx);
    div().relative().text_color(if good { c.good } else { c.bad }).font_weight(FontWeight::SEMIBOLD).child(text)
}

/// Spelling or listening: type the word, or the whole sentence, you hear.
pub struct Typed {
    q: Value,
    field: Entity<TextField>,
    listen: bool,
    result: Option<(bool, String, Compared)>,
    reader: Entity<Reader>,
    focus: bool,
}
impl EventEmitter<Checked> for Typed {}

impl Typed {
    pub fn new(q: Value, reader: Entity<Reader>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let listen = q["kind"] == "listen";
        let field = cx.new(|cx| {
            if listen {
                area("answer", "Type the sentence…", 1, Chord::Plain, 16., cx)
            } else {
                field("answer", "Type the word…", cx).part(TextFieldPart::Input, |s| s.text_size(px(16.)))
            }
            .label("Your answer")
        });
        cx.subscribe_in(&field, window, |s, field, e: &TextFieldEvent, window, cx| match e {
            TextFieldEvent::Submit => s.check(cx),
            TextFieldEvent::Change => {
                // One sentence, so no line breaks.
                let text = field.read(cx).text().to_owned();
                if text.contains('\n') {
                    let flat = text.split('\n').map(str::trim).collect::<Vec<_>>().join(" ");
                    field.update(cx, |f, cx| f.set_text(&flat, window, cx));
                }
                cx.notify();
            }
            _ => {}
        })
        .detach();
        cx.observe(&reader, |_, _, cx| cx.notify()).detach();
        // Listening starts with the sentence; spelling waits for Play.
        if let (true, Some(t)) = (listen, q["audio"].as_str()) {
            reader.update(cx, |r, cx| r.say(t.to_owned(), false, cx));
        }
        Self { q, field, listen, result: None, reader, focus: true }
    }

    #[cfg(debug_assertions)]
    pub fn field(&self) -> &Entity<TextField> {
        &self.field
    }

    pub fn check(&mut self, cx: &mut Context<Self>) {
        let text = self.field.read(cx).text().trim().to_owned();
        if self.result.is_some() || text.is_empty() {
            return;
        }
        let answer = s(&self.q, "answer_text");
        let c = compare(&answer, &text);
        let right = if self.listen { c.score >= 0.9 } else { norm(&text) == norm(&answer) };
        self.result = Some((right, text, c));
        cx.emit(Checked(right));
        cx.notify();
    }
}

impl Render for Typed {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *colours(cx);
        let done = self.result.is_some();
        let focus = std::mem::take(&mut self.focus);
        self.field.update(cx, |f, cx| {
            if done {
                f.set_editing(Editing::ReadOnly, window, cx);
            }
            if focus {
                f.focus(window, cx);
            }
        });
        let (q, listen) = (&self.q, self.listen);
        let text = |k: &str| q[k].as_str().filter(|t| !t.is_empty()).map(String::from);
        let mut out = div().children(text("scene").map(|t| scene(t, cx))).child(prompt(s(q, "prompt"), 8.));
        if !listen {
            out = out.children(text("detail").map(|t| detail(t, cx))).children(text("hint").map(|t| meta(format!("Meaning: {t}"), cx).mt(px(12.5)).mb(px(12.5))));
        }
        if let Some(t) = text("audio") {
            let play = play_row("typed", &t, listen, &self.reader, cx);
            if !play.is_empty() {
                out = out.child(row().mt(px(10.)).mb(px(4.)).children(play));
            }
        }
        let mut answer = div().flex().items_end().gap(px(8.)).mt(px(10.)).child(boxed('s', cx).flex_1().min_w_0().px(px(12.)).pt(px(6.)).pb(px(9.)).when(done && listen, |d| d.opacity(0.75)).children(ring(&self.field, !done, window, cx)).child(div().relative().child(self.field.clone())));
        if !done {
            let some = !self.field.read(cx).text().trim().is_empty();
            answer = answer.child(when_on(btn("check", Tone::Cherry, "Check", None, cx), some, cx.listener(|s, _, _, cx| s.check(cx))));
        }
        out = out.child(answer);
        if let Some((right, typed, cmp)) = &self.result {
            let mut card = result(cx);
            if listen {
                card = card
                    .child(verdict(format!("{} {}% of the words.", if *right { "Yes!" } else { "Nearly." }, (cmp.score * 100.).round()), *right, cx))
                    .child(div().relative().text_size(px(15.)).line_height(px(25.5)).child(marks(None, &cmp.want, ink(c.good), missed(&c), &c)));
                if cmp.got.iter().any(|m| !m.ok) {
                    card = card.child(div().relative().text_size(px(15.)).line_height(px(25.5)).child(marks(Some("You wrote: ".into()), &cmp.got, Default::default(), struck(c.bad), &c)));
                }
            } else if *right {
                card = card.child(verdict("Yes! Spelled right.", true, cx));
            } else {
                let line = rich(vec![
                    ("It's spelled ".into(), Default::default()),
                    (s(q, "answer_text"), bold(ink(c.good))),
                    (", not ".into(), Default::default()),
                    (typed.clone(), struck(c.bad)),
                    (".".into(), Default::default()),
                ]);
                card = card.child(verdict(line, false, cx));
            }
            if !listen {
                card = card.children(text("audio").map(|t| div().relative().italic().child(t)));
            }
            out = out.child(card.children(text("translation").map(|t| meta(t, cx).relative())));
        }
        out
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mic {
    Idle,
    Listening,
    Transcribing,
}

/// Sentence expansion: Mochi says a short sentence; then, for a detail and
/// then a connector, you say the longer sentence out loud before hearing
/// Mochi's. With the Voice part's listening, Mochi also hears what you said
/// and marks the words you got.
pub struct Expand {
    q: Value,
    /// What to add, and the sentence with it.
    steps: [(Option<String>, String); 3],
    step: usize,
    /// How many steps' sentences are shown (the first is shown at once).
    shown: usize,
    attempts: HashMap<usize, (String, Compared)>,
    mic: Mic,
    can_listen: bool,
    rated: bool,
    /// The listen in progress, 0 if none.
    listening: u64,
    reader: Entity<Reader>,
}
impl EventEmitter<Checked> for Expand {}

impl Expand {
    pub fn new(q: Value, reader: Entity<Reader>, cx: &mut Context<Self>) -> Self {
        let d = &q["expand"];
        let steps = [(None, s(d, "core")), (Some(s(d, "detail")), s(d, "middle")), (Some(format!("{} / {}", s(d, "connector"), s(d, "hint"))), s(d, "full"))];
        ask(cx, "voice_status", json!({}), |x, v, _| x.can_listen = v.is_ok_and(|v| v["listen"] == true));
        cx.observe(&reader, |_, _, cx| cx.notify()).detach();
        reader.update(cx, |r, cx| r.say(steps[0].1.clone(), false, cx));
        Self { q, steps, step: 0, shown: 1, attempts: HashMap::new(), mic: Mic::Idle, can_listen: false, rated: false, listening: 0, reader }
    }

    fn record(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.listening != 0 {
            // Pressed again: that's the end of what you're saying.
            stop_listening(self.listening, false);
            return;
        }
        let id = new_id();
        self.listening = id;
        self.mic = Mic::Listening;
        let (tx, rx) = std::sync::mpsc::channel::<Value>();
        let tx = std::sync::Mutex::new(tx);
        let said = listen_once(id, Some("en"), move |v| {
            let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send(v);
        });
        cx.spawn(async move |me, cx| {
            let mut said = std::pin::pin!(said);
            loop {
                let over = ready(said.as_mut()).await;
                let last = over.is_some();
                let alive = me.update(cx, |s, cx| {
                    if rx.try_iter().any(|e| e["kind"] == "transcribing") {
                        s.mic = Mic::Transcribing;
                        cx.notify();
                    }
                    if let Some(over) = over {
                        // No microphone: saying it out loud still counts.
                        s.heard(i, &over.unwrap_or_default());
                        if s.listening == id {
                            s.listening = 0;
                        }
                        s.mic = Mic::Idle;
                        cx.notify();
                    }
                });
                if last || alive.is_err() {
                    return;
                }
                cx.background_executor().timer(Duration::from_millis(50)).await;
            }
        })
        .detach();
        cx.notify();
    }

    pub fn heard(&mut self, i: usize, said: &str) {
        if !said.trim().is_empty() {
            self.attempts.insert(i, (said.to_owned(), compare(&self.steps[i].1, said)));
        }
    }

    pub fn reveal(&mut self, cx: &mut Context<Self>) {
        self.shown = self.step + 1;
        let text = self.steps[self.step].1.clone();
        self.reader.update(cx, |r, cx| r.say(text, false, cx));
        cx.notify();
    }

    pub fn more(&mut self, cx: &mut Context<Self>) {
        self.step = (self.step + 1).min(2);
        cx.notify();
    }

    pub fn rate(&mut self, smooth: bool, cx: &mut Context<Self>) {
        self.rated = true;
        cx.emit(Checked(smooth));
        cx.notify();
    }

    fn part(&self, i: usize, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let (cue, text) = &self.steps[i];
        let (open, current) = (i < self.shown, i == self.step);
        let mut card = boxed('s', cx).mb(px(8.)).px(px(12.)).pt(px(8.)).pb(px(12.)).flex().flex_col().gap(px(4.));
        card = card.child(match cue {
            Some(t) => div().relative().font_weight(FontWeight::SEMIBOLD).text_color(c.muted).child(format!("+ {t}")),
            None => h3("Say it after Mochi", cx).relative(),
        });
        if open {
            let (size, tint) = if current { (16., c.text) } else { (14., c.muted) };
            card = card.child(div().relative().text_size(px(size)).line_height(px(size * 1.5)).text_color(tint).child(text.clone()));
            let zh = s(&self.q["expand"], "zh");
            if i == 2 && !zh.is_empty() {
                card = card.child(meta(zh, cx).relative());
            }
        } else {
            card = card.child(meta("Say the longer sentence out loud, then hear Mochi's.", cx).relative());
        }
        if let Some((said, cmp)) = self.attempts.get(&i) {
            let line = div().relative().line_height(px(22.4));
            card = card.child(if open {
                let lead = format!("You said {}% of it: ", (cmp.score * 100.).round());
                let not = HighlightStyle { font_weight: None, ..missed(&c) };
                line.child(marks(Some(lead), &cmp.want, ink(c.good), not, &c))
            } else {
                line.child(rich(vec![("You said: ".into(), ink(c.muted)), (format!("“{said}”"), Default::default())]))
            });
        }
        if current {
            let mut tools = row().mt(px(2.));
            if self.can_listen {
                let label = match self.mic {
                    Mic::Listening => "Done",
                    Mic::Transcribing => "Listening back…",
                    Mic::Idle if self.attempts.contains_key(&i) => "Say it again",
                    Mic::Idle => "Say it",
                };
                let b = btn("say-it", Tone::Sponge, label, Some("mic"), cx).when(self.mic != Mic::Idle, |b| b.text_color(c.bad));
                tools = tools.child(when_on(b, self.mic != Mic::Transcribing, cx.listener(move |s, _, _, cx| s.record(i, cx))));
            }
            if open {
                tools = tools.children(play_row("expand", text, false, &self.reader, cx));
            } else {
                tools = tools.child(btn("hear", Tone::Cherry, "Hear it", Some("speaker"), cx).on_click(cx.listener(|s, _, _, cx| s.reveal(cx))));
            }
            card = card.child(tools);
        }
        card
    }
}

impl Drop for Expand {
    fn drop(&mut self) {
        if self.listening != 0 {
            stop_listening(self.listening, true);
        }
    }
}

impl Render for Expand {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut out = div().child(scene(format!("Scene: {}", s(&self.q["expand"], "scene")), cx)).child(prompt(s(&self.q, "prompt"), 8.));
        out = out.child(div().mt(px(10.)).children((0..=self.step).map(|i| self.part(i, cx)).collect::<Vec<_>>()));
        if self.step < 2 && self.shown > self.step {
            let label = if self.step == 0 { "Add a detail" } else { "Join on more" };
            out = out.child(div().flex().mt(px(2.)).child(btn("more", Tone::Cherry, label, None, cx).on_click(cx.listener(|s, _, _, cx| s.more(cx)))));
        }
        if self.step == 2 && self.shown > 2 && !self.rated {
            let rate = |id, tone, label: &'static str, ok: bool, cx: &mut Context<Self>| btn(id, tone, label, None, cx).on_click(cx.listener(move |s, _, _, cx| s.rate(ok, cx)));
            out = out.child(
                div()
                    .mt(px(4.))
                    .child(div().mb(px(6.)).child("How did the long one go?"))
                    .child(row().child(rate("smooth", Tone::Cherry, "I said it smoothly", true, cx)).child(rate("not-yet", Tone::Sponge, "Not yet", false, cx))),
            );
        }
        out
    }
}

/// Write & Polish: write a sentence or two for a real-life email or text; the
/// local AI marks real mistakes and shows one natural way to say it.
pub struct Polish {
    task: Value,
    field: Entity<TextField>,
    busy: bool,
    feedback: Option<Value>,
    error: Option<String>,
    reader: Entity<Reader>,
    focus: bool,
}
impl EventEmitter<Checked> for Polish {}

impl Polish {
    pub fn new(q: &Value, reader: Entity<Reader>, cx: &mut Context<Self>) -> Self {
        let task = q["polish"].clone();
        let hint = if task["form"] == "email" { "Write one or two sentences of the email…" } else { "Write the message…" };
        let field = cx.new(|cx| area("polish", hint, 3, Chord::Secondary, 15., cx).max_length(500).label("Your text"));
        cx.subscribe(&field, |s, _, e: &TextFieldEvent, cx| match e {
            TextFieldEvent::Submit => s.check(cx),
            TextFieldEvent::Change => cx.notify(),
            _ => {}
        })
        .detach();
        cx.observe(&reader, |_, _, cx| cx.notify()).detach();
        Self { task, field, busy: false, feedback: None, error: None, reader, focus: true }
    }

    #[cfg(debug_assertions)]
    pub fn field(&self) -> &Entity<TextField> {
        &self.field
    }

    fn enough(&self, cx: &App) -> bool {
        self.field.read(cx).text().split_whitespace().count() >= 2
    }

    pub fn check(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.feedback.is_some() || !self.enough(cx) {
            return;
        }
        self.busy = true;
        self.error = None;
        let text = self.field.read(cx).text().to_owned();
        ask(cx, "words_polish", json!({ "task": self.task, "text": text }), |s, v, cx| {
            s.busy = false;
            match v {
                Ok(f) => {
                    cx.emit(Checked(f["mistakes"].as_array().is_none_or(Vec::is_empty)));
                    s.feedback = Some(f);
                }
                Err(e) => s.error = Some(words(&e)),
            }
        });
        cx.notify();
    }
}

impl Render for Polish {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *colours(cx);
        let (locked, focus) = (self.busy || self.feedback.is_some(), std::mem::take(&mut self.focus));
        self.field.update(cx, |f, cx| {
            f.set_editing(if locked { Editing::ReadOnly } else { Editing::Editable }, window, cx);
            if focus {
                f.focus(window, cx);
            }
        });
        let text = self.field.read(cx).text().to_owned();
        let plain = text.to_lowercase().replace('\u{2019}', "'");
        let form = if self.task["form"] == "email" { "Email" } else { "Text message" };
        let mut try_words = div().flex().flex_wrap().items_center().gap(px(4.)).mt(px(6.)).mb(px(8.)).child(meta("Try to use", cx));
        for (i, w) in list(&self.task["words"]).into_iter().enumerate() {
            let used = plain.contains(&w.to_lowercase());
            let p = pill(("try", i), w, true, cx);
            try_words = try_words.child(match (&self.feedback, used) {
                (None, _) => p,
                (_, true) => p.border_color(c.ink).text_color(c.good),
                (_, false) => p.border_dashed().text_color(c.muted).tooltip(tip("Not in your text")),
            });
        }
        let mut out = div()
            .child(scene(format!("{form} · {}", s(&self.task, "scene")), cx))
            .child(prompt(s(&self.task, "task"), 8.))
            .child(try_words)
            .child(boxed('s', cx).px(px(12.)).pt(px(9.)).pb(px(12.)).when(locked, |d| d.opacity(0.75)).children(ring(&self.field, !locked, window, cx)).child(div().relative().child(self.field.clone())));
        if self.feedback.is_none() {
            let can = !self.busy && self.enough(cx);
            let label = if self.busy { "Mochi is reading it…" } else { "Check" };
            let keys = if cfg!(target_os = "macos") { "⌘ Enter" } else { "Ctrl+Enter" };
            out = out.child(row().mt(px(8.)).child(when_on(btn("check", Tone::Cherry, label, None, cx), can, cx.listener(|s, _, _, cx| s.check(cx)))).child(meta(keys, cx)));
        }
        if let Some(e) = &self.error {
            out = out.child(error(e.clone(), cx).mt(px(14.)));
        }
        if let Some(f) = &self.feedback {
            let mistakes = f["mistakes"].as_array().cloned().unwrap_or_default();
            let k = mistakes.len();
            let head = if k == 0 { "No mistakes Mochi could find. Nice!".into() } else { format!("{k} thing{} to fix:", if k == 1 { "" } else { "s" }) };
            let mut card = result(cx).child(verdict(head, k == 0, cx));
            if k > 0 {
                let wrong: Vec<String> = mistakes.iter().map(|m| s(m, "wrong")).collect();
                let wrong: Vec<&str> = wrong.iter().map(String::as_str).collect();
                let not = missed(&c);
                let parts = marked(&text, &wrong).into_iter().map(|m| (m.word, if m.ok { Default::default() } else { not })).collect();
                card = card.child(div().relative().text_size(px(15.)).line_height(px(25.5)).child(rich(parts)));
                for m in &mistakes {
                    let right = s(m, "right");
                    let mut line = vec![(s(m, "wrong"), struck(c.bad)), (" → ".into(), Default::default()), (if right.is_empty() { "(take it out)".into() } else { right }, bold(ink(c.good)))];
                    if !s(m, "why").is_empty() {
                        line.push((format!(" · {}", s(m, "why")), ink(c.muted)));
                    }
                    card = card.child(div().relative().child(rich(line)));
                }
            }
            let better = s(f, "rewrite");
            card = card.child(meta("A natural way to say it:", cx).relative().mt(px(6.))).child(div().relative().italic().text_size(px(15.)).line_height(px(22.5)).child(better.clone()));
            let play = play_row("polish", &better, false, &self.reader, cx);
            if !play.is_empty() {
                card = card.child(row().mt(px(4.)).children(play));
            }
            out = out.child(card);
        }
        out
    }
}
