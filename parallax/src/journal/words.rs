//! What the journal says, worked out from Mochi's adventures.
use chrono::{DateTime, Local, NaiveDate};
use serde_json::Value;

pub fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
pub fn n(v: &Value) -> i64 {
    v.as_i64().or(v.as_f64().map(|f| f as i64)).unwrap_or(0)
}
pub fn all(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
pub fn find<'a>(list: &'a Value, key: &str, value: &str) -> Option<&'a Value> {
    all(list).iter().find(|v| v[key] == value)
}

pub fn capital(text: &str) -> String {
    let mut c = text.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
pub fn plural(n: i64) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// What each trip treat does.
pub fn treat(recipe: &str) -> &'static str {
    match recipe {
        "acorn_cake" => "+2 finds",
        "blueberry_pie" => "rarer finds",
        "pumpkin_feast" => "+3 finds, rarer",
        _ => "",
    }
}
/// What each garden helper does for a trip.
pub fn boost(kind: &str) -> &'static str {
    match kind {
        "mint" => "+1 find",
        "moonflower" => "rarer finds",
        "pumpkin" => "+2 finds",
        "sunflower" => "+1 power",
        "tulip" => "a friend came along",
        "grapes" => "wins over shy critters",
        _ => "",
    }
}
pub fn perk(perk: &str) -> &'static str {
    match perk {
        "extra_find" => "+1 find every trip",
        "more_berries" => "More wild strawberries",
        "rarer" => "Rare finds more likely",
        _ => "",
    }
}
pub fn holiday(h: &str) -> &'static str {
    match h {
        "new_year" => "New Year's Day",
        "spring_festival" => "the Spring Festival",
        "halloween" => "Halloween",
        "christmas" => "Christmas",
        _ => "",
    }
}

pub fn seed_icon<'a>(view: &'a Value, kind: &str) -> &'a str {
    find(&view["seeds"], "kind", kind).map_or("🌱", |x| s(&x["icon"]))
}
pub fn recipe_icon<'a>(view: &'a Value, recipe: &str) -> &'a str {
    find(&view["recipes"], "recipe", recipe).map_or("🍽", |x| s(&x["icon"]))
}
/// A place's icon: its treasure's, or one of its own.
pub fn place_icon<'a>(view: &'a Value, p: &Value) -> &'a str {
    match s(&p["key"]) {
        "summit" => "⛰",
        "clouds" => "☁",
        _ => find(&view["finds"], "id", s(&p["treasure"])).map_or("🗺", |f| s(&f["icon"])),
    }
}

pub fn when(w: &Value) -> String {
    match s(&w["kind"]) {
        "season" => format!("Found in {}", s(&w["of"])),
        "holiday" => format!("A gift on {}", holiday(s(&w["of"]))),
        _ => "Not found yet".into(),
    }
}

/// "2 treasures, but no extras yet: Mochi keeps the first of each kind."
pub fn spare_line(total: i64, spares: i64) -> String {
    if spares > 0 {
        format!("Extras to spend: {spares}.")
    } else if total == 0 {
        "No treasures yet.".into()
    } else {
        format!("You have {total} treasure{}, but no extras yet: Mochi keeps the first of each kind, and copies after that can be spent.", plural(total))
    }
}

pub fn growth(p: &Value) -> String {
    let (stage, kind, fruits) = (s(&p["stage"]), s(&p["kind"]), n(&p["fruits"]));
    if p["dormant"] == true && !matches!(stage, "seed" | "sprout") {
        return "resting until its season".into();
    }
    match (stage, kind) {
        ("seed", _) => "just planted",
        ("sprout", _) => "sprouting",
        ("bush", _) => "growing",
        ("flower", _) => "flowering",
        (_, "sunflower") => "in bloom: +1 power next trip",
        (_, "moonflower") if p["open"] != true => "opens after dark",
        (_, "pumpkin" | "watermelon") => "ripe!",
        (_, "fir") => {
            if fruits > 0 {
                "something under it!"
            } else {
                "waiting"
            }
        }
        _ if fruits > 0 => return format!("{fruits} ready"),
        _ => "regrowing",
    }
    .into()
}

