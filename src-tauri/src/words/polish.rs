//! Write & Polish: a short real-life writing task (a semi-formal email or a
//! casual text message) with a word or two to use. You write a sentence or
//! two; the local AI marks real mistakes and shows one natural Canadian way
//! to say it, which Mochi can read aloud.
//!
//! The AI is asked twice. First it checks your text sentence by sentence and
//! returns a minimally corrected copy with a note per fix (a 4B model left a
//! plain "list the mistakes" empty, but finds them this way). Then, on its
//! own, a rewrite, which came out worse when asked in the same breath. The
//! notes and the corrected copy don't always agree, so the mistakes shown are
//! both merged: the notes, plus any other change the copy made.

use std::sync::OnceLock;

use rand::Rng;
use rand::seq::SliceRandom;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::AppHandle;

use super::quiz::{Kind, Question};
use crate::db::{Db, now};
use crate::llm::Message;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    /// A semi-formal email: to a landlord, a professor, a manager, a company.
    Email,
    /// A casual text message: to a friend, a group chat, a seller.
    Text,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub form: Form,
    /// "Renting", "Marketplace".
    pub scene: String,
    /// "Email your landlord: the bathroom fan stopped working..."
    pub task: String,
    /// One or two words or phrases to use.
    pub words: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Mistake {
    /// The words as written.
    pub wrong: String,
    /// The words as they should be.
    pub right: String,
    /// What kind of mistake, in a few words (may be empty).
    pub why: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Feedback {
    pub mistakes: Vec<Mistake>,
    /// The text with only its mistakes fixed.
    pub corrected: String,
    /// One natural way to write it.
    pub rewrite: String,
}

const BANK_TSV: &str = include_str!("../../polish.tsv");

fn bank() -> &'static [Task] {
    static BANK: OnceLock<Vec<Task>> = OnceLock::new();
    BANK.get_or_init(|| {
        BANK_TSV
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').map(str::trim).collect();
                let [form, scene, task, words] = f[..] else { return None };
                Some(Task {
                    form: match form {
                        "email" => Form::Email,
                        "text" => Form::Text,
                        _ => return None,
                    },
                    scene: scene.into(),
                    task: task.into(),
                    words: words.split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect(),
                })
            })
            .collect()
    })
}

// ---- which tasks were given lately ----

pub fn create_table(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS polish_seen (task TEXT PRIMARY KEY, at INTEGER NOT NULL, missed INTEGER NOT NULL DEFAULT 0);")?;
    crate::db::add_column(conn, "polish_seen", "missed", "INTEGER NOT NULL DEFAULT 0")
}

/// When each task was last done; one you made mistakes in counts as done
/// earlier, so it comes back sooner.
fn seen(db: &Db) -> std::collections::HashMap<String, i64> {
    let c = db.conn();
    c.prepare("SELECT task, at - CASE WHEN missed THEN ?1 ELSE 0 END FROM polish_seen")
        .and_then(|mut q| q.query_map([super::SOONER_SECS], |r| Ok((r.get(0)?, r.get(1)?))).map(|rows| rows.flatten().collect()))
        .unwrap_or_default()
}

/// Records a task you wrote, and whether it had mistakes.
pub fn done(db: &Db, task: &str, clean: bool) {
    let _ = db.conn().execute(
        "INSERT INTO polish_seen (task, at, missed) VALUES (?1, ?2, ?3)
         ON CONFLICT(task) DO UPDATE SET at = excluded.at, missed = excluded.missed",
        params![task, now(), !clean],
    );
}

use super::FRESH_SECS;

/// Per scene, in the order they first come: (scene, tasks, tasks not given lately).
pub fn counts(db: &Db) -> Vec<(String, usize, usize)> {
    let seen = seen(db);
    let cutoff = now() - FRESH_SECS;
    let mut out: Vec<(String, usize, usize)> = Vec::new();
    for t in bank() {
        let fresh = seen.get(&t.task).is_none_or(|at| *at < cutoff) as usize;
        match out.iter_mut().find(|c| c.0 == t.scene) {
            Some(c) => {
                c.1 += 1;
                c.2 += fresh;
            }
            None => out.push((t.scene.clone(), 1, fresh)),
        }
    }
    out
}

