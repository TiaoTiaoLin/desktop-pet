//! Mochi's diary.
use std::time::Duration;

use parallax::gpui::{AnyElement, Context, Div, FontWeight, IntoElement, accesskit::Role, div, prelude::*, px};
use serde_json::{Value, json};

use super::parts::*;
use super::words::*;
use super::{Id, Journal};
use crate::cake::{Skin, colours, icon, ring, tip};

impl Journal {
    pub(super) fn stories(&self, v: &Value, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let mut out = div();
        if self.undo {
            out = out.child(
                div()
                    .mt(px(4.))
                    .px(px(10.))
                    .py(px(6.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .rounded(px(8.))
                    .bg(c.cherry)
                    .text_color(c.on_cherry)
                    .text_size(px(13.))
                    .child("Story deleted. What Mochi found is kept.")
                    .child(div().id("undo").role(Role::Button).aria_label("Undo").tab_index(0).focus_visible(|d| d.underline()).cursor_pointer().px(px(4.)).font_weight(FontWeight::SEMIBOLD).child("Undo").on_click(cx.listener(|s, _, _, cx| {
                        s.undo = false;
                        s.run("adventure_undo_delete", json!({}), cx);
                    }))),
            );
        }
        let stories = all(&v["journal"]);
        if stories.is_empty() {
            return if self.undo { out } else { out.child(empty("No adventures yet. Send Mochi exploring, or start a focus session.", cx)) };
        }
        let today = local(chrono::Local::now().timestamp()).date_naive();
        let mut last = "";
        for (i, e) in stories.iter().enumerate() {
            let day = story_day(local(n(&e["at"])).date_naive(), today);
            if day != last {
                out = out.child(div().mt(px(if i == 0 { 8. } else { 14. })).mb(px(6.)).px(px(2.)).text_size(px(14.)).line_height(px(17.)).font_weight(FontWeight::SEMIBOLD).child(day));
                last = day;
            }
            let open = (i == 0) != self.flipped.contains(&n(&e["at"]));
            out = out.child(if open { self.story(v, e, today, cx).into_any_element() } else { self.folded(v, e, today, cx) });
        }
        out
    }

    fn stamp(&self, e: &Value, today: chrono::NaiveDate, cx: &Context<Self>) -> Div {
        let c = colours(cx);
        let words = format!("{} · {} min · power {}", story_time(local(n(&e["at"])), today), n(&e["minutes"]), n(&e["power"]));
        div().relative().flex_none().px(px(8.5)).py(px(1.5)).child(slip(c.line)).text_color(c.muted).text_size(px(11.)).line_height(px(16.5)).font_weight(FontWeight::SEMIBOLD).child(leaning(&words, -2., 5.7))
    }

    fn rare(e: &Value, cx: &Context<Self>) -> Option<Div> {
        let rare = n(&e["rare"]);
        (rare > 0).then(|| pill(Hue::Gold, if rare == 1 { "A rare find".into() } else { format!("{rare} rare finds") }, cx))
    }

    fn flip(&mut self, at: i64) {
        if !self.flipped.remove(&at) {
            self.flipped.insert(at);
        }
    }

    fn folded(&self, v: &Value, e: &Value, today: chrono::NaiveDate, cx: &mut Context<Self>) -> AnyElement {
        let c = *colours(cx);
        let at = n(&e["at"]);
        let loot = all(&e["loot"]);
        let mut row = div()
            .id(Id::from(format!("story-{at}")))
            .role(Role::Button)
            .aria_label("Open this story")
            .aria_expanded(false)
            .tab_index(0).focus_visible(ring(cx))
            .cursor_pointer()
            .relative()
            .mb(px(6.))
            .pl(px(16.))
            .pr(px(12.))
            .py(px(8.))
            .child(div().absolute().left(px(6.)).top_0().h_full().w(px(2.)).bg(c.frost))
            .child(div().flex().items_center().gap(px(8.)).child(self.stamp(e, today, cx)).children(Self::rare(e, cx)))
            .child(div().mt(px(3.)).truncate().text_color(c.muted).child(s(&e["story"]).to_owned()))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.flip(at);
                cx.notify();
            }));
        if !loot.is_empty() {
            let mut line = div().flex().items_center().gap(px(3.)).mt(px(3.)).text_size(px(13.)).line_height(px(15.));
            for l in loot.iter().take(6) {
                let icon = match s(&l["kind"]) {
                    "berries" => "🍓".into_any_element(),
                    "seed" => seed_icon(v, s(&l["seed"])).to_owned().into_any_element(),
                    "treasure" => find(&v["finds"], "id", s(&l["id"])).map_or("✦", |f| self::s(&f["icon"])).to_owned().into_any_element(),
                    _ => match find(&v["owned"], "id", s(&l["id"])) {
                        Some(item) => item_icon(item, 15.),
                        None => continue,
                    },
                };
                line = line.child(icon);
            }
            if loot.len() > 6 {
                line = line.child(div().ml(px(2.)).text_size(px(11.)).text_color(c.muted).child(format!("+{}", loot.len() - 6)));
            }
            row = row.child(line);
        }
        row.into_any_element()
    }

    fn story(&self, v: &Value, e: &Value, today: chrono::NaiveDate, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let c = *colours(cx);
        let at = n(&e["at"]);
        let group = Id::from(format!("open-{at}"));
        let line = |d: Div| d.mt(px(4.)).flex().flex_wrap().items_center();
        let good = || div().font_weight(FontWeight::SEMIBOLD).text_color(c.good);
        let delete = div()
            .id("delete")
            .role(Role::Button)
            .aria_label("Delete this story")
            .tab_index(0).focus_visible(ring(cx))
            .tooltip(tip("Delete this story (what Mochi found is kept)"))
            .cursor_pointer()
            .p(px(4.))
            .opacity(0.)
            .group_hover(group.clone(), |d| d.opacity(1.))
            .focus(|d| d.opacity(1.))
            .child(icon("cross", 9., cx))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.undo = true;
                s.undo_timer = cx.spawn(async move |me, cx| {
                    cx.background_executor().timer(Duration::from_secs(6)).await;
                    let _ = me.update(cx, |s, cx| {
                        s.undo = false;
                        cx.notify();
                    });
                });
                s.run("adventure_delete_story", json!({ "at": at }), cx);
            }));
        let fold = div()
            .id("fold")
            .role(Role::Button)
            .aria_label("Fold this story")
            .aria_expanded(true)
            .tab_index(0).focus_visible(ring(cx))
            .tooltip(tip("Fold this story"))
            .cursor_pointer()
            .child(self.stamp(e, today, cx))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.flip(at);
                cx.notify();
            }));
        let mut out = div()
            .id(group.clone())
            .group(group)
            .mb(px(10.))
            .pl(px(16.))
            .pr(px(12.))
            .py(px(10.))
            .child(div().flex().items_center().gap(px(8.)).child(fold).child(div().flex_1()).child(delete).children(Self::rare(e, cx)))
            .child(div().mt(px(4.)).line_height(px(24.)).child(s(&e["story"]).to_owned()));

        let meeting = &e["meeting"];
        if let Some(m) = find(&v["critters"], "id", s(&meeting["id"])) {
            let name = s(&m["name"]).to_lowercase();
            let (words, new) = if meeting["companion"] == true {
                (format!("Mochi's friend the {name} came along for the walk."), meeting["befriended"] == true)
            } else if meeting["befriended"] == true {
                (format!("A new friend: the {name}!"), true)
            } else {
                (format!("A {name} peeked out, but stayed shy."), false)
            };
            let base = if new { good() } else { div().text_color(c.muted) };
            out = out.child(line(base).child(div().mr(px(4.)).child(critter(s(&m["id"]), s(&m["icon"]), 22.))).children(words_of(&words)));
        }
        let t = &e["traveller"];
        if !t.is_null() {
            let words = s(&t["line"]);
            let words = words.strip_prefix(s(&t["icon"])).unwrap_or(words);
            let base = if t["event"] == "arrive" { good() } else { div().text_color(c.muted) };
            out = out.child(line(base).child(div().mr(px(4.)).child(critter(s(&t["folk"]), s(&t["icon"]), 22.))).children(words_of(words)));
            if !s(&t["news"]).is_empty() {
                out = out.child(div().mt(px(2.)).italic().font_weight(FontWeight::SEMIBOLD).text_size(px(12.5)).text_color(c.muted).child(s(&t["news"]).to_owned()));
            }
        }
        if e["lucky"] == true {
            out = out.child(good().mt(px(4.)).child("A lucky wish came along."));
        }
        let treats = all(&e["treats"]);
        if !treats.is_empty() {
            out = out.child(pills().child(meta("Snacks", cx)).children(treats.iter().map(|r| pill(Hue::Gold, format!("{} {}", recipe_icon(v, s(r)), treat(s(r))), cx))));
        }
        out = out.children(all(&e["unlocks"]).iter().map(|l| good().mt(px(4.)).child(s(l).to_owned())));
        let boosts = all(&e["boosts"]);
        if !boosts.is_empty() {
            out = out.child(pills().child(meta("Helped by", cx)).children(boosts.iter().map(|k| pill(Hue::Gold, format!("{} {}", seed_icon(v, s(k)), boost(s(k))), cx))));
        }
        let loot = all(&e["loot"]);
        if !loot.is_empty() {
            out = out.child(pills().children(loot.iter().map(|l| loot_chip(v, l, cx))));
        }
        out
    }

    /// The pink card of Shelby, and others like it.
    pub(super) fn frosted(cx: &Context<Self>) -> Div {
        div().relative().child(Skin::piped('s', colours(cx).frost).layer())
    }
}

