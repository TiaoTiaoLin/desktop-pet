//! Your word book: the words you saved, each with a little spaced-repetition
//! schedule (an easy SM-2): right answers push the next review further out,
//! a wrong one brings the word back soon.
//!
//! On top of plain SM-2:
//! - Picking the answer from four (recognising it) moves a word on less than
//!   typing it (recalling it), and a word can't count as learned until you've
//!   typed it right at least once.
//! - Missing a word you've known for a while halves its interval (after a
//!   quick retry) instead of starting it over.
//! - Due times are spread by up to 10% either way, so words saved together
//!   don't all come due on the same day forever.

use rand::Rng;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::db::{Db, now};

const DAY: i64 = 24 * 60 * 60;
/// A word you missed comes back after this long.
const RETRY: i64 = 10 * 60;
/// Reviews this far apart mean you know the word.
const LEARNED_DAYS: f64 = 21.0;
/// A word with an interval this long is one you've known a while: missing it
/// halves the interval rather than starting over.
const MATURE_DAYS: f64 = 7.0;
/// How much further a right answer you picked from four moves the interval
/// (typed answers use the word's ease, 1.3 to 3).
const RECOGNISE_STEP: f64 = 1.5;

/// How you answered: by picking from options, or by producing the word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Recognise,
    Recall,
}

impl Answer {
    pub fn of(kind: super::quiz::Kind) -> Answer {
        if kind.typed() { Answer::Recall } else { Answer::Recognise }
    }
}

/// A word's schedule.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Card {
    ease: f64,
    interval: f64,
    reps: i64,
    lapses: i64,
    /// Typed right at least once.
    recalled: bool,
    /// Missed after a long interval, waiting for its quick retry.
    relearn: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Saved {
    pub word: String,
    pub added_at: i64,
    /// Where you met it: "lookup", "chat", "quiz".
    pub source: String,
    pub due_at: i64,
    pub reps: i64,
    pub lapses: i64,
    pub interval_days: f64,
    pub learned: bool,
}

pub fn create_table(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS words (
             word TEXT PRIMARY KEY COLLATE NOCASE,
             source TEXT NOT NULL,
             added_at INTEGER NOT NULL,
             ease REAL NOT NULL DEFAULT 2.5,
             interval_days REAL NOT NULL DEFAULT 0,
             due_at INTEGER NOT NULL,
             reps INTEGER NOT NULL DEFAULT 0,
             lapses INTEGER NOT NULL DEFAULT 0,
             recalled INTEGER NOT NULL DEFAULT 0,
             relearn INTEGER NOT NULL DEFAULT 0
         );",
    )?;
    // Word books from before these columns.
    crate::db::add_column(conn, "words", "recalled", "INTEGER NOT NULL DEFAULT 0")?;
    crate::db::add_column(conn, "words", "relearn", "INTEGER NOT NULL DEFAULT 0")
}

fn saved(r: &rusqlite::Row) -> rusqlite::Result<Saved> {
    let interval_days: f64 = r.get(5)?;
    Ok(Saved {
        word: r.get(0)?,
        source: r.get(1)?,
        added_at: r.get(2)?,
        due_at: r.get(3)?,
        reps: r.get(4)?,
        interval_days,
        lapses: r.get(6)?,
        learned: interval_days >= LEARNED_DAYS,
    })
}

const COLUMNS: &str = "word, source, added_at, due_at, reps, interval_days, lapses";

impl Db {
    /// Saves a word (due for its first review right away); false if it was already saved.
    pub fn word_save(&self, word: &str, source: &str) -> Result<bool, String> {
        let t = now();
        self.conn()
            .execute(
                "INSERT OR IGNORE INTO words (word, source, added_at, due_at) VALUES (?1, ?2, ?3, ?3)",
                params![word.trim(), source, t],
            )
            .map(|n| n > 0)
            .map_err(|e| e.to_string())
    }

    pub fn word_remove(&self, word: &str) -> Result<(), String> {
        self.conn().execute("DELETE FROM words WHERE word = ?1", params![word.trim()]).map(|_| ()).map_err(|e| e.to_string())
    }

    pub fn word_get(&self, word: &str) -> Option<Saved> {
        self.conn()
            .query_row(&format!("SELECT {COLUMNS} FROM words WHERE word = ?1"), params![word.trim()], saved)
            .optional()
            .ok()
            .flatten()
    }

