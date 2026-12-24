//! Your word book.
use parallax::gpui::{Context, EventEmitter, FontWeight, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use serde_json::{Value, json};

use super::Go;
use super::kit::*;
use super::text::due;
use crate::cake::{Tone, colours, tip};

pub struct MyWords {
    rows: Option<Vec<Value>>,
}
impl EventEmitter<Go> for MyWords {}

impl MyWords {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self::load(cx);
        hear(cx, "words-changed", |_, _, cx| Self::load(cx));
        Self { rows: None }
    }

    fn load(cx: &mut Context<Self>) {
        ask(cx, "words_book", json!({}), |s, v, _| {
            if let Ok(v) = v {
                s.rows = Some(v.as_array().cloned().unwrap_or_default());
            }
        });
    }
}

impl Render for MyWords {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *colours(cx);
        let Some(rows) = &self.rows else { return meta("Loading…", cx) };
        if rows.is_empty() {
            let b = || bold(Default::default());
            return div().px(px(2.)).py(px(8.)).child(h2("No saved words yet").mt(px(4.)).mb(px(14.))).child(rich(vec![
                ("Press ".into(), Default::default()),
                ("Save".into(), b()),
                (" on a word you look up, or tell Mochi in chat: “save the word serendipity”. Saved words come back in your reviews, a little further apart each time you get them right.".into(), Default::default()),
            ]));
        }
        let now = now();
        let review = rows.iter().filter(|r| r["due_at"].as_f64().unwrap_or(0.) <= now).count();
        let learned = rows.iter().filter(|r| r["learned"] == true).count();
        let count = rows.len();
        let mut head = div().flex().items_center().justify_between().mb(px(10.)).child(meta(format!("{count} word{} · {learned} learned", if count == 1 { "" } else { "s" }), cx));
        if review > 0 {
            head = head.child(btn("review-now", Tone::Cherry, format!("Review {review} now"), None, cx).on_click(cx.listener(|_, _, _, cx| cx.emit(Go::Practice))));
        }
        let mut list = div().flex().flex_col().gap(px(7.));
        for (i, r) in rows.iter().enumerate() {
            let word = s(r, "word");
            let when = due(r["learned"] == true, n(r, "reps"), n(r, "lapses"), r["due_at"].as_f64().unwrap_or(0.), now);
            let (back, ink) = match when.as_str() {
                "to review" => (pink(&c), c.bad),
                "learned" => (mix(c.stem, 0.22, c.card), c.good),
                _ => (c.tint, c.text),
            };
            let (open, gone) = (word.clone(), word.clone());
            list = list.child(
                boxed('s', cx)
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(12.))
                    .pt(px(10.))
                    .pb(px(13.))
                    .child(link(("word", i), word.clone(), cx).flex_none().text_size(px(17.)).line_height(px(17.)).on_click(cx.listener(move |_, _, _, cx| cx.emit(Go::LookUp(open.clone())))))
                    .child(meta(s(r, "zh"), cx).flex_1().min_w_0().truncate())
                    .child(tag(when, back, ink).whitespace_nowrap())
                    .child(youglish(("youglish", i), &word, cx))
                    .child(
                        div()
                            .id(("remove", i))
                            .role(parallax::gpui::accesskit::Role::Button)
                            .aria_label(SharedString::from(format!("Remove {word}")))
                            .tab_index(0)
                            .flex_none()
                            .cursor_pointer()
                            .rounded(px(5.))
                            .px(px(6.))
                            .text_size(px(17.))
                            .line_height(px(17.))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(c.muted)
                            .hover(|s| s.text_color(c.bad))
                            .focus_visible(|s| s.bg(c.tint))
                            .tooltip(tip("Remove from my words"))
                            .child("×")
                            .on_click(move |_, _, _| go("words_remove", json!({ "word": gone }))),
                    ),
            );
        }
        div().child(head).child(list)
    }
}
