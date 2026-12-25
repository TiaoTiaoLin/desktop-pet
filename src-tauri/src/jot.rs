//! Hears to-dos in what you say to Mochi ("add buy milk to my list", "remind
//! me on Friday at 3 to call mum").
//!
//! A message that sounds like one is first read by the AI in a small request
//! of its own, whose answer has a fixed form, and Mochi's code puts the result
//! on the list. Only then does Mochi answer, told what was really saved. (When
//! the reply itself had to save things, it often said so without doing it.)
//! Only your own words are read, never what's on your screen.

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, TimeZone, Timelike, Weekday};
use serde_json::{Value, json};

use crate::llm::Message;

/// Words that a to-do or reminder comes with. Being too eager here only costs
/// a moment: the AI then finds nothing to add.
const HINTS: &[&str] = &[
    "remind", "to-do", "todo", "to do", "list", "note ", "note:", "jot", "write down", "write it down", "forget", "remember to", "alarm", "timer", "wake me",
    "ping me", "nudge me", "alert me", "tell me to", "tell me when it's", "add ", "put ", "tick ", "check it off", "check that off", "cross it", "cross off", "划掉", "勾", "提醒", "待办", "清单", "列表", "记一下", "记下", "记个", "记得", "记住", "忘",
    "叫我", "喊我", "加到", "加上", "加入", "添加", "闹钟", "要做的",
];

const RULES: &str = "\
You read what a person says to their desktop pet and pick out what they are asking the pet to put on their to-do list \
or to remind them of. Answer with the items to add, and with \"change\": true only if they ask to tick off, cross out, \
remove, move or reword something already on the list (you can't do that, so it gives no items).

Give no items when they don't ask for that: when they ask what is on the list, say they finished something, ask to \
remove or change something, talk about their day, or ask a question. Also none for a focus or pomodoro timer, or for \
saving a word to their word book: the pet does those another way. Never add something only because it was \
mentioned before.

