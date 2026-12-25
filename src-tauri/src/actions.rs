//! Pulls action tags out of the model's streamed text:
//!   [hop] [sit] [sleep]                  body animations
//!   [focus 25]                           start a focus (pomodoro) timer
//!
//! Tokens arrive in arbitrary pieces, so a tag can be split across chunks.
//! The parser holds back a possible tag until it can tell whether it is one.
//! Only recognised tags are removed; other bracketed text passes through.

use crate::pet::Anim;

/// Longest bracketed text held back while waiting to see if it is a tag.
const MAX_TAG_LEN: usize = 160;

#[derive(Debug, PartialEq)]
pub enum Action {
    Anim(Anim),
    Focus { minutes: u32 },
    /// Save an English word to the word book.
    SaveWord(String),
    /// A made-up gesture ("[nuzzle]"), or a tag for something the model doesn't
    /// do itself ("[todo | milk]"): not shown, and does nothing.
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
    if raw.contains('|') && ["remind", "todo", "to-do", "to do"].iter().any(|t| lower.starts_with(t)) {
        return Some(Action::Gesture);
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
    fn focus_tags() {
        assert_eq!(parse_tag("focus"), Some(Action::Focus { minutes: 25 }));
        assert_eq!(parse_tag("focus 50"), Some(Action::Focus { minutes: 50 }));
        assert_eq!(parse_tag("focus 999"), None);
    }

    #[test]
    fn list_tags_do_nothing() {
        // The to-do list has its own way in (jot.rs).
        let (text, acts) = strip_all("Okay! [remind in 30m | drink water] [todo | milk] Bye.");
        assert_eq!(text, "Okay!   Bye.");
        assert_eq!(acts, vec![Action::Gesture, Action::Gesture]);
    }
}
