//! Sentence expansion, for speaking longer sentences smoothly. A drill starts
//! from a short core sentence ("I missed the bus."), adds a detail ("+ to
//! campus"), then a connector with a hint ("+ because / freezing rain"), and
//! you say each longer version out loud before hearing Mochi say it.
//!
//! Drills come from the hand-written set (expansions.tsv) and from the local
//! AI, which writes new ones once you've been through the ones there are.
//! The AI's drills are checked by code and kept in mochi.db.

use std::sync::OnceLock;

use rand::Rng;
use rand::seq::{IndexedRandom, SliceRandom};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Manager};

use super::quiz::{Kind, Question};
use crate::db::{Db, now};
use crate::llm::Message;

/// Where drills happen, for the AI to write about.
pub const SCENES: &[&str] = &[
    "Coffee shop",
    "Grocery checkout",
    "Bank",
    "Renting",
    "Walk-in clinic",
    "Transit",
    "Winter weather",
    "Office hours",
    "Group project",
    "Workplace",
    "Store",
    "Customer service",
    "Government office",
    "Tech interviews",
    "Phone calls & appointments",
];

/// The joining words drills practise: textbook clauses, the connectors and
/// discourse markers people really use in everyday Canadian speech, and
/// polite requests.
pub const CONNECTORS: &[&str] = &[
    "because",
    "so that",
    "when",
    "although",
    "which",
    "that",
    "since",
    "even though",
    "though",
    "while",
    "unless",
    "as soon as",
    "in case",
    "as long as",
    "turns out",
    "that's why",
    "just so you know",
    "Could you let me know if",
    "I was wondering if",
    "Would it be possible to",
    "I'd appreciate it if",
];

/// Connectors that start their own sentence (or follow "so" or "and"):
/// after a bare comma they'd make a comma splice.
const STARTERS: &[&str] = &["Could you let me know if", "I was wondering if", "Would it be possible to", "I'd appreciate it if", "just so you know"];

/// The connectors the AI is given, each with what it does in a sentence.
/// ("that" is left to the hand-written drills: the model misuses it.)
const AI_CONNECTORS: &[(&str, &str)] = &[
    ("because", "gives the real reason for the first part"),
    ("so that", "gives the purpose: what the first part lets you do"),
    ("when", "says the time or moment it happened"),
    ("although", "adds a surprising contrast with the first part"),
    ("which", "adds more about the thing just named, or what the whole thing leads to"),
    ("since", "gives a reason the listener can easily accept, like \"since it's raining\""),
    ("even though", "adds a strong contrast: it happened anyway"),
    ("though", "at the END of a second short sentence, softly adds a contrast: \"The location is great, though.\""),
    ("while", "says two things happen at the same time, or contrasts them"),
    ("unless", "says the one case that would change things"),
    ("as soon as", "says it happens right after something else"),
    ("in case", "says what you do to be ready for something that might happen"),
    ("as long as", "gives the condition that has to be true"),
    ("turns out", "starts a second sentence that says what you found out: \"Turns out it's too small.\""),
    ("that's why", "starts a second sentence that gives the result of the first: \"That's why I'm late.\""),
    ("just so you know", "starts a second sentence that gives the listener useful information"),
    ("Could you let me know if", "politely asks someone for information, as a second sentence"),
    ("I was wondering if", "politely asks for something or asks a question"),
    ("Would it be possible to", "politely asks for something, as a second sentence"),
    ("I'd appreciate it if", "politely asks someone to do something, as a second sentence"),
];