For each item:
- text: what to do, short, starting with the action, in the SAME language the person used (Chinese stays Chinese). \
Leave out the time and words like \"remind me to\". Several things become several items.
- said: their own words for the time or day, copied exactly (\"at 3\", \"明天\"), or empty if they gave none.
- when: when to remind them, in English, in one of these forms, or empty if said is empty:
  \"in 20m\", \"in 2h\", \"in 3d\" for a delay
  \"at 15:30\" for a time without a day
  \"today 18:00\", \"tonight 21:00\", \"tomorrow 15:00\", \"tomorrow morning\", \"tomorrow\", \"day after tomorrow 12:00\"
  \"friday 10:00\", \"next monday 09:00\" for a weekday: write the weekday, never work out its date
  \"03-05 09:30\" for a date, as month-day
Times are 24-hour: 3pm is 15:00, 下午三点 is 15:00, \"9 tonight\" is tonight 21:00.
Weekdays: 周一 monday, 周二 tuesday, 周三 wednesday, 周四 thursday, 周五 friday, 周六 saturday, 周日 sunday; 下周二 is next tuesday. 明天 is tomorrow, 后天 is day after tomorrow.

Examples:
\"add milk and eggs to my list\" -> items [{\"text\":\"Buy milk\",\"said\":\"\",\"when\":\"\"},{\"text\":\"Buy eggs\",\"said\":\"\",\"when\":\"\"}], change false
\"remind me on Friday at 3 to call Sam\" -> items [{\"text\":\"Call Sam\",\"said\":\"on Friday at 3\",\"when\":\"friday 15:00\"}], change false
\"周四晚上八点提醒我收衣服\" -> items [{\"text\":\"收衣服\",\"said\":\"周四晚上八点\",\"when\":\"thursday 20:00\"}], change false
\"what do I have to do today?\" -> items [], change false
\"I finished the report, take it off my list\" -> items [], change true
\"I called Sam, check that off\" -> items [], change true";

/// Whether a message may ask for something to go on the list.
pub fn might_ask(said: &str) -> bool {
    let said = said.to_lowercase();
    HINTS.iter().any(|h| said.contains(h))
}

/// The request to the AI. `before`: Mochi's and your last messages, so "remind
/// me about that at 8" makes sense.
pub fn request(said: &str, before: &[(&str, &str)], now: DateTime<Local>) -> (Vec<Message>, Value) {
    let mut ask = format!("It is {}.\n", now.format("%A %Y-%m-%d %H:%M"));
    if !before.is_empty() {
        ask.push_str("\nSaid before, only to understand words like \"that\":\n");
        for (who, text) in before {
            let who = if *who == "user" { "Person" } else { "Pet" };
            ask.push_str(&format!("{who}: {}\n", text.chars().take(300).collect::<String>().replace('\n', " ")));
        }
    }
    // Said outright: a small model otherwise now and then translates.
    let language = if chinese(said) { "in Chinese (中文)" } else { "in the language of that message, not in Chinese" };
    ask.push_str(&format!("\nThe person now says:\n{said}\n\nWrite each text {language}."));
    let schema = json!({
        "type": "object",
        "properties": { "items": { "type": "array", "maxItems": 10, "items": {
            "type": "object",
            "properties": { "text": { "type": "string" }, "said": { "type": "string" }, "when": { "type": "string" } },
            "required": ["text", "said", "when"]
        } }, "change": { "type": "boolean" } },
        "required": ["items", "change"]
    });
    (vec![Message::new("system", RULES.to_string()), Message::new("user", ask)], schema)
}

#[derive(Debug, PartialEq)]
pub struct Item {
    pub text: String,
    pub due: Option<DateTime<Local>>,
    /// You gave a time that made no sense or has passed, so there's no reminder.
    pub lost_time: bool,
}

/// Whether the time words the AI quoted really came from what was said.
fn quoted(words: &str, heard: &str) -> bool {
    let (words, heard) = (words.to_lowercase(), heard.to_lowercase());
    let words = words.trim();
    if words.is_empty() {
        return false;
    }
    heard.contains(words) || words.split(|c: char| !c.is_alphanumeric()).any(|w| !["", "at", "on", "in", "the"].contains(&w) && heard.split(|c: char| !c.is_alphanumeric()).any(|h| h == w))
}

/// The items in the AI's answer. `heard`: your message and the ones before it.
pub fn items(answer: &Value, heard: &str, now: DateTime<Local>) -> Vec<Item> {
    let mut found: Vec<Item> = Vec::new();
    for item in answer["items"].as_array().into_iter().flatten() {
        let text = item["text"].as_str().unwrap_or("").trim();
        let when = item["when"].as_str().unwrap_or("").trim_matches(|c: char| c.is_whitespace() || c == '"');
        // No words of yours for it: the AI made the time up.
        let said = quoted(item["said"].as_str().unwrap_or(""), heard);
        let when = if !said || ["empty", "none", "null", "no time"].contains(&when) { "" } else { when };
        if text.is_empty() {
            continue;
        }
        let when = parse_when(when).ok_or(when);
        // Given no time, the AI now and then answers with the time it is now.
        let this_minute = When::On { day: Day::After(0), time: Some((now.hour(), now.minute())) };
        let when = if when == Ok(this_minute) { Err("") } else { when };
        let due = when.as_ref().ok().and_then(|w| w.resolve(now));
        let item = Item { text: text.to_string(), due, lost_time: due.is_none() && when != Err("") };
        if !found.contains(&item) {
            found.push(item);
        }
    }
    found
}

/// Whether you asked to tick off, change or remove something, which only you can.
pub fn asks_change(answer: &Value, said: &str) -> bool {
    // These words mean nothing else, whatever the AI made of them.
    const PLAIN: &[&str] = &["tick it off", "tick off", "tick that off", "check it off", "cross it off", "cross off", "off my list", "划掉", "勾掉", "打勾"];
    let said = said.to_lowercase();
    answer["change"].as_bool().unwrap_or(false) || PLAIN.iter().any(|w| said.contains(w))
}

/// Shown under the reply when you did. Said by Mochi's code, because the AI
/// likes to claim it's done.
pub fn change_note(said: &str) -> &'static str {
    if chinese(said) { "\n（我不能替你勾选或修改清单，请在我菜单里的 To-do 中操作。）" } else { "\n(I can't tick off or change to-dos for you: open To-do in my menu.)" }
}

