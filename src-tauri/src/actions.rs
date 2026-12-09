//! Pulls action tags such as `[hop]` out of the model's streamed text.
//!
//! Tokens arrive in arbitrary pieces, so a tag can be split across chunks
//! (`"[ho"` then `"p] hi"`). The parser holds back a possible tag until it can
//! tell whether it is one. Only known tags are removed; any other bracketed
//! text passes through untouched.

use crate::pet::Anim;

const MAX_TAG_LEN: usize = 12;

#[derive(Default)]
pub struct ActionParser {
    pending: String,
}

pub fn tag_to_anim(tag: &str) -> Option<Anim> {
    match tag.trim().to_lowercase().as_str() {
        "hop" | "jump" | "happy" | "wave" => Some(Anim::Happy),
        "sit" => Some(Anim::Sit),
        "sleep" | "nap" | "yawn" => Some(Anim::Sleep),
        _ => None,
    }
}

impl ActionParser {
    /// Feeds a chunk; returns the text safe to show now and any actions found.
    pub fn push(&mut self, chunk: &str) -> (String, Vec<Anim>) {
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
                let inner = &self.pending[1..];
                if let Some(anim) = tag_to_anim(inner) {
                    actions.push(anim);
                } else {
                    out.push_str(&self.pending);
                    out.push(c);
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

/// Removes known tags from a finished reply (used for stored history display).
#[cfg(test)]
fn strip_all(text: &str) -> (String, Vec<Anim>) {
    let mut p = ActionParser::default();
    let (mut out, acts) = p.push(text);
    out.push_str(&p.finish());
    (out, acts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_known_tags() {
        let (text, acts) = strip_all("[hop] Hi there!");
        assert_eq!(text, " Hi there!");
        assert_eq!(acts, vec![Anim::Happy]);
    }

    #[test]
    fn tag_split_across_chunks() {
        let mut p = ActionParser::default();
        let (a, acts_a) = p.push("Okay... [sl");
        let (b, acts_b) = p.push("eep]");
        assert_eq!(a, "Okay... ");
        assert_eq!(b, "");
        assert!(acts_a.is_empty());
        assert_eq!(acts_b, vec![Anim::Sleep]);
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
        assert_eq!(acts, vec![Anim::Sleep]);
    }
}