/// How many tasks were done in the last seven days.
pub fn done_this_week(db: &Db) -> usize {
    db.conn()
        .query_row("SELECT COUNT(*) FROM polish_seen WHERE at >= ?1", [now() - 7 * 24 * 3600], |r| r.get::<_, i64>(0))
        .unwrap_or(0) as usize
}

/// `n` tasks (in `scene`, or any), the ones done longest ago (or never)
/// first. They count as done once you write them (`done`).
pub fn pick(db: &Db, n: usize, scene: Option<&str>, rng: &mut impl Rng) -> Vec<Task> {
    let seen = seen(db);
    let mut pool: Vec<Task> = bank().iter().filter(|t| scene.is_none_or(|s| t.scene == s)).cloned().collect();
    pool.shuffle(rng);
    pool.sort_by_key(|t| seen.get(&t.task).copied().unwrap_or(0));
    pool.truncate(n);
    pool
}

pub fn question(t: Task) -> Question {
    Question {
        word: String::new(),
        kind: Kind::Polish,
        prompt: t.task.clone(),
        detail: None,
        options: Vec::new(),
        answer: 0,
        explain: String::new(),
        answer_text: None,
        audio: None,
        hint: None,
        translation: None,
        scene: Some(t.scene.clone()),
        expand: None,
        polish: Some(t),
    }
}

// ---- asking the local AI ----

/// The longest text checked: a sentence or two, not an essay.
pub const MAX_CHARS: usize = 500;

pub async fn feedback(app: &AppHandle, t: &Task, text: &str) -> Result<Feedback, String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.split_whitespace().count() < 2 {
        return Err("Write a sentence or two first.".into());
    }
    if text.chars().count() > MAX_CHARS {
        return Err("That's a bit long: a sentence or two is plenty.".into());
    }
    if !crate::llm::chat_ready(app) {
        return Err("Write & Polish needs Mochi's AI (the Chat part).".into());
    }
    let (form, tone) = match t.form {
        Form::Email => ("a semi-formal email", "polite and semi-formal, the way you'd write to a landlord, professor, manager or company"),
        Form::Text => ("a casual text message", "casual and friendly, the way people in Canada really text (short, with contractions, no greeting needed)"),
    };
    let head = format!("A Chinese-speaking student living in Canada wrote {form} for this task.\nTask: {}\nStudent's text: {text}\n\n", t.task);
    let rewrite = format!(
        "Words to try to use: {}\n\nrewrite: one natural way a Canadian would write the same message, keeping the \
         student's meaning and the words to use, in one or two sentences. Make it {tone}. Don't use dashes.",
        t.words.join(", ")
    );
    ask(&crate::llm::Local(app), &head, &text, &rewrite).await
}

/// The longest text "Check this" takes: a short message or a paragraph.
pub const CHECK_MAX_CHARS: usize = 600;

/// Checks any English you wrote elsewhere ("Check this"): the same two
/// passes as a writing task, with no task to go by.
pub async fn check_any(app: &AppHandle, text: &str) -> Result<Feedback, String> {
    let text = without_links(text);
    if text.is_empty() {
        return Err("That's only a link, so there's nothing for me to check.".into());
    }
    if text.split_whitespace().count() < 2 {
        return Err("That's only a word or two. Select a sentence and I'll check it.".into());
    }
    if text.chars().count() > CHECK_MAX_CHARS {
        return Err("That's a lot! Select a sentence or two and I'll check those.".into());
    }
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    if letters == 0 || text.chars().filter(|c| c.is_ascii_alphabetic()).count() * 2 < letters {
        return Err("I can only check English writing.".into());
    }
    if !crate::llm::chat_ready(app) {
        return Err("Checking writing needs Mochi's AI (the Chat part).".into());
    }
    check_with(&crate::llm::Local(app), &text).await
}

