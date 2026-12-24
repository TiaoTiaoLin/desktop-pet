//! Rounds of questions about your words, and real-life English.
use std::hash::{BuildHasher as _, RandomState};
use std::time::{Duration, Instant};

use parallax::gpui::{App, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, IntoElement, Render, ScrollHandle, SharedString, Task, Window, div, prelude::*, px};
use parallax::widgets::select::{SelectEvent, SelectState};
use parallax::widgets::select_list::SelectItem;
use serde_json::{Value, json};
use tauri::ui::{store, stored};

use super::Go;
use super::kit::*;
use super::questions::{Checked, Expand, Polish, Typed, detail, prompt, scene};
use crate::cake::{Tone, colours, icon, plain, plain_on, tip};
use crate::voice::words;

const KINDS: [(&str, &str); 10] = [
    ("meaning", "English → 中文"),
    ("word", "中文 → English"),
    ("definition", "English definition → word"),
    ("synonym", "Synonyms"),
    ("blank", "Fill in the blank"),
    ("chunk", "Word chunks"),
    ("listen", "Dictation"),
    ("spell", "Spelling"),
    ("expand", "Sentence expansion"),
    ("polish", "Write & Polish"),
];
/// The question types for your words, by skill.
const GROUPS: [(&str, &[&str]); 3] = [("Vocabulary", &["meaning", "word", "definition", "synonym"]), ("In a sentence", &["blank", "chunk"]), ("Listening & spelling", &["listen", "spell"])];

fn all_kinds() -> impl Iterator<Item = &'static str> {
    GROUPS.iter().flat_map(|g| g.1.iter().copied())
}
fn kind_name(kind: &str) -> &'static str {
    KINDS.iter().find(|k| k.0 == kind).map_or("", |k| k.1)
}

/// The scenes in the picker, grouped; any others go last.
const SCENES: [(&str, &[&str]); 4] = [
    ("Campus", &["Office hours", "Group project"]),
    ("Everyday life", &["Coffee shop", "Grocery checkout", "Bank", "Renting", "Walk-in clinic", "Transit", "Winter weather", "Phone calls & appointments"]),
    ("Work & errands", &["Tech interviews", "Workplace", "Store", "Customer service", "Government office"]),
    ("Chatting", &["Friends", "Group chat", "Marketplace"]),
];

const SCENE_KEY: &str = "learn-scene";
/// The kinds you turned off are kept, rather than the ones on, so kinds added
/// later start on. (An older list of the ones on still counts.)
const KINDS_OFF_KEY: &str = "learn-kinds-off";
const OLD_KINDS_KEY: &str = "learn-kinds";
const OLD_KINDS: [&str; 7] = ["meaning", "word", "definition", "synonym", "blank", "spell", "listen"];

fn kinds_from(off: Option<&str>, on: Option<&str>) -> Vec<&'static str> {
    let read = |t: Option<&str>| t.and_then(|t| serde_json::from_str::<Vec<String>>(t).ok());
    if let Some(off) = read(off) {
        return all_kinds().filter(|k| !off.iter().any(|o| o == k)).collect();
    }
    if let Some(on) = read(on).filter(|o| !o.is_empty()) {
        return all_kinds().filter(|k| on.iter().any(|o| o == k) || !OLD_KINDS.contains(k)).collect();
    }
    all_kinds().collect()
}

/// A missed question, to ask again with its options in a new order.
fn again(q: &Value, dice: impl Fn(usize) -> u64) -> Value {
    let options = q["options"].as_array().cloned().unwrap_or_default();
    let mut order: Vec<usize> = (0..options.len()).collect();
    order.sort_by_key(|i| dice(*i));
    let mut q = q.clone();
    let answer = q["answer"].as_u64().unwrap_or(0) as usize;
    q["options"] = order.iter().map(|i| options[*i].clone()).collect();
    q["answer"] = order.iter().position(|i| *i == answer).unwrap_or(0).into();
    q["retry"] = true.into();
    q
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Words,
    Speak,
    Write,
}
impl Mode {
    fn skill(self) -> (&'static str, usize) {
        if self == Mode::Write { ("write", 3) } else { ("speak", 5) }
    }
}

/// A question that reports right or wrong itself.
enum Card {
    Pick,
    Typed(Entity<Typed>),
    Expand(Entity<Expand>),
    Polish(Entity<Polish>),
}