/// Everyday situations in each scene, so the AI writes about real things.
const SITUATIONS: [(&str, [&str; 6]); 15] = [
    ("Coffee shop", ["ordering a drink", "an order that's taking long", "a lost item", "a table to sit at", "a wrong order", "a part-time shift"]),
    ("Grocery checkout", ["a price that rang up wrong", "a declined card", "reusable bags", "a points card", "a damaged item", "an item that's out of stock"]),
    ("Bank", ["opening an account", "a strange charge", "a lost card", "an e-transfer", "depositing a cheque", "a fee on the account"]),
    ("Renting", ["something broken in the unit", "a lease renewal", "a roommate moving out", "noise from neighbours", "a rent payment", "a package left in the lobby"]),
    ("Walk-in clinic", ["seeing a doctor today", "the wait time", "a sick note", "a prescription refill", "a health card", "a symptom getting worse"]),
    ("Transit", ["a missed bus", "a transfer", "a transit pass that won't scan", "a delayed train", "a stop to get off at", "a detour"]),
    ("Winter weather", ["icy roads", "a class cancelled for snow", "winter boots", "the wind chill", "shovelling snow", "a power outage"]),
    ("Office hours", ["a question on an assignment", "an extension", "a missed midterm", "a grade that seems wrong", "a confusing lecture", "a reference letter"]),
    ("Group project", ["splitting the work", "a meeting time", "a part that's finished", "a teammate who hasn't replied", "the slides", "a draft to review"]),
    ("Workplace", ["calling in sick to a manager", "running late for a shift", "rescheduling a meeting", "asking for a day off", "swapping a shift", "finishing a report"]),
    ("Store", ["returning an item", "asking for a price match", "getting a refund", "a product that doesn't work", "an item on hold", "a gift receipt"]),
    ("Customer service", ["a delayed package", "cancelling a gym membership", "a wrong phone bill", "cancelling an order", "internet that keeps cutting out", "a subscription charge"]),
    ("Government office", ["booking a ServiceOntario appointment", "renewing a driver's licence", "an expired health card", "updating an address", "a passport photo", "applying for a SIN"]),
    (
        "Tech interviews",
        [
            "introducing your backend engineering experience",
            "a production bug you found and fixed",
            "a trade-off like optimistic locking or retries",
            "your work permit and start date",
            "salary expectations with a recruiter",
            "questions to ask at the end of an interview",
        ],
    ),
    (
        "Phone calls & appointments",
        [
            "booking a dentist cleaning",
            "rescheduling a clinic appointment",
            "a restaurant reservation",
            "calling a pharmacy about a refill",
            "small talk with a neighbour",
            "small talk with a coworker",
        ],
    ),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drill {
    /// "Transit": shown as "Scene: Transit".
    pub scene: String,
    /// The short sentence to start from: "I missed the bus."
    pub core: String,
    /// The detail to add: "to campus".
    pub detail: String,
    /// The core with the detail: "I missed the bus to campus."
    pub middle: String,
    /// The joining word: "because".
    pub connector: String,
    /// What to join with it: "freezing rain".
    pub hint: String,
    /// The whole sentence.
    pub full: String,
    /// The whole sentence in Chinese (may be empty).
    pub zh: String,
}

const BANK_TSV: &str = include_str!("../../expansions.tsv");

fn bank() -> &'static [Drill] {
    static BANK: OnceLock<Vec<Drill>> = OnceLock::new();
    BANK.get_or_init(|| {
        BANK_TSV
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').map(str::trim).collect();
                let [scene, core, detail, middle, join, full, zh] = f[..] else { return None };
                let (connector, hint) = join.split_once(" / ")?;
                Some(Drill {
                    scene: scene.into(),
                    core: core.into(),
                    detail: detail.into(),
                    middle: middle.into(),
                    connector: connector.trim().into(),
                    hint: hint.trim().into(),
                    full: full.into(),
                    zh: zh.into(),
                })
            })
            .collect()
    })
}

// ---- drills the AI wrote, and which drills were done lately ----

pub fn create_table(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS practice_expansions (
             id INTEGER PRIMARY KEY,
             scene TEXT NOT NULL,
             core TEXT NOT NULL,
             detail TEXT NOT NULL,
             middle TEXT NOT NULL,
             connector TEXT NOT NULL,
             hint TEXT NOT NULL,
             full TEXT NOT NULL UNIQUE,
             zh TEXT NOT NULL,
             created_at INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS expansions_seen (
             full TEXT PRIMARY KEY,
             at INTEGER NOT NULL,
             missed INTEGER NOT NULL DEFAULT 0
         );",
    )?;
    crate::db::add_column(conn, "expansions_seen", "missed", "INTEGER NOT NULL DEFAULT 0")
}