/// Shown under the reply when you asked for a reminder but there's no time for
/// it, so you don't count on one.
pub fn time_note(items: &[Item], said: &str) -> &'static str {
    let lower = said.to_lowercase();
    let asked = ["remind", "提醒", "alarm", "闹钟"].iter().any(|w| lower.contains(w));
    if !items.iter().any(|i| i.due.is_none() && (asked || i.lost_time)) {
        ""
    } else if chinese(said) {
        "\n（没有听到可用的时间，所以到时不会提醒。可以在我菜单里的 To-do 中设置时间。）"
    } else {
        "\n(I didn't get a time I can use, so I won't remind you. Set one in To-do, in my menu.)"
    }
}

fn chinese(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

/// Tells Mochi, for its reply, what was just saved.
pub fn rule(items: &[Item], change: bool, now: DateTime<Local>) -> String {
    if items.is_empty() && change {
        return "Your human asks you to tick off, change or remove something on their to-do list. You can't, and it has NOT been done: \
                never say that you did it, marked it or removed it. A note under your reply tells them how to do it themselves. Just answer \
                in one short, friendly sentence, for example that you're proud of them if they finished something."
            .into();
    }
    if items.is_empty() {
        return "Nothing on your human's to-do list was added, changed or ticked off with this message. You are not able to tick, \
                change or remove things on it. If they ask for that, tell them to do it themselves in To-do, in your menu."
            .into();
    }
    let mut rule = String::from("You put this on your human's to-do list just now, because of this message (it wasn't there before). They see it under your reply:");
    for i in items {
        rule.push_str(&match i.due {
            Some(due) => format!("\n- {} (you will remind them {})", i.text, crate::todo::day_and_time(due, now)),
            None => format!("\n- {} (they gave no time, so you won't remind them)", i.text),
        });
    }
    rule.push_str("\nConfirm it in one short, friendly sentence in their language.");
    if items.iter().any(|i| i.lost_time) {
        rule.push_str(" You couldn't work out the time they gave, or it has already passed: say so, and that they can set it in To-do, in your menu.");
    }
    rule
}

/// Hour used for a day given without a time.
const DAY_HOUR: u32 = 9;

#[derive(Debug, PartialEq)]
pub enum When {
    /// After this many seconds.
    In(i64),
    /// At the next occurrence of this local clock time.
    At { hour: u32, minute: u32 },
    /// On a day, at a clock time if one was given.
    On { day: Day, time: Option<(u32, u32)> },
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Day {
    /// This many days from today.
    After(i64),
    /// The coming one; `next`: the one in next week (Monday to Sunday).
    Week { day: Weekday, next: bool },
    /// A date; without a year, the next time it comes round.
    Date { year: Option<i32>, month: u32, day: u32 },
}

impl When {
    /// The moment meant, or None if it has already passed.
    pub fn resolve(&self, now: DateTime<Local>) -> Option<DateTime<Local>> {
        let today = now.date_naive();
        let at = |date: NaiveDate, (h, m): (u32, u32)| Local.from_local_datetime(&date.and_hms_opt(h, m, 0)?).earliest();
        match *self {
            When::In(secs) => Some(now + Duration::seconds(secs)),
            When::At { hour, minute } => {
                let first = at(today, (hour, minute))?;
                if first > now { Some(first) } else { at(today.succ_opt()?, (hour, minute)) }
            }
            When::On { day, time } => {
                let clock = time.unwrap_or((DAY_HOUR, 0));
                let due = match day {
                    // "Today", said when the morning is over: in an hour.
                    Day::After(0) if time.is_none() => return Some(at(today, clock)?.max(now + Duration::hours(1))),
                    Day::After(n) => at(today + Duration::days(n), clock)?,
                    Day::Week { day, next: true } => {
                        let monday = today - Duration::days(today.weekday().num_days_from_monday() as i64) + Duration::days(7);
                        at(monday + Duration::days(day.num_days_from_monday() as i64), clock)?
                    }
                    Day::Week { day, next: false } => {
                        let ahead = (day.num_days_from_monday() + 7 - today.weekday().num_days_from_monday()) % 7;
                        let first = today + Duration::days(ahead as i64);
                        let due = at(first, clock)?;
                        if due > now { due } else { at(first + Duration::days(7), clock)? }
                    }
                    Day::Date { year: Some(y), month, day } => at(NaiveDate::from_ymd_opt(y, month, day)?, clock)?,
                    Day::Date { year: None, month, day } => {
                        let due = at(NaiveDate::from_ymd_opt(today.year(), month, day)?, clock)?;
                        if due > now { due } else { at(NaiveDate::from_ymd_opt(today.year() + 1, month, day)?, clock)? }
                    }
                };
                (due > now).then_some(due)
            }
        }
    }
}

/// "in 30m", "at 15:00", "tomorrow 9:00", "friday 15:00", "2026-12-31".
fn parse_when(spec: &str) -> Option<When> {
    let s = spec.trim().to_lowercase();
    if let Some(rest) = s.strip_prefix("in ") {
        return parse_duration(rest.trim()).map(When::In);
    }
    parse_duration(&s).map(When::In).or_else(|| parse_day(&s))
}

/// "at 15:00", "tomorrow 9:00", "fri at 3pm", "next monday", "2026-12-31 18:00", "明天 15:00".
fn parse_day(s: &str) -> Option<When> {
    // Longer words first, so 大后天 isn't read as 后天.
    const ZH: &[(&str, &str)] = &[
        ("大后天", "+3"), ("后天", "+2"), ("明天", "+1"), ("今天", "today"), ("今晚", "tonight"), ("明早", "+1 morning"), ("明晚", "+1 evening"),
        ("早上", "morning"), ("上午", "morning"), ("中午", "noon"), ("下午", "afternoon"), ("晚上", "evening"),
        ("下星期", "next 周"), ("下周", "next 周"), ("这周", "周"), ("本周", "周"), ("星期", "周"),
        ("周一", "mon"), ("周二", "tue"), ("周三", "wed"), ("周四", "thu"), ("周五", "fri"), ("周六", "sat"), ("周日", "sun"), ("周天", "sun"),
    ];
    let mut s = s.replace([',', '，'], " ").replace("day after tomorrow", "+2").replace('：', ":");
    for (zh, en) in ZH {
        // "next 周" must stay joined to the day that follows it.
        let end = if en.ends_with('周') { "" } else { " " };
        s = s.replace(zh, &format!(" {en}{end}"));
    }
    let (mut day, mut next, mut part, mut clock) = (None, false, None, String::new());
    for word in s.split_whitespace() {
        let found = match word {
            "at" | "on" | "the" | "this" | "in" => continue,
            "next" => {
                next = true;
                continue;
            }
            "today" => Day::After(0),
            "tonight" => {
                part = Some("evening");
                Day::After(0)
            }
            "tomorrow" | "tmr" | "+1" => Day::After(1),
            "+2" => Day::After(2),
            "+3" => Day::After(3),
            "morning" | "noon" | "afternoon" | "evening" | "night" => {
                part = Some(word);
                continue;
            }
            _ => match word.parse::<Weekday>().ok().map(|day| Day::Week { day, next: false }).or_else(|| parse_date(word)) {
                Some(d) => d,
                None => {
                    clock.push_str(word);
                    continue;
                }
            },
        };
        if day.replace(found).is_some() {
            return None;
        }
    }
    let time = if clock.is_empty() { None } else { Some(parse_clock(&clock)?) };
    let time = match (time, part) {
        // "tomorrow evening at 7"
        (Some((h @ 1..=11, m)), Some("afternoon" | "evening" | "night")) => Some((h + 12, m)),
        (Some(t), _) => Some(t),
        (None, Some("morning")) => Some((9, 0)),
        (None, Some("noon")) => Some((12, 0)),
        (None, Some("afternoon")) => Some((15, 0)),
        (None, Some(_)) => Some((19, 0)),
        (None, None) => None,
    };
    match (day, next, time) {
        (Some(Day::Week { day, .. }), _, _) => Some(When::On { day: Day::Week { day, next }, time }),
        // "next" goes with nothing else.
        (_, true, _) => None,
        (Some(day), ..) => Some(When::On { day, time }),
        (None, _, Some((hour, minute))) => Some(When::At { hour, minute }),
        (None, _, None) => None,
    }
}

/// "2026-12-31", "12-31", "12/31".
fn parse_date(s: &str) -> Option<Day> {
    let parts: Vec<u32> = s.split(['-', '/']).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let (year, month, day) = match parts[..] {
        [y @ 2000..=2199, m, d] => (Some(y as i32), m, d),
        [m, d] => (None, m, d),
        _ => return None,
    };
    // A leap year, so 29 February counts as a date.
    NaiveDate::from_ymd_opt(year.unwrap_or(2024), month, day).map(|_| Day::Date { year, month, day })
}

/// "30m", "2h", "1h30m", "90 min", "45 seconds", "10分钟", "2小时".
fn parse_duration(s: &str) -> Option<i64> {
    let mut total = 0i64;
    let mut number = String::new();
    let mut unit = String::new();
    let mut found = false;
    let flush = |number: &mut String, unit: &mut String, total: &mut i64, found: &mut bool| -> Option<()> {
        if number.is_empty() {
            return if unit.trim().is_empty() { Some(()) } else { None };
        }
        let n: f64 = number.parse().ok()?;
        let secs = match unit.trim() {
            "s" | "sec" | "secs" | "second" | "seconds" | "秒" => 1.0,
            "" | "m" | "min" | "mins" | "minute" | "minutes" | "分" | "分钟" => 60.0,
            "h" | "hr" | "hrs" | "hour" | "hours" | "小时" | "个小时" => 3600.0,
            "d" | "day" | "days" | "天" => 86400.0,
            _ => return None,
        };
        *total += (n * secs).round() as i64;
        *found = true;
        number.clear();
        unit.clear();
        Some(())
    };
    for c in s.chars() {
        if c.is_ascii_digit() || c == '.' {
            if !unit.trim().is_empty() {
                flush(&mut number, &mut unit, &mut total, &mut found)?;
            }
            number.push(c);
        } else if c == ' ' && unit.is_empty() {
            continue;
        } else {
            unit.push(c);
        }
    }
    flush(&mut number, &mut unit, &mut total, &mut found)?;
    (found && total > 0 && total <= 366 * 86400).then_some(total)
}

/// "15:00", "9:30", "3pm", "3:30 pm", "12am".
fn parse_clock(s: &str) -> Option<(u32, u32)> {
    let s = s.replace(' ', "");
    let (body, pm, am) = if let Some(b) = s.strip_suffix("pm") {
        (b.to_string(), true, false)
    } else if let Some(b) = s.strip_suffix("am") {
        (b.to_string(), false, true)
    } else {
        (s.clone(), false, false)
    };
    let (h, m) = match body.split_once(':') {
        Some((h, m)) => (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?),
        None => (body.parse::<u32>().ok()?, 0),
    };
    let hour = if pm && h < 12 {
        h + 12
    } else if am && h == 12 {
        0
    } else {
        h
    };
    (hour < 24 && m < 60).then_some((hour, m))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_messages_that_sound_like_it_are_read() {
        for said in ["Remind me at 3 to call mum", "add milk to my list", "don't let me forget the keys", "明天提醒我开会", "把牛奶加到清单", "帮我记一下交电费"] {
            assert!(might_ask(said), "{said}");
        }
        for said in ["how was your nap?", "tell me a joke", "今天好累啊", "what does serendipity mean?"] {
            assert!(!might_ask(said), "{said}");
        }
    }

    #[test]
    fn reads_the_answer() {
        let now = Local.with_ymd_and_hms(2026, 12, 9, 16, 0, 0).unwrap();
        let answer = json!({ "items": [
            { "text": " Buy milk ", "said": "", "when": "tonight" }, { "text": "Buy milk", "said": "", "when": "" }, { "text": "", "said": "at 3", "when": "at 15:00" },
            { "text": "交作业", "said": "周五下午三点", "when": "friday 15:00" }, { "text": "nap", "said": "someday", "when": "someday" }, { "text": "stretch", "said": "now", "when": "today 16:00" },
        ] });
        let due = Local.with_ymd_and_hms(2026, 12, 11, 15, 0, 0).unwrap();
        let found = items(&answer, "周五下午三点交作业, nap someday, stretch now", now);
        assert_eq!(found, [
            Item { text: "Buy milk".into(), due: None, lost_time: false },
            Item { text: "交作业".into(), due: Some(due), lost_time: false },
            Item { text: "nap".into(), due: None, lost_time: true },
            Item { text: "stretch".into(), due: None, lost_time: false },
        ]);
        let told = rule(&found, false, now);
        assert!(told.contains("- 交作业 (you will remind them Fri 15:00)") && told.contains("couldn't work out the time"));
        assert!(rule(&[], false, now).starts_with("Nothing on") && rule(&[], true, now).contains("NOT been done"));
        assert!(items(&json!({ "items": "?" }), "", now).is_empty());
    }

    #[test]
    fn made_up_times_are_dropped() {
        let answer = json!({ "items": [{ "text": "stretch", "said": "tonight", "when": "today 20:00" }] });
        let now = Local.with_ymd_and_hms(2026, 12, 9, 16, 0, 0).unwrap();
        let found = items(&answer, "remind me to stretch", now);
        assert_eq!(found, [Item { text: "stretch".into(), due: None, lost_time: false }]);
        assert!(time_note(&found, "remind me to stretch").contains("won't remind you"));
        assert_eq!(time_note(&found, "add it to my list"), "");
        assert!(quoted("Friday at 3", "remind me on friday at 3 to call"));
        assert!(quoted("for tomorrow", "call mum tomorrow"));
        assert!(quoted("明天", "明天带雨伞"));
        assert!(!quoted("tonight", "remind me to delete my old photos"));
        assert!(!quoted("at 8", "look at the photos") && !quoted("今天", "交电费") && !quoted("", "x") && !quoted("-", "x"));
    }

    #[test]
    fn durations() {
        for (spec, secs) in [("in 30m", 1800), ("in 1h30m", 5400), ("in 10分钟", 600), ("in 3d", 3 * 86400), ("45 seconds", 45)] {
            assert_eq!(parse_when(spec), Some(When::In(secs)), "{spec}");
        }
    }

    #[test]
    fn clock_times_resolve_to_the_next_occurrence() {
        let now = Local.with_ymd_and_hms(2026, 12, 9, 16, 0, 0).unwrap();
        let at = When::At { hour: 15, minute: 0 }.resolve(now).unwrap();
        assert_eq!(at, Local.with_ymd_and_hms(2026, 12, 10, 15, 0, 0).unwrap());
        let later = When::At { hour: 18, minute: 0 }.resolve(now).unwrap();
        assert_eq!(later, Local.with_ymd_and_hms(2026, 12, 9, 18, 0, 0).unwrap());
    }

    #[test]
    fn days_and_dates() {
        // A Wednesday afternoon.
        let now = Local.with_ymd_and_hms(2026, 12, 9, 16, 0, 0).unwrap();
        let when = |spec: &str| parse_when(spec).and_then(|w| w.resolve(now)).map(|t| t.format("%m-%d %H:%M").to_string());
        for (spec, due) in [
            ("at 15:00", "12-10 15:00"),
            ("15:00", "12-10 15:00"),
            ("tomorrow at 3 pm", "12-10 15:00"),
            ("at 9:30 tomorrow", "12-10 09:30"),
            ("tomorrow", "12-10 09:00"),
            ("tomorrow evening", "12-10 19:00"),
            ("day after tomorrow 8:00", "12-11 08:00"),
            ("today", "12-09 17:00"),
            ("today 18:00", "12-09 18:00"),
            ("tonight", "12-09 19:00"),
            ("tonight at 8", "12-09 20:00"),
            ("fri 15:30", "12-11 15:30"),
            ("on Friday, 15:30", "12-11 15:30"),
            ("wednesday 17:00", "12-09 17:00"),
            ("wed 10:00", "12-16 10:00"),
            ("next monday", "12-14 09:00"),
            ("next friday 10:00", "12-18 10:00"),
            ("2026-12-31 18:00", "12-31 18:00"),
            ("12-31", "12-31 09:00"),
            ("1/5 10:00", "01-05 10:00"),
            ("in 2 days", "12-11 16:00"),
            ("明天15:00", "12-10 15:00"),
            ("明天下午3:00", "12-10 15:00"),
            ("后天", "12-11 09:00"),
            ("大后天 8:00", "12-12 08:00"),
            ("周五 15:00", "12-11 15:00"),
            ("星期日", "12-13 09:00"),
            ("下周一 9:30", "12-14 09:30"),
            ("今晚", "12-09 19:00"),
        ] {
            assert_eq!(when(spec).as_deref(), Some(due), "{spec}");
        }
        for bad in ["2020-01-01 9:00", "today 9:00", "every day 9:00", "soon", "next 9:00", "fri mon 9:00", "13-45", "25:00", ""] {
            assert_eq!(when(bad), None, "{bad}");
        }
    }

    /// What a message should put on the list.
    enum Want {
        Nothing,
        /// Nothing, but a note that only you can tick or change things.
        Change,
        /// Untimed items, each containing one of these words.
        Items(&'static [&'static str]),
        /// One item with this word, reminded at a moment that passes the check.
        At(&'static str, fn(DateTime<Local>, DateTime<Local>) -> bool),
    }

    fn days(now: DateTime<Local>, due: DateTime<Local>) -> i64 {
        (due.date_naive() - now.date_naive()).num_days()
    }

    /// Asks the real chat model for to-dos and reminders in many ways. Start
    /// llama-server as llm.rs does, then:
    /// MOCHI_EVAL_PORT=8123 cargo test --lib todo_phrases -- --ignored --nocapture
    #[test]
    #[ignore]
    fn todo_phrases() {
        use Want::*;
        let port = std::env::var("MOCHI_EVAL_PORT").expect("MOCHI_EVAL_PORT");
        let cases: &[(&str, Want)] = &[
            ("add buy milk to my list", Items(&["milk"])),
            ("put \"renew my passport\" on my to-do list please", Items(&["passport"])),
            ("I need to wash the car at some point, can you note it down?", Items(&["car"])),
            ("add eggs, bread and call the bank to my to-do list", Items(&["egg", "bread", "bank"])),
            ("把买牛奶加到我的待办清单", Items(&["牛奶"])),
            ("帮我记一下要交电费", Items(&["电费"])),
            ("remind me in 20 minutes to stretch", At("stretch", |n, d| (19..=21).contains(&(d - n).num_minutes()))),
            ("remind me at 11:30 pm to lock the door", At("door", |_, d| (d.hour(), d.minute()) == (23, 30))),
            ("remind me tomorrow at 3pm to call mum", At("mum", |n, d| days(n, d) == 1 && d.hour() == 15)),
            ("remind me on Tuesday at 10 to hand in the essay", At("essay", |n, d| d.weekday() == Weekday::Tue && d.hour() == 10 && days(n, d) <= 7)),
            ("remind me on Wednesday to water the plants", At("plant", |n, d| d.weekday() == Weekday::Wed && days(n, d) <= 7)),
            ("I have a dentist appointment on March 5 at 9:30, remind me then", At("dentist", |_, d| (d.month(), d.day(), d.hour(), d.minute()) == (3, 5, 9, 30))),
            ("add water the plants to my list for tomorrow morning", At("plant", |n, d| days(n, d) == 1 && d.hour() < 12)),
            ("明天下午三点提醒我给妈妈打电话", At("妈", |n, d| days(n, d) == 1 && d.hour() == 15)),
            ("半小时后提醒我喝水", At("水", |n, d| (29..=31).contains(&(d - n).num_minutes()))),
            ("周二上午十点提醒我交作业", At("作业", |n, d| d.weekday() == Weekday::Tue && d.hour() == 10 && days(n, d) <= 7)),
            ("what's on my to-do list?", Nothing),
            ("I bought the birthday present, tick it off please", Change),
            ("I have so much to do today, I'm exhausted", Nothing),
            ("how do I make a good to-do list?", Nothing),
            ("今天好累啊，事情好多", Nothing),
            ("I had milk with breakfast this morning", Nothing),
            ("don't let me forget to take my medicine at 9 tonight", At("medicine", |_, d| d.hour() == 21)),
            ("can you wake me up in an hour and a half?", At("wake", |n, d| (89..=91).contains(&(d - n).num_minutes()))),
            ("remind me next Monday at noon to book the flights", At("flight", |n, d| d.weekday() == Weekday::Mon && d.hour() == 12 && days(n, d) <= 13)),
            ("remind me to charge my phone", Items(&["phone"])),
            ("take the bank call off my list", Change),
            ("move the dentist on my list to Friday", Change),
            ("can you delete buy milk from my list?", Change),
            ("remind me to delete my old photos", Items(&["photos"])),
            ("I forgot my umbrella today", Nothing),
            ("can you list three facts about cats?", Nothing),
            ("put this in simple words: photosynthesis", Nothing),
            ("start a 25 minute focus timer", Nothing),
            ("add the word serendipity to my word book", Nothing),
            ("I need to pay the electricity bill, put it on the list for Thursday 6pm", At("bill", |n, d| d.weekday() == Weekday::Thu && d.hour() == 18 && days(n, d) <= 7)),
            ("set an alarm for 7:15 tomorrow morning", At("", |n, d| days(n, d) == 1 && (d.hour(), d.minute()) == (7, 15))),
            ("remind me tonight at 10 to take out the trash", At("trash", |_, d| d.hour() == 22)),
            ("remind me the day after tomorrow to email Professor Lee", At("lee", |n, d| days(n, d) == 2)),
            ("todo: finish slides, print handouts", Items(&["slides", "handouts"])),
            ("周六晚上七点半提醒我看电影", At("电影", |n, d| d.weekday() == Weekday::Sat && (d.hour(), d.minute()) == (19, 30) && days(n, d) <= 7)),
            ("后天中午十二点提醒我寄包裹", At("包裹", |n, d| days(n, d) == 2 && d.hour() == 12)),
            ("开始专注25分钟", Nothing),
            ("remind me what we talked about yesterday", Nothing),
            ("remember that my sister's name is Lily", Nothing),
            ("下周一早上九点提醒我开会", At("会", |n, d| d.weekday() == Weekday::Mon && d.hour() == 9 && days(n, d) <= 13)),
            ("一月五号提醒我续签护照", At("护照", |_, d| (d.month(), d.day()) == (1, 5))),
            ("待办加上洗衣服和倒垃圾", Items(&["衣", "垃圾"])),
            ("别让我忘了明天带雨伞", At("伞", |n, d| days(n, d) == 1)),
            ("我的清单上有什么？", Nothing),
            ("交电费已经做完了，帮我从清单划掉", Change),
            ("我记得小时候很喜欢吃桃子", Nothing),
        ];
        let follow_ups: &[(&[(&str, &str)], &str, Want)] = &[
            (&[("user", "I have a call with the bank tonight"), ("assistant", "Good luck! I'll be napping nearby.")], "remind me about that at 11:30pm", At("bank", |_, d| (d.hour(), d.minute()) == (23, 30))),
            (&[("user", "add buy milk to my list"), ("assistant", "Milk is on your list!")], "and add bread too", Items(&["bread"])),
            (&[("user", "remind me tomorrow at 9 to call Sam"), ("assistant", "I'll remind you tomorrow at 9.")], "thanks! what else is on my list?", Nothing),
        ];
        let all: Vec<_> = cases.iter().map(|(said, want)| (&[][..], *said, want)).chain(follow_ups.iter().map(|(b, s, w)| (*b, *s, w))).collect();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let mut wrong = 0;
        for (before, said, want) in &all {
            let now = Local::now();
            let mut lost_when = String::new();
            let mut change = false;
            let found = if might_ask(said) {
                let (messages, schema) = request(said, before, now);
                let body = crate::llm::json_request(&messages, schema, 0.0, 500);
                let answer: Value = rt.block_on(async {
                    let url = format!("http://127.0.0.1:{port}/v1/chat/completions");
                    reqwest::Client::new().post(url).json(&body).send().await.unwrap().json().await.unwrap()
                });
                let answer = serde_json::from_str(answer["choices"][0]["message"]["content"].as_str().unwrap()).unwrap();
                let heard = before.iter().map(|b| b.1).chain([*said]).collect::<Vec<_>>().join("\n");
                let found = items(&answer, &heard, now);
                change = asks_change(&answer, said);
                if found.iter().any(|i| i.lost_time) {
                    lost_when = answer.to_string();
                }
                found
            } else {
                Vec::new()
            };
            let has = |i: &Item, word: &str| i.text.to_lowercase().contains(word);
            let ok = match want {
                Nothing => found.is_empty() && !change,
                Change => found.is_empty() && change,
                Items(words) => found.len() == words.len() && found.iter().all(|i| i.due.is_none() && !i.lost_time) && !change && words.iter().all(|w| found.iter().any(|i| has(i, w))),
                At(word, right) => !change && matches!(&found[..], [i] if has(i, word) && i.due.is_some_and(|d| right(now, d))),
            };
            wrong += !ok as usize;
            let found: Vec<String> = found.iter().map(|i| format!("{} @ {}", i.text, i.due.map_or("-".into(), |d| d.format("%a %m-%d %H:%M").to_string()))).collect();
            let lost = if lost_when.is_empty() { String::new() } else { format!("  (time not understood: {lost_when})") };
            println!("{} {said}  =>  {}{lost}", if ok { "ok   " } else { "WRONG" }, found.join("; "));
        }
        println!("{} of {} right", all.len() - wrong, all.len());
        assert!(wrong * 20 <= all.len(), "more than one in twenty wrong");
    }
}