pub fn local(at: i64) -> DateTime<Local> {
    DateTime::from_timestamp(at, 0).unwrap_or_default().with_timezone(&Local)
}
/// Which day heading a story goes under.
pub fn story_day(day: NaiveDate, today: NaiveDate) -> &'static str {
    match (today - day).num_days() {
        ..=0 => "Today",
        1 => "Yesterday",
        2..7 => "This week",
        _ => "Earlier",
    }
}
/// A story's stamp: the time alone under "Today" and "Yesterday", which already say the day.
pub fn story_time(at: DateTime<Local>, today: NaiveDate) -> String {
    let time = at.format("%I:%M %p");
    match story_day(at.date_naive(), today) {
        "Today" | "Yesterday" => time.to_string(),
        _ => format!("{} {time}", at.format("%b %-d")),
    }
}
/// "6:05"
pub fn clock(left: i64) -> String {
    format!("{}:{:02}", left / 60, left % 60)
}

/// The seeds waiting, counted, in the order they came.
pub fn pouch(view: &Value) -> Vec<(&str, usize)> {
    let mut out: Vec<(&str, usize)> = vec![];
    for k in all(&view["pouch"]).iter().map(s) {
        match out.iter_mut().find(|(o, _)| *o == k) {
            Some((_, n)) => *n += 1,
            None => out.push((k, 1)),
        }
    }
    out
}

/// Why Shelby won't trade this now, if it won't.
pub fn no_trade(view: &Value, w: &Value) -> Option<String> {
    if view["shop"]["here"] != true {
        return Some("Shelby isn't here today".into());
    }
    let short = n(&view["spare_common"]) < n(&w["common"]) || n(&view["spare_rare"]) < n(&w["rare"]);
    w["gone"].as_str().map(String::from).or(short.then(|| "Not enough extra treasures yet".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    #[test]
    fn names_the_day_of_a_story() {
        let d = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let names: Vec<_> = [24, 23, 22, 21, 17, 16, 1].map(|x| story_day(d(x), d(23))).to_vec();
        assert_eq!(names, ["Today", "Today", "Yesterday", "This week", "This week", "Earlier", "Earlier"]);
        let at = |d| Local.with_ymd_and_hms(2026, 12, d, 13, 5, 0).unwrap();
        assert_eq!(story_time(at(22), d(23)), "01:05 PM");
        assert_eq!(story_time(at(3), d(23)), "Dec 3 01:05 PM");
    }

    #[test]
    fn says_how_a_plant_is_doing() {
        let g = |kind: &str, stage: &str, fruits: i64, open: bool, dormant: bool| growth(&json!({ "kind": kind, "stage": stage, "fruits": fruits, "open": open, "dormant": dormant }));
        assert_eq!(g("tulip", "bush", 0, false, true), "resting until its season");
        assert_eq!(g("tulip", "sprout", 0, false, true), "sprouting");
        assert_eq!(g("moonflower", "fruit", 1, false, false), "opens after dark");
        assert_eq!(g("moonflower", "fruit", 1, true, false), "1 ready");
        assert_eq!(g("fir", "fruit", 0, false, false), "waiting");
        assert_eq!(g("strawberry", "fruit", 0, false, false), "regrowing");
    }

    #[test]
    fn counts_seeds_and_spares() {
        assert_eq!(pouch(&json!({ "pouch": ["mint", "pumpkin", "mint"] })), [("mint", 2), ("pumpkin", 1)]);
        assert_eq!(spare_line(0, 0), "No treasures yet.");
        assert!(spare_line(1, 0).starts_with("You have 1 treasure, but"));
        assert_eq!(spare_line(5, 2), "Extras to spend: 2.");
        assert_eq!(clock(65), "1:05");
    }

    #[test]
    fn says_why_shelby_wont_trade() {
        let view = |here: bool, common: i64| json!({ "shop": { "here": here }, "spare_common": common, "spare_rare": 0 });
        let w = json!({ "common": 3, "rare": 0, "gone": null });
        assert_eq!(no_trade(&view(false, 9), &w).as_deref(), Some("Shelby isn't here today"));
        assert_eq!(no_trade(&view(true, 2), &w).as_deref(), Some("Not enough extra treasures yet"));
        assert_eq!(no_trade(&view(true, 3), &w), None);
        assert_eq!(no_trade(&view(true, 3), &json!({ "common": 3, "rare": 0, "gone": "Sold" })).as_deref(), Some("Sold"));
    }
}
