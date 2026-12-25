//! Mochi's local memory: a SQLite file in the app data folder holding chat
//! history, long-term facts, your to-do list (todo.rs) and mood. Screen content is never
//! stored, only the title of what was looked at.

use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

/// How many chat messages to keep on disk.
const MESSAGE_KEEP: i64 = 500;

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct Fact {
    pub id: i64,
    pub text: String,
    pub created_at: i64,
}

#[derive(Clone, Debug)]
pub struct StoredMessage {
    pub role: String,
    pub text: String,
    pub seen_title: Option<String>,
    pub created_at: i64,
}

pub struct Db(Mutex<Connection>);

pub(crate) type Res<T> = Result<T, String>;

pub(crate) fn err(e: rusqlite::Error) -> String {
    format!("database error: {e}")
}

/// Checks that a file is a sound Mochi backup before it replaces anything.
pub fn check_backup(path: &Path) -> Res<()> {
    let bad = || "That file isn't a Mochi backup, or it's damaged.".to_string();
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|_| bad())?;
    let ok: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0)).map_err(|_| bad())?;
    if ok != "ok" {
        return Err(bad());
    }
    for table in ["messages", "facts", "reminders", "state"] {
        let found: i64 = conn
            .query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1", params![table], |r| r.get(0))
            .map_err(|_| bad())?;
        if found == 0 {
            return Err(bad());
        }
    }
    Ok(())
}

