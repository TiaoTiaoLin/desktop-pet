//! First-run setup: downloading the AI files (`SetupView.tsx`).
use parallax::gpui::{Context, Div, Entity, IntoElement, Render, ScrollHandle, SharedString, Window, div, prelude::*, px};
use serde_json::{Value, json};
use tauri::ui::invoke;

use super::folder::Moved;
use super::{Folder, HEAD, Portrait, ask, base, boxed, head, hear, is_mac, note, page, trouble};
use crate::art::FpsClock;
use crate::cake::{Tone, colours, meter, plain, toggle_row, toggle_row_with};

fn gb(n: f64) -> String {
    if n >= 1e9 { format!("{:.1} GB", n / 1e9) } else { format!("{} MB", (n / 1e6).round()) }
}

const PARTS: [(&str, &str, &str); 3] = [
    ("chat", "Chat and seeing your screen", "The AI model and the program that runs it. Best with a graphics card; Mochi picks the right version for yours."),
    ("voice", "Listening and speaking", "Speech recognition and Mochi's voice. Runs on any computer."),
    ("dict", "English dictionary", "For Learn English: looking up words, your word book and quizzes. Optional."),
];

pub struct Setup {
    status: Option<Value>,
    want: [bool; 3],
    progress: Option<Value>,
    settings: Option<Value>,
    folder: Entity<Folder>,
    portrait: Portrait,
    clock: FpsClock,
    scroll: ScrollHandle,
}

impl Setup {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let folder = cx.new(|cx| Folder::new("setup", cx));
        cx.subscribe(&folder, |_, _, _: &Moved, cx| Self::refresh(cx)).detach();
        cx.observe_window_appearance(window, |_, _, cx| crate::cake::follow_system(cx)).detach();
        hear("setup", "setup-progress", cx, |s, v, cx| {
            s.progress = Some(v.clone());
            if !s.downloading() {
                Self::refresh(cx);
            }
        });
        Self::refresh(cx);
        ask("settings_get", json!({}), cx, |s, v, _| s.settings = v.ok());
        ask("setup_progress", json!({}), cx, |s: &mut Self, v, _| {
            if let Ok(v) = v
                && v.is_object()
            {
                s.progress = Some(v);
            }
        });
        Self { status: None, want: [true, true, false], progress: None, settings: None, folder, portrait: Portrait::new("box", cx), clock: FpsClock::new(), scroll: ScrollHandle::new() }
    }

    fn refresh(cx: &mut Context<Self>) {
        ask("setup_status", json!({}), cx, |s, v, _| {
            if let Ok(v) = v {
                s.status = Some(v);
            }
        });
    }

    fn downloading(&self) -> bool {
        self.progress.as_ref().is_some_and(|p| p["kind"] == "downloading" || p["kind"] == "preparing")
    }

    fn progress(&self, p: &Value, cx: &Context<Self>) -> Div {
        match p["kind"].as_str() {
            Some(kind @ ("downloading" | "preparing")) => {
                let (done, total) = (p["done"].as_f64().unwrap_or(0.), p["total"].as_f64().unwrap_or(0.));
                let doing = if kind == "preparing" { "Checking and unpacking" } else { "Downloading" };
                div().flex().flex_col().gap(px(6.)).my(px(14.)).child(meter("download", "Download", (done / total.max(1.)) as f32, cx)).child(note(
                    format!("{doing} {} · {} of {}", p["file"].as_str().unwrap_or(""), gb(done), gb(total)),
                    cx,
                ))
            }
            Some("finished") => done("✓ Done! Everything you picked is installed.", cx),
            Some("cancelled") => note("Paused. Press Resume to carry on where it stopped.", cx).mt(px(4.)),
            _ => trouble(p["message"].as_str().unwrap_or("Something went wrong.").to_owned(), cx).my(px(14.)),
        }
    }
}

fn done(words: &'static str, cx: &Context<Setup>) -> Div {
    div().my(px(14.)).text_color(colours(cx).good).child(words)
}

/// The two big buttons at the end.
fn big(id: &'static str, tone: Tone, label: String, on: bool, cx: &Context<Setup>) -> parallax::gpui::Stateful<Div> {
    let label = SharedString::from(label);
    plain(id, tone, label.clone(), div().font_weight(parallax::gpui::FontWeight::SEMIBOLD).whitespace_nowrap().child(label), (18., 7.), 14., cx).when(!on, |s| s.opacity(0.5))
}

