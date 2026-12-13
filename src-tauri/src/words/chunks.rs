//! Word chunks (语块): the phrases a word lives in, like "meet a deadline",
//! "take notes" or "interested in", each in a sentence from everyday life in
//! Canada or at university. A question blanks one word of the chunk (the
//! verb, preposition or adjective learners mix up) and offers three wrong
//! words that are stored with the chunk: picked by hand for the hand-written
//! set, and for the AI's chunks, checked by a second AI pass that drops any
//! candidate that could also be right ("got advice" as well as "took advice").
//!
//! Chunks come from the hand-written set (chunks.tsv), then ones the local
//! AI wrote earlier (saved in mochi.db), then new ones from the local AI.

use std::sync::OnceLock;

use rand::Rng;
use rand::seq::SliceRandom;
use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Manager};

use super::dict::exchange;
use super::quiz::{self, Forms, Kind, Question, locate};
use crate::db::{Db, now};
use crate::llm::Message;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GapType {
    Verb,
    Preposition,
    Adjective,
}

impl GapType {
    fn parse(s: &str) -> Option<GapType> {
        match s.trim().to_lowercase().as_str() {
            "verb" | "v" => Some(GapType::Verb),
            "preposition" | "prep" | "particle" | "adverb particle" => Some(GapType::Preposition),
            "adjective" | "adj" => Some(GapType::Adjective),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            GapType::Verb => "verb",
            GapType::Preposition => "preposition",
            GapType::Adjective => "adjective",
        }
    }

    /// Words learners mix up in this kind of slot: the wrong options.
    fn confusables(self) -> &'static [&'static str] {
        match self {
            GapType::Verb => &[
                "make", "do", "take", "have", "give", "get", "put", "keep", "pay", "catch", "hold", "set", "bring", "go", "come", "break", "raise",
                "reach", "meet", "open", "run", "turn", "play", "find",
            ],
            GapType::Preposition => &["in", "on", "at", "for", "to", "with", "of", "from", "about", "by", "into", "out", "up", "over", "off"],
            GapType::Adjective => &["heavy", "strong", "big", "large", "high", "hard", "deep", "thick", "great", "fast", "tall", "wide", "long"],
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Chunk {
    /// "meet a deadline".
    pub chunk: String,
    /// The word of the chunk that is blanked: "meet".
    pub gap: String,
    pub gap_type: GapType,
    /// Words that are clearly wrong in the blank (base forms): the wrong options.
    pub wrong: Vec<String>,
    pub scene: String,
    pub sentence: String,
    /// The chunk and the sentence in Chinese.
    pub chunk_zh: String,
    pub sentence_zh: String,
}

/// What a word's dictionary card shows about its chunks.
#[derive(Clone, Debug, Serialize)]
pub struct ChunkView {
    pub chunk: String,
    pub zh: String,
    pub sentence: String,
}

const BANK_TSV: &str = include_str!("../../chunks.tsv");

/// The hand-written chunks: (word, chunk).
pub(crate) fn bank() -> &'static [(String, Chunk)] {
    static BANK: OnceLock<Vec<(String, Chunk)>> = OnceLock::new();
    BANK.get_or_init(|| {
        BANK_TSV
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').map(str::trim).collect();
                if f.len() < 9 {
                    return None;
                }
                Some((
                    f[0].to_string(),
                    Chunk {
                        chunk: f[1].into(),
                        gap: f[2].into(),
                        gap_type: GapType::parse(f[3])?,
                        wrong: split_list(f[4]),
                        scene: f[5].into(),
                        sentence: f[6].into(),
                        chunk_zh: f[7].into(),
                        sentence_zh: f[8].into(),
                    },
                ))
            })
            .collect()
    })
}

fn split_list(s: &str) -> Vec<String> {
    s.split(',').map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect()
}

/// Whether a chunk is about this word: filed under it, or the word is in the chunk.
fn about(key: &str, c: &Chunk, f: &Forms) -> bool {
    key.eq_ignore_ascii_case(&f.word) || locate(&c.chunk, &f.forms).is_some()
}

