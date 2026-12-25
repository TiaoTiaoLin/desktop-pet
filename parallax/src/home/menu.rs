//! Mochi's menu and hover tray: `MenuCard.tsx`, `HoverBar.tsx`, `FocusTimer.tsx`.
use parallax::gpui::{Context, Div, FontWeight, IntoElement, MouseButton, SharedString, accesskit::Role, div, prelude::*, px};
use serde_json::{Value, json};

use super::{Stage, go, now};
use crate::cake::{Skin, Tone, baking_cake, baking_step, button, colours, icon, meter, pop_in, tabs, tip};

/// How Mochi is doing.
#[derive(Clone, Copy, Default)]
pub struct Status {
    pub happiness: f32,
    pub energy: f32,
    pub slices: i64,
}

impl Status {
    pub fn read(v: &Value) -> Self {
        let n = |k: &str| v[k].as_f64().unwrap_or(0.) as f32;
        Self { happiness: n("happiness"), energy: n("energy"), slices: v["slices"].as_i64().unwrap_or(0) }
    }
    fn feeling(self) -> String {
        let mood = if self.happiness < 30. { "A little lonely" } else if self.happiness < 60. { "Content" } else { "Very happy" };
        let awake = if self.energy < 25. { "very sleepy" } else if self.energy < 60. { "a bit drowsy" } else { "wide awake" };
        format!("{mood}, {awake}")
    }
}

/// A focus session, or the break after one.
#[derive(Clone, Copy, PartialEq)]
pub struct Focus {
    pub on_break: bool,
    ends_at: f64,
    minutes: f64,
}

impl Focus {
    pub fn read(v: &Value) -> Option<Self> {
        Some(Self { on_break: v["phase"] == "break", ends_at: v["ends_at"].as_f64()?, minutes: v["focus_minutes"].as_f64()? })
    }
    pub fn progress(&self) -> f32 {
        if self.on_break { 1. } else { (1. - (self.ends_at - now()) / (self.minutes * 60.)).clamp(0., 1.) as f32 }
    }
    pub fn clock(&self) -> String {
        let left = (self.ends_at - now()).round().max(0.) as i64;
        format!("{}:{:02}", left / 60, left % 60)
    }
}

const LENGTHS: [&str; 4] = ["15", "25", "45", "60"];

