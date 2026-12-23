//! The journal's other pages.
use std::time::Duration;

use parallax::gpui::{Context, Div, FontWeight, accesskit::Role, canvas, div, prelude::*, px, rgb, rgba};
use serde_json::{Value, json};

use super::parts::*;
use super::words::*;
use super::{Id, Journal, dot, room};
use crate::art::{Scene, Vars};
use crate::cake::{Skin, Tone, colours, fill, icon, ring, tip};

const SPOTS: [(&str, &str, &str); 7] = [
    ("bed", "bed", "Bed"),
    ("lamp", "lamp", "Lamp"),
    ("rug", "rug", "Rug"),
    ("table", "table", "Table"),
    ("wall", "frame", "Wall"),
    ("window", "window", "Window"),
    ("corner", "plant", "Corner"),
];

/// Room above the first thing on a page.
fn first(d: Div) -> Div {
    d.mt(px(4.))
}

impl Journal {
    pub(super) fn finds(&self, v: &Value, wide: f32, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let (everyday, keepsakes): (Vec<_>, Vec<_>) = all(&v["finds"]).iter().partition(|f| f["when"]["kind"] == "always");
        let common: Vec<_> = everyday.iter().filter(|f| f["rare"] != true).collect();
        let found = |n: usize, of: usize| format!("({n}/{of})");
        let some = |f: &&&Value| n(&f["count"]) > 0;
        let goal = |icon: &str, name: String, note: String, cx: &Context<Self>| row(cx).child(mark(icon)).child(body().child(strong(name)).child(meta(note, cx)));
        let satchel = if v["satchel"] == true { "Earned! A charm with +1 find.".into() } else { format!("Find all {} common treasures {}.", common.len(), found(common.iter().filter(|f| some(f)).count(), common.len())) };
        let badge = if v["badge"] == true { "Earned! Mochi wears it everywhere.".into() } else { format!("Find every treasure {}.", found(everyday.iter().filter(some).count(), everyday.len())) };
        let mut out = div()
            .child(first(goal("🎒", "Explorer's satchel".into(), satchel, cx)))
            .child(goal("🏅", "Explorer's badge".into(), badge, cx))
            .child(h2("Places"))
            .child(hint("Rare treasures and power open new places, for good. Mochi heads there now and then.", cx).mb(px(2.)));
        for p in all(&v["places"]) {
            let (name, good) = (capital(s(&p["name"])), s(&p["good_for"]));
            out = out.child(if p["unlocked"] == true {
                goal(place_icon(v, p), name, good.into(), cx)
            } else if let Some(power) = p["needs_power"].as_i64().filter(|p| *p > 0) {
                goal("🔒", name, format!("Reach power {power} to go there (now {}). {good}", n(&v["power"])), cx).text_color(c.muted)
            } else {
                goal("🔒", "A hidden place".into(), "Find a rare treasure to open it.".into(), cx).text_color(c.muted)
            });
        }
        // As many as fit, 84 wide at least.
        let columns = ((wide + 8.) / 92.).floor().max(1.);
        let side = (wide - (columns - 1.) * 8.) / columns;
        let sticker = |f: &Value, unknown: String, title: Option<&'static str>, cx: &Context<Self>| {
            let has = n(&f["count"]) > 0;
            framed('s', c.card)
                .id(Id::from(format!("find-{}", s(&f["id"]))))
                .when_some(title, |d, t| d.tooltip(tip(t)))
                .w(px(side))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.))
                .px(px(4.))
                .pt(px(10.))
                .pb(px(8.))
                .text_center()
                .when(!has, |d| d.text_color(c.muted))
                .child(emoji(if has { s(&f["icon"]) } else { "?" }, 26.).relative())
                .child(div().relative().w_full().text_size(px(12.)).line_height(px(15.)).child(if has { s(&f["name"]).to_owned() } else { unknown }))
                .when(has, |d| d.child(meta(format!("×{}", n(&f["count"])), cx).relative()))
        };
        let album = || div().flex().flex_wrap().gap(px(8.));
        let mut treasures = album();
        for f in everyday {
            let rare = f["rare"] == true;
            let title = match (n(&f["count"]) > 0, rare) {
                (true, true) => Some("Rare find"),
                (true, false) => None,
                (false, true) => Some("A rare find, not found yet"),
                (false, false) => Some("Not found yet"),
            };
            treasures = treasures.child(sticker(f, if rare { "Something rare".into() } else { "Not found yet".into() }, title, cx));
        }
        let mut kept = album();
        for f in keepsakes {
            kept = kept.child(sticker(f, when(&f["when"]), (n(&f["count"]) == 0).then_some("Not found yet"), cx));
        }
        out.child(h2("Treasures"))
            .child(treasures)
            .child(h2("Keepsakes"))
            .child(hint("Each season has a keepsake Mochi can only find then, and on holidays Mochi brings you one. They're just for keeping: never spent, and not needed for the badge.", cx).mb(px(2.)))
            .child(kept)
    }

    /// Shelby the traveling snail's wares, for extra treasures.
    pub(super) fn shop(&self, v: &Value, cx: &mut Context<Self>) -> Div {
        let shop = &v["shop"];
        let back = n(&shop["back_in"]);
        let news = if shop["here"] == true { "is visiting the garden today! “Slow and steady, friend. Spare treasures for my wares?”".into() } else { format!("is out on the road. Back in about {back} day{}.", plural(back)) };
        let (common, rare) = (n(&v["spare_common"]), n(&v["spare_rare"]));
        let mut out = div()
            .child(
                Self::frosted(cx)
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .mt(px(4.))
                    .mb(px(8.))
                    .px(px(12.))
                    .py(px(10.))
                    .child(emoji("🐌", 30.).relative())
                    .child(body().gap(px(2.)).child(strong("Shelby, the traveling snail")).child(meta(news, cx))),
            )
            .child(hint(format!("Shelby takes extra treasures only: Mochi keeps the first of each kind. Extras now: {common} common, {rare} rare."), cx).mb(px(2.)));
        for w in all(&shop["wares"]) {
            let (id, name) = (s(&w["id"]).to_owned(), s(&w["name"]));
            let gone = w["gone"].as_str();
            let why = no_trade(v, w);
            let mut cost = pills().mt(px(3.)).mb(px(3.)).child(pill(if common >= n(&w["common"]) { Hue::Plain } else { Hue::Short }, format!("{} common", n(&w["common"])), cx));
            if n(&w["rare"]) > 0 {
                cost = cost.child(pill(if rare >= n(&w["rare"]) { Hue::Gold } else { Hue::Short }, format!("{} rare", n(&w["rare"])), cx));
            }
            let trade = Push::new(format!("trade-{id}"), "Trade", LISTED).off(why.is_some()).title(why.unwrap_or_else(|| format!("Trade for the {}", name.to_lowercase())));
            out = out.child(
                row(cx)
                    .when(gone.is_some(), |r| r.opacity(0.6))
                    .child(sign(s(&w["icon"])))
                    .child(body().child(strong(name.to_owned())).child(cost).child(meta(gone.unwrap_or(s(&w["note"])).to_owned(), cx)))
                    .child(trade.go(cx, move |s, cx| s.run("adventure_buy", json!({ "id": id }), cx))),
            );
        }
        out.child(hint("Shelby comes by every few days and stays the whole day. Seeds restock every visit.", cx))
    }

    /// The friends album: who Mochi has met, and clues for the rest.
    pub(super) fn friends(&self, v: &Value, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let mut album = div().grid().grid_cols(2).gap(px(8.));
        for f in all(&v["critters"]) {
            let (name, place) = (s(&f["name"]), s(&f["place"]));
            let (known, seen) = (f["friend"] == true, f["seen"] == true);
            let card = framed('s', c.card).flex().flex_col().items_center().gap(px(2.)).px(px(8.)).pt(px(12.)).pb(px(10.)).text_center();
            let face = || critter(s(&f["id"]), s(&f["icon"]), 46.);
            let words = |head: Div, note: String| div().relative().w_full().flex().flex_col().items_center().child(head).child(meta(note, cx));
            album = album.child(if known {
                let mut head = div().flex().flex_wrap().justify_center().items_center().gap(px(6.)).child(strong(name.to_owned()));
                if f["visiting"] == true {
                    head = head.child(div().px(px(6.)).rounded(px(6.)).bg(mix(c.cherry, 0.16, c.card)).text_color(c.bad).text_size(px(11.)).line_height(px(16.5)).whitespace_nowrap().child("in the garden today"));
                }
                card.child(div().relative().child(face())).child(words(head, format!("Lives in {place}. {}", s(&f["bonus_text"]))))
            } else if seen {
                card.child(div().relative().opacity(0.55).child(face())).child(words(strong(format!("{name} (shy)")), format!("In {place}. {}", s(&f["hint"]))))
            } else {
                let note = if f["place_known"] == true { format!("Someone lives in {place}.") } else { "Someone lives in a hidden place.".into() };
                card.text_color(c.muted).child(emoji("?", 32.).relative()).child(words(strong("Not met yet"), note))
            });
        }
        div()
            .child(self.road(v, cx))
            .child(h2("Critter friends"))
            .child(hint("A critter lives in each place. Bring along what it likes (gear, a snack, a garden helper) and it becomes a friend for good, helping a little on every trip after, and now and then it visits the garden with a little gift. A shy one leaves a hint.", cx).mb(px(2.)))
            .child(album)
    }

    /// Travellers Mochi knows from the road, what they're up to and what they asked for.
    fn road(&self, v: &Value, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let roster = all(&v["travellers"]["roster"]);
        let farewells = all(&v["travellers"]["farewells"]);
        let about = if roster.is_empty() {
            "No travellers yet. Mochi meets them now and then on its trips: wanderers with lives of their own."
        } else {
            "Wanderers Mochi meets on its trips. They help out, sometimes ask for a spare treasure, and one day move on."
        };
        let mut out = div().child(h2("On the road").mt(px(4.)).mb(px(2.))).child(hint(about, cx).mb(px(8.)));
        for t in roster {
            let (id, name, life, news) = (s(&t["id"]).to_owned(), s(&t["name"]), s(&t["life"]), s(&t["news"]));
            let met = n(&t["met"]);
            let mut text = body()
                .child(div().flex().flex_wrap().items_baseline().gap(px(4.)).child(strong(name.to_owned())).child(meta(format!("the {}", s(&t["noun"])), cx).font_weight(FontWeight::SEMIBOLD)))
                .child(meta(format!("{} · met {}", capital(s(&t["personality"])), if met == 1 { "once".into() } else { format!("{met} times") }), cx))
                .child(div().mt(px(3.)).child(life.to_owned()));
            if !news.is_empty() && news != life {
                text = text.child(div().mt(px(2.)).italic().text_color(c.muted).child(news.to_owned()));
            }
            let ask = &t["ask"];
            if !ask.is_null() {
                let words = s(&ask["words"]);
                let short = n(&ask["spare"]) < n(&ask["count"]);
                let title = if short { "Only extras can be given: Mochi keeps the first of each treasure".into() } else { format!("Give {name} {words}") };
                text = text.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .mt(px(6.))
                        .p(px(4.))
                        .pl(px(8.))
                        .rounded(px(8.))
                        .bg(hue(Hue::Gold, cx))
                        .child(div().flex_1().min_w_0().flex().flex_wrap().items_center().children(words_of(&format!("Asked for {} {words}", s(&ask["icon"])))).child(meta(format!("· {} spare", n(&ask["spare"])), cx)))
                        .child(Push::new(format!("give-{id}"), "Give", SMALL).off(short).title(title).go(cx, move |s, cx| s.run("traveller_give", json!({ "id": id }), cx))),
                );
            }
            if t["thanking"] == true {
                text = text.child(div().flex().child(div().mt(px(5.)).px(px(6.)).rounded(px(6.)).bg(hue(Hue::Leaf, cx)).text_color(c.good).text_size(px(11.)).line_height(px(16.5)).child("Will come back to say thank you")));
            }
            out = out.child(row(cx).items_start().child(div().relative().child(critter(s(&t["folk"]), s(&t["icon"]), 44.))).child(text));
        }
        if !farewells.is_empty() {
            let open = self.farewells_open;
            out = out.child(
                div()
                    .id("farewells")
                    .role(Role::Button)
                    .aria_label("Moved on")
                    .aria_expanded(open)
                    .tab_index(0).focus_visible(ring(cx))
                    .cursor_pointer()
                    .flex()
                    .gap(px(5.))
                    .mt(px(4.))
                    .mb(px(6.))
                    .text_size(px(12.5))
                    .text_color(c.muted)
                    .child(div().text_size(px(9.)).child(if open { "▼" } else { "▶" }))
                    .child(format!("Moved on ({})", farewells.len()))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.farewells_open = !s.farewells_open;
                        cx.notify();
                    })),
            );
            if open {
                for f in farewells {
                    let words = div().relative().flex_1().min_w_0().flex().flex_wrap().items_baseline().child(strong(s(&f["name"]).to_owned()).mr(px(4.))).children(words_of(s(&f["line"]))).text_color(c.muted);
                    out = out.child(framed('s', c.card).flex().items_center().gap(px(10.)).mt(px(4.)).px(px(10.)).pt(px(5.)).pb(px(8.)).text_size(px(12.5)).child(div().relative().child(critter(s(&f["folk"]), s(&f["icon"]), 22.))).child(words));
                }
            }
        }
        out
    }

    pub(super) fn gear(&self, v: &Value, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let (max, extra) = (n(&v["max_level"]), n(&v["spare_common"]));
        let slots = [
            ("weapon", "Weapon", "Mochi shows it off when it sets out and comes home."),
            ("charm", "Charm", "Tucked away for luck."),
            ("hat", "Hat", "Lighter than other gear (power 1 to 3). Mochi wears it setting out, coming home, and on the trail in adventure mode."),
        ];
        let mut out = div();
        for (i, (slot, title, about)) in slots.into_iter().enumerate() {
            out = out.child(h2(title).mb(px(2.)).when(i == 0, first)).child(hint(about, cx).mb(px(8.)));
            let mut none = true;
            for item in all(&v["owned"]).iter().filter(|o| o["slot"] == slot) {
                none = false;
                let (id, level) = (s(&item["id"]).to_owned(), n(&item["level"]));
                let on = v[slot] == id.as_str();
                let notes: Vec<_> = [perk(s(&item["perk"])), s(&item["note"])].into_iter().filter(|x| !x.is_empty()).collect();
                let name = div()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .gap(px(4.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(s(&item["name"]).to_owned())
                    .when(level > 0, |d| d.child(div().text_color(c.good).child(format!("+{level}"))))
                    .child(meta(format!("· power {}", n(&item["power"]) + level), cx));
                let mut line = framed('s', if on { c.tint } else { c.card }).flex().items_center().gap(px(10.)).px(px(12.)).pt(px(10.)).pb(px(13.)).mb(px(7.));
                line = line.child(div().relative().flex_none().w(px(28.)).flex().justify_center().child(item_icon(item, 28.))).child(body().child(name).child(meta(notes.join(" · "), cx)));
                if level < max {
                    let cost = n(&v["polish_cost"][level as usize]);
                    let id = id.clone();
                    let polish = Push::new(format!("polish-{id}"), format!("Polish · {cost}"), (12., 9., 24.))
                        .off(extra < cost)
                        .title(format!("Polish to +{} with {cost} extra common treasures (you have {extra})", level + 1));
                    line = line.child(polish.go(cx, move |s, cx| s.run("adventure_polish", json!({ "id": id }), cx)));
                }
                let wear = Push::new(format!("wear-{id}"), if on { "Unequip" } else { "Equip" }, LISTED);
                let wanted = if on { Value::Null } else { id.into() };
                out = out.child(line.child(wear.go(cx, move |s, cx| s.run("adventure_equip", json!({ "slot": slot, "id": wanted }), cx))));
            }
            if none {
                out = out.child(empty("None yet. Mochi might find one out there.", cx));
            }
        }
        let next = &v["odds"]["next_gear"];
        let further = if next.is_null() { String::new() } else { format!(" Reach power {} to find power {} gear too.", n(&next[0]), n(&next[1])) };
        out.child(hint(format!("Finding something again makes it stronger, up to +{max}. So does polishing it with extra common treasures: Mochi keeps the first of each kind for its collection, and only copies after that can be spent. Extra common treasures now: {extra}."), cx))
            .child(hint(format!("Mochi finds gear up to power {} now.{further}", n(&v["odds"]["gear_cap"])), cx))
    }

    pub(super) fn garden(&self, v: &Value, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let name = |k: &str| find(&v["seeds"], "kind", k).map_or(k.to_owned(), |x| s(&x["name"]).to_owned());
        let mut out = div().child(first(h2("Growing")));
        let plants = all(&v["garden"]);
        if plants.is_empty() {
            out = out.child(empty("Nothing planted yet. Give Mochi a strawberry, or bring seeds home from an adventure.", cx));
        }
        for p in plants {
            let (id, kind) = (n(&p["id"]), s(&p["kind"]));
            let asking = self.asking == Some(id);
            let group = Id::from(format!("plant-{id}"));
            let what = format!("Pull up this {}", name(kind).to_lowercase());
            let pull = div()
                .id("pull")
                .role(Role::Button)
                .aria_label(what.clone())
                .tab_index(0).focus_visible(ring(cx))
                .tooltip(tip(if asking { "Click again to pull it up".into() } else { what }))
                .relative()
                .flex_none()
                .cursor_pointer()
                .min_w(px(22.))
                .flex()
                .justify_center()
                .when(!asking, |b| b.opacity(0.).group_hover(group.clone(), |b| b.opacity(1.)).focus(|b| b.opacity(1.)).child(icon("cross", 9., cx)))
                .when(asking, |b| b.px(px(8.)).py(px(2.)).border(px(1.5)).border_color(c.bad).rounded_full().text_color(c.bad).text_size(px(12.)).line_height(px(14.)).child("Pull up?"))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if s.asking.take() == Some(id) {
                        return s.run("garden_pull_up", json!({ "id": id }), cx);
                    }
                    s.asking = Some(id);
                    s.ask_timer = cx.spawn(async move |me, cx| {
                        cx.background_executor().timer(Duration::from_secs(4)).await;
                        let _ = me.update(cx, |s, cx| {
                            s.asking = None;
                            cx.notify();
                        });
                    });
                    cx.notify();
                }));
            out = out.child(
                row(cx)
                    .id(group.clone())
                    .group(group)
                    .child(mark(seed_icon(v, kind)).when(p["dormant"] == true, |m| m.opacity(0.5)))
                    .child(div().relative().flex_1().min_w_0().child(name(kind)))
                    .child(meta(growth(p), cx).relative())
                    .child(pull),
            );
        }
        out = out.child(h2("Seed pouch"));
        let pouch = pouch(v);
        if pouch.is_empty() {
            out = out.child(empty("Empty. Mochi plants seeds from adventures as soon as there's room.", cx));
        } else {
            let mut line = pills();
            for (i, (kind, many)) in pouch.into_iter().enumerate() {
                let next = i == 0;
                let words = div().flex().items_center().gap(px(5.)).child(format!("{} {} ×{many}", seed_icon(v, kind), name(kind))).when(next, |d| d.child(div().text_size(px(10.)).text_color(c.good).child("next")));
                let kind = kind.to_owned();
                line = line.child(
                    pill(Hue::Leaf, words, cx)
                        .border(px(1.5))
                        .border_color(if next { c.good } else { c.good.opacity(0.) })
                        .id(Id::from(format!("seed-{kind}")))
                        .role(Role::Button)
                        .aria_label(name(&kind))
                        .tab_index(0).focus_visible(ring(cx))
                        .tooltip(tip(if next { "Mochi plants this one next" } else { "Plant this one next" }))
                        .when(!next, |b| b.cursor_pointer().hover(|b| b.border_color(c.line)).on_click(cx.listener(move |s, _, _, cx| s.run("garden_plant_next", json!({ "kind": kind }), cx)))),
                );
            }
            out = out.child(line);
        }
        out = out
            .child(hint("Tap a seed to have Mochi plant it next. When the garden is full, Mochi makes room by pulling up a season-only plant resting out of its season, then its oldest strawberry plant, then the oldest of whatever it grows most. Press × on a plant to pull it up yourself.", cx))
            .child(h2("Seeds"));
        for seed in all(&v["seeds"]) {
            let from = match (seed["season"].as_str(), seed["found"] == true, seed["rare"] == true) {
                (Some(season), ..) => format!("· {season} only"),
                (_, true, true) => "· rare find".into(),
                (_, true, false) => "· found on adventures".into(),
                _ => "· spreads on its own".into(),
            };
            let head = div().flex().flex_wrap().items_baseline().gap(px(4.)).font_weight(FontWeight::SEMIBOLD).child(s(&seed["name"]).to_owned()).child(meta(from, cx));
            out = out.child(row(cx).child(sign(s(&seed["icon"]))).child(body().child(head).child(meta(s(&seed["benefit"]).to_owned(), cx))));
        }
        out.child(hint(format!("Mochi packs up to {} things for the next trip. They're used up only by a trip long enough to find something.", n(&v["pack_limit"])), cx))
    }

    pub(super) fn kitchen(&self, v: &Value, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let extra = |id: &str| (find(&v["finds"], "id", id).map_or(0, |f| n(&f["count"])) - 1).max(0);
        let stocked = |k: &str| all(&v["pantry"]).iter().find(|p| p[0] == k).map_or(0, |p| n(&p[1]));
        let mut pantry = pills().mt(px(0.));
        for p in all(&v["pantry"]) {
            pantry = pantry.child(pill(Hue::Leaf, format!("{} {}/{}", seed_icon(v, s(&p[0])), n(&p[1]), n(&p[2])), cx));
        }
        pantry = pantry.child(pill(Hue::Gold, format!("Treats {}/{}", all(&v["treats"]).len(), n(&v["treat_limit"])), cx));
        let mut out = div()
            .child(first(h2("Pantry")))
            .child(pantry)
            .child(hint("When Mochi harvests, it keeps some fruit here for cooking: strawberries unless it's tired, blueberries unless it's feeling low, and a pumpkin if there's room.", cx))
            .child(h2("Recipes"));
        for r in all(&v["recipes"]) {
            if r["known"] != true {
                out = out.child(row(cx).text_color(c.muted).child(mark("🔒")).child(body().child(strong("A recipe Mochi hasn't thought of yet")).child(meta("Find more kinds of treasure to discover it.", cx))));
                continue;
            }
            let (id, name) = (s(&r["recipe"]).to_owned(), s(&r["name"]));
            let mut needs = pills().mt(px(3.)).mb(px(3.));
            for t in all(&r["treasures"]) {
                let (have, want) = (extra(s(&t[0])), n(&t[1]));
                needs = needs.child(pill(if have >= want { Hue::Plain } else { Hue::Short }, format!("{} {have}/{want}", find(&v["finds"], "id", s(&t[0])).map_or("", |f| s(&f["icon"]))), cx));
            }
            for p in all(&r["produce"]) {
                let (have, want) = (stocked(s(&p[0])), n(&p[1]));
                needs = needs.child(pill(if have >= want { Hue::Leaf } else { Hue::Short }, format!("{} {have}/{want}", seed_icon(v, s(&p[0]))), cx));
            }
            let blocked = r["blocked"].as_str();
            let cook = Push::new(format!("cook-{id}"), "Cook", LISTED).off(blocked.is_some()).title(blocked.map_or_else(|| format!("Cook {}", name.to_lowercase()), String::from));
            out = out.child(
                row(cx)
                    .child(sign(s(&r["icon"])))
                    .child(body().child(strong(name.to_owned())).child(needs).child(meta(s(&r["effect"]).to_owned(), cx)))
                    .child(cook.go(cx, move |s, cx| s.run("adventure_cook", json!({ "recipe": id }), cx))),
            );
        }
        out.child(hint("Recipes use extra treasures only: the first of each kind stays in the collection.", cx))
    }

    fn pick(&mut self, spot: &'static str) {
        self.spot = spot;
        self.hovered = None;
    }

    /// Mochi's room: pick a spot (in the room or the row below it), then what goes there.
    pub(super) fn home(&mut self, v: &Value, wide: f32, still: bool, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let home = &v["home"];
        let night = self.night.unwrap_or_else(room::is_night);
        let drawing = room::room(&home["look"], self.season(), night);
        if drawing != self.room_is {
            self.room.show(Scene::new(&drawing, sheet(still), &[if night { "room night" } else { "room" }], Vars::new()));
            self.room_is = drawing;
        }
        let k = wide / 320.;
        let high = 190. * k;
        let mut picture = div().relative().mt(px(6.)).w(px(wide)).h(px(high)).overflow_hidden().child(self.room.element((0., 0.), k).absolute().size_full());
        for (spot, [x, y, w, h]) in room::SPOTS {
            let on = spot == self.spot;
            let edge = rgb(0xd99a6c);
            picture = picture.child(
                div()
                    .id(spot)
                    .role(Role::Button)
                    .aria_label(spot)
                    .absolute()
                    .left(px(x * k))
                    .top(px(y * k))
                    .w(px(w * k))
                    .h(px(h * k))
                    .rounded(px(6. * k))
                    .cursor_pointer()
                    .border(px(1.6 * k))
                    .border_dashed()
                    .border_color(if on { edge.into() } else { rgba(0) })
                    .hover(move |d| d.bg(rgba(0xd99a6c1f)).border_color(edge))
                    .tooltip(tip(spot))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.pick(spot);
                        cx.notify();
                    })),
            );
        }
        // Round corners: the page's colour over the drawing's square ones.
        picture = picture
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, (), window, _| {
                        let (x, y, w, h, r) = (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height), 12.);
                        for (cx, cy, sx, sy) in [(x, y, 1., 1.), (x + w, y, -1., 1.), (x, y + h, 1., -1.), (x + w, y + h, -1., -1.)] {
                            let mut ring = vec![(cx - sx, cy - sy)];
                            ring.extend((0..=8).map(|i| {
                                let a = i as f32 / 8. * std::f32::consts::FRAC_PI_2;
                                (cx + sx * r * (1. - a.sin()), cy + sy * r * (1. - a.cos()))
                            }));
                            fill(window, &[ring], c.card);
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .child(div().absolute().size_full().border(px(1.5)).border_color(rgb(0xd8c9ad)).rounded(px(12.)));

        let furniture = all(&home["furniture"]);
        let ready = |f: &Value| f["owned"] != true && f["how"]["ready"] == true;
        let mut spots = div().flex().gap(px(3.)).mt(px(8.)).mb(px(6.));
        for (id, picture, name) in SPOTS {
            let on = id == self.spot;
            spots = spots.child(
                div()
                    .id(Id::from(format!("spot-{id}")))
                    .role(Role::Button)
                    .aria_label(name)
                    .tab_index(0).focus_visible(ring(cx))
                    .tooltip(tip(name))
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h(px(45.))
                    .pt(px(6.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(3.))
                    .cursor_pointer()
                    .hover(|d| d.top(px(-1.)))
                    .text_color(if on { c.on_sweet } else { c.muted })
                    .child(Skin::piped(if on { 's' } else { 'b' }, if on { c.sweet } else { c.sponge }).layer())
                    .child(div().relative().child(icon(picture, 15., cx)))
                    .child(div().relative().max_w_full().truncate().text_size(px(10.5)).line_height(px(15.)).child(name))
                    .when(furniture.iter().any(|f| f["spot"] == id && ready(f)), |d| d.child(dot("Something's ready to make", cx)))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.pick(id);
                        cx.notify();
                    })),
            );
        }

        let here = find(&home["spots"], "spot", self.spot).cloned().unwrap_or_default();
        let placed = here["placed"].as_str();
        let pieces: Vec<_> = furniture.iter().filter(|f| f["spot"] == self.spot).collect();
        let columns = ((wide + 6.) / 98.).floor().max(1.);
        let side = (wide - (columns - 1.) * 6.) / columns;
        let mut tiles = div().flex().flex_wrap().gap(px(6.));
        let spot = self.spot;
        let tile = |id: &str, picture: &str, name: &str, owned: bool, on: bool, cx: &mut Context<Self>| {
            let wanted = (!id.is_empty()).then(|| id.to_owned());
            let over = wanted.clone();
            framed('s', if on { c.sweet } else { c.card })
                .id(Id::from(format!("tile-{id}")))
                .w(px(side))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.))
                .px(px(4.))
                .pt(px(6.))
                .pb(px(8.))
                .text_center()
                .when(on, |d| d.text_color(c.on_sweet))
                .child(emoji(picture, 22.).relative().when(!owned, |d| d.opacity(0.55)))
                .child(div().relative().text_size(px(12.)).line_height(px(14.4)).child(name.to_owned()))
                .on_hover(cx.listener(move |s, on: &bool, _, cx| {
                    if *on {
                        s.hovered = over.clone();
                        cx.notify();
                    }
                }))
                .when(owned && !on, |d| {
                    d.role(Role::Button).aria_label(name.to_owned()).tab_index(0).focus_visible(ring(cx)).cursor_pointer().on_click(cx.listener(move |s, _, _, cx| s.run("home_place", json!({ "spot": spot, "id": wanted }), cx)))
                })
        };
        let small = |words: String, on: bool| div().relative().text_size(px(11.)).line_height(px(16.5)).text_color(if on { c.on_sweet.opacity(0.75) } else { c.muted }).child(words);
        for f in &pieces {
            let (id, name, owned) = (s(&f["id"]).to_owned(), s(&f["name"]), f["owned"] == true);
            let on = placed == Some(id.as_str());
            let mut t = tile(&id, s(&f["icon"]), name, owned, on, cx);
            if owned && !on {
                t = t.tooltip(tip(format!("Use the {}", name.to_lowercase())));
            }
            let how = &f["how"];
            let needs = all(&how["needs"]);
            let kind = s(&how["kind"]);
            t = if owned {
                t.child(small(if on { "✓ in use".into() } else { "use it".into() }, on))
            } else if kind == "shelby" {
                let rare = n(&how["rare"]);
                t.tooltip(tip(if v["shop"]["here"] == true { "Shelby is here: trade in the Shelby tab" } else { "Trade with Shelby when it visits" }))
                    .child(small("Shelby's".into(), false))
                    .child(small(format!("{} common{}", n(&how["common"]), if rare > 0 { format!(", {rare} rare") } else { String::new() }), false))
            } else if kind == "start" {
                t
            } else if let (true, Some(k)) = (kind == "keepsake", needs.first().filter(|k| n(&k["have"]) == 0)) {
                t.tooltip(tip(format!("Find the {} first", s(&k["name"]).to_lowercase()))).child(small(format!("needs {}", s(&k["icon"])), false).opacity(0.7))
            } else {
                let needs = &needs[usize::from(kind == "keepsake").min(needs.len())..];
                let mut cost = div().relative().flex().flex_wrap().justify_center().gap(px(4.)).text_size(px(11.)).line_height(px(16.5)).text_color(c.muted);
                for (i, x) in needs.iter().enumerate() {
                    let (have, need) = (n(&x["have"]), n(&x["need"]));
                    cost = cost.child(div().id(i).tooltip(tip(s(&x["name"]).to_owned())).child(format!("{}{}/{need}", s(&x["icon"]), have.min(need))));
                }
                t.child(cost).child(Push::new(format!("make-{id}"), "Make", (12., 12., 21.)).off(how["ready"] != true).tone(Tone::Sponge).go(cx, move |s, cx| s.run("home_make", json!({ "id": id }), cx)))
            };
            tiles = tiles.child(t);
        }
        if here["optional"] == true {
            let on = placed.is_none();
            tiles = tiles.child(tile("", "⬜", "Nothing", true, on, cx).child(small(if on { "in use".into() } else { "leave it bare".into() }, on)));
        }
        let by = |id: Option<&str>| pieces.iter().find(|f| Some(s(&f["id"])) == id);
        let shown = by(self.hovered.as_deref()).or_else(|| by(placed));
        let note = shown.map_or("Left bare, for now.".into(), |f| format!("{} {}", s(&f["icon"]), s(&f["note"])));
        div()
            .child(picture)
            .child(spots)
            .child(tiles)
            .child(div().mt(px(8.)).mx(px(2.)).min_h(px(18.)).text_size(px(13.)).text_color(c.muted).child(note))
            .child(hint("Furniture uses extra treasures only. Keepsake pieces just need the keepsake found, and it stays on the shelf.", cx))
    }
}