/// The hand-written chunks for a word.
pub fn from_bank(f: &Forms) -> Vec<Chunk> {
    bank().iter().filter(|(k, c)| about(k, c, f)).map(|(_, c)| c.clone()).collect()
}

// ---- chunks the AI wrote, kept for next time ----

pub fn create_table(conn: &Connection) -> rusqlite::Result<()> {
    // An early version kept "also right" words instead of wrong ones: start over.
    let old: bool = conn
        .query_row("SELECT 1 FROM pragma_table_info('practice_chunks') WHERE name = 'also_ok'", [], |_| Ok(()))
        .is_ok();
    if old {
        conn.execute_batch("DROP TABLE practice_chunks;")?;
    }
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS practice_chunks (
             id INTEGER PRIMARY KEY,
             word TEXT NOT NULL COLLATE NOCASE,
             chunk TEXT NOT NULL,
             gap TEXT NOT NULL,
             gap_type TEXT NOT NULL,
             wrong TEXT NOT NULL,
             scene TEXT NOT NULL,
             sentence TEXT NOT NULL,
             chunk_zh TEXT NOT NULL,
             sentence_zh TEXT NOT NULL,
             created_at INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS practice_chunks_word ON practice_chunks (word);",
    )
}

impl Db {
    pub fn chunks_for(&self, word: &str) -> Vec<Chunk> {
        let c = self.conn();
        let Ok(mut q) = c.prepare(
            "SELECT chunk, gap, gap_type, wrong, scene, sentence, chunk_zh, sentence_zh FROM practice_chunks WHERE word = ?1",
        ) else {
            return Vec::new();
        };
        q.query_map(params![word], |r| {
            let gap_type: String = r.get(2)?;
            let wrong: String = r.get(3)?;
            Ok((gap_type, wrong, r.get(0)?, r.get(1)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))
        })
        .map(|rows| {
            rows.flatten()
                .filter_map(|(t, wrong, chunk, gap, scene, sentence, chunk_zh, sentence_zh)| {
                    Some(Chunk { chunk, gap, gap_type: GapType::parse(&t)?, wrong: split_list(&wrong), scene, sentence, chunk_zh, sentence_zh })
                })
                .collect()
        })
        .unwrap_or_default()
    }