pub struct Practice {
    status: Value,
    level: Option<String>,
    kinds: Vec<&'static str>,
    round: Option<Vec<Value>>,
    at: usize,
    /// The card for the question at `at`, once it's up.
    card: Option<Card>,
    /// The answer: the option picked, and whether it was right.
    picked: Option<usize>,
    right: Option<bool>,
    score: usize,
    mode: Mode,
    editing: bool,
    real: Option<Value>,
    scene: String,
    /// Getting a round ready: what for, since when.
    loading: Option<(&'static str, Instant)>,
    /// A cancelled or replaced wait drops its round.
    ticket: u64,
    seconds: Task<()>,
    load_error: Option<String>,
    levels: Entity<SelectState>,
    scenes: Entity<SelectState>,
    reader: Entity<Reader>,
    next: FocusHandle,
    focus_next: bool,
    scroll: ScrollHandle,
    portraits: [Entity<Portrait>; 3],
}
impl EventEmitter<Go> for Practice {}

impl Practice {
    pub fn new(status: Value, reader: Entity<Reader>, scroll: ScrollHandle, cx: &mut Context<Self>) -> Self {
        let levels = cx.new(|cx| SelectState::new(vec![SelectItem::new("Everyday words").value("")], Some(0), cx));
        let scenes = cx.new(|cx| SelectState::new(vec![SelectItem::new("Any scene").value("")], Some(0), cx));
        cx.subscribe(&levels, |s, state, _: &SelectEvent, cx| {
            s.level = state.read(cx).selected_value().map(|v| v.to_string());
            cx.notify();
        })
        .detach();
        cx.subscribe(&scenes, |s, state, _: &SelectEvent, cx| {
            s.scene = state.read(cx).selected_value().map(|v| v.to_string()).unwrap_or_default();
            store(SCENE_KEY, Some(&s.scene));
            cx.notify();
        })
        .detach();
        cx.observe(&reader, |_, _, cx| cx.notify()).detach();
        ask(cx, "settings_get", json!({}), |p, v, cx| {
            if let Ok(v) = v {
                let level = s(&v, "word_level");
                p.levels.update(cx, |l, cx| l.set_selected_value(&level, cx));
                p.level = Some(level);
            }
        });
        Self::load_real(cx);
        let mut p = Self {
            status: Value::Null,
            level: None,
            kinds: kinds_from(stored(KINDS_OFF_KEY).as_deref(), stored(OLD_KINDS_KEY).as_deref()),
            round: None,
            at: 0,
            card: None,
            picked: None,
            right: None,
            score: 0,
            mode: Mode::Words,
            editing: false,
            real: None,
            scene: stored(SCENE_KEY).unwrap_or_default(),
            loading: None,
            ticket: 0,
            seconds: Task::ready(()),
            load_error: None,
            levels,
            scenes,
            reader,
            next: cx.focus_handle().tab_stop(true),
            focus_next: false,
            scroll,
            portraits: [("study", 70.), ("cheer", 70.), ("plain", 70.)].map(|(pose, size)| cx.new(|cx| Portrait::new(pose, size, cx))),
        };
        p.set_status(status, cx);
        p
    }

    pub fn set_status(&mut self, status: Value, cx: &mut Context<Self>) {
        if self.status["levels"] != status["levels"] {
            let mut items = vec![SelectItem::new("Everyday words").value("")];
            items.extend(status["levels"].as_array().into_iter().flatten().map(|l| SelectItem::new(l[1].as_str().unwrap_or("").to_owned()).value(l[0].as_str().unwrap_or("").to_owned())));
            let level = self.level.clone().unwrap_or_default();
            refill(&self.levels, items, &level, cx);
        }
        self.status = status;
        cx.notify();
    }

    fn load_real(cx: &mut Context<Self>) {
        ask(cx, "words_real_status", json!({}), |p, v, cx| {
            let Ok(v) = v else { return };
            let there: Vec<String> = v["scenes"].as_array().into_iter().flatten().map(|c| s(c, "scene")).collect();
            let mut items = vec![SelectItem::new("Any scene").value("")];
            for (group, scenes) in SCENES {
                items.extend(scenes.iter().filter(|x| there.iter().any(|t| t == *x)).map(|x| SelectItem::new(*x).group(group)));
            }
            items.extend(there.iter().filter(|t| !SCENES.iter().any(|g| g.1.contains(&t.as_str()))).map(|t| SelectItem::new(t.clone()).group("More")));
            let scene = p.scene.clone();
            refill(&p.scenes, items, &scene, cx);
            p.real = Some(v);
        });
    }

