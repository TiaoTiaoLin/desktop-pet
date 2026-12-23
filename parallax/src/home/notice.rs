//! What Mochi tells you on its own: `NoticeCard.tsx`.
use parallax::gpui::{App, ClickEvent, Context, FontWeight, HighlightStyle, IntoElement, SharedString, StrikethroughStyle, StyledText, Window, div, prelude::*, px};
use serde_json::{Value, json};

use super::Stage;
use crate::cake::{Skin, Tone, chip, colours, icon, pop_in, tip};

#[derive(Clone)]
pub struct Notice {
    pub id: String,
    icon: String,
    text: String,
    buttons: Vec<(String, SharedString)>,
    quiz: bool,
    help: Option<Value>,
    /// Which of the help's texts was just copied, or why it couldn't be.
    pub copied: Option<Result<&'static str, String>>,
}

impl Notice {
    pub fn read(v: &Value) -> Self {
        let s = |v: &Value| v.as_str().unwrap_or("").to_owned();
        Self {
            id: s(&v["id"]),
            icon: s(&v["icon"]),
            text: s(&v["text"]),
            buttons: v["buttons"].as_array().into_iter().flatten().map(|b| (s(&b["action"]), s(&b["label"]).into())).collect(),
            quiz: v["style"] == "quiz",
            help: v.get("help").filter(|h| !h.is_null()).cloned(),
            copied: None,
        }
    }

    /// Shown even while Mochi is tucked into an edge.
    pub fn shows_while_tucked(&self) -> bool {
        self.id.starts_with("reminder-") || ["focus", "check", "word-pick"].contains(&self.id.as_str())
    }
}