impl Stage {
    pub(super) fn menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let c = *colours(cx);
        let status = self.status;
        let head = |id: &'static str, label: &'static str| div().id(id).role(Role::Button).aria_label(label).tab_index(0).flex().items_center().justify_center().size(px(28.)).cursor_pointer().hover(|s| s.top(px(-1.5))).relative().tooltip(tip(label));
        let header = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .h(px(42.))
            .pl(px(4.))
            .text_color(c.on_frost)
            .text_size(px(14.5))
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().flex_1().child(status.map_or("Mochi".into(), Status::feeling)))
            .child(head("menu-settings", "Settings").child(icon("cog", 19., cx)).on_click(cx.listener(|s, _, _, cx| s.act("settings", cx))))
            .child(head("menu-close", "Close").child(icon("cross", 14., cx)).on_click(cx.listener(|s, _, _, cx| s.close_menu(cx))));

        let middle: Div = if let Some(f) = self.focus {
            let doing = if f.on_break { "Break time, cake's ready" } else { baking_step(f.progress()) };
            div().flex().items_center().gap(px(12.)).mt(px(11.)).child(baking_cake(f.progress(), 74.)).child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(3.))
                    .child(div().text_size(px(24.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).child(f.clock()))
                    .child(div().text_size(px(12.5)).child(doing))
                    .child(button("stop-focus", Tone::Sponge, true, "Stop", cx).on_click(cx.listener(|s, _, _, cx| s.act("focus-stop", cx)))),
            )
        } else {
            let bar = |name: &'static str, seed, v: f32| [div().child(name).into_any_element(), meter(seed, name, v / 100., cx).flex_1().into_any_element()];
            let s = status.unwrap_or_default();
            let me = cx.weak_entity();
            let items: Vec<(SharedString, SharedString)> = LENGTHS.iter().map(|m| ((*m).into(), (*m).into())).collect();
            let minutes = self.focus_minutes.to_string();
            let picked = if LENGTHS.contains(&minutes.as_str()) { minutes } else { "25".into() };
            div()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .mt(px(15.))
                        .mb(px(9.))
                        .mx(px(4.))
                        .text_size(px(12.))
                        .text_color(c.muted)
                        .children(bar("Happiness", "happy", s.happiness))
                        .children(bar("Energy", "energy", s.energy)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            tabs("minutes", "Focus minutes", &items, &picked, cx, move |v, _, cx| {
                                let v = v.parse().unwrap_or(25);
                                let _ = me.update(cx, |s, cx| s.pick_minutes(v, cx));
                            })
                            .flex_1(),
                        )
                        .child(
                            button("start-focus", Tone::Cherry, false, "Focus", cx)
                                .tooltip(tip(format!("Focus for {} minutes and bake a slice", self.focus_minutes)))
                                .on_click(cx.listener(|s, _, _, cx| s.act("focus", cx))),
                        ),
                )
        };

        let slices = status.map_or(0, |s| s.slices);
        let cake: SharedString = if slices > 0 { format!("Cake × {slices}").into() } else { "No cake yet".into() };
        let mut items: Vec<(&'static str, &'static str, SharedString, &'static str, bool)> =
            vec![if self.can_talk { ("voice", "mic", "Talk".into(), "", true) } else { ("chat", "chat", "Chat".into(), "", true) }];
        if self.can_look {
            items.push(("look", "eye", "My screen".into(), "Ask about what's on your screen", true));
        }
        items.extend([
            ("check", "pencil", "Fix a text".into(), "Check or translate the text you copied", true),
            ("learn", "letters", "English".into(), "Learn English", true),
            ("memories", "notebook", "Memories".into(), "What Mochi remembers", true),
            ("ball", "ball", "Play ball".into(), "", true),
            ("strawberry", "strawberry", "Strawberry".into(), "Give Mochi a strawberry", true),
            ("slice", "cake", cake, if slices > 0 { "Share a slice you baked" } else { "Finish a focus session to bake a slice" }, slices > 0),
        ]);
        match self.wake_paused {
            Some(true) => items.push(("wake-resume", "ears-rest", "Listen".into(), "Listen for “Hi Mochi” again", true)),
            Some(false) => items.push(("wake-pause", "ears", "Hush".into(), "Pause “Hi Mochi”", true)),
            None => {}
        }
        let mut grid = div().grid().grid_cols(3).gap_x(px(4.)).gap_y(px(2.)).mt(px(3.));
        for (action, picture, label, about, on) in items {
            let group: SharedString = format!("item-{action}").into();
            let mut item = div()
                .id(action)
                .role(Role::Button)
                .aria_label(label.clone())
                .group(group.clone())
                .relative()
                .h(px(48.))
                .pb(px(4.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .line_height(px(14.));
            if !about.is_empty() {
                item = item.tooltip(tip(about));
            }
            let mut picture = div().relative().child(icon(picture, 26., cx));
            if on {
                item = item
                    .tab_index(0)
                    .cursor_pointer()
                    .hover(|s| s.text_color(c.on_sweet))
                    .on_click(cx.listener(move |s, _, _, cx| s.act(action, cx)))
                    // The frame shows under the pointer.
                    .child(div().absolute().left_0().top_0().size_full().opacity(0.).group_hover(group.clone(), |s| s.opacity(1.)).child(Skin::piped('b', c.sweet).layer()));
                picture = picture.group_hover(group, |s| s.top(px(-2.)));
            } else {
                item = item.text_color(c.muted);
                picture = picture.opacity(0.4);
            }
            grid = grid.child(item.child(picture).child(div().relative().child(label)));
        }

        let card = div()
            .relative()
            .pb(px(5.))
            .child(Skin::new("menu", c.card).radius(18.).frost(42.).layer())
            .child(div().relative().px(px(12.)).pb(px(6.)).child(header).child(middle).child(grid));
        div()
            .id("menu")
            .role(Role::Dialog)
            .aria_label("Mochi's menu")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|s, e: &parallax::gpui::KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    s.close_menu(cx);
                }
            }))
            .child(pop_in("menu-in", 8., 200, card, cx))
    }

    pub(super) fn bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let c = *colours(cx);
        let focus = if self.focus.is_some() {
            ("focus-stop", "stop", "Stop", "Stop the focus timer".to_owned())
        } else {
            ("focus", "tomato", "Focus", format!("Focus for {} minutes", self.focus_minutes))
        };
        let mut tray = div().relative().flex().px(px(6.)).py(px(1.));
        for (action, picture, label, about) in [("chat", "chat", "Chat", String::new()), focus, ("journal", "map", "Trips", "Adventure journal".into()), ("menu", "list", "Menu", "Everything else (or right-click Mochi)".into())] {
            let group: SharedString = format!("bar-{action}").into();
            let mut b = div()
                .id(SharedString::from(format!("bar-{action}")))
                .role(Role::Button)
                .aria_label(label)
                .tab_index(0)
                .group(group.clone())
                .w(px(50.))
                .h(px(45.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(2.))
                .text_size(px(12.))
                .line_height(px(14.))
                .cursor_pointer()
                .on_click(cx.listener(move |s, _, _, cx| s.act(action, cx)))
                .child(div().relative().group_hover(group, |s| s.top(px(-2.))).child(icon(picture, 21., cx)))
                .child(label);
            if !about.is_empty() {
                b = b.tooltip(tip(about));
            }
            tray = tray.child(b);
        }
        let bar = div().relative().pb(px(4.)).child(Skin::new("bar", c.card).depth(4.).line(2.2).layer()).child(tray);
        let music = self.playing.as_ref().map(|(title, artist, playing)| {
            let control = |action: &'static str, picture, label: &'static str| {
                div()
                    .id(action)
                    .role(Role::Button)
                    .aria_label(label)
                    .size(px(22.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(tip(label))
                    .on_click(move |_, _, _| go("media_control", json!({ "action": action })))
                    .child(icon(picture, 12., cx))
            };
            let whole = if artist.is_empty() { title.clone() } else { format!("{title}, {artist}") };
            div().relative().w(px(190.)).mb(px(3.)).pb(px(2.)).child(Skin::new("music", c.sponge).depth(2.).radius(10.).line(1.9).layer()).child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .h(px(24.))
                    .pl(px(10.))
                    .pr(px(4.))
                    .child(div().id("music-title").flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(12.)).tooltip(tip(whole)).child(title.clone()))
                    .child(control("previous", "prev", "Previous"))
                    .child(if *playing { control("play_pause", "pause", "Pause") } else { control("play_pause", "play", "Play") })
                    .child(control("next", "next", "Next")),
            )
        });
        div().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(pop_in("bar-in", 6., 180, div().flex().flex_col().items_center().children(music).child(bar), cx))
    }

    /// The countdown on Mochi's belly.
    pub(super) fn timer(&self, f: &Focus, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let c = colours(cx);
        div().relative().child(Skin::piped('b', if f.on_break { c.good_fill } else { c.card }).layer()).child(
            div().relative().px(px(9.)).pb(px(3.)).text_size(px(13.)).line_height(px(21.)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(f.clock()),
        )
    }
}