impl Db {
    pub fn expansions_saved(&self) -> Vec<Drill> {
        let c = self.conn();
        let Ok(mut q) = c.prepare("SELECT scene, core, detail, middle, connector, hint, full, zh FROM practice_expansions") else {
            return Vec::new();
        };
        q.query_map([], |r| {
            Ok(Drill {
                scene: r.get(0)?,
                core: r.get(1)?,
                detail: r.get(2)?,
                middle: r.get(3)?,
                connector: r.get(4)?,
                hint: r.get(5)?,
                full: r.get(6)?,
                zh: r.get(7)?,
            })
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    }

    /// Saves an AI drill; false if one with the same full sentence was there.
    pub fn expansion_add(&self, d: &Drill) -> Result<bool, String> {
        self.conn()
            .execute(
                "INSERT OR IGNORE INTO practice_expansions (scene, core, detail, middle, connector, hint, full, zh, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![d.scene, d.core, d.detail, d.middle, d.connector, d.hint, d.full, d.zh, now()],
            )
            .map(|n| n > 0)
            .map_err(|e| e.to_string())
    }

    /// When each drill was last done, by its full sentence; one that didn't
    /// go smoothly counts as done earlier, so it comes back sooner.
    fn expansions_seen(&self) -> std::collections::HashMap<String, i64> {
        let c = self.conn();
        let Ok(mut q) = c.prepare("SELECT full, at - CASE WHEN missed THEN ?1 ELSE 0 END FROM expansions_seen") else {
            return Default::default();
        };
        q.query_map([super::SOONER_SECS], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// Records a drill you did, and whether it went smoothly.
    pub fn expansion_done(&self, full: &str, smooth: bool) {
        let _ = self.conn().execute(
            "INSERT INTO expansions_seen (full, at, missed) VALUES (?1, ?2, ?3)
             ON CONFLICT(full) DO UPDATE SET at = excluded.at, missed = excluded.missed",
            params![full, now(), !smooth],
        );
    }
}

use super::FRESH_SECS;

/// Every drill there is: the hand-written ones and the AI's.
fn pool(db: &Db) -> Vec<Drill> {
    let mut pool: Vec<Drill> = bank().to_vec();
    for d in db.expansions_saved() {
        if !pool.iter().any(|b| b.full == d.full) {
            pool.push(d);
        }
    }
    pool
}

/// How many drills (in `scene`, or any) haven't been given lately.
pub fn fresh_count(db: &Db, scene: Option<&str>) -> usize {
    let seen = db.expansions_seen();
    let cutoff = now() - FRESH_SECS;
    pool(db)
        .iter()
        .filter(|d| scene.is_none_or(|s| d.scene == s))
        .filter(|d| seen.get(&d.full).is_none_or(|at| *at < cutoff))
        .count()
}

/// Per scene: (scene, drills, drills not given lately).
pub fn counts(db: &Db) -> Vec<(String, usize, usize)> {
    let seen = db.expansions_seen();
    let cutoff = now() - FRESH_SECS;
    let pool = pool(db);
    SCENES
        .iter()
        .map(|s| {
            let here: Vec<&Drill> = pool.iter().filter(|d| d.scene == *s).collect();
            let fresh = here.iter().filter(|d| seen.get(&d.full).is_none_or(|at| *at < cutoff)).count();
            (s.to_string(), here.len(), fresh)
        })
        .collect()
}

/// How many drills were done in the last seven days.
pub fn done_this_week(db: &Db) -> usize {
    db.conn()
        .query_row("SELECT COUNT(*) FROM expansions_seen WHERE at >= ?1", [now() - 7 * 24 * 3600], |r| r.get::<_, i64>(0))
        .unwrap_or(0) as usize
}

/// `n` drills (in `scene`, or any), the ones done longest ago (or never)
/// first. They count as done once you answer them (`Db::expansion_done`).
pub fn pick(db: &Db, n: usize, scene: Option<&str>, rng: &mut impl Rng) -> Vec<Drill> {
    let seen = db.expansions_seen();
    let mut pool: Vec<Drill> = pool(db).into_iter().filter(|d| scene.is_none_or(|s| d.scene == s)).collect();
    pool.shuffle(rng);
    pool.sort_by_key(|d| seen.get(&d.full).copied().unwrap_or(0));
    pool.truncate(n);
    pool
}

pub fn question(d: Drill) -> Question {
    Question {
        word: String::new(),
        kind: Kind::Expand,
        prompt: "Build the sentence out loud, one step at a time.".into(),
        detail: None,
        options: Vec::new(),
        answer: 0,
        explain: String::new(),
        answer_text: None,
        audio: Some(d.full.clone()),
        hint: None,
        translation: (!d.zh.is_empty()).then(|| d.zh.clone()),
        scene: Some(d.scene.clone()),
        expand: Some(d),
        polish: None,
    }
}

// ---- checking a drill ----

/// The words of a sentence, lower case, for comparing.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '\'' && c != '-')
        .filter(|w| !w.is_empty())
        .map(|w| w.to_ascii_lowercase())
        .collect()
}

/// Whether most (three quarters) of `short`'s words are in `long`.
fn keeps(short: &str, long: &str) -> bool {
    let long = words(long);
    let short = words(short);
    let kept = short.iter().filter(|w| long.contains(w)).count();
    !short.is_empty() && kept * 4 >= short.len() * 3
}

/// Whether a cue ("medium / to go") shows up in a sentence: some word of
/// each of its parts does.
fn shows(cue: &str, text: &str) -> bool {
    let text = words(text);
    cue.split('/').all(|part| words(part).iter().any(|w| text.contains(w)))
}

/// A sentence fit to be said and heard: plain English, properly ended.
fn plain(text: &str) -> bool {
    text.ends_with(['.', '?', '!'])
        && text.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && text.chars().all(|c| c.is_ascii_alphabetic() || " ,.'?!-".contains(c))
}

/// Whether the connector is used in `full` and only there, and a polite
/// request starts its own sentence or clause ("... . Could you let me know
/// if", "..., so I was wondering if"), not after a bare comma.
fn joined(d: &Drill) -> bool {
    let c = d.connector.to_ascii_lowercase();
    let has = |t: &str| format!(" {} ", words(t).join(" ")).contains(&format!(" {} ", words(&c).join(" ")));
    if !has(&d.full) || has(&d.core) || has(&d.middle) {
        return false;
    }
    if !STARTERS.iter().any(|st| st.eq_ignore_ascii_case(&c)) {
        return true;
    }
    let full = d.full.to_ascii_lowercase();
    full.match_indices(&c).all(|(at, _)| {
        let before = full[..at].trim_end();
        before.is_empty() || before.ends_with(['.', '?', '!']) || before.ends_with(" so") || before.ends_with(" and")
    })
}

/// Whether a drill holds together: each step grows from the one before and
/// adds its cue, and the last adds one of the practised connectors.
pub fn sound(d: &Drill) -> bool {
    let core = words(&d.core).len();
    let middle = words(&d.middle).len();
    let full = words(&d.full).len();
    let core_words = words(&d.core);
    let detail_is_new = words(&d.detail).iter().any(|w| !core_words.contains(w));
    let known = CONNECTORS.iter().any(|c| c.eq_ignore_ascii_case(&d.connector));
    (3..=7).contains(&core)
        && middle > core
        && middle <= 14
        && full > middle
        && (8..=32).contains(&full)
        && [&d.core, &d.middle, &d.full].iter().all(|t| plain(t))
        && keeps(&d.core, &d.middle)
        && keeps(&d.middle, &d.full)
        && shows(&d.detail, &d.middle)
        && detail_is_new
        && known
        && joined(d)
        && words(&d.hint).iter().any(|w| w.len() >= 3 && words(&d.full).contains(w))
        && SCENES.contains(&d.scene.as_str())
}

// ---- asking the local AI ----

/// Asks the local AI for `n` new drills; keeps the ones that pass `sound`.
/// Returns how many it kept. A 4B model can't judge whether a sentence makes
/// sense (tried: it passes everything), so a concrete situation, the
/// connector's meaning and matching examples keep it on track instead.
pub async fn write(app: &AppHandle, n: usize, scene: Option<&str>) -> usize {
    if n == 0 || !crate::llm::chat_ready(app) {
        return 0;
    }
    let written = generate(&crate::llm::Local(app), n, scene).await;
    let db = app.state::<std::sync::Arc<Db>>();
    let fresh = unseen(written, &pool(&db));
    fresh.iter().filter(|d| db.expansion_add(d).unwrap_or(false)).count()
}

/// The drills the AI wrote that are `sound` (repeats not yet taken out).
pub(crate) async fn generate(ai: &impl crate::llm::JsonAi, n: usize, scene: Option<&str>) -> Vec<Drill> {
    // Each drill gets a scene, a situation there and a connector; the
    // examples are hand-written drills with the same connectors.
    let (jobs, examples): (Vec<(&str, &str, (&str, &str))>, Vec<&Drill>) = {
        let mut rng = rand::rng();
        let jobs: Vec<_> = (0..n)
            .map(|_| {
                // A chosen scene, or any.
                let here: Vec<&(&str, [&str; 6])> = SITUATIONS.iter().filter(|(s, _)| scene.is_none_or(|want| *s == want)).collect();
                let (scene, situations) = here.choose(&mut rng).copied().unwrap_or(&SITUATIONS[0]);
                (*scene, *situations.choose(&mut rng).unwrap_or(&situations[0]), *AI_CONNECTORS.choose(&mut rng).unwrap_or(&AI_CONNECTORS[0]))
            })
            .collect();
        let examples = jobs
            .iter()
            .take(3)
            .filter_map(|(_, _, (c, _))| {
                let same: Vec<&Drill> = bank().iter().filter(|d| d.connector == *c).collect();
                same.choose(&mut rng).copied().or_else(|| bank().choose(&mut rng))
            })
            .collect();
        (jobs, examples)
    };
    let list: Vec<String> = jobs
        .iter()
        .enumerate()
        .map(|(i, (scene, situation, (c, meaning)))| format!("{}. scene: {scene}; situation: {situation}; connector: {c} ({meaning})", i + 1))
        .collect();
    let example = |d: &Drill| {
        json!({ "scene": d.scene, "full": d.full, "connector": d.connector, "hint": d.hint, "middle": d.middle, "detail": d.detail, "core": d.core })
            .to_string()
    };
    let task = format!(
        "Write {n} speaking drills for a Chinese-speaking university student living in Canada, one for each line below, about \
         the situation given there, said by the student to someone in that scene. The connector part must follow logically \
         from the rest: it is the kind of thing a real person would say next.\n\n\
         For each drill, write the sentences in this order:\n\
         - full: one natural spoken sentence of 12 to 22 words (or two short ones, when the connector starts or ends a \
         sentence), using the connector the way Canadians really say it.\n\
         - connector: the connector given, exactly.\n\
         - hint: two to four words from the part of full that the connector adds.\n\
         - middle: full with the connector part taken out: a complete sentence of 6 to 10 words.\n\
         - detail: the two or three words of middle that are not in core.\n\
         - core: middle with the detail taken out: a short, complete sentence of 4 or 5 words.\n\
         - zh: full in Simplified Chinese.\n\
         Every sentence must be correct, natural English that ends with a full stop or question mark. Write numbers as \
         words. No names of people.\n\nExamples:\n{}\n\nDrills to write:\n{}",
        examples.iter().map(|d| example(d)).collect::<Vec<_>>().join("\n"),
        list.join("\n")
    );
    let drill = json!({
        "type": "object",
        "properties": {
            "scene": { "type": "string", "enum": SCENES },
            "full": { "type": "string" },
            "connector": { "type": "string", "enum": CONNECTORS },
            "hint": { "type": "string" },
            "middle": { "type": "string" },
            "detail": { "type": "string" },
            "core": { "type": "string" },
            "zh": { "type": "string" }
        },
        "required": ["scene", "full", "connector", "hint", "middle", "detail", "core", "zh"]
    });
    let schema = json!({
        "type": "object",
        "properties": { "drills": { "type": "array", "items": drill } },
        "required": ["drills"]
    });
    let messages = [
        Message::new("system", "You write English speaking practice for learners. Reply with JSON only."),
        Message::new("user", task),
    ];
    let Ok(reply) = ai.json(&messages, schema, 0.7, 160 * n as u32 + 100).await else {
        return Vec::new();
    };
    reply["drills"].as_array().into_iter().flatten().filter_map(checked).collect()
}

/// A sentence as compared for repeats: lower case, single spaces, no closing
/// punctuation or curly quotes ("I missed the bus." = "i missed the bus").
fn same_key(text: &str) -> String {
    let t = super::sentences::tidy(text).to_lowercase();
    t.split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches(['.', '?', '!']).trim().to_string()
}

/// The drills whose starter (core) and full sentence are both new: not in
/// `existing` (the hand-written ones and the AI's saved ones), and not
/// repeated within the batch itself.
fn unseen(written: Vec<Drill>, existing: &[Drill]) -> Vec<Drill> {
    let mut cores: std::collections::HashSet<String> = existing.iter().map(|d| same_key(&d.core)).collect();
    let mut fulls: std::collections::HashSet<String> = existing.iter().map(|d| same_key(&d.full)).collect();
    written
        .into_iter()
        .filter(|d| {
            let (core, full) = (same_key(&d.core), same_key(&d.full));
            if cores.contains(&core) || fulls.contains(&full) {
                return false;
            }
            cores.insert(core);
            fulls.insert(full);
            true
        })
        .collect()
}

/// A drill from the AI, tidied, if it is `sound`.
fn checked(v: &serde_json::Value) -> Option<Drill> {
    let text = |k: &str| super::sentences::tidy(v[k].as_str().unwrap_or_default().trim());
    let cue = |k: &str| text(k).trim_start_matches('+').trim().trim_end_matches('.').to_string();
    let d = Drill {
        scene: text("scene"),
        core: text("core"),
        detail: cue("detail"),
        middle: text("middle"),
        connector: cue("connector"),
        hint: cue("hint"),
        full: text("full"),
        zh: text("zh"),
    };
    sound(&d).then_some(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bank_drill_holds_together() {
        assert!(bank().len() >= 40);
        for d in bank() {
            assert!(sound(d), "{d:?}");
            assert!(!d.zh.is_empty(), "{}", d.full);
            assert!((3..=6).contains(&words(&d.core).len()), "a short core: {}", d.core);
        }
        for scene in SCENES.iter().copied() {
            assert!(bank().iter().filter(|d| d.scene == scene).count() >= 4, "{scene}");
        }
        for c in CONNECTORS.iter().filter(|c| **c != "that") {
            // Every connector has a hand-written drill to show the AI.
            assert!(bank().iter().any(|d| d.connector == *c), "{c}");
        }
    }

    #[test]
    fn checks_what_the_ai_writes() {
        let good = json!({ "scene": "Transit", "core": "I missed the bus.", "detail": "+ to campus", "middle": "I missed the bus to campus.",
            "connector": "because", "hint": "freezing rain", "full": "I missed the bus to campus because the sidewalk was icy from the freezing rain.",
            "zh": "我没赶上去学校的公交车。" });
        let d = checked(&good).expect("a good drill");
        assert_eq!((d.detail.as_str(), d.connector.as_str()), ("to campus", "because"));

        let mut lost = good.clone();
        lost["full"] = json!("Because of the freezing rain, the sidewalk was icy and slippery all day long.");
        assert!(checked(&lost).is_none(), "the full sentence must keep the middle one");
        let mut no_join = good.clone();
        no_join["full"] = json!("I missed the bus to campus, as the sidewalk was icy from the freezing rain.");
        assert!(checked(&no_join).is_none(), "the connector must be used");
        let mut long_core = good.clone();
        long_core["core"] = json!("I missed the early morning bus to campus today.");
        assert!(checked(&long_core).is_none(), "the core stays short");
        let mut same = good.clone();
        same["detail"] = json!("the bus");
        assert!(checked(&same).is_none(), "the detail must add something");
        let mut early = good.clone();
        early["middle"] = json!("I missed the bus because of rain.");
        assert!(checked(&early).is_none(), "the connector comes in the last step");
        let polite = json!({ "scene": "Bank", "core": "I'm depositing a cheque.", "detail": "from work", "middle": "I'm depositing a cheque from work.",
            "connector": "Could you let me know if", "hint": "a fee", "full": "I'm depositing a cheque from work, could you let me know if there's a fee?", "zh": "" });
        assert!(checked(&polite).is_none(), "no comma splice before a polite request");
        let mut polite = polite.clone();
        polite["full"] = json!("I'm depositing a cheque from work. Could you let me know if there's a fee for it?");
        assert!(checked(&polite).is_some());
        let mut digits = good.clone();
        digits["full"] = json!("I missed the bus to campus because the 7 bus was icy from the freezing rain.");
        assert!(checked(&digits).is_none());
    }

    #[test]
    fn drops_drills_that_repeat_a_starter_or_full_sentence() {
        let bus = bank().iter().find(|d| d.core == "I missed the bus.").unwrap().clone();
        let new = |core: &str, full: &str| Drill { core: core.into(), full: full.into(), ..bus.clone() };
        let written = vec![
            // The same starter as a hand-written drill, in other case and spacing.
            new("i  missed the BUS", "I missed the bus to class because my alarm didn't go off this morning."),
            // The same full sentence as a hand-written drill, without its full stop.
            new("I was late today.", "I missed the bus to campus because the sidewalk was icy from the freezing rain"),
            new("I lost my keys.", "I lost my keys at the library, so I couldn't get into my room until noon."),
            // A repeat within the batch.
            new("I lost my keys!", "I lost my keys again, which means I have to call my landlord tonight."),
            new("The printer is jammed.", "The printer in the lab is jammed, so I can't print my report before class."),
        ];
        let kept: Vec<String> = unseen(written, bank()).into_iter().map(|d| d.core).collect();
        assert_eq!(kept, vec!["I lost my keys.", "The printer is jammed."]);
    }

    #[test]
    fn picks_drills_not_given_lately_first() {
        let dir = std::env::temp_dir().join(format!("mochi-expand-{}-{}", std::process::id(), rand::random::<u32>()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("mochi.db")).unwrap();
        let mut rng = rand::rng();
        let first = pick(&db, 5, None, &mut rng);
        assert_eq!(first.len(), 5);
        assert_eq!(fresh_count(&db, None), bank().len(), "nothing counts as done until you answer it");
        for d in &first {
            db.expansion_done(&d.full, true);
        }
        assert_eq!(fresh_count(&db, None), bank().len() - 5);
        let next = pick(&db, 5, None, &mut rng);
        assert!(next.iter().all(|d| !first.contains(d)), "fresh drills come before ones just done");
        for d in &next {
            db.expansion_done(&d.full, true);
        }
        assert_eq!(done_this_week(&db), 10);
        // One that didn't go smoothly comes back after a few days, not weeks.
        db.expansion_done(&first[0].full, false);
        db.conn().execute("UPDATE expansions_seen SET at = at - 4 * 86400", []).unwrap();
        assert_eq!(fresh_count(&db, None), bank().len() - 9);
        let clinic = pick(&db, 3, Some("Walk-in clinic"), &mut rng);
        assert!(clinic.len() == 3 && clinic.iter().all(|d| d.scene == "Walk-in clinic"));
        let counts = counts(&db);
        assert_eq!(counts.len(), SCENES.len());
        assert_eq!(counts.iter().map(|c| c.1).sum::<usize>(), bank().len());
    }
}
