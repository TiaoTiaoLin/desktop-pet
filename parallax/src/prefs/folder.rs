//! Where the AI files live, with room to choose another folder: `AiFolder.tsx`.
use parallax::gpui::{Context, EventEmitter, IntoElement, Render, Window, accesskit::Role, div, prelude::*, px};
use serde_json::{Value, json};

use super::{ask, boxed, files_name, hear, note, row_label, small_button, trouble};
use crate::cake::{Tone, colours, meter, tip};

fn size(n: f64) -> String {
    if n >= 1e12 {
        format!("{:.1} TB", n / 1e12)
    } else if n >= 1e9 {
        format!("{:.1} GB", n / 1e9)
    } else {
        format!("{} MB", (n / 1e6).round().max(1.))
    }
}

/// A folder that was picked, waiting for "Move here". No path: Mochi's own.
struct Picked {
    path: Option<String>,
    free: Option<f64>,
}

pub struct Folder {
    folder: Option<Value>,
    /// Bytes about to be downloaded, to warn when the drive is too full.
    pub need: f64,
    pub disabled: bool,
    asking: Option<Picked>,
    moving: Option<(f64, f64)>,
    error: Option<String>,
}

/// The files are in another folder now.
pub struct Moved;
impl EventEmitter<Moved> for Folder {}

impl Folder {
    pub fn new(window: &'static str, cx: &mut Context<Self>) -> Self {
        hear(window, "ai-folder-progress", cx, |s, v, _| s.moving = Some((v["done"].as_f64().unwrap_or(0.), v["total"].as_f64().unwrap_or(0.))));
        let s = Self { folder: None, need: 0., disabled: false, asking: None, moving: None, error: None };
        s.refresh(cx);
        s
    }

    fn refresh(&self, cx: &mut Context<Self>) {
        ask("ai_folder_info", json!({}), cx, |s, v, _| s.folder = v.ok());
    }

    fn pick(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        ask("ai_folder_pick", json!({}), cx, |s, v, _| match v {
            Ok(v) if v.is_object() => {
                if s.folder.as_ref().is_none_or(|f| f["path"] != v["path"]) {
                    s.asking = Some(Picked { path: v["path"].as_str().map(Into::into), free: v["free_bytes"].as_f64() });
                }
            }
            Ok(_) => {}
            Err(e) => s.error = Some(e),
        });
    }

    fn go_there(&mut self, cx: &mut Context<Self>) {
        let Some(to) = self.asking.take() else { return };
        self.error = None;
        self.moving = Some((0., 0.));
        ask("ai_folder_set", json!({ "path": to.path }), cx, |s, v, cx| {
            s.moving = None;
            match v {
                Ok(v) => {
                    s.folder = Some(v);
                    cx.emit(Moved);
                }
                Err(e) => {
                    s.error = Some(e);
                    s.refresh(cx);
                }
            }
        });
        cx.notify();
    }
}

impl Render for Folder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(folder) = &self.folder else { return div() };
        let c = *colours(cx);
        let path = folder["path"].as_str().unwrap_or("").to_owned();
        let free = folder["free_bytes"].as_f64();
        let on = !self.disabled;
        let foot = if let Some((done, total)) = self.moving {
            let how = if total > 0. { format!(" {} of {}", size(done), size(total)) } else { "…".into() };
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(meter("moving", "Moving files", (done / total.max(1.)) as f32, cx))
                .child(note(format!("Moving{how} · chat and voice wake up again when it's done"), cx))
        } else if let Some(to) = &self.asking {
            let there = to.free.map_or(String::new(), |f| format!(" {} free there.", size(f)));
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(div().text_size(px(13.)).child(format!("Move to {}?{there} Files already downloaded come along.", to.path.as_deref().unwrap_or("Mochi's own folder"))))
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(small_button("move-here", Tone::Cherry, "Move here", true, cx).on_click(cx.listener(|s, _, _, cx| s.go_there(cx))))
                        .child(small_button("stay", Tone::Sponge, "Cancel", true, cx).on_click(cx.listener(|s, _, _, cx| {
                            s.asking = None;
                            cx.notify();
                        }))),
                )
        } else {
            let short = free.is_some_and(|f| self.need > 0. && f < self.need);
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(small_button("change-folder", Tone::Sponge, "Change folder…", on, cx).when(on, |s| s.on_click(cx.listener(|s, _, _, cx| s.pick(cx)))))
                        .when(folder["chosen"] == true, |s| {
                            s.child(small_button("default-folder", Tone::Sponge, "Use default", on, cx).tooltip(tip("Back to Mochi's own folder")).when(on, |s| {
                                s.on_click(cx.listener(|s, _, _, cx| {
                                    s.asking = Some(Picked { path: None, free: None });
                                    cx.notify();
                                }))
                            }))
                        }),
                )
                .children(free.map(|f| {
                    let words = if short { format!("Only {} free; needs {}", size(f), size(self.need)) } else { format!("{} free", size(f)) };
                    note(words, cx).when(short, |s| s.text_color(c.bad))
                }))
        };
        let open = div()
            .id("folder-path")
            .role(Role::Button)
            .aria_label(format!("Open {path}"))
            .tab_index(0)
            .focus_visible(|s| s.text_color(colours(cx).cherry))
            .flex()
            .gap(px(8.))
            .text_size(px(12.5))
            .line_height(px(18.))
            .cursor_pointer()
            .tooltip(tip(format!("Open in {}", files_name())))
            .on_click(cx.listener(|_, _, _, cx| {
                ask("ai_folder_open", json!({}), cx, |s: &mut Self, v, _| s.error = v.err());
            }))
            .child(div().flex_1().min_w_0().underline().text_decoration_color(c.line).hover(|s| s.text_decoration_color(c.cherry)).child(path))
            .child("↗");
        boxed(cx)
            .gap(px(10.))
            .mb(px(9.))
            .pt(px(12.))
            .pb(px(15.))
            .child(div().child(row_label("Where AI files are kept")).child(note("Chat, voice and the dictionary. A few GB, so any drive with room is fine.", cx)))
            .child(open)
            .child(foot)
            .children(self.error.clone().map(|e| trouble(e, cx)))
    }
}
