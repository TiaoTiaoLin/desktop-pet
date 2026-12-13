//! Practice sentences for spelling and listening, set in everyday life in
//! Canada and at university. They come from, in order: the hand-written bank
//! (sentences.tsv), sentences the local AI wrote earlier (saved in mochi.db),
//! new ones from the local AI, and last WordNet's own examples. The AI's
//! sentences are checked by code before they're kept, like the travellers'.

use std::sync::OnceLock;

use rand::Rng;
use rand::seq::IndexedRandom;
use rusqlite::params;
use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Manager};

use super::quiz::{Forms, locate};
use crate::db::{Db, now};
use crate::llm::Message;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Bank,
    Ai,
    Wordnet,
}

#[derive(Clone, Debug, Serialize)]
pub struct Sentence {
    pub text: String,
    /// The Chinese translation, if known.
    pub zh: String,
    /// Where it happens, e.g. "Office hours"; empty for WordNet examples.
    pub scene: String,
    pub source: Source,
}

const BANK_TSV: &str = include_str!("../../sentences.tsv");

/// The hand-written bank: (target word, sentence).
fn bank() -> &'static [(String, Sentence)] {
    static BANK: OnceLock<Vec<(String, Sentence)>> = OnceLock::new();
    BANK.get_or_init(|| {
        BANK_TSV
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let mut f = l.split('\t');
                let (word, scene, text, zh) = (f.next()?, f.next()?, f.next()?, f.next()?);
                Some((word.trim().to_string(), Sentence { text: text.trim().into(), zh: zh.trim().into(), scene: scene.trim().into(), source: Source::Bank }))
            })
            .collect()
    })
}

/// A hand-written sentence with the word in it, in any of its forms.
pub fn from_bank(f: &Forms, rng: &mut impl Rng) -> Option<Sentence> {
    let fits: Vec<&Sentence> = bank()
        .iter()
        .filter(|(w, s)| w.eq_ignore_ascii_case(&f.word) || locate(&s.text, &f.forms).is_some())
        .map(|(_, s)| s)
        .filter(|s| locate(&s.text, &f.forms).is_some())
        .collect();
    fits.choose(rng).map(|s| (*s).clone())
}

// ---- sentences the AI wrote, kept for next time ----

pub fn create_table(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS practice_sentences (
             id INTEGER PRIMARY KEY,
             word TEXT NOT NULL COLLATE NOCASE,
             text TEXT NOT NULL,
             zh TEXT NOT NULL,
             scene TEXT NOT NULL,
             created_at INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS practice_sentences_word ON practice_sentences (word);",
    )
}