    pub fn chunk_add(&self, word: &str, c: &Chunk) -> Result<(), String> {
        let conn = self.conn();
        let exists = conn
            .query_row("SELECT 1 FROM practice_chunks WHERE word = ?1 AND sentence = ?2", params![word, c.sentence], |_| Ok(()))
            .is_ok();
        if exists {
            return Ok(());
        }
        conn.execute(
            "INSERT INTO practice_chunks (word, chunk, gap, gap_type, wrong, scene, sentence, chunk_zh, sentence_zh, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![word, c.chunk, c.gap, c.gap_type.name(), c.wrong.join(","), c.scene, c.sentence, c.chunk_zh, c.sentence_zh, now()],
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }
}

/// Every chunk known for a word: hand-written first, then saved ones.
pub fn known(db: &Db, f: &Forms) -> Vec<Chunk> {
    let mut all = from_bank(f);
    for c in db.chunks_for(&f.word) {
        if !all.iter().any(|a| a.chunk.eq_ignore_ascii_case(&c.chunk)) {
            all.push(c);
        }
    }
    all
}

/// For the dictionary card: each chunk once, with its meaning and an example.
pub fn views(db: &Db, f: &Forms) -> Vec<ChunkView> {
    known(db, f).into_iter().map(|c| ChunkView { chunk: c.chunk, zh: c.chunk_zh, sentence: c.sentence }).collect()
}

// ---- questions ----

/// The forms of a word as the dictionary knows them, or just the word.
fn forms_or_plain(conn: &Connection, word: &str) -> Forms {
    quiz::forms(conn, word).unwrap_or_else(|| Forms { word: word.to_lowercase(), zh: String::new(), forms: vec![('0', word.to_lowercase())] })
}

/// `base` in the same form as a word with form code `code` ("p" past...), if it has one.
fn inflect(conn: &Connection, base: &str, code: char) -> Option<String> {
    if code == '0' {
        return Some(base.to_string());
    }
    let ex: String = conn.query_row("SELECT exchange FROM entry WHERE word = ?1", params![base], |r| r.get(0)).ok()?;
    exchange(&ex).into_iter().find(|(c, _)| *c == code).map(|(_, f)| f)
}

/// A pick-one question from a chunk: the sentence with the chunk's gap
/// blanked, the gap's word in the form the sentence uses, and three of the
/// chunk's wrong words, in the same form.
pub fn question(conn: &Connection, f: &Forms, c: &Chunk, rng: &mut impl Rng) -> Option<Question> {
    let gap = forms_or_plain(conn, &c.gap);
    // The gap must be another word than the one being practised.
    if f.forms.iter().any(|(_, w)| w.eq_ignore_ascii_case(&c.gap)) {
        return None;
    }
    let (start, token, code) = locate(&c.sentence, &gap.forms)?;
    let blanked = format!("{}____{}", &c.sentence[..start], &c.sentence[start + token.len()..]);
    let capital = token.chars().next().is_some_and(char::is_uppercase);
    let shape = |w: String| if capital { capitalize(&w) } else { w };

    let mut pool: Vec<&String> = c.wrong.iter().collect();
    pool.shuffle(rng);
    let right_base = gap.word.to_lowercase();
    let mut wrong: Vec<String> = Vec::new();
    for base in pool {
        if *base == right_base {
            continue;
        }
        // A wrong verb in the sentence's form ("took" for "made"); as it is if it has no such form.
        let form = shape(inflect(conn, base, code).unwrap_or_else(|| base.clone()));
        if form.eq_ignore_ascii_case(token) || wrong.contains(&form) {
            continue;
        }
        wrong.push(form);
        if wrong.len() == 3 {
            break;
        }
    }
    if wrong.len() < 3 {
        return None;
    }
    let at = rng.random_range(0..=3);
    let mut options = wrong;
    options.insert(at, token.to_string());
    Some(Question {
        word: f.word.clone(),
        kind: Kind::Chunk,
        prompt: "Which word completes the chunk?".into(),
        detail: Some(blanked),
        options,
        answer: at,
        explain: if c.chunk_zh.is_empty() { c.chunk.clone() } else { format!("{} · {}", c.chunk, c.chunk_zh) },
        answer_text: None,
        audio: Some(c.sentence.clone()),
        hint: None,
        translation: (!c.sentence_zh.is_empty()).then(|| c.sentence_zh.clone()),
        scene: (!c.scene.is_empty()).then(|| c.scene.clone()),
        expand: None,
        polish: None,
    })
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// A chunk question for the word from what's known (bank or saved), if any works.
pub fn from_known(conn: &Connection, db: &Db, f: &Forms, rng: &mut impl Rng) -> Option<Question> {
    let mut all = known(db, f);
    all.shuffle(rng);
    all.iter().find_map(|c| question(conn, f, c, rng))
}

// ---- asking the local AI ----

/// Asks the local AI for two chunks per word, each in a sentence; keeps the
/// ones that pass the checks; then has it judge the wrong options (see
/// `judge`). Returns how many chunks it kept.
pub async fn write(app: &AppHandle, words: &[Forms]) -> usize {
    if words.is_empty() || !crate::llm::chat_ready(app) {
        return 0;
    }
    let blank = |chunks: &[Chunk]| app.state::<super::Words>().with_dict(app, |conn| blanks(conn, chunks)).unwrap_or_default();
    let judged = generate(&crate::llm::Local(app), words, blank).await;
    let db = app.state::<std::sync::Arc<Db>>();
    judged.iter().filter(|(w, c)| db.chunk_add(w, c).is_ok()).count()
}

/// Each chunk's sentence with its gap blanked (see `blank_gap`).
pub(crate) fn blanks(conn: &Connection, chunks: &[Chunk]) -> Vec<Option<String>> {
    chunks.iter().map(|c| blank_gap(&c.sentence, &forms_or_plain(conn, &c.gap))).collect()
}

/// The chunks the AI wrote that pass the checks and kept three judged wrong
/// options, each with its word. `blank` blanks their sentences (it needs the
/// dictionary).
pub(crate) async fn generate(
    ai: &impl crate::llm::JsonAi,
    words: &[Forms],
    blank: impl FnOnce(&[Chunk]) -> Vec<Option<String>>,
) -> Vec<(String, Chunk)> {
    let list: Vec<String> = words.iter().map(|f| format!("- {} ({})", f.word, f.zh)).collect();
    let task = format!(
        "For each word below, give 2 common English word chunks (collocations) that a learner should know: phrases of 2 to 5 \
         words such as \"meet a deadline\", \"take notes\", \"pay attention to\" or \"interested in\". Use each chunk in a sentence \
         set in the life of a university student in Canada: either daily life (transit, renting, winter, a coffee shop, a \
         part-time job, the bank, a clinic) or university (a lecture, office hours, an assignment, a lab, the library, an exam, \
         residence, a co-op job).\n\
         For each chunk:\n\
         - gap: one word of the chunk, NOT the word itself, that learners often get wrong: its verb (make, take, do, pay...) \
         or its preposition (in, on, for, to...). Choose chunks where only that word fits naturally.\n\
         - gap_type: verb or preposition.\n\
         - sentence: 8 to 20 words of natural Canadian English that uses the chunk; a past or plural form is fine. Write \
         numbers as words, no quotation marks, no names of people.\n\
         - scene: two or three words. chunk_zh: the chunk's meaning in Simplified Chinese. sentence_zh: the sentence in \
         Simplified Chinese.\n\nWords:\n{}",
        list.join("\n")
    );
    let item = json!({
        "type": "object",
        "properties": {
            "chunk": { "type": "string" },
            "gap": { "type": "string" },
            "gap_type": { "type": "string", "enum": ["verb", "preposition"] },
            "scene": { "type": "string" },
            "sentence": { "type": "string" },
            "chunk_zh": { "type": "string" },
            "sentence_zh": { "type": "string" }
        },
        "required": ["chunk", "gap", "gap_type", "scene", "sentence", "chunk_zh", "sentence_zh"]
    });
    let schema = json!({
        "type": "object",
        "properties": {
            "items": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": { "word": { "type": "string" }, "chunks": { "type": "array", "items": item } },
                    "required": ["word", "chunks"]
                }
            }
        },
        "required": ["items"]
    });
    let messages = [
        Message::new("system", "You teach English collocations to Chinese-speaking learners. Reply with JSON only."),
        Message::new("user", task),
    ];
    let Ok(reply) = ai.json(&messages, schema, 0.7, 240 * words.len() as u32 + 100).await else {
        return Vec::new();
    };
    let mut found: Vec<(String, Chunk)> = Vec::new();
    for it in reply["items"].as_array().into_iter().flatten() {
        let Some(f) = it["word"].as_str().and_then(|w| words.iter().find(|f| f.word.eq_ignore_ascii_case(w.trim()))) else { continue };
        for c in it["chunks"].as_array().into_iter().flatten() {
            if let Some(chunk) = checked(c, f) {
                found.push((f.word.clone(), chunk));
            }
        }
    }
    judge(ai, found, blank).await
}

