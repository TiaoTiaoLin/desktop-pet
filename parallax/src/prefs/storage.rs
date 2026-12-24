//! How much room Mochi takes, removing an AI part, and backing Mochi up.
use std::time::Duration;

use parallax::gpui::{Context, Div, Entity, IntoElement, Render, Task, Window, deferred, div, prelude::*, px};
use serde_json::{Value, json};
use tauri::ui::invoke;

use super::folder::Moved;
use super::{Folder, ask, files_name, group, hear, note, row_label, small_button, trouble};
use crate::cake::{Skin, Tone, colours, tip, toast};

/// A part's name, and what it's for.
fn about(part: &str) -> (&'static str, &'static str) {
    match part {
        "chat" => ("Chat", "chatting and looking at the screen"),
        "voice" => ("Voice", "talking out loud and Mochi's voice"),
        _ => ("Dictionary", "looking up words and quizzes (your saved words stay)"),
    }
}

fn bytes(v: &Value) -> String {
    let n = v.as_f64().unwrap_or(0.);
    if n >= 1e9 {
        format!("{:.1} GB", n / 1e9)
    } else if n >= 1e6 {
        format!("{} MB", (n / 1e6).round())
    } else {
        format!("{} KB", (n / 1e3).round().max(1.))
    }
}

fn plural(n: i64, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

pub struct Storage {
    status: Option<Value>,
    ai: Option<Value>,
    folder: Entity<Folder>,
    /// What's being asked about: a part, "ai" or "restore".
    confirm: Option<String>,
    show_ai: bool,
    busy: bool,
    said: Option<String>,
    said_timer: Task<()>,
    error: Option<String>,
}

impl Storage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let folder = cx.new(|cx| Folder::new("settings", cx));
        cx.subscribe(&folder, |s, _, _: &Moved, cx| s.refresh(cx)).detach();
        // After a download finishes in the setup window.
        hear("settings", "setup-progress", cx, |s, v, cx| {
            if v["kind"] == "finished" {
                s.refresh(cx);
            }
        });
        // The old model removed, once the new one has started.
        hear("settings", "models-changed", cx, |s, _, cx| s.refresh(cx));
        Self { status: None, ai: None, folder, confirm: None, show_ai: false, busy: false, said: None, said_timer: Task::ready(()), error: None }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        ask("storage_status", json!({}), cx, |s, v, _| {
            if let Ok(v) = v {
                s.status = Some(v);
            }
        });
        ask("words_ai_list", json!({}), cx, |s, v, _| s.ai = v.ok());
    }

    /// Does something to the files, one at a time.
    fn act(&mut self, name: &str, args: Value, cx: &mut Context<Self>, then: impl FnOnce(&mut Self, Value, &mut Context<Self>) + 'static) {
        (self.error, self.said) = (None, None);
        self.busy = true;
        ask(name, args, cx, |s, v, cx| {
            s.busy = false;
            s.confirm = None;
            match v {
                Ok(v) => then(s, v, cx),
                Err(e) => s.error = Some(e),
            }
        });
        cx.notify();
    }

    fn say(&mut self, words: String, cx: &mut Context<Self>) {
        self.said = Some(words);
        self.said_timer = cx.spawn(async move |me, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let _ = me.update(cx, |s, cx| {
                s.said = None;
                cx.notify();
            });
        });
    }

    fn remove(&mut self, part: String, cx: &mut Context<Self>) {
        self.act("storage_remove", json!({ "part": part }), cx, move |s, v, cx| {
            s.status = Some(v);
            s.say(format!("{} removed. You can download it again anytime.", about(&part).0), cx);
        });
    }

    fn clear_ai(&mut self, cx: &mut Context<Self>) {
        self.act("words_ai_clear", json!({}), cx, |s, v, cx| {
            s.ai = Some(v);
            s.show_ai = false;
            s.say("AI-written practice cleared. Mochi writes new ones when they're needed.".into(), cx);
        });
    }

    /// A button that asks `what` before it does anything.
    fn asks(&self, id: &str, label: &'static str, what: &str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let what = what.to_owned();
        small_button(parallax::gpui::SharedString::from(id.to_owned()), Tone::Sponge, label, !self.busy, cx).when(!self.busy, |s| {
            s.on_click(cx.listener(move |s, _, _, cx| {
                s.confirm = Some(what.clone());
                cx.notify();
            }))
        })
    }

    /// The question, the button that does it, and Cancel.
    fn question(&self, words: String, yes: &'static str, cx: &mut Context<Self>, act: impl Fn(&mut Self, &mut Context<Self>) + 'static) -> Div {
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_end()
            .gap(px(8.))
            .text_size(px(13.))
            .line_height(px(18.))
            .child(div().flex_1().min_w(px(120.)).child(words))
            .child(small_button("yes", Tone::Cherry, yes, !self.busy, cx).when(!self.busy, |s| s.on_click(cx.listener(move |s, _, _, cx| act(s, cx)))))
            .child(small_button("no", Tone::Sponge, "Cancel", true, cx).on_click(cx.listener(|s, _, _, cx| {
                s.confirm = None;
                cx.notify();
            })))
    }

    fn part(&self, p: &Value, cx: &mut Context<Self>) -> Div {
        let part = p["part"].as_str().unwrap_or("").to_owned();
        let (name, what) = about(&part);
        let installed = p["installed"] == true;
        let upgrade = !p["upgrade_bytes"].is_null();
        let kept = p["keep_reason"].as_str();
        let words = if installed { format!("{} · for {what}", bytes(&p["bytes"])) } else { format!("Not downloaded ({})", bytes(&p["download_bytes"])) };
        let text = div()
            .flex_1()
            .min_w_0()
            .child(row_label(name))
            .child(note(words, cx))
            .when_some(kept.filter(|_| installed), |s, k| s.child(note(k.to_owned(), cx)))
            .when(upgrade, |s| s.child(note(format!("A smarter model is ready ({}). The current one keeps working until it's in, then it's removed.", bytes(&p["upgrade_bytes"])), cx)));
        if self.confirm.as_deref() == Some(&part) {
            let ask = format!("Remove {}?", bytes(&p["bytes"]));
            return line(cx).child(text).child(self.question(ask, "Remove", cx, move |s, cx| s.remove(part.clone(), cx)));
        }
        let buttons = div().flex().gap(px(8.));
        let buttons = if installed {
            buttons
                .when(upgrade, |s| s.child(small_button("upgrade", Tone::Cherry, "Upgrade", !self.busy, cx).on_click(|_, _, _| drop(invoke("chat_upgrade", json!({}))))))
                .when(kept.is_none(), |s| s.child(self.asks(&format!("remove-{part}"), "Remove", &part, cx)))
        } else {
            let dict = part == "dict";
            let id = parallax::gpui::SharedString::from(format!("get-{part}"));
            buttons.child(
                small_button(id, Tone::Sponge, "Get it", true, cx)
                    .tooltip(tip(format!("Not on this computer. Opens {} to download it.", if dict { "Learn English" } else { "Set up Mochi" })))
                    .on_click(move |_, _, _| drop(if dict { invoke("open_learn", json!({ "word": null })) } else { invoke("open_setup", json!({})) })),
            )
        };
        line(cx).child(text).child(buttons)
    }

    /// What Mochi's AI wrote for practice.
    fn written(&self, ai: &Value, cx: &mut Context<Self>) -> Div {
        let n = |k: &str| ai[k].as_i64().unwrap_or(0);
        let total = n("sentences") + n("chunks") + n("drills");
        let words = if total == 0 {
            "None yet. Mochi's AI writes practice when the hand-written sets run short.".to_owned()
        } else {
            [plural(n("sentences"), "sentence"), plural(n("chunks"), "word chunk"), plural(n("drills"), "speaking drill")].join(" · ")
        };
        let row = line(cx).child(div().flex_1().min_w_0().child(row_label("AI-written practice")).child(note(words, cx)));
        if self.confirm.as_deref() == Some("ai") {
            return row.child(self.question(format!("Clear all {total}? Your words and progress stay."), "Clear", cx, |s, cx| s.clear_ai(cx)));
        }
        if total == 0 {
            return row;
        }
        let see = small_button("see-ai", Tone::Sponge, if self.show_ai { "Hide" } else { "See them" }, true, cx).on_click(cx.listener(|s, _, _, cx| {
            s.show_ai = !s.show_ai;
            cx.notify();
        }));
        row.child(div().flex().gap(px(8.)).child(see).child(self.asks("clear-ai", "Clear", "ai", cx))).when(self.show_ai, |s| s.child(self.list(ai, total, cx)))
    }

    fn list(&self, ai: &Value, total: i64, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let c = *colours(cx);
        let items = ai["items"].as_array().cloned().unwrap_or_default();
        let shown = items.len() as i64;
        let mut list = div().id("ai-list").w_full().max_h(px(280.)).overflow_y_scroll().text_size(px(13.));
        for (kind, title) in [("sentence", "Sentences for spelling and dictation"), ("chunk", "Word chunks"), ("drill", "Speaking drills")] {
            let mine: Vec<&Value> = items.iter().filter(|i| i["kind"] == kind).collect();
            if mine.is_empty() {
                continue;
            }
            list = list.child(div().mt(px(8.)).mb(px(2.)).font_weight(parallax::gpui::FontWeight::SEMIBOLD).child(title));
            for (at, i) in mine.into_iter().enumerate() {
                let get = |k: &str| i[k].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
                let (id, text) = (i["id"].as_i64().unwrap_or(0), get("text").unwrap_or_default());
                let more = [get("label"), get("zh")].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                list = list.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(8.))
                        .py(px(5.))
                        .when(at > 0, |s| s.border_t_1().border_color(c.line))
                        .child(div().flex_1().min_w_0().child(text.clone()).child(note(more, cx)))
                        .child(
                            div()
                                .id((kind, id as usize))
                                .role(parallax::gpui::accesskit::Role::Button)
                                .aria_label(format!("Remove: {text}"))
                                .tab_index(0)
                                .px(px(6.))
                                .text_size(px(17.))
                                .text_color(c.muted)
                                .hover(|s| s.text_color(c.bad))
                                .cursor_pointer()
                                .tooltip(tip("Remove this one"))
                                .child("×")
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    if !s.busy {
                                        s.act("words_ai_remove", json!({ "kind": kind, "id": id }), cx, |s, v, _| s.ai = Some(v));
                                    }
                                })),
                        ),
                );
            }
        }
        list.when(shown < total, |s| s.child(note(format!("Showing the newest {shown}."), cx)))
    }
}

