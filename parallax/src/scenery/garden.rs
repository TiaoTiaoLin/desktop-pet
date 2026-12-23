//! Mochi's garden, a click-through strip along the bottom of the screen: `GardenView.tsx`.
use std::fmt::Write as _;
use std::sync::OnceLock;

use parallax::gpui::{Context, IntoElement, Render, Window, prelude::*};
use serde_json::Value;

use super::{Hears, follow, is_night, size_of};
use crate::art::{Art, FpsClock, Scene, Sheet, Vars, escape, reduced_motion};
use crate::pet::{ART, art};

fn sheet(still: bool) -> &'static Sheet {
    static MOVING: OnceLock<Sheet> = OnceLock::new();
    static STILL: OnceLock<Sheet> = OnceLock::new();
    (if still { &STILL } else { &MOVING }).get_or_init(|| {
        Sheet::read(
            &[
                include_str!("../../../src/Strawberry.css"),
                include_str!("../../../src/Home.css"),
                include_str!("../../../src/Critters.css"),
                include_str!("../../../src/Garden.css"),
            ],
            still,
        )
    })
}

pub struct Garden {
    plants: Value,
    today: Value,
    home: Value,
    cottage: bool,
    size: f32,
    art: Art,
    /// What the drawing was made from.
    drawn: String,
    clock: FpsClock,
}

impl Garden {
    pub fn new(cx: &mut Context<Self>) -> Self {
        follow(
            "garden",
            &["garden", "season", "home", "settings-changed"],
            &[("season", "season_today"), ("home", "home_look"), ("settings-changed", "settings_get")],
            cx,
        );
        Self {
            plants: Value::Null,
            today: Value::Null,
            home: Value::Null,
            cottage: false,
            size: 1.,
            art: Art::new(Scene { items: vec![], endless: false, ends: 0. }),
            drawn: String::new(),
            clock: FpsClock::new(),
        }
    }