impl Stage {
    pub(super) fn notice(&self, n: &Notice, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let c = *colours(cx);
        let id = n.id.clone();
        let me = cx.weak_entity();
        let press = |action: String| {
            let (me, id) = (me.clone(), id.clone());
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                let _ = me.update(cx, |s, cx| s.answer(&id, &action, cx));
            }
        };
        let key = |a: &str| SharedString::from(format!("{id}-{a}"));
        let (answers, buttons): (Vec<_>, Vec<_>) = n.buttons.iter().cloned().partition(|(a, _)| n.quiz && a.starts_with("quiz:"));
        let mut body = div().relative().px(px(14.)).pt(px(11.)).pb(px(11.)).child(div().child(format!("{}  {}", n.icon, n.text)));
        if let Some(h) = &n.help {
            body = body.child(self.help(n, h, cx));
        }
        if !answers.is_empty() {
            let mut grid = div().grid().grid_cols(2).gap(px(6.)).mt(px(9.));
            for (action, label) in answers.iter().cloned() {
                grid = grid.child(chip(key(&action), Tone::Sponge, label.clone(), label, 34., cx).on_click(press(action)));
            }
            body = body.child(grid);
        }
        let mut row = div().flex().flex_wrap().items_center().gap(px(7.)).mt(px(9.));
        for (i, (action, label)) in buttons.into_iter().enumerate() {
            let t = if i == 0 && answers.is_empty() { Tone::Cherry } else { Tone::Sponge };
            row = row.child(chip(key(&action), t, label.clone(), label, 26., cx).on_click(press(action)));
        }
        row = row.child(div().flex_1()).child(
            div().id(key("reply")).cursor_pointer().px(px(2.)).tooltip(tip("Talk to Mochi")).child(icon("chat", 18., cx)).on_click(press("reply".into())),
        );
        let card = div().relative().pb(px(4.)).child(Skin::piped('m', c.card).layer()).child(body.child(row));
        div().flex_none().child(pop_in(key("in"), 6., 240, card, cx))
    }

    /// The fixes and a natural way to say it, or a translation.
    fn help(&self, n: &Notice, h: &Value, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let c = *colours(cx);
        let s = |k: &str| h[k].as_str().unwrap_or("").to_owned();
        let translate = h["kind"] == "translate";
        let mut out = div().mt(px(6.)).text_size(px(12.5)).child(div().mb(px(6.)).text_color(c.muted).line_clamp(3).child(format!("“{}”", s("text"))));
        let mistakes = h["mistakes"].as_array().cloned().unwrap_or_default();
        if !translate {
            for m in &mistakes {
                let t = |k: &str| m[k].as_str().unwrap_or("").to_owned();
                let (wrong, right, why) = (t("wrong"), t("right"), t("why"));
                let (w, w_style) = if wrong.is_empty() {
                    ("(missing)".into(), HighlightStyle { color: Some(c.muted), ..Default::default() })
                } else {
                    (wrong, HighlightStyle { color: Some(c.bad), strikethrough: Some(StrikethroughStyle { thickness: px(1.), color: Some(c.bad) }), ..Default::default() })
                };
                let r = if right.is_empty() { "(remove)".into() } else { right };
                let head = format!("•  {w} → {r}");
                let from = "•  ".len();
                let arrow = from + w.len() + " → ".len();
                let whole = if why.is_empty() { head.clone() } else { format!("{head} · {why}") };
                let styles = vec![
                    (from..from + w.len(), w_style),
                    (arrow..arrow + r.len(), HighlightStyle { color: Some(c.good), font_weight: Some(FontWeight::SEMIBOLD), ..Default::default() }),
                    (head.len()..whole.len(), HighlightStyle { color: Some(c.muted), ..Default::default() }),
                ];
                out = out.child(div().mb(px(2.)).child(StyledText::new(whole).with_highlights(styles)));
            }
            out = out.child(div().mt(px(4.)).text_color(c.muted).font_weight(FontWeight::SEMIBOLD).child("More natural"));
        }
        out = out.child(div().mt(px(1.)).text_size(px(13.5)).child(s(if translate { "translation" } else { "rewrite" })));
        let mut tools = vec![];
        let mut copy = |which: &'static str, name: &'static str, text: String| {
            let label = if matches!(n.copied, Some(Ok(w)) if w == which) { "Copied ✓" } else { name };
            let id = n.id.clone();
            let b = chip(SharedString::from(format!("{id}-copy-{which}")), Tone::Sponge, label, label, 26., cx).on_click(cx.listener(move |_, _, _, cx| {
                let (answer, id) = (tauri::ui::invoke("check_copy", json!({ "text": text })), id.clone());
                cx.spawn(async move |me, cx| {
                    let done = answer.await.map(|_| which).map_err(|e| e.as_str().unwrap_or("It couldn't be copied").to_owned());
                    let _ = me.update(cx, |s, cx| {
                        s.notices.iter_mut().filter(|n| n.id == id).for_each(|n| n.copied = Some(done.clone()));
                        cx.notify();
                    });
                })
                .detach();
            }));
            tools.push(b);
        };
        if translate {
            copy("translation", "Copy", s("translation"));
        } else {
            if !mistakes.is_empty() {
                copy("fixed", "Copy fixed", s("corrected"));
            }
            copy("natural", "Copy natural", s("rewrite"));
        }
        let hear = self.can_speak.then(|| {
            let (label, english) = (if translate { "Read the English aloud" } else { "Read it aloud" }, s("english"));
            chip(SharedString::from(format!("{}-hear", n.id)), Tone::Sponge, label, icon("speaker", 15., cx), 26., cx)
                .tooltip(tip(label))
                .on_click(cx.listener(move |_, _, _, cx| Self::read_aloud(english.clone(), cx)))
        });
        out = out.child(div().flex().gap(px(6.)).mt(px(7.)).children(tools).children(hear));
        if let Some(Err(e)) = &n.copied {
            out = out.child(div().mt(px(4.)).text_color(c.bad).child(e.clone()));
        }
        out
    }

    /// In Mochi's English voice at a natural pitch, like the words in Learn English.
    fn read_aloud(english: String, cx: &mut Context<Self>) {
        let settings = tauri::ui::invoke("settings_get", json!({}));
        cx.spawn(async move |me, cx| {
            let Ok(mut v) = settings.await else { return };
            if v["word_voice"].as_i64().unwrap_or(-1) >= 0 {
                v["voice_en"] = v["word_voice"].clone();
            }
            (v["language"], v["pitch"], v["speed"]) = (json!("en"), json!(1), json!(1));
            let _ = me.update(cx, |s, cx| s.speaker.say(&english, Some(v), cx, |_, _| {}));
        })
        .detach();
    }
}
