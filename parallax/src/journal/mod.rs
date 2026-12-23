//! The adventure journal and Mochi's home: `JournalView.tsx`, `Home.tsx`.
mod pages;
mod parts;
pub mod room;
mod stories;
mod words;
pub use words::local;

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use parallax::gpui::{App, Bounds, Context, Div, FontWeight, IntoElement, Pixels, Render, ScrollHandle, SharedString, Task, Window, accesskit::Role, canvas, div, fill, linear_color_stop, linear_gradient, point, prelude::*, px, rgba, size};
use serde_json::{Value, json};
use tauri::ui::{invoke, listen};

use crate::art::{Art, FpsClock, Scene, Vars, reduced_motion};
use crate::cake::{self, FONT, Skin, Tone, colours, icon, ring, tip};
use crate::pet::art;
use parts::*;
use words::*;

const TABS: [(&str, &str, &str); 8] = [
    ("stories", "book", "Stories"),
    ("finds", "gem", "Finds"),
    ("friends", "paw", "Friends"),
    ("gear", "sword", "Gear"),
    ("garden", "sprout", "Garden"),
    ("home", "house", "Home"),
    ("kitchen", "pot", "Kitchen"),
    ("shop", "snail", "Shelby"),
];

/// Things to look at while working on the journal: MOCHI_SAMPLE names a file
/// with a `view`, `today` and so on, used in place of Mochi's own.
pub fn sample() -> Value {
    let file = std::env::var("MOCHI_SAMPLE").ok().and_then(|f| std::fs::read_to_string(f).ok());
    file.and_then(|f| serde_json::from_str(&f).ok()).unwrap_or(Value::Null)
}

pub struct Journal {
    view: Rc<Value>,
    today: Value,
    tab: &'static str,
    error: Option<String>,
    scroll: ScrollHandle,
    /// Where the tabs are on the page, when they aren't held at the top.
    tabs_at: Rc<Cell<f32>>,
    portrait: Art,
    away: bool,
    room: Art,
    room_is: String,
    clock: FpsClock,
    well_open: bool,
    /// The story just deleted can be brought back for a few seconds.
    undo: bool,
    undo_timer: Task<()>,
    /// The newest story starts open and the rest folded; these were flipped from that.
    flipped: HashSet<i64>,
    farewells_open: bool,
    /// Pulling up a plant asks once more, on the same button.
    asking: Option<i64>,
    ask_timer: Task<()>,
    spot: &'static str,
    hovered: Option<String>,
    /// For looking at the room at another hour.
    night: Option<bool>,
}

fn known(tab: &str) -> Option<&'static str> {
    TABS.iter().map(|t| t.0).find(|t| *t == tab)
}

