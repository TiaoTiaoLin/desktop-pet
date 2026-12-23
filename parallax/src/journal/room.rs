//! Mochi's room and its cottage, put together from the parts of `Home.tsx`.
use chrono::Timelike;
use serde_json::Value;

use super::words::{all, s};
use crate::art::escape;
use crate::pet::art;

/// Evening and night, when the lamp is lit.
pub fn is_night() -> bool {
    let h = chrono::Local::now().hour();
    !(6..18).contains(&h)
}

/// The colour each lamp glows.
fn glow(lamp: &str) -> &'static str {
    match lamp {
        "acorn_lamp" => "#ffbe6b",
        "crystal_lamp" => "#bfe6ff",
        "pumpkin_lamp" => "#ffa04d",
        _ => "#ffd27a",
    }
}

/// Where each spot is in the room, for clicking it: x, y, width, height.
pub const SPOTS: [(&str, [f32; 4]); 7] = [
    ("window", [122., 10., 76., 72.]),
    ("wall", [214., 16., 54., 50.]),
    ("bed", [10., 96., 104., 58.]),
    ("lamp", [114., 84., 30., 70.]),
    ("table", [206., 100., 66., 54.]),
    ("corner", [272., 78., 46., 76.]),
    ("rug", [118., 150., 116., 30.]),
];

/// The room, drawn with whatever is in each spot, 320 by 190. For the class `room`.
pub fn room(look: &Value, season: Option<&str>, night: bool) -> String {
    // A spot missing from the look has its starting piece; null is a bare spot.
    let piece = |spot: &str, start: &'static str| match look["placed"].get(spot) {
        Some(p) => s(p).to_owned(),
        None => start.into(),
    };
    let part = |spot: &str, start: &'static str| {
        let id = piece(spot, start);
        art(&format!("room/{spot}/{id}"))
    };
    let lamp = Some(piece("lamp", "candle")).filter(|l| !l.is_empty()).unwrap_or("candle".into());
    let mut out = String::from(art("room/back"));
    out += art(&format!("room/view/{}{}", season.unwrap_or("null"), if night { "/night" } else { "" }));
    out += part("window", "");
    out += art("room/shelf");
    for (i, icon) in all(&look["keepsakes"]).iter().take(8).enumerate() {
        out += &format!(r#"<text class="r-keepsake" x="{}" y="44">{}</text>"#, 24. + i as f32 * 11.5, escape(s(icon)));
    }
    out += part("wall", "");
    out += part("rug", "woven_mat");
    out += part("corner", "");
    out += part("bed", "straw_bed");
    out += art(&format!("room/lamp/{lamp}"));
    out += part("table", "crate_table");
    // Mochi, at home on its rug.
    out += &format!(r#"<g transform="translate(150 112) scale(0.45)">{}</g>"#, art("portrait/plain"));
    if night {
        out += r#"<rect class="r-dusk" x="0" y="0" width="320" height="190"/>"#;
        // A glow that fades outward, as rings laid over each other.
        let (rings, mut under) = (20, 0.);
        for i in 0..rings {
            let k = (i as f32 + 0.5) / rings as f32;
            let want = 0.75 * k;
            let add = 1. - (1. - want) / (1. - under);
            under = want;
            out += &format!(r#"<circle class="r-glow" cx="128" cy="122" r="{}" fill="{}" fill-opacity="{add:.4}"/>"#, 70. * (1. - i as f32 / rings as f32), glow(&lamp));
        }
    }
    out
}

/// Mochi's little cottage in the garden, at its place there. Its window shows
/// the room's curtains or lanterns, lit by the room's lamp in the evening.
/// Its styles are in `Home.css`.
#[allow(dead_code)] // For the garden window.
pub fn cottage(look: &Value, season: Option<&str>, holiday: Option<&str>, night: bool) -> String {
    let mut out = art(&format!("cottage/{}/{}", season.unwrap_or("null"), holiday.unwrap_or("null"))).to_owned();
    if night {
        let lamp = glow(s(&look["placed"]["lamp"]));
        out = out.replacen(r#"class="cottage""#, r#"class="cottage night""#, 1).replacen(r#"class="c-window""#, &format!(r#"class="c-window" style="fill:{lamp}""#), 1);
    }
    let bars = r#"M4 -15.5 H 16"></path>"#;
    let bars = out.find(bars).map(|i| i + bars.len()).or_else(|| out.find(r#"class="c-bars""#).and_then(|i| out[i..].find("</path>").map(|j| i + j + 7)));
    if let Some(at) = bars {
        out.insert_str(at, art(&format!("cottage_window/{}", s(&look["placed"]["window"]))));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_missing_spot_has_its_first_piece_and_a_bare_one_nothing() {
        let first = room(&json!({ "placed": {}, "keepsakes": ["<"] }), None, false);
        assert!(first.contains(art("room/bed/straw_bed")) && first.contains(art("room/lamp/candle")) && first.contains(">&lt;</text>"));
        let bare = room(&json!({ "placed": { "bed": null, "lamp": null }, "keepsakes": [] }), Some("winter"), true);
        assert!(!bare.contains(art("room/bed/straw_bed")) && bare.contains(art("room/lamp/candle")) && bare.contains("r-dusk"));
    }

    #[test]
    fn the_cottage_shows_the_rooms_window() {
        let c = cottage(&json!({ "placed": { "window": "lace_curtains", "lamp": "crystal_lamp" } }), Some("summer"), Some("christmas"), true);
        assert!(c.contains("c-lace") && c.contains("fill:#bfe6ff") && c.contains("c-wreath") && c.contains("c-flower"));
        assert!(c.find("c-bars") < c.find("c-lace") && c.find("c-lace") < c.find("c-box"));
    }
}
