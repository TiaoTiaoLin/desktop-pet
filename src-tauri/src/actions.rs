//! Pulls action tags out of the model's streamed text:
//!   [hop] [sit] [sleep]                  body animations
//!   [remind in 30m | drink water]        a reminder after a delay
//!   [remind at 15:00 | call mom]         a reminder at a clock time
//!   [focus 25]                           start a focus (pomodoro) timer
//!
//! Tokens arrive in arbitrary pieces, so a tag can be split across chunks.
//! The parser holds back a possible tag until it can tell whether it is one.
//! Only recognised tags are removed; other bracketed text passes through.

use chrono::{DateTime, Duration, Local, TimeZone};

use crate::pet::Anim;

/// Longest bracketed text held back while waiting to see if it is a tag.
const MAX_TAG_LEN: usize = 160;

#[derive(Debug, PartialEq)]
pub enum When {
    /// After this many seconds.
    In(i64),
    /// At the next occurrence of this local clock time.
    At { hour: u32, minute: u32 },
}

impl When {
    pub fn resolve(&self, now: DateTime<Local>) -> DateTime<Local> {
        match *self {
            When::In(secs) => now + Duration::seconds(secs),
            When::At { hour, minute } => {
                let today = now.date_naive().and_hms_opt(hour, minute, 0).unwrap_or(now.naive_local());
                let at = Local.from_local_datetime(&today).earliest().unwrap_or(now);
                if at <= now { at + Duration::days(1) } else { at }
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Anim(Anim),
    Remind { when: When, text: String },
    /// A reminder tag whose time could not be understood.
    BadRemind,
    Focus { minutes: u32 },
    /// Save an English word to the word book.
    SaveWord(String),
    /// A made-up gesture ("[nuzzle]"): not shown, and does nothing.
    Gesture,
}

/// Gestures a model sometimes writes as tags though it was given only a few:
/// they're dropped rather than shown as "[nuzzle]".
const GESTURES: &[&str] = &[
    "nuzzle", "snuggle", "cuddle", "hug", "purr", "giggle", "smile", "blush", "wiggle", "bounce", "nod", "stretch", "sigh",
    "munch", "pat", "curl up", "tilt head", "beam", "cheer", "twirl", "peek", "listen", "think", "blink",
];

fn tag_to_anim(tag: &str) -> Option<Anim> {
    match tag {
        "hop" | "jump" | "happy" | "wave" => Some(Anim::Happy),
        "sit" => Some(Anim::Sit),
        "sleep" | "nap" | "yawn" => Some(Anim::Sleep),
        _ => None,
    }
}

/// Interprets the text between `[` and `]`, or returns None if it is not a tag.
pub fn parse_tag(inner: &str) -> Option<Action> {
    let raw = inner.trim();
    let lower = raw.to_lowercase();
    if let Some(anim) = tag_to_anim(&lower) {
        return Some(Action::Anim(anim));
    }
    if GESTURES.contains(&lower.as_str()) || GESTURES.iter().any(|g| lower.strip_suffix('s') == Some(g) || lower.strip_suffix("es") == Some(g)) {
        return Some(Action::Gesture);
    }
    if lower.starts_with("remind") {
        let rest = &raw["remind".len()..];
        let Some((spec, text)) = rest.split_once('|') else { return Some(Action::BadRemind) };
        let text = text.trim();
        return Some(match parse_when(spec) {
            Some(when) if !text.is_empty() => Action::Remind { when, text: text.to_string() },
            _ => Action::BadRemind,
        });
    }
    if let Some(rest) = lower.strip_prefix("save word") {
        let word = rest.trim_start_matches([' ', '|', ':']).trim().trim_matches(['"', '\'', '“', '”']);
        let ok = !word.is_empty() && word.len() <= 48 && word.chars().all(|c| c.is_ascii_alphabetic() || matches!(c, ' ' | '-' | '\''));
        return ok.then(|| Action::SaveWord(word.to_string()));
    }
    if let Some(rest) = lower.strip_prefix("focus") {
        let digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
        let minutes = if digits.is_empty() { 25 } else { digits.parse().ok()? };
        return (1..=180).contains(&minutes).then_some(Action::Focus { minutes });
    }
    None
}

fn parse_when(spec: &str) -> Option<When> {
    let s = spec.trim().to_lowercase();
    if let Some(rest) = s.strip_prefix("at ") {
        return parse_clock(rest.trim());
    }
    let rest = s.strip_prefix("in ").unwrap_or(&s);
    parse_duration(rest.trim()).map(When::In)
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
    (found && total > 0 && total <= 7 * 86400).then_some(total)
}

/// "15:00", "9:30", "3pm", "3:30 pm", "12am".
fn parse_clock(s: &str) -> Option<When> {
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
    (hour < 24 && m < 60).then_some(When::At { hour, minute: m })
}

#[derive(Default)]
pub struct ActionParser {
    pending: String,
}

impl ActionParser {
    /// Feeds a chunk; returns the text safe to show now and any actions found.
    pub fn push(&mut self, chunk: &str) -> (String, Vec<Action>) {
        let mut out = String::new();
        let mut actions = Vec::new();
        for c in chunk.chars() {
            if self.pending.is_empty() {
                if c == '[' {
                    self.pending.push(c);
                } else {
                    out.push(c);
                }
                continue;
            }
            if c == ']' {
                match parse_tag(&self.pending[1..]) {
                    Some(action) => actions.push(action),
                    None => {
                        out.push_str(&self.pending);
                        out.push(c);
                    }
                }
                self.pending.clear();
            } else if c == '[' {
                // A new bracket starts; the old one was not a tag.
                out.push_str(&self.pending);
                self.pending.clear();
                self.pending.push(c);
            } else if c == '\n' || self.pending.chars().count() >= MAX_TAG_LEN {
                out.push_str(&self.pending);
                out.push(c);
                self.pending.clear();
            } else {
                self.pending.push(c);
            }
        }
        (out, actions)
    }

    /// Returns whatever was held back at the end of the stream.
    pub fn finish(&mut self) -> String {
        std::mem::take(&mut self.pending)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip_all(text: &str) -> (String, Vec<Action>) {
        let mut p = ActionParser::default();
        let (mut out, acts) = p.push(text);
        out.push_str(&p.finish());
        (out, acts)
    }

    #[test]
    fn removes_animation_tags() {
        let (text, acts) = strip_all("[hop] Hi there!");
        assert_eq!(text, " Hi there!");
        assert_eq!(acts, vec![Action::Anim(Anim::Happy)]);
    }

    #[test]
    fn drops_made_up_gestures() {
        let (text, acts) = strip_all("oh hello there. [nuzzle] you did so much today [Giggles]");
        assert_eq!(text, "oh hello there.  you did so much today ");
        assert_eq!(acts, vec![Action::Gesture, Action::Gesture]);
        // Other bracketed words stay.
        assert_eq!(strip_all("the [sic] spelling").0, "the [sic] spelling");
    }

    #[test]
    fn saves_a_word() {
        let (text, acts) = strip_all("[save word | Serendipity] Saved it!");
        assert_eq!(text, " Saved it!");
        assert_eq!(acts, vec![Action::SaveWord("serendipity".into())]);
        assert_eq!(parse_tag("save word: give up"), Some(Action::SaveWord("give up".into())));
        assert_eq!(parse_tag("save word | 苹果"), None);
    }

    #[test]
    fn tag_split_across_chunks() {
        let mut p = ActionParser::default();
        let (a, acts_a) = p.push("Okay... [sl");
        let (b, acts_b) = p.push("eep]");
        assert_eq!(a, "Okay... ");
        assert_eq!(b, "");
        assert!(acts_a.is_empty());
        assert_eq!(acts_b, vec![Action::Anim(Anim::Sleep)]);
    }

    #[test]
    fn keeps_unknown_brackets() {
        let (text, acts) = strip_all("see [1] and [not a tag at all here]");
        assert_eq!(text, "see [1] and [not a tag at all here]");
        assert!(acts.is_empty());
    }

    #[test]
    fn unfinished_bracket_flushes_at_end() {
        let (text, _) = strip_all("ends with [ho");
        assert_eq!(text, "ends with [ho");
    }

    #[test]
    fn chinese_text_passes_through() {
        let (text, acts) = strip_all("好困呀～[nap]晚安");
        assert_eq!(text, "好困呀～晚安");
        assert_eq!(acts, vec![Action::Anim(Anim::Sleep)]);
    }

    #[test]
    fn reminder_tags() {
        let (text, acts) = strip_all("Okay! [remind in 30m | drink water] I'll tell you.");
        assert_eq!(text, "Okay!  I'll tell you.");
        assert_eq!(acts, vec![Action::Remind { when: When::In(1800), text: "drink water".into() }]);

        assert_eq!(
            parse_tag("remind at 3:30pm | call mom"),
            Some(Action::Remind { when: When::At { hour: 15, minute: 30 }, text: "call mom".into() })
        );
        assert_eq!(
            parse_tag("remind in 1h30m | stretch"),
            Some(Action::Remind { when: When::In(5400), text: "stretch".into() })
        );
        assert_eq!(
            parse_tag("remind in 10分钟 | 喝水"),
            Some(Action::Remind { when: When::In(600), text: "喝水".into() })
        );
        assert_eq!(parse_tag("remind tomorrow-ish | x"), Some(Action::BadRemind));
        assert_eq!(parse_tag("remind in 30m"), Some(Action::BadRemind));
    }

    #[test]
    fn focus_tags() {
        assert_eq!(parse_tag("focus"), Some(Action::Focus { minutes: 25 }));
        assert_eq!(parse_tag("focus 50"), Some(Action::Focus { minutes: 50 }));
        assert_eq!(parse_tag("focus 999"), None);
    }

    #[test]
    fn clock_times_resolve_to_the_next_occurrence() {
        let now = Local.with_ymd_and_hms(2026, 12, 9, 16, 0, 0).unwrap();
        let at = When::At { hour: 15, minute: 0 }.resolve(now);
        assert_eq!(at, Local.with_ymd_and_hms(2026, 12, 10, 15, 0, 0).unwrap());
        let later = When::At { hour: 18, minute: 0 }.resolve(now);
        assert_eq!(later, Local.with_ymd_and_hms(2026, 12, 9, 18, 0, 0).unwrap());
    }
}