/// A chunk from the AI, if it holds together: a short chunk with the word in
/// it, a gap that is its verb (the chunk's first word: "MEET a deadline") or
/// one of the prepositions quizzed ("apply FOR a job"), never the word itself
/// or an article or noun ("schedule A meeting"), and a clean sentence with
/// the word. Its wrong options come later, from `judge`.
fn checked(c: &serde_json::Value, f: &Forms) -> Option<Chunk> {
    let text = |k: &str| c[k].as_str().unwrap_or_default().trim().to_string();
    let chunk = text("chunk").to_lowercase();
    let gap = text("gap").to_lowercase();
    let gap_type = GapType::parse(&text("gap_type")).filter(|t| *t != GapType::Adjective)?;
    let sentence = super::sentences::tidy(&text("sentence"));
    let words = chunk.split_whitespace().count();
    let tokens: Vec<&str> = chunk.split(|ch: char| !ch.is_ascii_alphabetic() && ch != '-').filter(|w| !w.is_empty()).collect();
    let in_chunk = tokens.contains(&gap.as_str());
    let is_word = |w: &str| f.forms.iter().any(|(_, form)| form.eq_ignore_ascii_case(w));
    let has_word = tokens.iter().any(|w| is_word(w));
    let gap_fits = match gap_type {
        GapType::Verb => tokens.first() == Some(&gap.as_str()),
        _ => gap_type.confusables().contains(&gap.as_str()),
    };
    if !(2..=6).contains(&words) || gap.is_empty() || !in_chunk || is_word(&gap) || !has_word || !gap_fits || !super::sentences::fits(&sentence, f) {
        return None;
    }
    let scene = text("scene");
    let scene = capitalize(scene.trim_end_matches('.').chars().take(30).collect::<String>().as_str());
    Some(Chunk { chunk, gap, gap_type, wrong: Vec::new(), scene, sentence, chunk_zh: text("chunk_zh"), sentence_zh: text("sentence_zh") })
}