impl Db {
    pub fn sentences_for(&self, word: &str) -> Vec<Sentence> {
        let c = self.conn();
        let Ok(mut q) = c.prepare("SELECT text, zh, scene FROM practice_sentences WHERE word = ?1") else { return Vec::new() };
        q.query_map(params![word], |r| Ok(Sentence { text: r.get(0)?, zh: r.get(1)?, scene: r.get(2)?, source: Source::Ai }))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    pub fn sentence_add(&self, word: &str, s: &Sentence) -> Result<(), String> {
        let c = self.conn();
        let exists: bool = c
            .query_row("SELECT 1 FROM practice_sentences WHERE word = ?1 AND text = ?2", params![word, s.text], |_| Ok(()))
            .is_ok();
        if exists {
            return Ok(());
        }
        c.execute(
            "INSERT INTO practice_sentences (word, text, zh, scene, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![word, s.text, s.zh, s.scene, now()],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }
}

/// A saved AI sentence for the word, if any.
pub fn from_saved(db: &Db, f: &Forms, rng: &mut impl Rng) -> Option<Sentence> {
    let saved: Vec<Sentence> = db.sentences_for(&f.word).into_iter().filter(|s| locate(&s.text, &f.forms).is_some()).collect();
    saved.choose(rng).cloned()
}

// ---- checking a sentence ----

/// A sentence fit to be read aloud and typed: plain English, 6–28 words,
/// no digits, properly ended, with the word in it.
pub fn fits(text: &str, f: &Forms) -> bool {
    let text = text.trim();
    let words = text.split_whitespace().count();
    (6..=28).contains(&words)
        && text.ends_with(['.', '?', '!'])
        && text.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && text.chars().all(|c| c.is_ascii_alphabetic() || " ,.'?!-;:".contains(c))
        && locate(text, &f.forms).is_some()
}

/// Straightens curly quotes and spaces the model sometimes uses.
pub(crate) fn tidy(text: &str) -> String {
    text.trim()
        .replace(['\u{2019}', '\u{2018}'], "'")
        .replace(['\u{201c}', '\u{201d}', '"'], "")
        .replace(['\u{2014}', '\u{2013}'], ", ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" ,", ",")
        .replace(",,", ",")
}

// ---- asking the local AI ----

const SCENES: &str = "Canadian daily life (a coffee shop, public transit, the grocery store, renting an apartment, winter weather, \
the bank, a walk-in clinic, a part-time job, neighbours, hockey, holidays) and university life (a lecture, a seminar, \
office hours, an assignment, a lab, the library, an exam, residence, student loans, a co-op job)";

/// Asks the local AI for two sentences per word, and keeps the ones that pass
/// the checks. Returns how many it kept.
pub async fn write(app: &AppHandle, words: &[Forms]) -> usize {
    if words.is_empty() || !crate::llm::chat_ready(app) {
        return 0;
    }
    let db = app.state::<std::sync::Arc<Db>>();
    generate(&crate::llm::Local(app), words).await.iter().filter(|(w, s)| db.sentence_add(w, s).is_ok()).count()
}

/// The sentences the AI wrote that pass the checks, each with its word.
pub(crate) async fn generate(ai: &impl crate::llm::JsonAi, words: &[Forms]) -> Vec<(String, Sentence)> {
    let list: Vec<String> = words.iter().map(|f| format!("- {} ({})", f.word, f.zh)).collect();
    let task = format!(
        "Write practice sentences for an English learner: a university student living in Canada. For each word below, \
         write 2 sentences that use the word with the meaning given, each in a different scene from {SCENES}: one from \
         daily life and one from university life.\n\
         Rules: natural, everyday Canadian English with Canadian spelling. 8 to 20 words each. Use the word exactly once; \
         a plural or past form is fine. Write numbers as words, never digits. No quotation marks, no names of people. \
         Give the scene in two or three words, and a natural Simplified Chinese translation.\n\nWords:\n{}",
        list.join("\n")
    );
    let schema = json!({
        "type": "object",
        "properties": {
            "items": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "word": { "type": "string" },
                        "sentences": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "scene": { "type": "string" },
                                    "text": { "type": "string" },
                                    "zh": { "type": "string" }
                                },
                                "required": ["scene", "text", "zh"]
                            }
                        }
                    },
                    "required": ["word", "sentences"]
                }
            }
        },
        "required": ["items"]
    });
    let messages = [
        Message::new("system", "You write clear example sentences for English learners. Reply with JSON only."),
        Message::new("user", task),
    ];
    let Ok(reply) = ai.json(&messages, schema, 0.8, 200 * words.len() as u32 + 100).await else {
        return Vec::new();
    };
    let mut kept = Vec::new();
    for item in reply["items"].as_array().into_iter().flatten() {
        let Some(f) = item["word"].as_str().and_then(|w| words.iter().find(|f| f.word.eq_ignore_ascii_case(w.trim()))) else { continue };
        for s in item["sentences"].as_array().into_iter().flatten() {
            let text = tidy(s["text"].as_str().unwrap_or_default());
            if !fits(&text, f) {
                continue;
            }
            let scene = tidy(s["scene"].as_str().unwrap_or_default());
            let scene = scene.trim_end_matches('.').chars().take(30).collect::<String>();
            let scene = capitalize(&scene);
            let zh = s["zh"].as_str().unwrap_or_default().trim().to_string();
            kept.push((f.word.clone(), Sentence { text, zh, scene, source: Source::Ai }));
        }
    }
    kept
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// ---- WordNet, the last resort ----

