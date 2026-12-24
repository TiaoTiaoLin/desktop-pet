//! What Mochi remembers: `MemoriesView.tsx`. See, add and delete what Mochi keeps.
use chrono::{DateTime, TimeZone};
use parallax::gpui::{App, Context, Div, Entity, FontWeight, IntoElement, PromptLevel, Render, ScrollHandle, SharedString, Subscription, Window, accesskit::Role, div, prelude::*, px, size};
use parallax::widgets::text_field::{TextField, TextFieldEvent};
use serde_json::{Value, json};
use tauri::ui::{invoke, listen};

use crate::cake::{self, FONT, Skin, Tone, colours, field, field_box, ring, scroller, sized_chip, tip};

pub struct Memories {
    scroll: ScrollHandle,
    data: Value,
    error: Option<String>,
    draft: Entity<TextField>,
    _typed: Subscription,
}

/// "Dec 20, 2026"
fn day<Z: TimeZone>(t: &DateTime<Z>) -> String
where
    Z::Offset: std::fmt::Display,
{
    t.format("%b %-d, %Y").to_string()
}
/// "Wed, Dec 23, 02:52 PM"
fn moment<Z: TimeZone>(t: &DateTime<Z>) -> String
where
    Z::Offset: std::fmt::Display,
{
    t.format("%a, %b %-d, %I:%M %p").to_string()
}