/// Six words people confuse in the chunk's slot, to be judged.
fn candidates(c: &Chunk, rng: &mut impl Rng) -> Vec<String> {
    let mut pool: Vec<&str> = c.gap_type.confusables().iter().copied().filter(|w| *w != c.gap).collect();
    pool.shuffle(rng);
    pool.into_iter().take(6).map(String::from).collect()
}

/// Asks the local AI whether each candidate wrong option would in fact also
/// be right in the sentence, and keeps the clear misfits as wrong options.
/// Chunks left with fewer than three are dropped.
pub(crate) async fn judge(
    ai: &impl crate::llm::JsonAi,
    found: Vec<(String, Chunk)>,
    blank: impl FnOnce(&[Chunk]) -> Vec<Option<String>>,
) -> Vec<(String, Chunk)> {
    if found.is_empty() {
        return found;
    }
    // Each sentence with its gap blanked; chunks whose gap isn't in their
    // sentence couldn't make a question, so they go now.
    let chunks: Vec<Chunk> = found.iter().map(|(_, c)| c.clone()).collect();
    let blanked = blank(&chunks);
    let found: Vec<(String, Chunk, String)> =
        found.into_iter().zip(blanked).filter_map(|((w, c), b)| b.map(|b| (w, c, b))).collect();
    if found.is_empty() {
        return Vec::new();
    }
    let cands: Vec<Vec<String>> = {
        let mut rng = rand::rng();
        found.iter().map(|(_, c, _)| candidates(c, &mut rng)).collect()
    };
    // One sentence per candidate, the candidate in capitals: a 4B model
    // judges these one by one far better than it lists the ones that fit.
    let mut tried: Vec<(usize, &str)> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    for (i, ((_, _, blanked), cand)) in found.iter().zip(&cands).enumerate() {
        for w in cand {
            tried.push((i, w));
            lines.push(format!("{}. {}", lines.len() + 1, blanked.replacen("____", &w.to_uppercase(), 1)));
        }
    }
    let (messages, schema, max_tokens) = judge_request(&lines);
    let Ok(reply) = ai.json(&messages, schema, 0.0, max_tokens).await else {
        return Vec::new();
    };
    // Only a clear "no" makes a wrong option; anything unanswered is dropped.
    let mut wrong: Vec<Vec<String>> = vec![Vec::new(); found.len()];
    let mut seen = vec![false; tried.len()];
    for a in reply["answers"].as_array().into_iter().flatten() {
        let Some(n) = a["id"].as_u64().and_then(|n| (n as usize).checked_sub(1)).filter(|n| *n < tried.len()) else { continue };
        if a["natural"].as_bool() == Some(false) && !seen[n] {
            let (i, w) = tried[n];
            wrong[i].push(w.to_string());
        }
        seen[n] = true;
    }
    found
        .into_iter()
        .zip(wrong)
        .filter_map(|((w, mut c, _), wrong)| {
            c.wrong = wrong;
            (c.wrong.len() >= 3).then_some((w, c))
        })
        .collect()
}