    fn has(&self, part: &str) -> bool {
        self.status[part] == true
    }
    /// Dictation needs Mochi's voice.
    fn offered(&self, kind: &str) -> bool {
        kind != "listen" || self.has("voice")
    }
    fn usable(&self) -> Vec<&'static str> {
        self.kinds.iter().copied().filter(|k| self.offered(k)).collect()
    }

    /// Gets a round ready. The local AI may write sentences first, which can
    /// take a while; stepping away is fine, as Rust keeps what it writes.
    fn load(&mut self, note: &'static str, mode: Mode, command: &str, args: Value, cx: &mut Context<Self>) {
        self.ticket += 1;
        let mine = self.ticket;
        self.loading = Some((note, Instant::now()));
        self.load_error = None;
        self.seconds = cx.spawn(async move |me, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if me.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        });
        ask(cx, command, args, move |p, v, _| {
            if p.ticket != mine {
                return;
            }
            p.wait_over();
            match v {
                Ok(v) => {
                    p.round = Some(v.as_array().cloned().unwrap_or_default());
                    p.mode = mode;
                    p.score = 0;
                    p.turn_to(0);
                    p.scroll.set_offset(Default::default());
                }
                Err(e) => p.load_error = Some(words(&e)),
            }
        });
        cx.notify();
    }

    fn wait_over(&mut self) {
        self.loading = None;
        self.seconds = Task::ready(());
    }

    fn turn_to(&mut self, at: usize) {
        self.at = at;
        self.card = None;
        self.picked = None;
        self.right = None;
    }

    pub fn start_real(&mut self, mode: Mode, cx: &mut Context<Self>) {
        let (skill, count) = mode.skill();
        let scene = (!self.scene.is_empty()).then_some(&self.scene);
        // New drills are written in the background, so this one is quick.
        self.load("Getting ready…", mode, "words_real_round", json!({ "skill": skill, "scene": scene, "count": count }), cx);
    }

    pub fn start(&mut self, review: bool, cx: &mut Context<Self>) {
        let kinds = self.usable();
        let writing = kinds.iter().any(|k| ["spell", "listen", "chunk"].contains(k));
        let note = if writing && self.has("writer") { "Getting sentences ready… Mochi may write a few new ones first." } else { "Getting ready…" };
        let level = (!review).then(|| self.level.clone().unwrap_or_default());
        self.load(note, Mode::Words, "words_round", json!({ "level": level, "count": 10, "kinds": kinds }), cx);
    }

    fn finish(&mut self, cx: &mut Context<Self>) {
        self.round = None;
        self.turn_to(0);
        Self::load_real(cx);
        cx.notify();
    }

    pub fn next(&mut self, cx: &mut Context<Self>) {
        self.turn_to(self.at + 1);
        cx.notify();
    }

    fn toggle(&mut self, kind: &'static str, cx: &mut Context<Self>) {
        if self.kinds.contains(&kind) {
            self.kinds.retain(|k| *k != kind);
        } else {
            self.kinds.push(kind);
        }
        let off: Vec<_> = all_kinds().filter(|k| !self.kinds.contains(k)).collect();
        store(KINDS_OFF_KEY, Some(&json!(off).to_string()));
        store(OLD_KINDS_KEY, None);
        cx.notify();
    }

    pub fn pick(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(q) = self.round.as_ref().and_then(|r| r.get(self.at)) else { return };
        if self.picked.is_none() {
            let right = q["answer"].as_u64() == Some(i as u64);
            self.picked = Some(i);
            self.answered(right, cx);
        }
    }

    fn answered(&mut self, right: bool, cx: &mut Context<Self>) {
        let Some(round) = &mut self.round else { return };
        let Some(q) = round.get(self.at).cloned() else { return };
        self.right = Some(right);
        self.focus_next = true;
        // The way on comes into view.
        self.scroll.scroll_to_bottom();
        let retry = q["retry"] == true;
        // The score counts first tries; a missed word comes back at the end of the round.
        if right && !retry {
            self.score += 1;
        }
        if !s(&q, "word").is_empty() {
            // The kind tells Rust how much the answer counts; a missed word is saved.
            go("words_answer", json!({ "word": q["word"], "right": right, "kind": q["kind"] }));
            if !right && !retry {
                let dice = RandomState::new();
                round.push(again(&q, |i| dice.hash_one(i)));
            }
        } else if q["expand"].is_object() {
            go("words_real_done", json!({ "skill": "speak", "key": q["expand"]["full"], "ok": right }));
        } else if q["polish"].is_object() {
            go("words_real_done", json!({ "skill": "write", "key": q["polish"]["task"], "ok": right }));
        }
        cx.notify();
    }

    #[cfg(debug_assertions)]
    pub fn rehearse(&mut self, step: &str, v: &Value, window: &mut Window, cx: &mut Context<Self>) {
        let text = v.as_str().unwrap_or("");
        match (step, &self.card) {
            ("review", _) => self.start(v == true, cx),
            ("speak", _) => self.start_real(Mode::Speak, cx),
            ("write", _) => self.start_real(Mode::Write, cx),
            ("pick", _) => self.pick(v.as_u64().unwrap_or(0) as usize, cx),
            ("next", _) => self.next(cx),
            ("edit", _) => self.editing = true,
            ("type", Some(Card::Typed(t))) => {
                let f = t.read(cx).field().clone();
                f.update(cx, |f, cx| f.set_text(text, window, cx));
            }
            ("type", Some(Card::Polish(t))) => {
                let f = t.read(cx).field().clone();
                f.update(cx, |f, cx| f.set_text(text, window, cx));
            }
            ("check", Some(Card::Typed(t))) => t.clone().update(cx, |t, cx| t.check(cx)),
            ("check", Some(Card::Polish(t))) => t.clone().update(cx, |t, cx| t.check(cx)),
            (_, Some(Card::Expand(e))) => e.clone().update(cx, |e, cx| match step {
                "reveal" => e.reveal(cx),
                "more" => e.more(cx),
                "rate" => e.rate(v == true, cx),
                "said" => e.heard(v[0].as_u64().unwrap_or(0) as usize, v[1].as_str().unwrap_or("")),
                _ => {}
            }),
            _ => {}
        }
        cx.notify();
    }

    fn deal(&mut self, q: &Value, window: &mut Window, cx: &mut Context<Self>) {
        if self.card.is_some() {
            return;
        }
        let reader = self.reader.clone();
        self.card = Some(if q["kind"] == "polish" {
            let e = cx.new(|cx| Polish::new(q, reader, cx));
            cx.subscribe(&e, |p, _, r: &Checked, cx| p.answered(r.0, cx)).detach();
            Card::Polish(e)
        } else if q["kind"] == "expand" {
            let e = cx.new(|cx| Expand::new(q.clone(), reader, cx));
            cx.subscribe(&e, |p, _, r: &Checked, cx| p.answered(r.0, cx)).detach();
            Card::Expand(e)
        } else if q["answer_text"].is_string() {
            let e = cx.new(|cx| Typed::new(q.clone(), reader, window, cx));
            cx.subscribe(&e, |p, _, r: &Checked, cx| p.answered(r.0, cx)).detach();
            Card::Typed(e)
        } else {
            Card::Pick
        });
    }

    fn question(&mut self, q: Value, count: usize, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.deal(&q, window, cx);
        let c = *colours(cx);
        let at = self.at;
        let stop = plain("stop", Tone::Sponge, "Stop", "Stop", (10., 3.), 14., cx).on_click(cx.listener(|p, _, _, cx| p.finish(cx)));
        let mut out = div().child(div().flex().items_center().gap(px(10.)).child(meta(format!("{} / {count}", at + 1), cx)).child(track(at as f32 / count as f32, cx)).child(stop));
        if q["retry"] == true {
            out = out.child(div().flex().mt(px(14.)).child(tag("Once more", pink(&c), c.bad)));
        }
        out = match self.card.as_ref().expect("dealt above") {
            Card::Typed(e) => out.child(e.clone()),
            Card::Expand(e) => out.child(e.clone()),
            Card::Polish(e) => out.child(e.clone()),
            Card::Pick => out.child(self.options(&q, cx)),
        };
        match self.right {
            Some(right) => out.child(self.verdict(&q, right, at + 1 < self.round.as_ref().map_or(0, Vec::len), window, cx)),
            None => out,
        }
    }

    fn options(&self, q: &Value, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let text = |k: &str| q[k].as_str().filter(|t| !t.is_empty()).map(String::from);
        let mut grid = div().grid().grid_cols(2).gap(px(8.)).mt(px(12.));
        let answer = q["answer"].as_u64().unwrap_or(0) as usize;
        for (i, o) in list(&q["options"]).into_iter().enumerate() {
            let (fill, dim) = match self.picked {
                None => (c.sponge, false),
                Some(_) if i == answer => (c.good_fill, false),
                Some(p) if i == p => (c.bad_fill, false),
                Some(_) => (c.sponge, true),
            };
            let body = div().flex().w_full().items_center().justify_center().text_center().min_h(px(29.)).min_w_0().child(div().min_w_0().child(o.clone()));
            grid = grid.child(
                plain_on(("option", i), fill, c.text, o, body, (10., 8.5), 15., cx)
                    .when(dim, |b| b.opacity(0.45))
                    .when(self.picked.is_some(), |b| b.cursor_default().tab_stop(false))
                    .on_click(cx.listener(move |p, _, _, cx| p.pick(i, cx))),
            );
        }
        div().children(text("scene").map(|t| scene(t, cx))).child(prompt(s(q, "prompt"), 18.)).children(text("detail").map(|t| detail(t, cx))).child(grid)
    }

    fn verdict(&mut self, q: &Value, right: bool, more: bool, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let text = |k: &str| q[k].as_str().filter(|t| !t.is_empty()).map(String::from);
        let mut card = boxed('m', cx).mt(px(14.)).px(px(14.)).pt(px(10.)).pb(px(10.)).flex().flex_col().gap(px(4.));
        let line = match self.card {
            Some(Card::Polish(_)) => Some(if right { "Nicely written!".into() } else { "Good practice: the fixes are above.".into() }),
            Some(Card::Expand(_)) => Some(if right { "Nicely said!".into() } else { "That's how it gets smooth: one more go next time.".into() }),
            Some(Card::Pick) => Some(if right { "Yes!".to_owned() } else { format!("Not quite: it's “{}”.", q["options"][q["answer"].as_u64().unwrap_or(0) as usize].as_str().unwrap_or("")) }),
            _ => None,
        };
        card = card.children(line.map(|l| div().relative().font_weight(FontWeight::SEMIBOLD).text_color(if right { c.good } else { c.bad }).child(l)));
        card = card.children(text("explain").map(|t| meta(t, cx).relative()));
        let word = s(q, "word");
        if !word.is_empty() && !right {
            let note = if q["retry"] == true { "It's in My words, and comes back soon." } else { "Saved in My words. It comes back once more at the end of this round." };
            card = card.child(div().relative().flex().items_center().gap(px(5.)).child(icon("bookmark", 15., cx)).child(meta(note, cx).flex_1().min_w_0()));
        }
        if let (Some(Card::Pick), Some(t)) = (&self.card, text("audio")) {
            card = card.child(div().relative().italic().child(t.clone())).children(text("translation").map(|t| meta(t, cx).relative()));
            let play = play_row("verdict", &t, false, &self.reader, cx);
            if !play.is_empty() {
                card = card.child(row().mt(px(4.)).children(play));
            }
        }
        if std::mem::take(&mut self.focus_next) {
            self.next.focus(window, cx);
        }
        let mut last = row().mt(px(8.));
        if !word.is_empty() {
            let label = format!("Look up “{word}”");
            let shown = div().underline().text_decoration_color(c.muted).font_weight(FontWeight::SEMIBOLD).child(label.clone());
            last = last.child(plain_on("look-up", c.sponge, c.muted, label, shown, (14., 6.), 14., cx).on_click(cx.listener(move |_, _, _, cx| cx.emit(Go::LookUpFromPractice(word.clone())))));
        }
        let next = btn("next", Tone::Cherry, if more { "Next" } else { "See how I did" }, None, cx).track_focus(&self.next).on_click(cx.listener(|p, _, _, cx| p.next(cx)));
        card.child(last.child(div().flex_1()).child(next))
    }

    fn done(&self, round: &[Value], cx: &mut Context<Self>) -> Div {
        let firsts = round.iter().filter(|q| q["retry"] != true).count();
        let perfect = self.score == firsts;
        let how = match self.mode {
            Mode::Speak => "said smoothly",
            Mode::Write => "with nothing to fix",
            Mode::Words => "right",
        };
        let say = match self.mode {
            _ if perfect => "Perfect! Mochi is doing a little hop.",
            Mode::Speak => "Long sentences get smoother every time you say them.",
            Mode::Write => "Every fix is one you won't need next time.",
            Mode::Words if self.score * 2 >= firsts => "Nicely done.",
            Mode::Words => "Every miss is a word you'll know better next time.",
        };
        let mut buttons = row();
        if self.mode != Mode::Words {
            let mode = self.mode;
            buttons = buttons.child(when_on(btn("another", Tone::Sponge, "Another round", None, cx), self.loading.is_none(), cx.listener(move |p, _, _, cx| p.start_real(mode, cx))));
        }
        div()
            .flex()
            .flex_col()
            .items_center()
            .text_center()
            .pt(px(24.))
            .child(self.portraits[if perfect { 1 } else { 2 }].clone())
            .child(div().mt(px(4.)).mb(px(8.)).text_size(px(18.)).line_height(px(27.)).font_weight(FontWeight::SEMIBOLD).child(format!("{} of {firsts} {how}!", self.score)))
            .child(div().my(px(14.)).child(say))
            .child(buttons.child(btn("done", Tone::Cherry, "Done", None, cx).on_click(cx.listener(|p, _, _, cx| p.finish(cx)))))
    }

    /// While a round gets ready: what's happening, and that leaving is fine.
    fn waiting(&self, note: &'static str, since: Instant, cx: &mut Context<Self>) -> Div {
        let secs = since.elapsed().as_secs();
        let small = |t: SharedString| meta(t, cx).max_w(px(340.));
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .px(px(24.))
            .py(px(36.))
            .text_center()
            .child(self.portraits[0].clone())
            .child(div().mt(px(8.)).mb(px(2.)).text_size(px(17.)).line_height(px(25.5)).font_weight(FontWeight::SEMIBOLD).child(note))
            .when(secs >= 3, |d| d.child(small(format!("{secs} seconds so far. Writing new sentences can take a little while.").into())))
            .child(small("You can close this window or do something else. Anything Mochi writes is kept, so next time is quicker.".into()))
            .child(div().mt(px(12.)).child(btn("back", Tone::Sponge, "Back", None, cx).on_click(cx.listener(|p, _, _, cx| {
                p.ticket += 1;
                p.wait_over();
                cx.notify();
            }))))
    }

    fn my_words(&self, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let (due, saved, usable) = (n(&self.status, "due"), n(&self.status, "saved"), self.usable());
        let ready = self.loading.is_none() && !usable.is_empty();
        let line = if due > 0 {
            format!("{due} saved word{} ready for review.", if due == 1 { " is" } else { "s are" })
        } else if saved > 0 {
            "Nothing to review right now. Your words come back when it's time.".into()
        } else {
            "Save words as you look them up, and they'll come back here for review.".into()
        };
        let many = if due > 0 { format!("{} ", due.min(10)) } else { String::new() };
        let review = format!("Review {many}word{}", if due == 1 { "" } else { "s" });
        let offered = all_kinds().filter(|k| self.offered(k)).count();
        let summary = match usable.len() {
            0 => "none".into(),
            k if k == offered => format!("all {offered}"),
            ..=2 => usable.iter().map(|k| kind_name(k)).collect::<Vec<_>>().join(" · "),
            k => format!("{k} of {offered}"),
        };
        let names = usable.iter().map(|k| kind_name(k)).collect::<Vec<_>>().join(" · ");
        let edit = link("edit-kinds", if self.editing { "Done" } else { "Edit" }, cx).aria_expanded(self.editing).on_click(cx.listener(|p, _, _, cx| {
            p.editing = !p.editing;
            cx.notify();
        }));
        let summary = div()
            .id("kinds")
            .relative()
            .flex()
            .flex_wrap()
            .mt(px(12.))
            .text_size(px(13.))
            .line_height(px(19.5))
            .child(rich(vec![("Question types: ".into(), ink(c.muted)), (format!("{summary} · "), Default::default())]))
            .child(edit)
            .when(!names.is_empty(), |d| d.tooltip(tip(names)));
        let mut card = boxed('m', cx)
            .mb(px(12.))
            .px(px(14.))
            .pt(px(12.))
            .pb(px(12.))
            .child(h2("My words").relative().mb(px(12.5)))
            .child(meta(line, cx).relative().mb(px(10.)))
            .child(row().child(when_on(btn("review", Tone::Cherry, review, None, cx), due > 0 && ready, cx.listener(|p, _, _, cx| p.start(true, cx)))))
            .child(
                row()
                    .mt(px(8.))
                    .child(meta("New words from", cx))
                    .child(picker("level", "Word list", &self.levels, 14., cx).min_w(px(136.)))
                    .child(when_on(btn("learn-new", Tone::Sponge, "Learn new", None, cx), ready, cx.listener(|p, _, _, cx| p.start(false, cx)))),
            )
            .child(summary);
        if self.editing {
            let mut all = ruled(cx).relative().mt(px(8.));
            for (i, (title, kinds)) in GROUPS.iter().enumerate() {
                let mut chips = div().flex().flex_wrap().gap(px(6.)).mt(px(6.)).mb(px(4.));
                for k in kinds.iter().copied() {
                    let there = self.offered(k);
                    let on = there && self.kinds.contains(&k);
                    let toggle = cx.listener(move |p, _, _, cx| p.toggle(k, cx));
                    // On and off differ by colour only: a change of weight would reflow the row.
                    let chip = plain_on(k, c.sponge, if on { c.text } else { c.muted }, kind_name(k), kind_name(k), (14., 6.), 14., cx).aria_toggled(on.into());
                    chips = chips.child(if there { chip.on_click(toggle) } else { chip.opacity(0.45).cursor_default().tab_stop(false).tooltip(tip("Needs the Voice part")) });
                }
                let group = if i > 0 { ruled(cx).mt(px(10.)) } else { div() };
                all = all.child(group.child(h3(*title, cx)).child(chips));
            }
            card = card.child(all);
        }
        if usable.is_empty() {
            card = card.child(error("Pick at least one question type.", cx).relative().my(px(14.)));
        }
        card
    }

    fn real_life(&self, cx: &mut Context<Self>) -> Div {
        // The counts for the chosen scene, or all scenes.
        let sum = |k: &str| -> i64 { self.real.iter().flat_map(|r| r["scenes"].as_array()).flatten().filter(|x| self.scene.is_empty() || s(x, "scene") == self.scene).map(|x| n(x, k)).sum() };
        let week = |k: &str| self.real.as_ref().map(|r| n(r, k)).filter(|w| *w > 0).map_or(String::new(), |w| format!(" · {w} this week"));
        let intro = if self.scene.is_empty() {
            "Campus, work, errands and everyday chats in Canada. Pick a scene to practise just that one.".into()
        } else {
            format!("Only “{}” for now: handy right before you need it.", self.scene)
        };
        let speak = (sum("speak"), sum("speak_new"), week("speak_week"));
        let write = (sum("write"), sum("write_new"), week("write_week"));
        let part = |mode: Mode, mark: &'static str, head: &'static str, title: &'static str, about: &'static str, there: bool, need: &'static str, empty: &'static str, (total, fresh, week): (i64, i64, String), unit: &str, cx: &mut Context<Self>| {
            let ok = there && total > 0;
            let count = if !there { need.into() } else if total == 0 { empty.into() } else { format!("{fresh} new{week}") };
            let go = when_on(btn(head, Tone::Cherry, format!("Start · {} {unit}", mode.skill().1), None, cx), ok && self.loading.is_none(), cx.listener(move |p, _, _, cx| p.start_real(mode, cx)));
            boxed('m', cx)
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .px(px(14.))
                .pt(px(12.))
                .pb(px(12.))
                .child(div().relative().flex().items_center().gap(px(6.)).child(icon(mark, 16.1, cx)).child(h3(head, cx)))
                .child(div().relative().mt(px(6.)).mb(px(2.)).text_size(px(16.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).child(title))
                .child(meta(about, cx).relative().flex_1().mb(px(8.)).line_height(px(17.5)))
                .child(meta(count, cx).relative().mb(px(8.)).font_weight(if ok { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }))
                .child(go)
        };
        div()
            .mt(px(18.))
            .child(div().flex().items_center().justify_between().gap(px(10.)).child(h2("Real-life English")).child(picker("scene", "Scene", &self.scenes, 13., cx).min_w(px(130.)).max_w(px(218.))))
            .child(meta(intro, cx).mt(px(4.)).mb(px(10.)))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(part(Mode::Speak, "mic", "Speak", "Sentence expansion", "Build a short sentence into a long one, out loud, with the connectors people really use.", self.has("voice"), "Needs the Voice part", "Writing only in this scene", speak, "drills", cx))
                    .child(part(Mode::Write, "pencil", "Write", "Write & Polish", "A short email or text message, with fixes and a natural version from Mochi's AI.", self.has("writer"), "Needs the Chat part", "Speaking only in this scene", write, "tasks", cx)),
            )
    }
}