fn loot_chip(v: &Value, l: &Value, cx: &Context<Journal>) -> Div {
    let id = s(&l["id"]);
    match s(&l["kind"]) {
        "berries" => pill(Hue::Plain, format!("🍓 ×{}", n(&l["count"])), cx),
        "seed" => match find(&v["seeds"], "kind", s(&l["seed"])) {
            Some(x) => pill(if x["rare"] == true { Hue::Gold } else { Hue::Leaf }, format!("{} {} seed", s(&x["icon"]), s(&x["name"])), cx),
            None => pill(Hue::Leaf, s(&l["seed"]).to_owned(), cx),
        },
        "treasure" => match find(&v["finds"], "id", id) {
            Some(t) => pill(if t["rare"] == true { Hue::Gold } else { Hue::Plain }, format!("{} {}", s(&t["icon"]), s(&t["name"])), cx),
            None => pill(Hue::Plain, id.to_owned(), cx),
        },
        _ => match find(&v["owned"], "id", id) {
            Some(item) => {
                let level = n(&l["level"]);
                let words = format!("{} {}", s(&item["name"]), if level == 0 { "(new!)".into() } else { format!("+{level}") });
                pill(Hue::Plain, div().flex().items_center().gap(px(4.)).child(item_icon(item, 16.)).child(words), cx)
            }
            None => pill(Hue::Plain, id.to_owned(), cx),
        },
    }
}