/// The judging request for numbered sentences ("1. ... MAKE ..."): the
/// messages, the schema and a length.
pub(crate) fn judge_request(lines: &[String]) -> ([Message; 2], serde_json::Value, u32) {
    let task = format!(
        "In each sentence below, one word is in capitals. Ignore verb tense and agreement (\"he make\" is fine). Is the word \
         in capitals a natural choice that a native speaker would use in that sentence, with the same sensible meaning? \
         Answer for every sentence.\n\n{}",
        lines.join("\n")
    );
    let schema = json!({
        "type": "object",
        "properties": {
            "answers": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": { "id": { "type": "integer" }, "natural": { "type": "boolean" } },
                    "required": ["id", "natural"]
                }
            }
        },
        "required": ["answers"]
    });
    let messages = [
        Message::new("system", "You are a careful English teacher checking quiz answers. Reply with JSON only."),
        Message::new("user", task),
    ];
    (messages, schema, 20 * lines.len() as u32 + 100)
}

/// The sentence with the gap's word (in whatever form it takes) blanked.
fn blank_gap(sentence: &str, gap: &Forms) -> Option<String> {
    let (start, token, _) = locate(sentence, &gap.forms)?;
    Some(format!("{}____{}", &sentence[..start], &sentence[start + token.len()..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::dict::tests::sample;

    fn plain(word: &str) -> Forms {
        Forms { word: word.into(), zh: String::new(), forms: vec![('0', word.into())] }
    }

    #[test]
    fn every_bank_chunk_holds_together() {
        assert!(bank().len() >= 60, "{} chunks", bank().len());
        // The past forms the bank's sentences use.
        let past = [("make", "made"), ("take", "took"), ("hold", "holds"), ("raise", "raised"), ("catch", "caught"), ("do", "does"), ("give", "gave"), ("pay", "paid"), ("get", "got"), ("meet", "met")];
        for (word, c) in bank() {
            let lower = c.sentence.to_lowercase();
            let stem: String = word.chars().take(word.len().saturating_sub(1).max(3)).collect();
            assert!(lower.contains(&stem.to_lowercase()), "{word} not in: {}", c.sentence);
            assert!(c.chunk.split_whitespace().any(|w| w == c.gap), "gap {} not in chunk {}", c.gap, c.chunk);
            assert!(!c.gap.eq_ignore_ascii_case(word), "the gap is the word itself: {}", c.chunk);
            let gap_stem: String = c.gap.chars().take(c.gap.len().saturating_sub(1).max(2)).collect();
            let has_gap = lower.split(|ch: char| !ch.is_ascii_alphabetic()).any(|w| {
                w.starts_with(&gap_stem) || past.iter().any(|(b, p)| *b == c.gap && w == *p)
            });
            assert!(has_gap, "gap {} not in: {}", c.gap, c.sentence);
            assert!(!c.sentence.chars().any(|ch| ch.is_ascii_digit()), "digits: {}", c.sentence);
            assert!(!c.chunk_zh.is_empty() && !c.sentence_zh.is_empty() && !c.scene.is_empty(), "{}", c.chunk);
            assert!(c.wrong.len() >= 3 && !c.wrong.contains(&c.gap), "{} needs three wrong words, not its own gap", c.chunk);
        }
    }

    #[test]
    fn finds_chunks_by_word_or_by_the_chunk() {
        assert!(from_bank(&plain("deadline")).len() >= 2);
        // "make friends" is filed under "friend" and found through the plural.
        let friend = Forms { word: "friend".into(), zh: String::new(), forms: vec![('0', "friend".into()), ('s', "friends".into())] };
        assert!(from_bank(&friend).iter().any(|c| c.chunk == "make friends"));
    }

    #[test]
    fn a_chunk_question_offers_only_its_wrong_words() {
        let conn = sample();
        let mut rng = rand::rng();
        let f = plain("appointment");
        let c = from_bank(&f).into_iter().find(|c| c.chunk == "make an appointment").unwrap();
        for _ in 0..30 {
            let q = question(&conn, &f, &c, &mut rng).unwrap();
            assert_eq!(q.options[q.answer], "make");
            assert_eq!(q.options.len(), 4);
            for (i, o) in q.options.iter().enumerate() {
                if i != q.answer {
                    assert!(["do", "take", "give"].contains(&o.as_str()), "{o} isn't one of its wrong words");
                }
            }
            assert!(q.detail.as_deref().unwrap().contains("to ____ an appointment"));
        }
    }

    #[test]
    fn checks_what_the_ai_writes() {
        let f = plain("deadline");
        let good = json!({ "chunk": "Meet a deadline", "gap": "meet", "gap_type": "verb", "scene": "assignment",
            "sentence": "I worked all weekend to meet the deadline for my lab report.", "chunk_zh": "赶上截止日期", "sentence_zh": "……" });
        let c = checked(&good, &f).unwrap();
        assert_eq!((c.chunk.as_str(), c.scene.as_str()), ("meet a deadline", "Assignment"));
        let mut adjective = good.clone();
        adjective["gap_type"] = json!("adjective");
        assert!(checked(&adjective, &f).is_none(), "adjective chunks are too loose to quiz");
        let meet = Forms { word: "meet".into(), zh: String::new(), forms: vec![('0', "meet".into()), ('p', "met".into())] };
        assert_eq!(blank_gap("Yesterday I met the deadline.", &meet).as_deref(), Some("Yesterday I ____ the deadline."));
        assert_eq!(blank_gap("I meet friends.", &meet).as_deref(), Some("I ____ friends."));
        assert_eq!(blank_gap("We meeting soon.", &meet), None);
        let mut bad = good.clone();
        bad["gap"] = json!("deadline");
        assert!(checked(&bad, &f).is_none(), "the gap can't be the word itself");
        let mut bad = good.clone();
        bad["gap"] = json!("extend");
        assert!(checked(&bad, &f).is_none(), "the gap must be in the chunk");
        let mut bad = good.clone();
        bad["gap"] = json!("a");
        assert!(checked(&bad, &f).is_none(), "an article is no verb");
        let mut bad = good.clone();
        bad["chunk"] = json!("work to a deadline");
        bad["gap"] = json!("work");
        bad["sentence"] = json!("I had to work to a tight deadline for my lab report.");
        assert!(checked(&bad, &f).is_some(), "a verb gap first in the chunk is fine");
        bad["gap"] = json!("to");
        bad["gap_type"] = json!("preposition");
        assert!(checked(&bad, &f).is_some(), "so is a quizzed preposition");
        bad["gap"] = json!("a");
        assert!(checked(&bad, &f).is_none(), "an article is no preposition");
        let mut bad = good.clone();
        bad["chunk"] = json!("hand in");
        bad["gap"] = json!("hand");
        assert!(checked(&bad, &f).is_none(), "the chunk must have the word in it");
        let mut bad = good;
        bad["sentence"] = json!("I worked all weekend to finish my lab report on time.");
        assert!(checked(&bad, &f).is_none(), "the word must be in the sentence");
    }
}