impl Render for Setup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(status) = self.status.clone() else { return base(cx).p(px(20.)).child("Loading…") };
        self.clock.set(if self.portrait.art.moving() && window.is_window_active() { 10 } else { 0 }, cx);
        let busy = status["busy"] == true || self.downloading();
        let upgrade = status["chat_upgrade"] == true;
        // Ready, unless it's Chat on an older model.
        let ready = |p: &str| status[format!("{p}_ready")] == true && !(p == "chat" && upgrade);
        let size = |p: &str| status[format!("{p}_bytes")].as_f64().unwrap_or(0.);
        let missing: Vec<usize> = (0..3).filter(|&i| !ready(PARTS[i].0)).collect();
        let chosen: Vec<&str> = missing.iter().filter(|&&i| self.want[i]).map(|&i| PARTS[i].0).collect();
        let bytes: f64 = chosen.iter().map(|p| size(p)).sum();

        let mut parts = boxed(cx);
        for (i, (part, label, hint)) in PARTS.into_iter().enumerate() {
            let got = ready(part);
            let newer = part == "chat" && upgrade;
            let extra = if got { "Installed".to_owned() } else if newer { format!("Upgrade, {}", gb(size(part))) } else { gb(size(part)) };
            let hint = if newer { "A smarter model. The current one keeps working until the new one is in, then it's removed." } else { hint };
            let me = cx.entity();
            parts = parts.child(toggle_row_with(part, got || self.want[i], label, Some(extra.into()), Some(hint.into()), got || busy, false, cx, move |on, _, cx| {
                me.update(cx, |s, cx| {
                    s.want[i] = on;
                    cx.notify();
                })
            }));
        }
        if let Some(settings) = &self.settings {
            let me = cx.entity();
            let hint = "Asks GitHub once a day. Nothing about you is sent, and nothing installs until you say so.";
            parts = parts.child(toggle_row("update_check", settings["update_check"] == true, "Tell me when a new Mochi is out", Some(hint.into()), false, false, cx, move |on, _, cx| {
                me.update(cx, |s, cx| {
                    if let Some(settings) = &mut s.settings {
                        settings["update_check"] = json!(on);
                        ask("settings_set", json!({ "settings": settings }), cx, |s: &mut Self, v, _| {
                            if let Ok(v) = v {
                                s.settings = Some(v);
                            }
                        });
                    }
                    cx.notify();
                })
            }));
        }

        let mut foot = None;
        let mut content = div().relative().child(head("Set up Mochi")).child(parts);
        if missing.is_empty() {
            content = content.child(done("✓ Everything is installed. Mochi is ready to chat and talk.", cx));
        } else {
            self.folder.update(cx, |f, cx| {
                if (f.need, f.disabled) != (bytes, busy) {
                    (f.need, f.disabled) = (bytes, busy);
                    cx.notify();
                }
            });
            let first = if busy {
                big("pause", Tone::Sponge, "Pause".into(), true, cx).on_click(|_, _, _| drop(invoke("setup_cancel", json!({}))))
            } else {
                let again = self.progress.as_ref().is_some_and(|p| p["kind"] == "cancelled" || p["kind"] == "failed");
                let on = !chosen.is_empty();
                let label = format!("{}{}", if again { "Resume" } else { "Download" }, if on { format!(" {}", gb(bytes)) } else { String::new() });
                let parts = json!({ "parts": chosen });
                big("download-all", Tone::Cherry, label, on, cx).when(on, |s| s.on_click(move |_, _, _| drop(invoke("setup_start", parts.clone()))))
            };
            let hide = big("hide", Tone::Sponge, if busy { "Hide (keeps downloading)" } else { "Skip for now" }.into(), true, cx).on_click(|_, window, _| window.remove_window());
            // The way on stays in view, however long the page is.
            let c = colours(cx);
            foot = Some(
                div()
                    .flex_none()
                    .px(px(22.))
                    .py(px(12.))
                    .bg(c.tint)
                    .border_t(px(2.4))
                    .border_color(c.ink)
                    .children(self.progress.as_ref().map(|p| self.progress(p, cx).mt_0().mb(px(10.))))
                    .child(div().flex().flex_wrap().gap(px(10.)).child(first).child(hide)),
            );
            content = content
                .child(div().mt(px(9.)).child(self.folder.clone()))
                .child(note(
                    format!("Mochi's AI runs only on this computer, so it downloads once. You can skip it: Mochi is a fine pet without it, and this stays in the {} menu.", if is_mac() { "menu bar" } else { "tray" }),
                    cx,
                ).mt(px(14.)))
                .child(
                    note(
                        "Files come from github.com (llama.cpp, sherpa-onnx, ECDICT and Open English WordNet) and huggingface.co (the Qwen model), and each is checked against a known checksum. Nothing about you is sent.",
                        cx,
                    )
                    .mt(px(4.)),
                );
        }
        base(cx).flex_col().child(page("setup", &self.scroll, content.child(self.portrait.standing(HEAD)))).children(foot)
    }
}