impl Journal {
    pub fn new(query: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let test = sample();
        let me = cx.weak_entity();
        let hear = |event: &'static str, f: fn(&mut Self, &Value), cx: &mut Context<Self>| {
            let me = cx.weak_entity();
            listen("journal", event, move |v, cx: &mut App| {
                me.update(cx, |s, cx| {
                    f(s, v);
                    cx.notify();
                })
                .is_ok()
            });
        };
        if test.is_null() {
            hear("adventure-changed", |s, v| s.view = Rc::new(v.clone()), cx);
            hear("season", |s, v| s.today = v.clone(), cx);
        }
        hear("journal-tab", |s, v| s.tab = v.as_str().and_then(known).unwrap_or(s.tab), cx);
        for (command, put) in [("adventure_view", (|s, v| s.view = Rc::new(v)) as fn(&mut Self, Value)), ("season_today", |s, v| s.today = v)] {
            let me = me.clone();
            let answer = invoke(command, json!({}));
            cx.spawn(async move |_, cx| {
                if let Ok(v) = answer.await {
                    let _ = me.update(cx, |s, cx| {
                        if sample().is_null() {
                            put(s, v);
                        }
                        cx.notify();
                    });
                }
            })
            .detach();
        }
        cx.observe_window_appearance(window, |_, _, cx| cake::follow_system(cx)).detach();
        let asked = query.split(['?', '&']).find_map(|p| p.strip_prefix("tab=")).and_then(known);
        let scroll = ScrollHandle::new();
        if !test.is_null() {
            if test["flavour"].is_string() {
                cake::set_flavour(&test, cx);
            }
            window.resize(size(px(440.), px(test["tall"].as_f64().unwrap_or(580.) as f32)));
            // Once there's something to scroll.
            let (scroll, to) = (scroll.clone(), test["scroll"].as_f64().unwrap_or(0.) as f32);
            cx.spawn(async move |me, cx| {
                cx.background_executor().timer(Duration::from_millis(600)).await;
                scroll.set_offset(point(px(0.), px(-to)));
                let _ = me.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
        Self {
            view: Rc::new(test["view"].clone()),
            today: test["today"].clone(),
            tab: test["tab"].as_str().and_then(known).or(asked).unwrap_or("stories"),
            error: None,
            scroll,
            tabs_at: Rc::default(),
            portrait: Art::new(Scene::new(art("portrait/plain"), sheet(reduced_motion(cx)), &[], Vars::new())),
            away: false,
            room: Art::new(Scene::new("", sheet(true), &[], Vars::new())),
            room_is: String::new(),
            clock: FpsClock::new(),
            well_open: test["open"] == true,
            undo: test["open"] == true,
            undo_timer: Task::ready(()),
            flipped: HashSet::new(),
            farewells_open: test["open"] == true,
            asking: None,
            ask_timer: Task::ready(()),
            spot: "bed",
            hovered: None,
            night: test["night"].as_bool(),
        }
    }

    fn run(&mut self, command: &str, args: Value, cx: &mut Context<Self>) {
        self.error = None;
        let answer = invoke(command, args);
        cx.spawn(async move |me, cx| {
            if let Err(e) = answer.await {
                let _ = me.update(cx, |s, cx| {
                    s.error = Some(crate::voice::words(&e));
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    fn season(&self) -> Option<&str> {
        self.today["season"].as_str()
    }

    fn cover(&self, v: &Value, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let mut line = div().flex().flex_wrap().items_center().text_size(px(12.5)).line_height(px(18.75)).text_color(c.muted);
        if let Some(season) = self.season() {
            let day = self.today["holiday"].as_str();
            let mut words = capital(season);
            if let Some(h) = day {
                words += &format!(" · {}", capital(holiday(h).trim_start_matches("the ")));
            }
            let title = format!("It's {season}{}", day.map_or(String::new(), |h| format!(", and today is {}", holiday(h))));
            line = line.child(div().id("season").mr(px(6.)).px(px(6.)).rounded(px(8.)).bg(c.tint).text_color(c.text).tooltip(tip(title)).child(words));
        }
        let line = line.children(words_of(&format!("{}% of finds are rare · about {}% are gear", n(&v["odds"]["rare"]), n(&v["odds"]["gear"]))));
        let flowers = n(&v["sunflower_power"]);
        let why = format!(
            "Gear {} + happy Mochi {}{}. Power only makes finds better: trips never fail, and nothing is lost while Mochi is away.",
            n(&v["gear_power"]),
            n(&v["mood_power"]),
            if flowers > 0 { format!(" + sunflowers {flowers}") } else { String::new() }
        );
        let power = div()
            .relative()
            .child(Skin::piped('s', c.frost).tilt(3.).layer())
            .id("power")
            .tooltip(tip(why))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .w(px(56.))
            .pt(px(7.))
            .pb(px(11.))
            .text_color(c.on_frost)
            .child(div().relative().text_size(px(20.)).line_height(px(22.)).font_weight(FontWeight::SEMIBOLD).child(leaning(&n(&v["power"]).to_string(), 3., 11.)))
            .child(div().relative().text_size(px(11.)).line_height(px(11.)).child(leaning("power", 3., 5.6)));
        let k = 58. / 120.;
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(self.portrait.element((0., 0.), k).flex_none().w(px(58.)).h(px(103. * k)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(21.)).line_height(px(25.)).font_weight(FontWeight::SEMIBOLD).child("Mochi's adventures"))
                    .child(line),
            )
            .child(power)
    }

    fn trip(&self, v: &Value, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let trip = &v["trip"];
        let mut text = body().gap(px(2.));
        let mut button = None;
        if trip.is_null() {
            text = text.child(strong("Mochi is home")).child(meta("Start a focus session and Mochi explores while you work: the longer, the more it finds.", cx));
            button = Some(Push::new("explore", format!("Explore · {} min", n(&v["explore_minutes"])), FULL).tone(Tone::Cherry).go(cx, |s, cx| s.run("adventure_explore", json!({}), cx)));
        } else {
            let now = chrono::Local::now().timestamp_millis() as f64 / 1000.;
            let (from, to) = (trip["started_at"].as_f64().unwrap_or(0.), trip["ends_at"].as_f64().unwrap_or(0.));
            let left = (to - now).round().max(0.);
            let done = (1. - left / (to - from).max(1.)).clamp(0., 1.) as f32;
            let time = clock(left as i64);
            let back = if trip["kind"] == "focus" { format!("Home when your focus session ends ({time}).") } else { format!("Back in {time}.") };
            let mut line = div().flex().flex_wrap().items_center().text_size(px(12.5)).line_height(px(18.75)).text_color(c.muted).children(words_of(&back));
            let friend = &trip["critter"];
            if friend["companion"] == true {
                line = line
                    .child(div().mr(px(4.)).child(critter(s(&friend["id"]), s(&friend["icon"]), 18.)))
                    .children(words_of(&format!("The {} came along.", s(&friend["name"]).to_lowercase())));
            }
            let bar = div()
                .relative()
                .h(px(6.))
                .mt(px(6.))
                .mb(px(4.))
                .mr(px(12.))
                .child(
                    canvas(
                        |_, _, _| (),
                        move |b, (), window, _| {
                            let wide = f32::from(b.size.width);
                            let mut x = 0.;
                            while x < wide {
                                window.paint_quad(fill(Bounds::new(point(b.origin.x + px(x), b.origin.y), size(px((wide - x).min(6.)), b.size.height)), c.tint));
                                x += 10.;
                            }
                        },
                    )
                    .absolute()
                    .size_full(),
                )
                .child(div().absolute().left_0().top_0().h_full().w(parallax::gpui::relative(done)).rounded_full().bg(c.sweet))
                .child(div().absolute().top(px(-8.)).left(parallax::gpui::relative(done)).ml(px(-8.)).child(icon("paw", 14., cx)));
            text = text.child(strong(format!("Exploring {}", s(&trip["place"])))).child(line).child(bar);
            if trip["kind"] == "explore" {
                button = Some(Push::new("recall", "Call home", FULL).go(cx, |s, cx| s.run("adventure_recall", json!({}), cx)));
            }
        }
        let flowers = std::iter::repeat_n("sunflower", n(&v["sunflower_power"]).max(0) as usize);
        let helpers: Vec<&str> = all(&v["pack"]).iter().map(s).chain(flowers).collect();
        let treats = all(&v["treats"]);
        if !helpers.is_empty() || !treats.is_empty() {
            let packed = pills()
                .text_size(px(12.5))
                .text_color(c.muted)
                .child("For the next trip:")
                .children(helpers.iter().map(|k| pill(Hue::Plain, format!("{} {}", seed_icon(v, k), boost(k)), cx)))
                .children(treats.iter().map(|r| pill(Hue::Gold, format!("{} {}", recipe_icon(v, s(r)), treat(s(r))), cx)));
            text = text.child(packed);
        }
        framed('m', c.card).mt(px(14.)).px(px(14.)).py(px(10.)).flex().items_center().gap(px(12.)).child(text).children(button)
    }

    /// Toss a spare treasure in to choose the next trip's place, or for luck.
    fn well(&self, v: &Value, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let spares = n(&v["spare_common"]) + n(&v["spare_rare"]);
        let frame = div().mt(px(8.)).border(px(1.5)).border_color(c.line).rounded(px(14.));
        let wish = &v["wish"];
        if !wish.is_null() {
            let what = if wish["kind"] == "luck" {
                "luck: rare finds more likely".to_owned()
            } else {
                format!("a trip to {}", find(&v["places"], "key", s(&wish["treasure"])).map_or("somewhere special", |p| s(&p["name"])))
            };
            return frame
                .bg(c.tint)
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                .py(px(7.))
                .child(div().flex_1().min_w_0().text_size(px(13.)).line_height(px(19.5)).child(format!("Mochi wished for {what}. It comes true on the next trip.")))
                .child(Push::new("unwish", "Take it back", SMALL).go(cx, |s, cx| s.run("adventure_wish", json!({ "wish": null }), cx)));
        }
        let open = self.well_open;
        let extras = if spares > 0 { format!("· {spares} extra treasure{} to wish with", plural(spares)) } else { "· no extras yet".into() };
        let head = div()
            .id("well")
            .role(Role::Button)
            .aria_label("Wishing well")
            .aria_expanded(open)
            .tab_index(0).focus_visible(ring(cx))
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(4.))
            .px(px(12.))
            .py(px(7.))
            .text_size(px(13.))
            .line_height(px(21.))
            .child(strong("Wishing well"))
            .child(meta(extras, cx).flex_1())
            .child(div().text_color(c.muted).text_size(px(10.)).child(if open { "▴" } else { "▾" }))
            .on_click(cx.listener(|s, _, _, cx| {
                s.well_open = !s.well_open;
                cx.notify();
            }));
        let mut well = frame.border_dashed().bg(c.card).child(head);
        if open {
            let total = all(&v["finds"]).iter().map(|f| n(&f["count"])).sum();
            const WISH: Size = (12., 9., 24.);
            let mut wishes = pills().child(Push::new("wish-luck", "Luck", WISH).off(spares == 0).go(cx, |s, cx| s.run("adventure_wish", json!({ "wish": { "kind": "luck" } }), cx)));
            for p in all(&v["places"]).iter().filter(|p| p["unlocked"] == true) {
                let key = s(&p["key"]).to_owned();
                let words = format!("{} {}", place_icon(v, p), capital(s(&p["name"]).trim_start_matches("the ")));
                wishes = wishes.child(Push::new(format!("wish-{key}"), words, WISH).off(spares == 0).go(cx, move |s, cx| s.run("adventure_wish", json!({ "wish": { "kind": "place", "treasure": key } }), cx)));
            }
            well = well.child(
                div().pl(px(36.)).pr(px(12.)).pb(px(10.)).child(meta(format!("Toss in an extra treasure to wish for the next trip. {}", spare_line(total, spares)), cx)).child(wishes),
            );
        }
        well
    }

    fn tabs(&self, v: &Value, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let everyday: Vec<_> = all(&v["finds"]).iter().filter(|f| f["when"]["kind"] == "always").collect();
        let count = |list: &Value, yes: &dyn Fn(&Value) -> bool| format!("{}/{}", all(list).iter().filter(|x| yes(x)).count(), all(list).len());
        let can_give = all(&v["travellers"]["roster"]).iter().any(|t| !t["ask"].is_null() && n(&t["ask"]["spare"]) >= n(&t["ask"]["count"]));
        let counts: [String; 8] = [
            all(&v["journal"]).len().to_string(),
            format!("{}/{}", everyday.iter().filter(|f| n(&f["count"]) > 0).count(), everyday.len()),
            count(&v["critters"], &|c| c["friend"] == true),
            format!("{}/{}", all(&v["owned"]).len(), n(&v["items_total"])),
            all(&v["garden"]).len().to_string(),
            count(&v["home"]["furniture"], &|f| f["owned"] == true),
            count(&v["recipes"], &|r| r["known"] == true),
            if v["shop"]["here"] == true { "here!".into() } else { format!("in {}d", n(&v["shop"]["back_in"])) },
        ];
        let mut bar = div().id("tabs").role(Role::TabList).occlude().flex().gap(px(3.)).pt(px(10.)).px(px(22.)).h(px(74.)).bg(linear_gradient(180., linear_color_stop(c.bg, 0.85), linear_color_stop(c.bg.opacity(0.), 1.)));
        for ((id, picture, label), count) in TABS.into_iter().zip(counts) {
            let on = self.tab == id;
            let tab = div()
                .id(id)
                .role(Role::Tab)
                .aria_label(label)
                .aria_selected(on)
                .tab_index(0).focus_visible(ring(cx))
                .tooltip(tip(format!("{label} · {count}")))
                .relative()
                .top(px(if on { 0. } else { 5. }))
                .when(!on, |t| t.hover(|t| t.top(px(2.))))
                .flex_basis(px(0.))
                .flex_grow(if on { 2.2 } else { 1. })
                .min_w_0()
                .h(px(68.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .border(px(2.2))
                .border_b(px(0.))
                .border_color(c.ink)
                .rounded_t(px(11.))
                .bg(if on { c.card } else { c.sponge })
                .cursor_pointer()
                .child(icon(picture, 17., cx))
                .when(on, |t| t.child(div().mt(px(3.)).text_size(px(12.)).line_height(px(14.4)).font_weight(FontWeight::SEMIBOLD).child(label)))
                .child(div().mt(px(if on { 0. } else { 6. })).text_size(px(10.)).line_height(px(14.)).whitespace_nowrap().child(count))
                .when(id == "friends" && can_give, |t| t.child(dot("A traveller asked for something you can give", cx)))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.tab = id;
                    cx.notify();
                }));
            bar = bar.child(tab);
        }
        div().child(bar)
    }
}

/// Something's ready here.
fn dot(why: &'static str, cx: &App) -> impl IntoElement + use<> {
    div().id("dot").absolute().top(px(3.)).right(px(5.)).size(px(7.)).rounded_full().bg(hue(Hue::Leaf, cx)).tooltip(tip(why))
}

/// A faint dot grid, like a bullet journal.
fn paper() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |b: Bounds<Pixels>, (), window, _| {
            let (w, h) = (f32::from(b.size.width) as i32, f32::from(b.size.height) as i32);
            for (x, y) in (0..=w / 16).flat_map(|x| (0..=h / 16).map(move |y| (x, y))) {
                let at = b.origin + point(px(x as f32 * 16. + 7.), px(y as f32 * 16. + 7.));
                window.paint_quad(fill(Bounds::new(at, size(px(2.), px(2.))), rgba(0x967d5a29)).corner_radii(px(1.)));
            }
        },
    )
    .absolute()
    .size_full()
}

impl Render for Journal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *colours(cx);
        let page = div()
            .size_full()
            .relative()
            .bg(c.bg)
            .font_family(FONT)
            .font_weight(FontWeight::NORMAL)
            .text_size(px(14.))
            .line_height(px(21.))
            .text_color(c.text)
            .child(paper());
        let v = self.view.clone();
        if v.is_null() {
            return page.child(div().relative().px(px(22.)).py(px(16.)).child("Loading…"));
        }
        let still = reduced_motion(cx);
        let away = !v["trip"].is_null();
        if away != self.away {
            self.away = away;
            self.portrait.show(Scene::new(art(if away { "portrait/away" } else { "portrait/plain" }), sheet(still), &[], Vars::new()));
        }
        let moves = self.portrait.moving() || (self.tab == "home" && self.room.moving());
        self.clock.set(if moves { 10 } else { u32::from(away) }, cx);

        let wide = f32::from(window.viewport_size().width) - 44. - 28.;
        let inside = match self.tab {
            "finds" => self.finds(&v, wide, cx),
            "friends" => self.friends(&v, cx),
            "gear" => self.gear(&v, cx),
            "garden" => self.garden(&v, cx),
            "home" => self.home(&v, wide, still, cx),
            "kitchen" => self.kitchen(&v, cx),
            "shop" => self.shop(&v, cx),
            _ => self.stories(&v, cx),
        };
        // The tabs stay at the top once they've been scrolled there.
        let (at, scroll) = (self.tabs_at.clone(), self.scroll.clone());
        let place = canvas(
            move |b, window, _| {
                let y = f32::from(b.origin.y - scroll.bounds().origin.y - scroll.offset().y);
                if (y - at.replace(y)).abs() > 0.5 {
                    window.refresh();
                }
            },
            |_, (), _, _| {},
        );
        let top = self.tabs_at.get().max(-f32::from(self.scroll.offset().y));
        let sheet = div()
            .relative()
            .px(px(22.))
            .py(px(16.))
            .child(self.cover(&v, cx))
            .child(self.trip(&v, cx))
            .child(self.well(&v, cx))
            .children(self.error.clone().map(|e| div().my(px(14.)).text_color(c.bad).child(e)))
            .child(div().mt(px(16.)).h(px(74.)).child(place.size_full()))
            .child(div().relative().min_h(px(200.)).px(px(14.)).pt(px(6.)).pb(px(16.)).child(Skin::piped('m', c.card).layer()).child(div().relative().child(inside)))
            .child(self.tabs(&v, cx).absolute().left_0().w_full().top(px(top)));
        page.child(div().id("journal").relative().size_full().overflow_y_scroll().track_scroll(&self.scroll).child(sheet))
    }
}

type Id = SharedString;