/// "Check this" on text that passed the checks above.
pub(crate) async fn check_with(ai: &impl crate::llm::JsonAi, text: &str) -> Result<Feedback, String> {
    let head = format!(
        "A Chinese-speaking student living in Canada wrote this (a message, an email, a post or part of a document).\n\
         Student's text: {text}\n\n"
    );
    let rewrite = "rewrite: one natural way a Canadian would write the same thing, keeping the student's meaning and about \
                   the same length. Keep the student's tone: casual stays casual (contractions, no greeting needed), \
                   polite or formal stays polite or formal. Don't use dashes.";
    ask(ai, &head, text, rewrite).await
}

/// The text with web links, emails and file paths taken out (they aren't
/// English to check), its spaces tidied.
pub fn without_links(text: &str) -> String {
    let link = |w: &str| {
        let w = w.trim_matches(|c: char| "()[]<>\"'“”‘’,;".contains(c));
        let lower = w.to_lowercase();
        lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("www.")
            || lower.starts_with("file:")
            || (w.contains('@') && w.contains('.'))
            || (w.len() > 2 && w.as_bytes()[1] == b':' && (w.contains('\\') || w.contains('/')))
    };
    text.split_whitespace().filter(|w| !link(w)).collect::<Vec<_>>().join(" ")
}

/// Asks the AI twice: first for the real mistakes, then for a natural rewrite.
async fn ask(ai: &impl crate::llm::JsonAi, head: &str, text: &str, rewrite_ask: &str) -> Result<Feedback, String> {
    let busy = |_| "Mochi's AI couldn't read it just now. Try again in a moment.".to_string();

    let check = format!(
        "{head}Correct it.\n\
         check: go through the text one sentence at a time. For each sentence, copy it into \"sentence\", then in \"errors\" \
         name every real error in it, or write \"none\". Look carefully for: verb tense (for example \"since\"/\"for\" with a \
         time need the present perfect: \"has been broken for three days\"), the verb form after \"to\", modals and \"would it \
         be possible to\", prepositions (in/on/at/for, and none before \"tomorrow\"/\"tonight\"), missing or wrong articles \
         (a/an/the), plurals, and missing words. Casual texting (wanna, lol, no capitals) is fine in a casual message.\n\
         corrected: the student's text with ONLY its real errors fixed (grammar, verb tense, prepositions, articles, wrong \
         words, spelling), changing as little as possible. Keep everything else exactly as written, including the tone, slang, \
         punctuation and capital letters. If nothing is wrong, copy the text exactly.\n\
         notes: one note for each fix you made in corrected: \"from\" (the student's words), \"to\" (your words), and \"why\" in \
         two to six words, like \"present perfect with for\" or \"no preposition after discuss\"."
    );
    let check_schema = json!({
        "type": "object",
        "properties": {
            "check": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": { "sentence": { "type": "string" }, "errors": { "type": "string" } },
                    "required": ["sentence", "errors"]
                }
            },
            "corrected": { "type": "string" },
            "notes": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": { "from": { "type": "string" }, "to": { "type": "string" }, "why": { "type": "string" } },
                    "required": ["from", "to", "why"]
                }
            }
        },
        "required": ["check", "corrected", "notes"]
    });
    let system = "You are a kind, careful English writing tutor. Reply with JSON only.";
    let checked = ai
        .json(&[Message::new("system", system), Message::new("user", check)], check_schema, 0.0, 1000)
        .await
        .map_err(busy)?;
    let notes: Vec<(String, String, String)> = checked["notes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|n| {
            let s = |k: &str| n[k].as_str().unwrap_or_default().trim().to_string();
            (s("from"), s("to"), s("why"))
        })
        .collect();
    let corrected = checked["corrected"].as_str().unwrap_or_default().trim();
    let mistakes = merge(text, corrected, &notes);
    let corrected = if corrected.is_empty() { text.to_string() } else { corrected.to_string() };

    let rewrite = format!("{head}{rewrite_ask}");
    let schema = json!({ "type": "object", "properties": { "rewrite": { "type": "string" } }, "required": ["rewrite"] });
    let reply = ai
        .json(&[Message::new("system", system), Message::new("user", rewrite)], schema, 0.3, 300)
        .await
        .map_err(busy)?;
    let rewrite = tidy_rewrite(reply["rewrite"].as_str().unwrap_or_default());
    if rewrite.is_empty() {
        return Err("Mochi's AI couldn't read it just now. Try again in a moment.".into());
    }
    Ok(Feedback { mistakes, corrected, rewrite })
}