impl Memories {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let test = crate::journal::sample();
        let draft = cx.new(|cx| field("fact", "Tell Mochi something to remember", cx).max_length(200));
        let _typed = cx.subscribe_in(&draft, window, |s, _, e, window, cx| match e {
            TextFieldEvent::Submit => s.add(window, cx),
            _ => cx.notify(),
        });
        let me = cx.weak_entity();
        listen("memories", "memories-changed", move |_, cx: &mut App| me.update(cx, |s, cx| s.reload(cx)).is_ok());
        cx.observe_window_appearance(window, |_, _, cx| cake::follow_system(cx)).detach();
        if test["flavour"].is_string() {
            cake::set_flavour(&test, cx);
        }
        if let Some(tall) = test["tall"].as_f64() {
            window.resize(size(px(460.), px(tall as f32)));
        }
        let mut new = Self { scroll: ScrollHandle::new(), data: test["memories"].clone(), error: None, draft, _typed };
        if new.data.is_null() {
            new.reload(cx);
        }
        new
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let answer = invoke("memories_list", json!({}));
        cx.spawn(async move |me, cx| {
            let answer = answer.await;
            let _ = me.update(cx, |s, cx| {
                match answer {
                    Ok(v) => s.data = v,
                    Err(e) => s.error = Some(crate::voice::words(&e)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn run(&mut self, command: &str, args: Value, cx: &mut Context<Self>) {
        let answer = invoke(command, args);
        cx.spawn(async move |me, cx| {
            let answer = answer.await;
            let _ = me.update(cx, |s, cx| match answer {
                Ok(_) => s.reload(cx),
                Err(e) => {
                    s.error = Some(crate::voice::words(&e));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn typed(&self, cx: &App) -> String {
        self.draft.read(cx).text().trim().to_owned()
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.typed(cx);
        if text.is_empty() {
            return;
        }
        self.run("fact_add", json!({ "text": text }), cx);
        self.draft.update(cx, |d, cx| d.set_text("", window, cx));
        cx.notify();
    }

    fn forget(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = window.prompt(PromptLevel::Warning, "Forget all remembered facts and the whole conversation? Reminders are kept.", None, &["Forget everything", "Cancel"], cx);
        cx.spawn(async move |me, cx| {
            if asked.await == Ok(0) {
                let _ = me.update(cx, |s, cx| s.run("forget_everything", json!({}), cx));
            }
        })
        .detach();
    }

    fn row(&self, v: &Value, when: String, (command, label, title): (&'static str, &'static str, &'static str), cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let id = v["id"].as_i64().unwrap_or(0);
        div()
            .relative()
            .flex()
            .items_baseline()
            .gap(px(10.))
            .px(px(12.))
            .pt(px(10.))
            .pb(px(13.))
            .mb(px(7.))
            .child(Skin::piped('s', c.card).layer())
            .child(div().relative().flex_1().min_w_0().child(v["text"].as_str().unwrap_or("").to_owned()))
            .child(div().relative().flex_none().text_size(px(12.5)).text_color(c.muted).child(when))
            .child(
                div()
                    .id(SharedString::from(format!("{command}-{id}")))
                    .role(Role::Button)
                    .aria_label(label)
                    .tab_index(0).focus_visible(ring(cx))
                    .tooltip(tip(title))
                    .relative()
                    .flex_none()
                    .px(px(6.))
                    .text_size(px(17.))
                    .line_height(px(17.))
                    .top(px(-3.))
                    .text_color(c.muted)
                    .cursor_pointer()
                    .hover(|d| d.text_color(c.bad))
                    .child("×")
                    .on_click(cx.listener(move |s, _, _, cx| s.run(command, json!({ "id": id }), cx))),
            )
    }
}

impl Render for Memories {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.page(cx);
        div().size_full().flex().bg(colours(cx).bg).child(scroller("memories", &self.scroll, page))
    }
}

impl Memories {
    fn page(&mut self, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let page = div()
            .px(px(22.))
            .py(px(20.))
            .text_color(c.text)
            .font_family(FONT)
            .font_weight(FontWeight::NORMAL)
            .text_size(px(14.))
            .line_height(px(21.));
        if self.data.is_null() {
            return page.child(self.error.clone().unwrap_or("Loading…".into()));
        }
        let small = |words: String| div().text_size(px(12.5)).line_height(px(18.75)).text_color(c.muted).child(words);
        let h2 = |words: &'static str| div().mt(px(24.)).mb(px(8.)).text_size(px(15.)).line_height(px(22.5)).font_weight(FontWeight::SEMIBOLD).child(words);
        let list = |key: &str| self.data[key].as_array().cloned().unwrap_or_default();
        let local = |v: &Value| crate::journal::local(v.as_f64().unwrap_or(0.) as i64);
        let (facts, reminders) = (list("facts"), list("reminders"));

        let mut about = div().child(h2("About you"));
        if facts.is_empty() {
            about = about.child(small("Nothing yet. Mochi picks things up as you chat, or you can add something below.".into()).my(px(12.5)));
        }
        for f in facts.iter().rev() {
            about = about.child(self.row(f, day(&local(&f["created_at"])), ("fact_delete", "Forget this", "Forget this"), cx));
        }
        let none = self.typed(cx).is_empty();
        const BIG: (f32, f32, f32) = (13., 13., 32.);
        let add = sized_chip("add", Tone::Cherry, "Add", BIG, cx).map(|b| if none { b.opacity(0.5).cursor_default() } else { b.on_click(cx.listener(|s, _, window, cx| s.add(window, cx))) });
        about = about.child(div().flex().items_center().gap(px(8.)).mt(px(10.)).child(field_box(&self.draft, 37., cx)).child(add));

        let mut soon = div().child(h2("Upcoming reminders"));
        if reminders.is_empty() {
            soon = soon.child(small("None. Ask Mochi, e.g. \"remind me in 20 minutes to stretch\".".into()).my(px(12.5)));
        }
        for r in &reminders {
            soon = soon.child(self.row(r, moment(&local(&r["due_at"])), ("reminder_cancel", "Cancel reminder", "Cancel"), cx));
        }
        page.child(div().text_size(px(24.)).line_height(px(28.8)).font_weight(FontWeight::SEMIBOLD).child("What Mochi remembers"))
            .child(small("Everything here stays on this computer. Mochi learns facts only from what you type, never from your screen.".into()).mt(px(4.)))
            .children(self.error.clone().map(|e| div().my(px(14.)).text_color(c.bad).child(e)))
            .child(about)
            .child(soon)
            .child(
                div()
                    .mt(px(26.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(small(format!("{} chat messages saved", self.data["messages"].as_i64().unwrap_or(0))))
                    .child(sized_chip("forget", Tone::Cherry, "Forget everything", BIG, cx).on_click(cx.listener(|s, _, window, cx| s.forget(window, cx)))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_dates_as_the_web_app_does() {
        let t = chrono::Utc.with_ymd_and_hms(2026, 12, 3, 14, 5, 0).unwrap();
        assert_eq!(day(&t), "Dec 3, 2026");
        assert_eq!(moment(&t), "Thu, Dec 3, 02:05 PM");
    }
}
