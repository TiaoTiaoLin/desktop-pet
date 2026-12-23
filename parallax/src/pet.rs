//! Mochi itself: `Pet.tsx` and `turn.ts`, part for part. The small drawings
//! (faces, hats, toys) are the web app's own, from `assets/art.json`.
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::LazyLock;
use std::time::Instant;

use serde_json::Value;

pub static ART: LazyLock<HashMap<String, String>> = LazyLock::new(|| serde_json::from_str(include_str!("../assets/art.json")).expect("the drawings"));

pub fn art(name: &str) -> &'static str {
    ART.get(name).map_or("", String::as_str)
}

/// How far round Mochi stands when it faces a side.
const REST: f32 = -11.;
const TURN_MS: f32 = 360.;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Turn {
    /// Where the face points, in degrees: 0 is straight at you.
    pub yaw: f32,
    /// The leaf turns too, but has further to go: it points sideways.
    pub leaf: f32,
}

pub const RESTING: Turn = Turn { yaw: REST, leaf: 0. };

fn ease(k: f32) -> f32 {
    if k < 0.5 { 2. * k * k } else { 1. - (2. - 2. * k).powi(2) / 2. }
}

/// The turn `ms` into a pose that turns by itself.
fn pose_turn(anim: &str, ms: f32) -> Option<Turn> {
    let pi = std::f32::consts::PI;
    let side = |yaw: f32| Some(Turn { yaw: REST + yaw, leaf: yaw });
    match anim {
        // Twice round, quick in the middle.
        "spin" => side(-720. * ease((ms / 1700.).min(1.))),
        // Over one shoulder, then the other.
        "look_around" => {
            let k = ms / 3200.;
            side(if k < 0.4 {
                -46. * (k / 0.4 * pi).sin()
            } else if k < 0.92 {
                52. * ((k - 0.4) / 0.52 * pi).sin()
            } else {
                0.
            })
        }
        "dance" => side(26. * (ms / 1000. * pi).sin()),
        _ => None,
    }
}

/// Follows Mochi round as it changes sides and poses.
pub struct Turning {
    anim: String,
    facing: f32,
    flipped: bool,
    began: Instant,
}

impl Turning {
    pub fn new() -> Self {
        Self { anim: String::new(), facing: -1., flipped: false, began: Instant::now() }
    }

    /// Where it is now, and whether it's still turning.
    pub fn at(&mut self, anim: &str, facing: f32, still: bool) -> (Turn, bool) {
        if anim != self.anim || facing != self.facing {
            self.flipped = facing != self.facing;
            self.anim = anim.into();
            self.facing = facing;
            self.began = Instant::now();
        }
        if still {
            return (RESTING, false);
        }
        let ms = self.began.elapsed().as_secs_f32() * 1000.;
        let posed = pose_turn(anim, ms);
        let left = if self.flipped { 1. - ease((ms / TURN_MS).min(1.)) } else { 0. };
        let base = posed.unwrap_or(RESTING);
        (Turn { yaw: base.yaw - 2. * REST * left, leaf: base.leaf + 180. * left }, posed.is_some() || left > 0.)
    }
}

fn sin(d: f32) -> f32 {
    d.to_radians().sin()
}
fn cos(d: f32) -> f32 {
    d.to_radians().cos()
}

/// Where everything on Mochi goes at an angle, in its drawing's units.
struct Body {
    face: String,
    mouth: String,
    belly: String,
    front: bool,
    edge: bool,
    ears: [f32; 2],
    arms: [(f32, bool); 2],
    feet: [f32; 2],
    tail: (f32, bool),
    leaf: f32,
}

fn body_at(Turn { yaw, leaf }: Turn) -> Body {
    // A patch drawn centred on `from`, moved round a ball of radius `r`.
    let patch = |from: f32, r: f32| format!("translate({:.2} 0) scale({:.3} 1) translate({} 0)", 60. + r * sin(yaw), cos(yaw).max(0.), -from);
    let arm = |at: f32| (60. + 45. * sin(yaw + at), cos(yaw + at) > -0.35);
    Body {
        face: patch(55., 44.),
        mouth: format!("translate({:.2} 0)", 5. + 44. * sin(yaw)),
        belly: patch(58., 41.),
        front: cos(yaw) > 0.02,
        edge: sin(yaw).abs() > 0.4,
        ears: [60. - 25. * cos(yaw), 60. + 25. * cos(yaw)],
        arms: [arm(-90.), arm(90.)],
        feet: [60. - 21. * cos(yaw) + 9. * sin(yaw), 60. + 21. * cos(yaw) + 9. * sin(yaw)],
        tail: (60. - 49. * sin(yaw), cos(yaw) < 0.),
        leaf: cos(leaf),
    }
}