/// One of WordNet's examples with the word in it, made into a sentence.
pub fn from_wordnet(conn: &rusqlite::Connection, f: &Forms, rng: &mut impl Rng) -> Option<Sentence> {
    let mut q = conn
        .prepare_cached("SELECT e.text FROM wn_sense s JOIN wn_example e ON e.synset = s.synset WHERE s.lemma = ?1 LIMIT 30")
        .ok()?;
    let examples: Vec<String> = q.query_map(params![f.word], |r| r.get(0)).ok()?.flatten().collect();
    let usable: Vec<String> = examples
        .into_iter()
        .map(|e| {
            let e = tidy(&e);
            let e = capitalize(&e);
            if e.ends_with(['.', '?', '!']) { e } else { format!("{e}.") }
        })
        .filter(|e| e.split_whitespace().count() >= 4 && e.chars().all(|c| c.is_ascii_alphabetic() || " ,.'?!-;:".contains(c)))
        .filter(|e| locate(e, &f.forms).is_some())
        .collect();
    usable.choose(rng).map(|text| Sentence { text: text.clone(), zh: String::new(), scene: String::new(), source: Source::Wordnet })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forms_of(word: &str, extra: &[(char, &str)]) -> Forms {
        let mut forms = vec![('0', word.to_string())];
        forms.extend(extra.iter().map(|(c, f)| (*c, f.to_string())));
        Forms { word: word.into(), zh: String::new(), forms }
    }

    #[test]
    fn every_bank_sentence_has_its_word_and_reads_cleanly() {
        assert!(bank().len() >= 150, "{} sentences", bank().len());
        for (word, s) in bank() {
            let words = s.text.split_whitespace().count();
            assert!((6..=28).contains(&words), "length: {}", s.text);
            assert!(s.text.ends_with(['.', '?', '!']), "ending: {}", s.text);
            assert!(!s.text.chars().any(|c| c.is_ascii_digit()), "digits: {}", s.text);
            assert!(!s.zh.is_empty() && !s.scene.is_empty(), "translation and scene: {}", s.text);
            // The word itself, or an obvious form of it.
            let lower = s.text.to_lowercase();
            let stem: String = word.chars().take(word.len().saturating_sub(1).max(3)).collect();
            assert!(lower.contains(&stem.to_lowercase()), "{word} not in: {}", s.text);
        }
    }

    #[test]
    fn finds_bank_sentences_by_any_form() {
        let mut rng = rand::rng();
        let f = forms_of("cancel", &[('d', "cancelled"), ('p', "cancelled")]);
        let s = from_bank(&f, &mut rng).unwrap();
        assert!(s.text.contains("cancelled"));
        assert_eq!(s.source, Source::Bank);
        assert!(from_bank(&forms_of("zebra", &[]), &mut rng).is_none());
    }

    #[test]
    fn checks_what_the_ai_writes() {
        let f = forms_of("deadline", &[('s', "deadlines")]);
        assert!(fits("The deadline for the lab report is next Monday.", &f));
        assert!(fits("All my deadlines fall in the same week, sadly.", &f));
        assert!(!fits("The deadline is at 5 pm.", &f), "digits and too short");
        assert!(!fits("We met at the coffee shop near campus yesterday.", &f), "the word is missing");
        assert!(!fits("the deadline for the lab report is next Monday.", &f), "no capital");
        assert!(!fits("The deadline for the lab report is next Monday", &f), "no full stop");
        assert_eq!(tidy("  It\u{2019}s  \u{201c}late\u{201d} \u{2014} sorry. "), "It's late, sorry.");
    }

    #[test]
    fn keeps_ai_sentences_for_next_time() {
        let db = Db::in_memory();
        let f = forms_of("deadline", &[]);
        let s = Sentence { text: "The deadline is next Monday morning.".into(), zh: "截止日期是下周一上午。".into(), scene: "Assignment".into(), source: Source::Ai };
        db.sentence_add("deadline", &s).unwrap();
        db.sentence_add("deadline", &s).unwrap();
        assert_eq!(db.sentences_for("Deadline").len(), 1);
        let mut rng = rand::rng();
        assert_eq!(from_saved(&db, &f, &mut rng).unwrap().scene, "Assignment");
    }
}