impl Db {
    pub fn open(path: &Path) -> Res<Db> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        Self::init(Connection::open(path).map_err(err)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> Db {
        Self::init(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn init(conn: Connection) -> Res<Db> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS messages (
                 id INTEGER PRIMARY KEY,
                 role TEXT NOT NULL,
                 text TEXT NOT NULL,
                 seen_title TEXT,
                 created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS facts (
                 id INTEGER PRIMARY KEY,
                 text TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );
             -- Reminders from before the to-do list (see todo.rs).
             CREATE TABLE IF NOT EXISTS reminders (
                 id INTEGER PRIMARY KEY,
                 text TEXT NOT NULL,
                 due_at INTEGER NOT NULL,
                 fired INTEGER NOT NULL DEFAULT 0,
                 created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS state (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );",
        )
        .map_err(err)?;
        crate::todo::create_table(&conn).map_err(err)?;
        crate::words::book::create_table(&conn).map_err(err)?;
        crate::words::sentences::create_table(&conn).map_err(err)?;
        crate::words::chunks::create_table(&conn).map_err(err)?;
        crate::words::expansions::create_table(&conn).map_err(err)?;
        crate::words::polish::create_table(&conn).map_err(err)?;
        Ok(Db(Mutex::new(conn)))
    }

    /// Writes a complete, consistent copy of the database to `path`.
    pub fn backup_to(&self, path: &Path) -> Res<()> {
        if path.exists() {
            std::fs::remove_file(path).map_err(|e| format!("Couldn't replace {}: {e}", path.display()))?;
        }
        let target = path.to_str().ok_or("That folder's name can't be used")?;
        self.conn().execute("VACUUM INTO ?1", params![target]).map_err(err)?;
        Ok(())
    }

    pub(crate) fn conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    // ---- messages ----

    pub fn add_message(&self, role: &str, text: &str, seen_title: Option<&str>) -> Res<()> {
        let c = self.conn();
        c.execute(
            "INSERT INTO messages (role, text, seen_title, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![role, text, seen_title, now()],
        )
        .map_err(err)?;
        c.execute(
            "DELETE FROM messages WHERE id <= (SELECT MAX(id) FROM messages) - ?1",
            params![MESSAGE_KEEP],
        )
        .map_err(err)?;
        Ok(())
    }

    /// The newest `limit` messages, oldest first.
    pub fn recent_messages(&self, limit: usize) -> Res<Vec<StoredMessage>> {
        let c = self.conn();
        let mut stmt = c
            .prepare("SELECT role, text, seen_title, created_at FROM messages ORDER BY id DESC LIMIT ?1")
            .map_err(err)?;
        let mut rows: Vec<StoredMessage> = stmt
            .query_map(params![limit as i64], |r| {
                Ok(StoredMessage { role: r.get(0)?, text: r.get(1)?, seen_title: r.get(2)?, created_at: r.get(3)? })
            })
            .map_err(err)?
            .filter_map(Result::ok)
            .collect();
        rows.reverse();
        Ok(rows)
    }

    pub fn clear_messages(&self) -> Res<()> {
        self.conn().execute("DELETE FROM messages", []).map_err(err).map(|_| ())
    }

    pub fn message_count(&self) -> i64 {
        self.conn().query_row("SELECT COUNT(*) FROM messages", [], |r| r.get(0)).unwrap_or(0)
    }

    // ---- facts ----

    /// Adds a fact unless an equivalent one is already stored. Returns whether it was added.
    pub fn add_fact(&self, text: &str) -> Res<bool> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(false);
        }
        let key = normalize(text);
        if self.facts()?.iter().any(|f| normalize(&f.text) == key) {
            return Ok(false);
        }
        self.conn()
            .execute("INSERT INTO facts (text, created_at) VALUES (?1, ?2)", params![text, now()])
            .map_err(err)?;
        Ok(true)
    }

    /// All facts, oldest first.
    pub fn facts(&self) -> Res<Vec<Fact>> {
        let c = self.conn();
        let mut stmt = c.prepare("SELECT id, text, created_at FROM facts ORDER BY id").map_err(err)?;
        let rows = stmt
            .query_map([], |r| Ok(Fact { id: r.get(0)?, text: r.get(1)?, created_at: r.get(2)? }))
            .map_err(err)?
            .filter_map(Result::ok)
            .collect();
        Ok(rows)
    }

    pub fn delete_fact(&self, id: i64) -> Res<()> {
        self.conn().execute("DELETE FROM facts WHERE id = ?1", params![id]).map_err(err).map(|_| ())
    }

    pub fn clear_facts(&self) -> Res<()> {
        self.conn().execute("DELETE FROM facts", []).map_err(err).map(|_| ())
    }

    // ---- small key/value state (mood) ----

    pub fn get_state(&self, key: &str) -> Option<String> {
        self.conn()
            .query_row("SELECT value FROM state WHERE key = ?1", params![key], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn set_state(&self, key: &str, value: &str) -> Res<()> {
        self.conn()
            .execute(
                "INSERT INTO state (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(err)
            .map(|_| ())
    }
}

/// Comparison key for duplicate facts: case, spacing and final punctuation ignored.
fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .trim_end_matches(['.', '。', '!', '！'])
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_round_trip_oldest_first() {
        let db = Db::in_memory();
        db.add_message("user", "hi", None).unwrap();
        db.add_message("assistant", "hello", None).unwrap();
        db.add_message("user", "look", Some("Browser")).unwrap();
        let recent = db.recent_messages(2).unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].text, "hello");
        assert_eq!(recent[1].seen_title.as_deref(), Some("Browser"));
    }

    #[test]
    fn duplicate_facts_are_skipped() {
        let db = Db::in_memory();
        assert!(db.add_fact("The user likes peaches.").unwrap());
        assert!(!db.add_fact("the user likes  peaches").unwrap());
        assert_eq!(db.facts().unwrap().len(), 1);
    }

    #[test]
    fn state_upserts() {
        let db = Db::in_memory();
        db.set_state("mood", "a").unwrap();
        db.set_state("mood", "b").unwrap();
        assert_eq!(db.get_state("mood").as_deref(), Some("b"));
    }
}

/// Adds a column to a table made before it existed (does nothing if it's there).
pub(crate) fn add_column(conn: &Connection, table: &str, column: &str, decl: &str) -> rusqlite::Result<()> {
    let has: bool = conn
        .query_row(&format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1"), [column], |_| Ok(()))
        .is_ok();
    if !has {
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"))?;
    }
    Ok(())
}