/// Everything that decides how Mochi looks, as `Pet`'s props.
#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub anim: String,
    pub facing: f32,
    pub feel: String,
    pub tired: bool,
    pub gaze: (f32, f32),
    pub outfit: Option<String>,
    pub weapon: Option<String>,
    pub hat: Option<String>,
    pub item: Option<String>,
    pub held: Option<String>,
    pub badge: bool,
    pub listening: bool,
    pub heard: bool,
    pub word: Option<(String, String)>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            anim: "fall".into(),
            facing: -1.,
            feel: "content".into(),
            tired: false,
            gaze: (0., 0.),
            outfit: None,
            weapon: None,
            hat: None,
            item: None,
            held: None,
            badge: false,
            listening: false,
            heard: false,
            word: None,
        }
    }
}

impl Look {
    /// Takes in a `pet-state` event.
    pub fn state(&mut self, v: &Value) {
        let s = |k: &str| v[k].as_str().map(String::from);
        self.anim = s("anim").unwrap_or_else(|| "idle".into());
        self.facing = v["facing"].as_f64().unwrap_or(-1.) as f32;
        self.feel = s("feel").unwrap_or_else(|| "content".into());
        self.tired = v["tired"].as_bool().unwrap_or(false);
        self.held = s("held");
        self.item = s("item");
    }

    fn playing(&self) -> Option<&str> {
        self.item.as_deref().filter(|_| matches!(self.anim.as_str(), "gear_play" | "charm_play" | "hat_play"))
    }

    /// The classes on the element round the drawing.
    pub fn classes(&self) -> String {
        if self.anim == "away" {
            return "pet anim-away".into();
        }
        let mut c = format!("pet anim-{} feel-{}", self.anim, self.feel);
        if let Some(p) = self.playing() {
            let kind = match self.anim.as_str() {
                "gear_play" => 'w',
                "hat_play" => 'h',
                _ => 'c',
            };
            let _ = write!(c, " {kind}-{p}");
        }
        for (on, name) in [(self.tired, " tired"), (self.listening, " listening"), (self.heard, " heard")] {
            if on {
                c.push_str(name);
            }
        }
        c
    }