    /// Every saved word, newest first.
    pub fn words(&self) -> Vec<Saved> {
        let c = self.conn();
        let Ok(mut q) = c.prepare(&format!("SELECT {COLUMNS} FROM words ORDER BY added_at DESC, rowid DESC")) else { return Vec::new() };
        q.query_map([], saved).map(|rows| rows.flatten().collect()).unwrap_or_default()
    }

    /// Words due for review, the longest-waiting first.
    pub fn words_due(&self, limit: usize) -> Vec<Saved> {
        let c = self.conn();
        let Ok(mut q) = c.prepare(&format!("SELECT {COLUMNS} FROM words WHERE due_at <= ?1 ORDER BY due_at LIMIT ?2")) else {
            return Vec::new();
        };
        q.query_map(params![now(), limit as i64], saved).map(|rows| rows.flatten().collect()).unwrap_or_default()
    }

    /// Records a review of a saved word; does nothing for words you haven't saved.
    pub fn word_reviewed(&self, word: &str, right: bool, how: Answer) -> Result<Option<Saved>, String> {
        let c = self.conn();
        let card: Option<Card> = c
            .query_row(
                "SELECT ease, interval_days, reps, lapses, recalled, relearn FROM words WHERE word = ?1",
                params![word.trim()],
                |r| {
                    Ok(Card {
                        ease: r.get(0)?,
                        interval: r.get(1)?,
                        reps: r.get(2)?,
                        lapses: r.get(3)?,
                        recalled: r.get::<_, i64>(4)? != 0,
                        relearn: r.get::<_, i64>(5)? != 0,
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(card) = card else { return Ok(None) };
        let (card, wait) = schedule(card, right, how);
        let wait = spread(wait, &mut rand::rng());
        c.execute(
            "UPDATE words SET ease = ?2, interval_days = ?3, reps = ?4, lapses = ?5, recalled = ?6, relearn = ?7, due_at = ?8 WHERE word = ?1",
            params![word.trim(), card.ease, card.interval, card.reps, card.lapses, card.recalled, card.relearn, now() + wait],
        )
        .map_err(|e| e.to_string())?;
        drop(c);
        Ok(self.word_get(word))
    }

    /// Records an answer about any word: a saved word is reviewed; a word you
    /// missed that isn't saved yet is saved first, so it comes back. Returns
    /// the word as saved (if it is), and whether it was just added.
    pub fn word_answered(&self, word: &str, right: bool, how: Answer, source: &str) -> Result<(Option<Saved>, bool), String> {
        let added = !right && self.word_save(word, source)?;
        Ok((self.word_reviewed(word, right, how)?, added))
    }
}

/// The next schedule after an answer, and the seconds until it's due.
fn schedule(c: Card, right: bool, how: Answer) -> (Card, i64) {
    if !right {
        let ease = (c.ease - 0.2).max(1.3);
        let lapses = c.lapses + 1;
        if c.interval >= MATURE_DAYS {
            // Known a while: a quick retry, then half the interval.
            let interval = (c.interval * 0.5).max(1.0);
            return (Card { ease, interval, lapses, relearn: true, ..c }, RETRY);
        }
        return (Card { ease, interval: 0.0, reps: 0, lapses, relearn: false, ..c }, RETRY);
    }
    let recalled = c.recalled || how == Answer::Recall;
    if c.relearn {
        // The retry after a lapse: back to the halved interval.
        return (Card { recalled, relearn: false, ..c }, (c.interval * DAY as f64) as i64);
    }
    let reps = c.reps + 1;
    let step = match how {
        Answer::Recall => c.ease,
        Answer::Recognise => c.ease.min(RECOGNISE_STEP),
    };
    let mut interval = match reps {
        1 => 1.0,
        2 => 3.0,
        _ => (c.interval.max(1.0) * step).min(365.0),
    };
    if !recalled {
        // Learned means you can produce it, not just pick it out.
        interval = interval.min(LEARNED_DAYS - 1.0);
    }
    let ease = if how == Answer::Recall { (c.ease + 0.05).min(3.0) } else { c.ease };
    (Card { ease, interval, reps, recalled, ..c }, (interval * DAY as f64) as i64)
}

/// A wait of three days or more, moved by up to 10% either way.
fn spread(wait: i64, rng: &mut impl Rng) -> i64 {
    if wait < 3 * DAY {
        return wait;
    }
    (wait as f64 * rng.random_range(0.9..=1.1)) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: Card = Card { ease: 2.5, interval: 0.0, reps: 0, lapses: 0, recalled: false, relearn: false };

    fn run(mut c: Card, answers: &[(bool, Answer)]) -> Card {
        for &(right, how) in answers {
            c = schedule(c, right, how).0;
        }
        c
    }

    #[test]
    fn saved_words_are_due_at_once_and_spread_out_as_you_learn_them() {
        let db = Db::in_memory();
        assert!(db.word_save("apple", "lookup").unwrap());
        assert!(!db.word_save("Apple", "chat").unwrap(), "already saved, whatever the case");
        assert_eq!(db.words_due(10).len(), 1);

        let w = db.word_reviewed("apple", true, Answer::Recall).unwrap().unwrap();
        assert_eq!((w.reps, w.interval_days), (1, 1.0));
        assert!(db.words_due(10).is_empty());
        let w = db.word_reviewed("apple", true, Answer::Recall).unwrap().unwrap();
        assert_eq!(w.interval_days, 3.0);

        let w = db.word_reviewed("apple", false, Answer::Recall).unwrap().unwrap();
        assert_eq!((w.reps, w.lapses, w.interval_days), (0, 1, 0.0));
        assert!(w.due_at - now() <= RETRY);

        assert_eq!(db.word_reviewed("pear", true, Answer::Recall).unwrap(), None);
        db.word_remove("APPLE").unwrap();
        assert!(db.words().is_empty());
    }

    #[test]
    fn a_missed_word_is_saved_and_a_right_one_is_left_alone() {
        let db = Db::in_memory();
        let (w, added) = db.word_answered("pear", true, Answer::Recognise, "practice").unwrap();
        assert!(w.is_none() && !added, "getting a new word right doesn't save it");
        let (w, added) = db.word_answered("pear", false, Answer::Recognise, "practice").unwrap();
        assert!(added);
        let w = w.unwrap();
        assert_eq!((w.source.as_str(), w.lapses), ("practice", 1));
        assert!(w.due_at - now() <= RETRY, "and it comes back soon");
    }

    #[test]
    fn a_word_is_learned_after_a_few_good_typed_reviews() {
        let c = run(NEW, &[(true, Answer::Recall); 5]);
        assert!(c.interval >= LEARNED_DAYS, "{}", c.interval);
    }

    #[test]
    fn picking_moves_a_word_on_less_than_typing_it() {
        let picked = run(NEW, &[(true, Answer::Recognise); 4]);
        let typed = run(NEW, &[(true, Answer::Recall); 4]);
        assert!(picked.interval < typed.interval, "{} vs {}", picked.interval, typed.interval);
        assert_eq!(picked.ease, 2.5, "picking doesn't make a word easier");
        // However often you pick it right, it isn't learned until you type it.
        let picked = run(NEW, &[(true, Answer::Recognise); 20]);
        assert!(picked.interval < LEARNED_DAYS, "{}", picked.interval);
        let then_typed = run(picked, &[(true, Answer::Recall)]);
        assert!(then_typed.interval >= LEARNED_DAYS, "{}", then_typed.interval);
    }

    #[test]
    fn missing_a_well_known_word_halves_its_interval() {
        let known = run(NEW, &[(true, Answer::Recall); 5]);
        let (missed, wait) = schedule(known, false, Answer::Recall);
        assert_eq!(wait, RETRY, "a quick retry first");
        assert!(missed.relearn && (missed.interval - known.interval * 0.5).abs() < 1e-9);
        let (back, wait) = schedule(missed, true, Answer::Recall);
        assert!(!back.relearn && back.reps == known.reps);
        assert_eq!(wait, (known.interval * 0.5 * DAY as f64) as i64, "then half the old interval");
        // A word you barely know starts over.
        let young = run(NEW, &[(true, Answer::Recall); 2]);
        let (missed, _) = schedule(young, false, Answer::Recall);
        assert_eq!((missed.reps, missed.interval, missed.relearn), (0, 0.0, false));
    }

    #[test]
    fn long_waits_are_spread_a_little() {
        let mut rng = rand::rng();
        assert_eq!(spread(RETRY, &mut rng), RETRY);
        assert_eq!(spread(DAY, &mut rng), DAY);
        let waits: Vec<i64> = (0..50).map(|_| spread(10 * DAY, &mut rng)).collect();
        assert!(waits.iter().all(|w| (9 * DAY..=11 * DAY).contains(w)));
        assert!(waits.iter().any(|w| *w != waits[0]), "not all the same");
    }
}
