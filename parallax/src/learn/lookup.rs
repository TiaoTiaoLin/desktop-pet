//! Looking a word up in the offline dictionary.
use std::time::Duration;

use parallax::gpui::{Context, Div, Entity, Focusable as _, FontWeight, IntoElement, MouseButton, Render, ScrollHandle, SharedString, Subscription, Task, Window, deferred, div, prelude::*, px};
use parallax::widgets::text_field::{TextField, TextFieldEvent, TextFieldPart};
use serde_json::{Value, json};
use tauri::ui::{store, stored};

use super::kit::*;
use crate::cake::{Skin, Tone, colours, field, icon, plain, tip};

const RECENT: &str = "learn-recent";

fn recent() -> Vec<String> {
    stored(RECENT).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub struct LookUp {
    field: Entity<TextField>,
    /// Goes in the box at the next drawing, which has the window. It needs no suggestions.
    fill: Option<String>,
    focus: bool,
    suggestions: Vec<(SharedString, SharedString)>,
    highlight: Option<usize>,
    view: Option<Value>,
    missing: Option<String>,
    history: Vec<String>,
    meanings: String,
    reader: Entity<Reader>,
    scroll: ScrollHandle,
    suggesting: Task<()>,
    _keys: Subscription,
}

impl LookUp {
    pub fn new(wanted: Option<String>, reader: Entity<Reader>, scroll: ScrollHandle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            field("learn-search", "Type an English word…", cx).label("Look up a word").part(TextFieldPart::Field, |s| s.h(px(34.))).part(TextFieldPart::Input, |s| s.text_size(px(16.)))
        });
        cx.subscribe(&field, |s, field, e: &TextFieldEvent, cx| {
            match e {
                TextFieldEvent::Change => s.typed(field.read(cx).text().to_owned(), cx),
                TextFieldEvent::Submit => {
                    let word = s.highlight.and_then(|i| s.suggestions.get(i)).map(|x| x.0.to_string());
                    let word = word.unwrap_or_else(|| field.read(cx).text().to_owned());
                    s.open(&word, cx);
                }
                TextFieldEvent::Blur => s.suggestions.clear(),
                _ => return,
            }
            cx.notify();
        })
        .detach();
        // The arrows walk the suggestions; the field would take them as its own.
        let (me, here) = (cx.weak_entity(), window.window_handle());
        let keys = cx.intercept_keystrokes(move |e, window, cx| {
            if window.window_handle() != here || e.keystroke.modifiers.modified() {
                return;
            }
            let took = me.update(cx, |s, cx| s.field.focus_handle(cx).is_focused(window) && s.key(&e.keystroke.key, cx));
            if took.unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        ask(cx, "settings_get", json!({}), |s, v, _| {
            if let Ok(v) = v {
                s.meanings = self::s(&v, "meanings");
            }
        });
        hear(cx, "settings-changed", |s, v, _| s.meanings = self::s(v, "meanings"));
        // Saved or removed elsewhere (a quiz, the word list): refresh the card.
        hear(cx, "words-changed", |s, _, cx| {
            let Some(word) = s.view.as_ref().map(|v| v["entry"]["word"].clone()) else { return };
            ask(cx, "words_lookup", json!({ "word": word }), |s, v, _| {
                if let Ok(v) = v
                    && v.is_object()
                {
                    s.view = Some(v);
                }
            });
        });
        cx.observe(&reader, |_, _, cx| cx.notify()).detach();
        let mut s = Self {
            field,
            fill: None,
            focus: wanted.is_none(),
            suggestions: vec![],
            highlight: None,
            view: None,
            missing: None,
            history: recent(),
            meanings: "both".into(),
            reader,
            scroll,
            suggesting: Task::ready(()),
            _keys: keys,
        };
        if let Some(w) = wanted {
            s.open(&w, cx);
        }
        s
    }

    fn key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        match key {
            "down" => {
                let last = self.suggestions.len().checked_sub(1);
                self.highlight = last.map(|l| self.highlight.map_or(0, |h| (h + 1).min(l)));
            }
            "up" => self.highlight = self.highlight.and_then(|h| h.checked_sub(1)),
            "escape" => self.suggestions.clear(),
            _ => return false,
        }
        cx.notify();
        true
    }

    pub fn typed(&mut self, text: String, cx: &mut Context<Self>) {
        self.highlight = None;
        self.suggesting = Task::ready(());
        let q = text.trim().to_owned();
        if q.is_empty() {
            self.suggestions.clear();
            return;
        }
        self.suggesting = cx.spawn(async move |me, cx| {
            cx.background_executor().timer(Duration::from_millis(120)).await;
            let _ = me.update(cx, |_, cx| {
                ask(cx, "words_suggest", json!({ "prefix": q }), move |s, v, cx| {
                    // Answers for what the box said before are too late.
                    if s.fill.is_none() && s.field.read(cx).text().trim() == q {
                        s.suggestions = v.unwrap_or_default().as_array().into_iter().flatten().map(|x| (self::s(x, "word").into(), self::s(x, "zh").into())).collect();
                    }
                });
            });
        });
    }

    pub fn open(&mut self, word: &str, cx: &mut Context<Self>) {
        let w = word.trim().to_owned();
        if w.is_empty() {
            return;
        }
        self.fill = Some(w.clone());
        self.suggesting = Task::ready(());
        self.suggestions.clear();
        self.highlight = None;
        ask(cx, "words_lookup", json!({ "word": w }), move |s, v, _| {
            s.view = v.ok().filter(Value::is_object);
            s.suggestions.clear();
            s.missing = s.view.is_none().then_some(w);
            if let Some(v) = &s.view {
                let found = self::s(&v["entry"], "word");
                let mut next = vec![found.clone()];
                next.extend(recent().into_iter().filter(|x| x.to_lowercase() != found.to_lowercase()));
                next.truncate(12);
                store(RECENT, Some(&json!(next).to_string()));
                s.history = next;
            }
            s.scroll.set_offset(Default::default());
        });
        cx.notify();
    }

    #[cfg(debug_assertions)]
    pub fn rehearse(&mut self, step: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        match step {
            "type" => {
                self.field.update(cx, |f, cx| f.set_text(text, window, cx));
                self.typed(text.to_owned(), cx);
            }
            "open" => self.open(text, cx),
            _ => {
                self.key(step, cx);
            }
        }
    }

    /// Chips that open the words on them.
    fn words(&self, id: &str, words: &[String], small: bool, cx: &mut Context<Self>) -> Vec<impl IntoElement + use<>> {
        words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let word = w.clone();
                let open = cx.listener(move |s, _, _, cx| s.open(&word, cx));
                press_pill(SharedString::from(format!("{id}-{i}")), w.clone(), small, cx, open)
            })
            .collect()
    }

    fn search(&self, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let mut out = boxed('m', cx).flex().items_center().gap(px(8.)).pt(px(4.)).pb(px(7.)).pl(px(12.)).pr(px(8.)).child(icon("search", 20.7, cx)).child(div().relative().px(px(4.)).flex_1().min_w_0().child(self.field.clone()));
        if !self.suggestions.is_empty() {
            let mut list = div().relative().flex().flex_col().px(px(6.)).pt(px(5.)).pb(px(8.));
            for (i, (word, zh)) in self.suggestions.iter().cloned().enumerate() {
                let pick = word.clone();
                list = list.child(
                    div()
                        .id(("suggestion", i))
                        .role(parallax::gpui::accesskit::Role::ListBoxOption)
                        .aria_label(word.clone())
                        .flex()
                        .items_baseline()
                        .gap(px(10.))
                        .px(px(8.))
                        .py(px(5.))
                        .rounded(px(8.))
                        .cursor_pointer()
                        .when(self.highlight == Some(i), |s| s.bg(c.tint))
                        .hover(|s| s.bg(c.tint))
                        .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(word))
                        .child(meta(zh, cx).flex_1().min_w_0().truncate())
                        // The box keeps the keyboard.
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |s, _, window, cx| {
                                window.prevent_default();
                                cx.stop_propagation();
                                s.open(&pick, cx);
                            }),
                        ),
                );
            }
            out = out.child(deferred(div().absolute().left_0().right_0().top_full().mt(px(4.)).occlude().child(Skin::piped('m', c.card).layer()).child(list)));
        }
        out
    }

    fn entry(&self, v: &Value, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let e = &v["entry"];
        let word = s(e, "word");
        let saved = v["saved"].is_object();
        let all = e["senses"].as_array().cloned().unwrap_or_default();
        let (zh, en, tags) = (list(&e["zh"]), list(&e["en"]), list(&e["tags"]));
        let english = !all.is_empty() || !en.is_empty();
        // A word with no English definition still shows its Chinese, whatever the setting.
        let show_zh = !zh.is_empty() && (self.meanings != "en" || !english);
        let gloss = self.meanings != "zh" || zh.is_empty();
        let has = |x: &Value, k: &str| x[k].as_array().is_some_and(|a| !a.is_empty());
        // Chinese only: keep each sense's examples and synonyms, without its definition.
        let senses: Vec<_> = all.into_iter().filter(|x| gloss || has(x, "examples") || has(x, "synonyms")).collect();
        let ipas = e["ipa"].as_array().cloned().unwrap_or_default();
        let ipa = ipas.iter().find(|i| i[0] == "US").or_else(|| ipas.iter().find(|i| i[0] == "GB")).or(ipas.first());

        let mut sound = row().text_color(c.muted);
        if !s(e, "phonetic").is_empty() {
            sound = sound.child(format!("/{}/", s(e, "phonetic")));
        }
        if let Some(i) = ipa {
            let (from, how) = (i[0].as_str().unwrap_or(""), i[1].as_str().unwrap_or(""));
            sound = sound.child(meta(if from.is_empty() { format!("/{how}/") } else { format!("{from} /{how}/") }, cx));
        }
        if self.reader.read(cx).can {
            let (reader, word) = (self.reader.clone(), word.clone());
            sound = sound.child(
                div()
                    .id("say-it")
                    .role(parallax::gpui::accesskit::Role::Button)
                    .aria_label("Say it")
                    .tab_index(0)
                    .px(px(4.))
                    .py(px(2.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .hover(|s| s.bg(c.tint))
                    .focus_visible(|s| s.bg(c.tint))
                    .tooltip(tip("Say it"))
                    .child(icon("speaker", 16.1, cx))
                    .on_click(move |_, _, cx| reader.update(cx, |r, cx| r.say(word.clone(), false, cx))),
            );
        }
        sound = sound.child(youglish("youglish", &word, cx));
        let label = if saved { "Saved" } else { "Save" };
        let keep = word.clone();
        let save = plain(
            "save",
            if saved { Tone::Sweet } else { Tone::Sponge },
            label,
            div().flex().items_center().gap(px(5.)).child(icon("bookmark", 16.1, cx)).child(label),
            (12., 5.),
            14.,
            cx,
        )
        .on_click(move |_, _, _| go(if saved { "words_remove" } else { "words_save" }, json!({ "word": keep })));
        let head = div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(10.))
            .child(div().min_w_0().child(div().text_size(px(26.)).line_height(px(39.)).font_weight(FontWeight::SEMIBOLD).child(word)).child(sound))
            .child(save);

        let mut card = boxed('m', cx).mt(px(14.)).px(px(16.)).py(px(14.)).child(head);
        let stars = n(e, "collins").max(0) as usize;
        if !tags.is_empty() || stars > 0 || e["oxford"] == true {
            let mut line = div().flex().flex_wrap().gap(px(4.)).mt(px(8.));
            if stars > 0 {
                line = line.child(tag("★".repeat(stars), yellow(&c), c.muted));
            }
            if e["oxford"] == true {
                line = line.child(tag("Oxford 3000", c.tint, c.text));
            }
            card = card.child(line.children(tags.into_iter().map(|t| tag(t, c.tint, c.text))));
        }
        if let Some(base) = e["base"].as_str().map(String::from) {
            let to = base.clone();
            card = card.child(div().flex().gap(px(4.)).mt(px(10.)).child("A form of").child(link("base", base, cx).on_click(cx.listener(move |s, _, _, cx| s.open(&to, cx)))));
        }
        let lines = |l: Vec<String>| div().mt(px(10.)).children(l.into_iter().map(|t| div().py(px(1.)).child(t)));
        if show_zh {
            card = card.child(lines(zh));
        }
        if !senses.is_empty() {
            let mut part = if show_zh { ruled(cx) } else { div() }.mt(px(12.));
            // Senses come grouped by part of speech; show each heading once.
            let mut last = String::new();
            for (i, x) in senses.iter().enumerate() {
                let pos = s(x, "pos");
                if pos != last {
                    part = part.child(h3(pos.clone(), cx).italic().mt(px(10.)).mb(px(2.)));
                    last = pos;
                }
                if gloss {
                    part = part.child(div().mt(px(4.)).child(s(x, "gloss")));
                }
                part = part.children(list(&x["examples"]).iter().map(|t| example(t, cx)));
                let same = list(&x["synonyms"]);
                if !same.is_empty() {
                    part = part.child(small_row(cx).mt(px(4.)).child(meta("same as", cx)).children(self.words(&format!("same-{i}"), &same, true, cx)));
                }
            }
            card = card.child(part);
        }
        if gloss && !en.is_empty() {
            card = card.child(lines(en));
        }
        let against = list(&e["antonyms"]);
        if !against.is_empty() {
            card = card.child(small_row(cx).mt(px(12.)).child(meta("opposite", cx)).children(self.words("opposite", &against, true, cx)));
        }
        let forms = e["forms"].as_array().cloned().unwrap_or_default();
        if !forms.is_empty() {
            let mut parts = vec![];
            for (i, f) in forms.iter().enumerate() {
                if i > 0 {
                    parts.push((" · ".into(), Default::default()));
                }
                parts.push((s(f, "label"), ink(c.muted)));
                parts.push((format!(" {}", s(f, "word")), Default::default()));
            }
            card = card.child(div().mt(px(10.)).child(rich(parts)));
        }
        let chunks = v["chunks"].as_array().cloned().unwrap_or_default();
        if !chunks.is_empty() {
            let mut part = ruled(cx).mt(px(12.)).child(h3("Chunks", cx).italic().mb(px(4.)));
            for x in &chunks {
                let mut line = vec![(s(x, "chunk"), bold(Default::default()))];
                if !s(x, "zh").is_empty() {
                    line.push((format!(" · {}", s(x, "zh")), ink(c.muted)));
                }
                part = part.child(div().mt(px(4.)).child(rich(line)));
                if !s(x, "sentence").is_empty() {
                    part = part.child(example(&s(x, "sentence"), cx));
                }
            }
            card = card.child(part);
        }
        card
    }
}

fn example(text: &str, cx: &parallax::gpui::App) -> Div {
    div().mt(px(1.)).ml(px(12.)).italic().text_color(colours(cx).muted).child(format!("“{text}”"))
}
fn small_row(_: &parallax::gpui::App) -> Div {
    div().flex().flex_wrap().items_center().gap(px(4.))
}

impl Render for LookUp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (fill, focus) = (self.fill.take(), std::mem::take(&mut self.focus));
        if fill.is_some() || focus {
            self.field.update(cx, |f, cx| {
                if let Some(t) = fill {
                    f.set_text(&t, window, cx);
                }
                if focus {
                    f.focus(window, cx);
                }
            });
        }
        let mut out = div().child(self.search(cx));
        if let Some(m) = &self.missing {
            out = out.child(meta(format!("Mochi couldn't find “{m}”. Check the spelling, or try its base form."), cx).mt(px(4.)));
        }
        if let Some(v) = &self.view {
            out = out.child(self.entry(v, cx));
        } else if self.missing.is_none() && !self.history.is_empty() {
            out = out.child(h2("Recently looked up").mt(px(24.)).mb(px(8.))).child(div().flex().flex_wrap().gap(px(6.)).children(self.words("recent", &self.history, false, cx)));
        }
        out
    }
}