    pub fn vars(&self) -> super::art::Vars {
        [("--facing", self.facing), ("--gx", -self.gaze.0 / 10. * self.facing * 3.), ("--gy", self.gaze.1 / 10. * 2.)]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_string()))
            .collect()
    }

    /// Which eyes and mouth to borrow for a moment.
    fn face(&self) -> (&str, &str) {
        if self.anim == "bug" {
            return ("peek", "peek");
        }
        let kind = match self.anim.as_str() {
            "gear_play" => 0,
            "hat_play" => 1,
            "charm_play" => 2,
            a => return (a, a),
        };
        self.item.as_deref().map(|i| art(&format!("face/{i}"))).and_then(|f| f.split(',').nth(kind)).and_then(|f| f.split_once(' ')).unwrap_or(("happy", "happy"))
    }

    /// The drawing, turned this far.
    pub fn markup(&self, turn: Turn) -> String {
        let anim = self.anim.as_str();
        if anim == "away" {
            return art("part/Signpost").into();
        }
        let at = body_at(turn);
        let is = |v: &Option<String>, k: &str| v.as_deref() == Some(k);
        let warm = is(&self.outfit, "cold") || is(&self.outfit, "snow");
        let trail = matches!(anim, "depart" | "return" | "trek");
        let playing = self.playing();
        let gear_hat = if trail { self.hat.as_deref() } else { playing.filter(|_| anim == "hat_play") };
        let shut = matches!(anim, "sleep" | "yawn" | "dizzy" | "shake" | "melt");
        let held = |x: f32, y: f32, scale: f32, seed: bool, or: &str| {
            let kind = self.held.as_deref().unwrap_or(or);
            // Exported at (0, 0): put where it's held.
            format!(r#"<g transform="translate({x} {y}) scale({scale})">{}</g>"#, art(&format!("held/{kind}{}", if seed { "/seed" } else { "" })))
        };
        let mut o = String::with_capacity(8000);
        macro_rules! put { ($($t:tt)*) => { let _ = write!(o, $($t)*); } }
        put!(r#"<svg class="pet-svg"><clipPath id="mochi-body"><path d="{BODY}"/></clipPath><ellipse class="shadow" cx="60" cy="97" rx="44" ry="4"/><g class="facing">"#);
        o.push_str(match anim {
            "snowman" => r#"<g class="snowman"><circle cx="138" cy="86" r="10"/><circle cx="138" cy="70" r="7"/><circle class="coal" cx="135.5" cy="68.5" r="1.1"/><circle class="coal" cx="140.5" cy="68.5" r="1.1"/><path class="carrot" d="M138 71 L 131 72.5 L 138 73 Z"/></g>"#,
            "fan" => r#"<g class="fan"><path d="M6 54 L -8 32 A 26 26 0 0 1 20 32 Z"/><path class="folds" d="M6 54 L -2 30 M 6 54 L 6 28 M 6 54 L 14 30"/></g>"#,
            "shiver" => r#"<g class="breath"><circle cx="46" cy="58" r="3"/><circle cx="46" cy="58" r="2.4"/></g>"#,
            "butterfly" => r#"<g class="butterfly"><g class="wings"><path d="M0 0 C -6 -7, -10 -1, -1 2 Z"/><path d="M0 0 C 6 -7, 10 -1, 1 2 Z"/></g><path class="body" d="M0 -2 L 0 3"/></g>"#,
            _ => "",
        });
        o.push_str(r#"<g class="body-group">"#);
        o.push_str(match anim {
            "float" => art("part/Parachute"),
            "hula" => art("part/HoopBack"),
            _ => "",
        });
        put!(r#"<g transform="translate(58 0) scale({:.3} 1) translate(-58 0)"><g class="sprout"><path class="stem" d="M58 20 Q 57 12 52 7"/><path class="leaf" d="M52 8 C 44 2, 36 6, 36 10 C 42 14, 50 13, 52 8 Z"/><path class="leaf-vein" d="M49 8.5 Q 44 7.5 40 9"/></g></g>"#, at.leaf);
        let tail = |o: &mut String| {
            let x = at.tail.0;
            let _ = write!(o, r#"<g><circle class="skin" cx="{x:.2}" cy="81" r="7"/>{}</g>"#, gloss(&format!("M{:.2} 79.5 q 0.8 -2 2.5 -2.6", x - 3.5), 1.6, 0.45));
        };
        let arm = |o: &mut String, i: usize| {
            let (side, cx) = [("l", 15.), ("r", 105.)][i];
            let _ = write!(o, r#"<g transform="translate({:.2} 0)"><ellipse class="skin arm arm-{side}" cx="{cx}" cy="64" rx="7" ry="11"/></g>"#, at.arms[i].0 - cx);
        };
        if !at.tail.1 {
            tail(&mut o);
        }
        for i in 0..2 {
            if !at.arms[i].1 {
                arm(&mut o, i);
            }
        }
        for (x, home, side) in [(at.ears[0], 35., "left"), (at.ears[1], 85., "right")] {
            put!(r#"<g transform="translate({:.2} 0)"><circle class="skin ear ear-{side}" cx="{home}" cy="28" r="8"/></g>"#, x - home);
        }
        for (x, home, class) in [(at.feet[0], 38., "foot"), (at.feet[1], 80., "foot foot-r")] {
            put!(r#"<g transform="translate({:.2} 0)"><ellipse class="{class}" cx="{home}" cy="94" rx="12" ry="5"/></g>"#, x - home);
        }
        put!(r#"<path class="skin" d="{BODY}"/>"#);
        if at.front {
            put!(r#"<g clip-path="url(#mochi-body)"><ellipse class="belly" cx="58" cy="72" rx="34" ry="20" transform="{}"/></g>"#, at.belly);
        }
        put!(
            r##"<g{}><path d="M101 47 C 111 66, 112 84, 94 91 C 80 96, 42 97, 26 91 C 58 92, 98 86, 101 47 Z" fill="#3b2f4a" fill-opacity="0.12" stroke="none"/>{}</g>"##,
            if self.facing > 0. { r#" transform="matrix(-1 0 0 1 120 0)""# } else { "" },
            gloss("M27 47 Q 32 36 41 29.5", 3.2, 0.38)
        );
        if at.tail.1 {
            tail(&mut o);
        }
        if warm {
            o.push_str(r#"<g class="scarf"><path d="M82 70 L 86 89 L 95 86 L 89 68 Z"/><path d="M17 63 Q 60 74 103 63 L 103 71 Q 60 82 17 71 Z"/><path class="scarf-stripe" d="M86 77 L 93 75 M 88 83 L 94 81"/></g>"#);
        }
        if self.badge {
            o.push_str(r#"<g class="badge" transform="translate(36 78)"><path class="ribbon" d="M-3 -2 L -5 6 L -1 4 L 1 6 Z M 3 -2 L 5 6 L 1 4 L -1 6 Z"/><circle class="medal" r="4.6"/><path class="medal-star" d="M0.00 -3.20 L 0.82 -1.13 L 3.04 -0.99 L 1.33 0.43 L 1.88 2.59 L 0.00 1.40 L -1.88 2.59 L -1.33 0.43 L -3.04 -0.99 L -0.82 -1.13 Z"/></g>"#);
        }
        if let Some(w) = self.weapon.as_deref().filter(|_| trail) {
            put!(r#"<g class="held-weapon" transform="translate(13 66) rotate(-18)">{}</g>"#, art(&format!("weapon/{w}")));
        }
        if anim == "read" {
            o.push_str(art("part/Book"));
        }
        for i in 0..2 {
            if at.arms[i].1 {
                arm(&mut o, i);
            }
        }
        if at.front {
            let (eyes, mouth) = self.face();
            put!(
                r#"<g{}><g transform="{}"><g class="eyes">{}</g><ellipse class="blush" cx="32" cy="54" rx="6" ry="3"/><ellipse class="blush" cx="78" cy="54" rx="6" ry="3"/>{}</g></g>"#,
                if at.edge { r#" clip-path="url(#mochi-body)""# } else { "" },
                at.face,
                art(&format!("eyes/{eyes}")),
                art(&format!("mouth/{mouth}/{}", self.feel)),
            );
        }
        if let Some(p) = playing.filter(|_| anim != "hat_play") {
            o.push_str(art(&format!("{anim}/{p}")));
        }
        match anim {
            "catch_snow" => {
                put!(r#"<ellipse class="tongue" cx="55" cy="61" rx="2.6" ry="2.2" transform="{}"/>"#, at.mouth);
            }
            "carry" => o.push_str(&held(10., 50., 0.9, self.held.as_deref().is_some_and(|h| h != "strawberry"), "strawberry")),
            "eat" => {
                put!(r#"<g transform="{}"><g class="munch">{}</g></g>"#, at.mouth, held(55., 62., if is(&self.held, "pumpkin") { 1. } else { 0.8 }, false, "strawberry"));
            }
            "cake" => o.push_str(art("part/CakeSlice")),
            "bubblegum" => {
                put!(r#"<g transform="{}">{}</g>"#, at.mouth, art("part/Bubblegum"));
            }
            "hula" => o.push_str(art("part/Hoop")),
            "tea" => o.push_str(art("part/Teacup")),
            "stash" => {
                put!(r#"<g class="stash">{}</g>"#, held(60., 6., 0.9, false, "mint"));
            }
            _ => {}
        }
        if warm && gear_hat.is_none() {
            o.push_str(r#"<g class="beanie"><path class="knit" d="M33 33 C 36 8, 84 8, 87 33 Z"/><path class="band" d="M31 33 Q 60 26 89 33 L 88 39 Q 60 32 32 39 Z"/><circle class="pompom" cx="70" cy="12" r="5"/></g>"#);
        }
        if is(&self.outfit, "rain") && gear_hat.is_none() {
            o.push_str(r#"<g class="souwester"><path d="M38 31 C 40 12, 80 12, 82 31 Z"/><path d="M24 33 Q 60 24 96 33 Q 98 39 90 38 Q 60 30 30 38 Q 22 39 24 33 Z"/></g>"#);
        }
        if is(&self.outfit, "hot") {
            if !shut && at.front {
                put!(r#"<g class="shades" transform="{}"><path d="M33 40 H 49 V 45 Q 49 50 44 50 H 38 Q 33 50 33 45 Z"/><path d="M61 40 H 77 V 45 Q 77 50 72 50 H 66 Q 61 50 61 45 Z"/><path class="bridge" d="M49 42 Q 55 39 61 42"/><path class="glint" d="M36 43 L 39 41 M 64 43 L 67 41"/></g>"#, at.face);
            }
            o.push_str(r#"<path class="sweat" d="M92 30 Q 95 36 92 38 Q 89 36 92 30 Z"/>"#);
        }
        if let Some(h) = gear_hat {
            put!(r#"<g class="gear-hat">{}</g>"#, art(&format!("hat/{h}")));
        }
        if let Some(p) = playing.filter(|_| anim == "hat_play") {
            o.push_str(art(&format!("hat_play/{p}")));
        }
        o.push_str("</g>");
        match anim {
            "sneeze" => {
                o.push_str(r#"<g class="puff">"#);
                for (dx, dy) in [(-22, -4), (-26, 6), (-16, 10)] {
                    put!(r#"<circle cx="40" cy="62" r="4" style="--dx:{dx}px;--dy:{dy}px"/>"#);
                }
                o.push_str("</g>");
            }
            "zoomies" => o.push_str(r#"<g class="speed"><path d="M116 46 H 134"/><path d="M120 64 H 142"/><path d="M116 82 H 132"/></g>"#),
            "juggle" => o.push_str(art("part/Juggling")),
            "plane" => o.push_str(art("part/PaperPlane")),
            "bug" => o.push_str(art("part/Ladybug")),
            "cook" => {
                put!(
                    r#"<g class="cooking"><g class="steam"><path d="M34 74 q -3 -5 0 -9 q 3 -4 0 -8"/><path d="M42 72 q -3 -5 0 -9 q 3 -4 0 -8"/><path d="M50 74 q -3 -5 0 -9 q 3 -4 0 -8"/></g><g class="stir"><g transform="translate(27 58) rotate(144)">{}</g></g><ellipse class="pot" cx="42" cy="89" rx="16" ry="9"/><ellipse class="pot-rim" cx="42" cy="81" rx="16" ry="3.5"/><ellipse class="soup" cx="42" cy="81" rx="13" ry="2.2"/></g>"#,
                    art("weapon/wooden_spoon")
                );
            }
            _ => {}
        }
        o.push_str("</g>");
        match anim {
            "eat" => o.push_str(r#"<text class="nom" x="78" y="40">nom</text>"#),
            "dig" => o.push_str(r#"<g class="dirt"><circle cx="30" cy="92" r="2.4"/><circle cx="24" cy="90" r="2"/><circle cx="36" cy="93" r="1.8"/></g>"#),
            "dance" => o.push_str(r#"<g class="notes"><text x="96" y="26">♪</text><text x="14" y="20">♫</text><text x="104" y="6">♪</text></g>"#),
            "sleep" => o.push_str(r#"<g class="zzz"><text x="86" y="22">z</text><text x="98" y="12">Z</text></g>"#),
            "dizzy" => o.push_str(r#"<g class="stars"><text x="34" y="20">✦</text><text x="78" y="20">✦</text><text x="56" y="8">✦</text></g>"#),
            "return" => o.push_str(r#"<g class="sparkles"><text x="18" y="22">✦</text><text x="96" y="30">✦</text><text x="64" y="6">✦</text></g>"#),
            "wave" => o.push_str(r#"<text class="hello" x="92" y="20">!</text>"#),
            "loved" => {
                o.push_str(r#"<g class="hearts">"#);
                for (x, y) in [(30., 22.), (88., 18.), (60., 8.)] {
                    put!(r#"<path class="heart" d="{}"/>"#, heart(x, y));
                }
                o.push_str("</g>");
            }
            "shake" => {
                o.push_str(r#"<g class="flung">"#);
                for (x, y, dx, dy) in [(8, 40, -14, -8), (112, 40, 14, -8), (4, 70, -16, 2), (116, 70, 16, 2), (30, 20, -8, -14), (90, 20, 8, -14)] {
                    put!(r#"<circle cx="{x}" cy="{y}" r="2" style="--dx:{dx}px;--dy:{dy}px"/>"#);
                }
                o.push_str("</g>");
            }
            _ => {}
        }
        if matches!(anim, "splash" | "melt") {
            o.push_str(r#"<ellipse class="puddle" cx="60" cy="96" rx="44" ry="5"/>"#);
        }
        if anim == "splash" {
            o.push_str(r#"<g class="splash">"#);
            for d in [-1., -0.4, 0.4, 1.] {
                put!(r#"<circle cx="{}" cy="94" r="2.4" style="--dx:{}px"/>"#, 60. + d * 30., d * 14.);
            }
            o.push_str("</g>");
        }
        if is(&self.outfit, "rain") {
            o.push_str(r#"<g class="raindrops">"#);
            for (i, x) in [8, 30, 52, 74, 96, 114].into_iter().enumerate() {
                put!(r#"<path d="M{x} -8 l -2 7" style="animation-delay:{:.2}s"/>"#, (i as f32 * 0.37) % 1.1);
            }
            o.push_str("</g>");
        }
        if is(&self.outfit, "snow") {
            o.push_str(r#"<g class="snowflakes">"#);
            for (i, x) in [10, 34, 58, 82, 106].into_iter().enumerate() {
                put!(r#"<circle cx="{x}" cy="-6" r="2.2" style="animation-delay:{:.2}s"/>"#, (i as f32 * 0.9) % 3.5);
            }
            o.push_str("</g>");
        }
        if let Some(word) = &self.word {
            match anim {
                "hold_word" => o.push_str(&held_word(word, true)),
                "tuck_word" => {
                    put!(
                        r#"<g class="tuck"><g class="tuck-card">{}</g><g class="tuck-bookmark"><path d="M54 30 H 66 V 48 L 60 43 L 54 48 Z"/></g><g class="sparkles tuck-sparkles"><text x="40" y="26">✦</text><text x="76" y="22">✦</text></g></g>"#,
                        held_word(word, false)
                    );
                }
                _ => {}
            }
        }
        o.push_str("</svg>");
        o
    }
}

/// Mochi's outline, the same from every side.
const BODY: &str = "M60 18 C 90 18, 108 50, 108 72 C 108 90, 90 96, 60 96 C 30 96, 12 90, 12 72 C 12 50, 30 18, 60 18 Z";

fn gloss(d: &str, w: f32, o: f32) -> String {
    format!(r##"<path d="{d}" fill="none" stroke="#fff" stroke-opacity="{o}" stroke-width="{w}" stroke-linecap="round"/>"##)
}

fn heart(x: f32, y: f32) -> String {
    format!("M{x} {} C {} {}, {} {}, {x} {} C {} {}, {} {}, {x} {} Z", y - 2., x - 3., y - 7., x - 9., y - 2., y + 5., x + 9., y - 2., x + 3., y - 7., y - 2.)
}

fn shorten(s: &str, most: usize) -> String {
    if s.chars().count() > most { s.chars().take(most - 1).chain(['…']).collect() } else { s.into() }
}

/// The word card in Mochi's paws.
fn held_word((text, zh): &(String, String), paws: bool) -> String {
    let (text, zh) = (shorten(text, 16), shorten(zh, 8));
    let long = text.chars().count() as f32 * 6.1;
    let w = 40f32.max(14. + long).max(14. + zh.chars().count() as f32 * 7.5).min(98.);
    let x = 60. - w / 2.;
    let esc = super::art::escape;
    // Too long for the card: smaller letters.
    let fit = if long > w - 14. { format!(r#" style="font-size:{:.1}px""#, 10. * (w - 14.) / long) } else { String::new() };
    let mut o = format!(
        r#"<g class="word-card"><g class="card" transform="rotate(-4 60 72)"><rect class="card-paper" x="{x}" y="58" width="{w}" height="{}" rx="4"/><path class="card-ribbon" d="M{} 58 V 66 L {} 63.5 L {} 66 V 58 Z"/><text class="card-word" x="60" y="70.5" text-anchor="middle"{fit}>{}</text>"#,
        if zh.is_empty() { 19 } else { 27 },
        x + w - 12.,
        x + w - 9.,
        x + w - 6.,
        esc(&text)
    );
    if !zh.is_empty() {
        let _ = write!(o, r#"<text class="card-zh" x="60" y="80" text-anchor="middle">{}</text>"#, esc(&zh));
    }
    o.push_str("</g></g>");
    if paws {
        let arm = |(sx, sy): (f32, f32), (px, py): (f32, f32)| {
            let (dx, dy) = (px - sx, py - sy);
            let (cx, cy) = ((sx + px) / 2., (sy + py) / 2.);
            let angle = (-dx).atan2(dy).to_degrees();
            format!(r#"<ellipse class="skin" cx="{cx}" cy="{cy}" rx="6.5" ry="{}" transform="rotate({angle} {cx} {cy})"/><ellipse class="skin" cx="{px}" cy="{py}" rx="6" ry="5.5"/>"#, dx.hypot(dy) / 2. + 3.)
        };
        let _ = write!(o, r#"<g class="hug">{}{}</g>"#, arm((16., 58.), (x + 1., 73.)), arm((104., 58.), (x + w - 1., 70.)));
    }
    o
}