/// Straight quotes, no dashes (Mochi reads it aloud), tidy spaces.
fn tidy_rewrite(text: &str) -> String {
    let t = super::sentences::tidy(text).replace(['\u{2014}', '\u{2013}'], ", ").replace(" - ", ", ");
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    t.replace(" ,", ",").replace(",,", ",").replace(", ,", ",").trim().to_string()
}

/// A word for comparing: lower case, letters and digits only.
fn key(w: &str) -> String {
    w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The mistakes to show: the AI's notes whose words are really in the text
/// and really changed, then any other change the corrected copy made.
fn merge(text: &str, corrected: &str, notes: &[(String, String, String)]) -> Vec<Mistake> {
    let lower = text.to_lowercase();
    let mut out: Vec<Mistake> = Vec::new();
    for (from, to, why) in notes {
        if from.is_empty() || from.len() > 80 || key(from) == key(to) || !lower.contains(&from.to_lowercase()) {
            continue;
        }
        if out.iter().any(|m| m.wrong.eq_ignore_ascii_case(from)) {
            continue;
        }
        out.push(Mistake { wrong: from.clone(), right: to.clone(), why: why.chars().take(60).collect() });
    }
    // Changes in the corrected copy that no note explains.
    for (wrong, right) in changes(text, corrected) {
        // Covered if a note is about any of the same words.
        let words: Vec<String> = wrong.split_whitespace().map(key).collect();
        let covered = out.iter().any(|m| m.wrong.split_whitespace().map(key).any(|w| words.contains(&w)));
        if !covered && wrong.len() <= 80 {
            out.push(Mistake { wrong, right, why: String::new() });
        }
    }
    out.truncate(6);
    out
}

/// The spans where `corrected` differs from `text`, word by word (ignoring
/// case and punctuation): (the words in text, the words in corrected). A word
/// only added or taken out is shown with the word after it ("fever" → "a
/// fever", "in tomorrow" → "tomorrow").
fn changes(text: &str, corrected: &str) -> Vec<(String, String)> {
    let a: Vec<&str> = text.split_whitespace().collect();
    let b: Vec<&str> = corrected.split_whitespace().collect();
    if b.is_empty() || b.len() > a.len() * 2 + 10 {
        return Vec::new();
    }
    let (ka, kb): (Vec<String>, Vec<String>) = (a.iter().map(|w| key(w)).collect(), b.iter().map(|w| key(w)).collect());
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            dp[i][j] = if ka[i] == kb[j] { dp[i + 1][j + 1] + 1 } else { dp[i + 1][j].max(dp[i][j + 1]) };
        }
    }
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && ka[i] == kb[j] {
            i += 1;
            j += 1;
            continue;
        }
        let (si, sj) = (i, j);
        while (i < a.len() || j < b.len()) && !(i < a.len() && j < b.len() && ka[i] == kb[j]) {
            if j < b.len() && (i >= a.len() || dp[i][j + 1] >= dp[i + 1][j]) {
                j += 1;
            } else {
                i += 1;
            }
        }
        let (mut wa, mut wb) = (a[si..i].to_vec(), b[sj..j].to_vec());
        if wa.is_empty() || wb.is_empty() {
            // Only added or only taken out: show it with the next word (or
            // the one before, at the end).
            if i < a.len() && j < b.len() {
                wa.push(a[i]);
                wb.push(b[j]);
            } else if si > 0 && sj > 0 {
                wa.insert(0, a[si - 1]);
                wb.insert(0, b[sj - 1]);
            }
        }
        let trim = |w: Vec<&str>| w.join(" ").trim_matches(|c: char| ",.!?;:".contains(c)).to_string();
        let (wa, wb) = (trim(wa), trim(wb));
        if !wa.is_empty() && key(&wa) != key(&wb) {
            out.push((wa, wb));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn leaves_links_out_of_a_check() {
        assert_eq!(without_links("https://house.51.ca/rental/toronto/693146"), "");
        assert_eq!(without_links("Is this one (https://x.ca/a) still free?"), "Is this one still free?");
        assert_eq!(without_links("email me at a.b@uoft.ca or see C:\\Docs\\cv.pdf"), "email me at or see");
        assert_eq!(without_links("I has a car."), "I has a car.");
    }

    use super::*;

    #[test]
    fn every_task_is_ready_to_write() {
        assert!(bank().len() >= 30);
        assert!(bank().iter().filter(|t| t.form == Form::Email).count() >= 12);
        assert!(bank().iter().filter(|t| t.form == Form::Text).count() >= 12);
        for t in bank() {
            assert!((1..=2).contains(&t.words.len()), "{}", t.task);
            assert!(t.task.ends_with('.') && t.task.contains(':'), "{}", t.task);
            assert!(t.task.is_ascii(), "English only: {}", t.task);
        }
        for scene in ["Workplace", "Customer service", "Store", "Government office", "Marketplace", "Group chat", "Tech interviews", "Phone calls & appointments", "Grocery checkout"] {
            assert!(bank().iter().any(|t| t.scene == scene), "{scene}");
        }
    }

    #[test]
    fn finds_what_the_corrected_copy_changed() {
        let text = "Hi Sarah, I woke up with fever. I already tell Mike to cover my shift.";
        let fixed = "Hi Sarah, I woke up with a fever. I already told Mike to cover my shift.";
        assert_eq!(changes(text, fixed), vec![("fever".to_string(), "a fever".to_string()), ("tell".to_string(), "told".to_string())]);
        assert!(changes("hey wanna grab tea? lol", "hey wanna grab tea? lol").is_empty());
        assert!(changes("I can pick up in tomorrow.", "I can pick up tomorrow.") == vec![("in tomorrow".to_string(), "tomorrow".to_string())]);
    }

    #[test]
    fn merges_notes_with_changes() {
        let text = "Can we discuss about it? I look forward to hear from you.";
        let fixed = "Can we discuss it? I look forward to hearing from you.";
        let notes = vec![
            ("discuss about".to_string(), "discuss".to_string(), "no preposition after discuss".to_string()),
            ("three days".to_string(), "three days".to_string(), "no change needed".to_string()),
            ("not in the text".to_string(), "x".to_string(), "made up".to_string()),
        ];
        let m = merge(text, fixed, &notes);
        assert_eq!(m.len(), 2, "{m:?}");
        assert_eq!((m[0].wrong.as_str(), m[0].why.as_str()), ("discuss about", "no preposition after discuss"));
        assert_eq!((m[1].wrong.as_str(), m[1].right.as_str(), m[1].why.as_str()), ("hear", "hearing", ""));
    }

    #[test]
    fn tidies_the_rewrite_for_reading_aloud() {
        assert_eq!(tidy_rewrite("I\u{2019}m very worried\u{2014} could you check?"), "I'm very worried, could you check?");
        assert_eq!(tidy_rewrite("Got it done \u{2014} in case anyone asks!"), "Got it done, in case anyone asks!");
    }
}