/// New choices for a picker, with this one picked if it's there.
fn refill(state: &Entity<SelectState>, items: Vec<SelectItem>, value: &str, cx: &mut App) {
    let at = items.iter().position(|i| i.value == value).unwrap_or(0);
    state.update(cx, |s, cx| {
        *s = SelectState::new(items, Some(at), cx);
        cx.notify();
    });
}

/// How far along a round or a download is.
pub fn track(part: f32, cx: &App) -> Div {
    let c = colours(cx);
    div().flex_1().h(px(8.)).rounded_full().bg(c.tint).overflow_hidden().child(div().h_full().w(parallax::gpui::relative(part.clamp(0., 1.))).rounded_full().bg(c.sweet))
}

impl Render for Practice {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Another round after a real-life one waits on the last one's result, as its button does.
        if let Some(round) = self.round.take() {
            let out = if round.is_empty() {
                let why = if self.mode == Mode::Words {
                    "Mochi couldn't make questions just now. Try another word list, or more question types."
                } else {
                    "Nothing to practise here just now. Try another scene, or any scene."
                };
                let back = btn("back", Tone::Sponge, "Back", None, cx).on_click(cx.listener(|p, _, _, cx| p.finish(cx)));
                div().px(px(2.)).py(px(8.)).child(div().my(px(14.)).child(why)).child(div().flex().child(back))
            } else if self.at >= round.len() {
                self.done(&round, cx)
            } else {
                let (q, count) = (round[self.at].clone(), round.len());
                self.round = Some(round);
                return self.question(q, count, window, cx);
            };
            self.round = Some(round);
            return out;
        }
        if let Some((note, since)) = self.loading {
            return self.waiting(note, since, cx);
        }
        let failed = self.load_error.as_ref().map(|e| error(format!("Mochi couldn't get that round ready: {e}"), cx).my(px(14.)));
        div().child(self.my_words(cx)).children(failed).child(self.real_life(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_kinds_you_turned_off() {
        assert_eq!(kinds_from(None, None).len(), 8);
        assert_eq!(kinds_from(Some(r#"["listen","spell"]"#), Some(r#"["word"]"#)), ["meaning", "word", "definition", "synonym", "blank", "chunk"]);
        // An older list of the ones on: kinds it didn't know start on.
        assert_eq!(kinds_from(None, Some(r#"["word"]"#)), ["word", "chunk"]);
        assert_eq!(kinds_from(Some("null"), Some("[]")).len(), 8);
    }

    #[test]
    fn asks_a_missed_question_again_in_a_new_order() {
        let q = json!({ "word": "thaw", "options": ["a", "b", "c", "d"], "answer": 1 });
        let r = again(&q, |i| 10 - i as u64);
        assert_eq!(r["options"], json!(["d", "c", "b", "a"]));
        assert_eq!((&r["answer"], &r["retry"]), (&json!(2), &json!(true)));
        // Typed ones have no options.
        assert_eq!(again(&json!({ "options": [], "answer": 0 }), |_| 0)["options"], json!([]));
    }

    #[test]
    fn every_kind_has_a_name() {
        assert!(all_kinds().all(|k| !kind_name(k).is_empty()));
    }
}