/// A row on its own piece of fondant.
fn line(cx: &Context<Storage>) -> Div {
    div().relative().flex().flex_wrap().items_center().gap(px(10.)).px(px(12.)).pt(px(9.)).pb(px(12.)).mb(px(7.)).child(Skin::piped('s', colours(cx).card).layer())
}

impl Render for Storage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(status) = self.status.clone() else { return div() };
        let mut all = div().child(self.folder.clone());
        for p in status["parts"].as_array().into_iter().flatten() {
            all = all.child(self.part(p, cx));
        }
        let own = format!("{} · chats, memories, reminders, journal, gear and garden", bytes(&status["data_bytes"]));
        all = all.child(line(cx).child(div().flex_1().min_w_0().child(row_label("Mochi")).child(note(own, cx))));
        if let Some(ai) = self.ai.clone() {
            all = all.child(self.written(&ai, cx));
        }
        let on = !self.busy;
        let folder = small_button("open-storage", Tone::Sponge, format!("Show in {}", files_name()), true, cx).on_click(cx.listener(|s, _, _, cx| s.act("storage_open_folder", json!({}), cx, |_, _, _| {})));
        let back_up = small_button("back-up", Tone::Sponge, "Back up…", on, cx).when(on, |s| {
            s.on_click(cx.listener(|s, _, _, cx| {
                s.act("storage_backup", json!({}), cx, |s, v, cx| {
                    if let Some(path) = v.as_str() {
                        s.say(format!("Backed up to {path}"), cx);
                    }
                })
            }))
        });
        all = all.child(div().mt(px(12.)).flex().flex_wrap().gap(px(8.)).child(folder).child(back_up).child(self.asks("restore", "Restore…", "restore", cx)));
        if self.confirm.as_deref() == Some("restore") {
            let ask = "Restoring replaces Mochi's memories, journal, gear and garden with the backup, then restarts Mochi. (The current data is kept beside it as mochi.db.before-restore.)";
            all = all.child(self.question(ask.into(), "Choose a backup…", cx, |s, cx| s.act("storage_restore", json!({}), cx, |_, _, _| {})).mt(px(12.)));
        }
        all = all
            .children(self.error.clone().map(|e| trouble(e, cx).mt(px(8.))))
            .child(note("A backup is one file with everything Mochi knows and has. The AI files download again on their own.", cx).mt(px(8.)));
        // Over the page, at the foot of the window, however far it's scrolled.
        if let Some(said) = self.said.clone() {
            let v = window.viewport_size();
            let over = parallax::gpui::anchored().position(parallax::gpui::point(px(0.), px(0.))).child(div().relative().w(v.width).h(v.height).child(toast(said.into(), cx)));
            all = all.child(deferred(over));
        }
        group(Some("Storage"), all)
    }
}