    /// The whole strip, `width` of its own units wide.
    fn markup(&self, width: f32, night: bool) -> String {
        let empty = vec![];
        let plants = self.plants.as_array().unwrap_or(&empty);
        // Plants keep their place on the screen at every size.
        let place = |p: &Value| p["x"].as_f64().unwrap_or(0.) as f32 / self.size;
        let season = self.today["season"].as_str().unwrap_or("");
        let holiday = self.today["holiday"].as_str().unwrap_or("");
        let mut xs: Vec<f32> = plants.iter().map(place).collect();
        xs.sort_by(f32::total_cmp);
        let mut out = String::new();
        if self.cottage {
            out += &cottage(&self.home, season, holiday, night);
        }
        if holiday == "christmas" {
            out += &lights(&xs);
        }
        for (i, p) in plants.iter().enumerate() {
            let s = |k: &str| p[k].as_str().unwrap_or("");
            let (kind, stage) = (s("kind"), s("stage"));
            let fruits = if stage == "fruit" { p["fruits"].as_i64().unwrap_or(0).clamp(0, 3) } else { 0 };
            let open = kind == "moonflower" && stage == "fruit" && p["open"] == true;
            let name = format!("plant/{kind}/{stage}/{fruits}/{}/{}", if open { "open" } else { "shut" }, if p["dormant"] == true { "rests" } else { "grows" });
            let _ = write!(out, r#"<g class="p{}" transform="translate({} 60)">{}{}{}</g>"#, p["id"], place(p), art(&name), art(&format!("season/{season}/{}", i % 2)), art(&format!("holiday/{holiday}/{}", i % 12)));
        }
        out += &falling(season, &xs);
        if width > 0. {
            if self.today["snail"] == true {
                let _ = write!(out, r#"<g transform="translate({} 0)">{}</g>"#, shelby_spot(&xs, width), art("shelby"));
            }
            if let Some(id) = self.today["visitor"]["id"].as_str() {
                let friend = match ART.get(&format!("friend/{id}")) {
                    Some(f) => friend_drawn(f),
                    None => art("friend/").replace("ICON", &escape(self.today["visitor"]["icon"].as_str().unwrap_or(""))),
                };
                let _ = write!(out, r#"<g transform="translate({} 0)">{friend}</g>"#, friend_spot(&xs, width, self.cottage));
            }
        }
        out
    }
}

/// The friend's own 100-unit drawing, brought to the 28 it has in the garden.
fn friend_drawn(f: &str) -> String {
    let Some(open) = f.find("<svg") else { return f.into() };
    let Some(end) = f[open..].find('>').map(|i| open + i + 1) else { return f.into() };
    format!(r#"{}<g class="critter-art in-garden" transform="scale(0.28)">{}"#, &f[..open], f[end..].replacen("</svg>", "</g>", 1))
}

/// Mochi's little cottage: its window shows what's in the room, lit by its lamp in the evening.
fn cottage(home: &Value, season: &str, holiday: &str, night: bool) -> String {
    let placed = |k: &str| home["placed"][k].as_str().unwrap_or("");
    let mut bare = art("cottage").to_owned();
    if night {
        let glow = ART.get(&format!("glow/{}", placed("lamp"))).map_or("#ffd27a", String::as_str);
        bare = bare.replacen("class=\"cottage\"", "class=\"cottage night\"", 1).replacen("class=\"c-window\"", &format!("class=\"c-window\" style=\"fill:{glow}\""), 1);
    }
    let more = |k: &str| if k.is_empty() { "" } else { art(&format!("cottage/{k}")) };
    // The season lies on the roof, under the door; the rest goes on top.
    let (roof, boxes) = if season == "summer" { ("", more(season)) } else { (more(season), "") };
    bare = bare.replacen("<path class=\"c-door\"", &format!("{roof}<path class=\"c-door\""), 1);
    bare.replacen("<path class=\"c-step\"", &format!("{}{boxes}{}<path class=\"c-step\"", more(placed("window")), more(holiday)), 1)
}

/// A string of little lights from plant to plant.
fn lights(xs: &[f32]) -> String {
    let y = 36.;
    let Some(first) = xs.first().filter(|_| xs.len() > 1) else { return String::new() };
    let (mut d, mut bulbs, mut k) = (format!("M{first} {y}"), String::new(), 0);
    for w in xs.windows(2) {
        let (a, b) = (w[0], w[1]);
        let _ = write!(d, " Q {} {} {b} {y}", (a + b) / 2., y + 14.);
        for t in [0.2, 0.4, 0.6, 0.8f32] {
            // A point on the sagging curve.
            let x = (1. - t) * (1. - t) * a + 2. * (1. - t) * t * ((a + b) / 2.) + t * t * b;
            let colour = ["#e26d6d", "#f6d65b", "#7fc8e8", "#8fd18a"][k % 4];
            let _ = write!(bulbs, r#"<circle class="bulb" cx="{x}" cy="{}" r="2.4" fill="{colour}" style="animation-delay:{}s"/>"#, y + 2. * (1. - t) * t * 14. + 3., (k % 4) as f32 * 0.4);
            k += 1;
        }
    }
    format!(r#"<g><path class="light-wire" d="{d}"/>{bulbs}</g>"#)
}

/// Snow, leaves or petals drifting down around the plants.
fn falling(season: &str, xs: &[f32]) -> String {
    let what = match season {
        "winter" => r#"<circle class="flake" r="1.6"/>"#,
        "autumn" => r#"<path class="fallen-leaf" d="M0 -2.5 C 2.5 -2.5, 3 1, 0 2.5 C -3 1, -2.5 -2.5, 0 -2.5 Z"/>"#,
        "spring" => r#"<ellipse class="blossom" rx="1.8" ry="1.3"/>"#,
        _ => return String::new(),
    };
    let mut out = format!(r#"<g class="falling falling-{season}">"#);
    for (i, x) in xs.iter().enumerate() {
        for k in 0..2 {
            let left = x - 24. + k as f32 * 22. + (i % 3) as f32 * 5.;
            let delay = -((i as f32 * 1.7 + k as f32 * 2.3) % 7.);
            let _ = write!(out, r#"<g transform="translate({left} 0)"><g class="drift" style="animation-delay:{delay}s;animation-duration:{}s">{what}</g></g>"#, 6 + (i + k) % 3);
        }
    }
    out + "</g>"
}

/// Where Shelby sets up: near the right edge, clear of the plants (its sign stands to its left).
fn shelby_spot(xs: &[f32], width: f32) -> f32 {
    let mut x = width - 60.;
    while x > 90. {
        if xs.iter().all(|p| *p < x - 80. || *p > x + 40.) {
            return x;
        }
        x -= 20.;
    }
    width - 60.
}

/// Where a visiting friend sits: toward the left, between the plants.
fn friend_spot(xs: &[f32], width: f32, cottage: bool) -> f32 {
    let mut x = if cottage { 110. } else { 70. };
    while x < width - 160. {
        if xs.iter().all(|p| (p - x).abs() > 40.) {
            return x;
        }
        x += 10.;
    }
    40.
}

impl Hears for Garden {
    fn hear(&mut self, event: &str, v: &Value) {
        match event {
            "garden" => self.plants = v.clone(),
            "season" => self.today = v.clone(),
            "home" => self.home = v.clone(),
            _ => {
                self.cottage = v["cottage"] == true;
                self.size = size_of(v);
            }
        }
    }
}

impl Render for Garden {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let still = reduced_motion(cx);
        let markup = self.markup(f32::from(window.viewport_size().width) / self.size, is_night());
        if markup != self.drawn {
            let season = format!("garden season-{}", self.today["season"].as_str().unwrap_or("none"));
            self.art.show(Scene::new(&markup, sheet(still), &[&season], Vars::new()));
            self.drawn = markup;
        }
        // Slow, gentle swaying: a few frames a second is plenty, and this
        // window spans the whole screen.
        self.clock.set(if self.art.moving() { 6 } else { 0 }, cx);
        self.art.element((0., 0.), self.size).size_full()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visitors_keep_clear_of_the_plants() {
        assert_eq!(shelby_spot(&[], 1000.), 940.);
        assert_eq!(shelby_spot(&[930.], 1000.), 880.);
        assert_eq!(friend_spot(&[80., 150.], 1000., false), 200.);
        assert_eq!(friend_spot(&[], 1000., true), 110.);
    }

    #[test]
    fn every_plant_is_drawn() {
        for (k, v) in ART.iter().filter(|(k, _)| k.starts_with("plant/")) {
            assert!(v.contains("mound"), "{k}");
        }
        assert!(cottage(&Value::Null, "winter", "christmas", true).contains("c-snowcap"));
    }
}
