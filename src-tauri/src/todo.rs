//! Your to-do list. Each item can have a time, and then Mochi reminds you of
//! it. A reminder never finishes an item by itself: only ticking it does, so
//! one you missed stays on the list.

use chrono::{DateTime, Local};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::db::{Db, Res, err, now};

/// Longest item kept, in characters.
const MAX_TEXT: usize = 200;

#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct Todo {
    pub id: i64,
    pub text: String,
    /// When to remind you, if you asked for that.
    pub due_at: Option<i64>,
    /// When you ticked it off.
    pub done_at: Option<i64>,
    pub created_at: i64,
}

/// Makes the table. The first time, reminders still waiting from before the
/// list existed (v0.9.1 and older, or an old backup) move onto it.
pub fn create_table(conn: &Connection) -> rusqlite::Result<()> {
    let had = conn.query_row("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'todos'", [], |_| Ok(())).optional()?.is_some();
    if had {
        return Ok(());
    }
    conn.execute_batch(
        "BEGIN IMMEDIATE;
         CREATE TABLE todos (
             id INTEGER PRIMARY KEY,
             text TEXT NOT NULL,
             due_at INTEGER,
             reminded INTEGER NOT NULL DEFAULT 0,
             done_at INTEGER,
             created_at INTEGER NOT NULL
         );
         INSERT INTO todos (text, due_at, created_at)
             SELECT text, due_at, created_at FROM reminders WHERE fired = 0 ORDER BY id;
         DELETE FROM reminders WHERE fired = 0;
         COMMIT;",
    )
    .inspect_err(|_| {
        let _ = conn.execute_batch("ROLLBACK");
    })
}

/// "Fri 15:00", with the date once a weekday alone could mean two days.
pub fn day_and_time(t: DateTime<Local>, now: DateTime<Local>) -> String {
    let near = (t.date_naive() - now.date_naive()).num_days().abs() < 7;
    t.format(if near { "%a %H:%M" } else { "%a %Y-%m-%d %H:%M" }).to_string()
}

const COLUMNS: &str = "id, text, due_at, done_at, created_at";

fn read(r: &Row) -> rusqlite::Result<Todo> {
    Ok(Todo { id: r.get(0)?, text: r.get(1)?, due_at: r.get(2)?, done_at: r.get(3)?, created_at: r.get(4)? })
}

/// One line, trimmed and not too long; an error if nothing is left.
fn tidy(text: &str) -> Res<String> {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        return Err("Write what there is to do first.".into());
    }
    Ok(line.chars().take(MAX_TEXT).collect())
}

impl Db {
    fn todos_where(&self, rest: &str) -> Res<Vec<Todo>> {
        let c = self.conn();
        let mut stmt = c.prepare(&format!("SELECT {COLUMNS} FROM todos WHERE {rest}")).map_err(err)?;
        let rows = stmt.query_map([], read).map_err(err)?.filter_map(Result::ok).collect();
        Ok(rows)
    }

    /// What's still to do: the ones with a time first, soonest first, then the
    /// rest in the order you added them.
    pub fn todos_open(&self) -> Res<Vec<Todo>> {
        self.todos_where("done_at IS NULL ORDER BY due_at IS NULL, due_at, id")
    }

    /// What you've ticked off, newest first.
    pub fn todos_done(&self) -> Res<Vec<Todo>> {
        self.todos_where("done_at IS NOT NULL ORDER BY done_at DESC, id DESC LIMIT 100")
    }

    pub fn todo_add(&self, text: &str, due_at: Option<i64>) -> Res<i64> {
        let text = tidy(text)?;
        let c = self.conn();
        c.execute("INSERT INTO todos (text, due_at, created_at) VALUES (?1, ?2, ?3)", params![text, due_at, now()]).map_err(err)?;
        Ok(c.last_insert_rowid())
    }

    /// Changes an item's words and time. A new time reminds you again.
    pub fn todo_edit(&self, id: i64, text: &str, due_at: Option<i64>) -> Res<()> {
        let text = tidy(text)?;
        self.conn()
            .execute(
                "UPDATE todos SET text = ?2, reminded = CASE WHEN due_at IS ?3 THEN reminded ELSE 0 END, due_at = ?3 WHERE id = ?1",
                params![id, text, due_at],
            )
            .map_err(err)
            .map(|_| ())
    }

    /// Reminds you again at `due_at`.
    pub fn todo_snooze(&self, id: i64, due_at: i64) -> Res<()> {
        self.conn().execute("UPDATE todos SET due_at = ?2, reminded = 0 WHERE id = ?1", params![id, due_at]).map_err(err).map(|_| ())
    }

    /// Ticks an item, or puts it back. Returns whether that changed anything.
    /// One put back after its time has passed is overdue, without a new reminder.
    pub fn todo_tick(&self, id: i64, done: bool, now: i64) -> Res<bool> {
        let c = self.conn();
        let changed = if done {
            c.execute("UPDATE todos SET done_at = ?2 WHERE id = ?1 AND done_at IS NULL", params![id, now])
        } else {
            c.execute(
                "UPDATE todos SET done_at = NULL, reminded = CASE WHEN due_at <= ?2 THEN 1 ELSE reminded END WHERE id = ?1 AND done_at IS NOT NULL",
                params![id, now],
            )
        };
        Ok(changed.map_err(err)? > 0)
    }

    pub fn todo_delete(&self, id: i64) -> Res<()> {
        self.conn().execute("DELETE FROM todos WHERE id = ?1", params![id]).map_err(err).map(|_| ())
    }

    pub fn todos_clear_done(&self) -> Res<()> {
        self.conn().execute("DELETE FROM todos WHERE done_at IS NOT NULL", []).map_err(err).map(|_| ())
    }

    /// Items whose time has come by `now`, each handed out once.
    pub fn todos_take_due(&self, now: i64) -> Res<Vec<Todo>> {
        let c = self.conn();
        let mut stmt = c
            .prepare(&format!(
                "UPDATE todos SET reminded = 1 WHERE done_at IS NULL AND reminded = 0 AND due_at <= ?1 RETURNING {COLUMNS}"
            ))
            .map_err(err)?;
        let mut due: Vec<Todo> = stmt.query_map([now], read).map_err(err)?.filter_map(Result::ok).collect();
        due.sort_by_key(|t| (t.due_at, t.id));
        Ok(due)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(list: Vec<Todo>) -> Vec<String> {
        list.into_iter().map(|t| t.text).collect()
    }

    #[test]
    fn timed_items_come_first_then_the_order_added() {
        let db = Db::in_memory();
        db.todo_add("buy milk", None).unwrap();
        db.todo_add("late", Some(900)).unwrap();
        db.todo_add("  water \n the plants ", None).unwrap();
        db.todo_add("soon", Some(100)).unwrap();
        assert_eq!(texts(db.todos_open().unwrap()), ["soon", "late", "buy milk", "water the plants"]);
        assert!(db.todo_add("  \n", None).is_err());
    }

    #[test]
    fn a_reminder_comes_once_and_does_not_finish_the_item() {
        let db = Db::in_memory();
        let id = db.todo_add("drink water", Some(100)).unwrap();
        db.todo_add("later", Some(10_000)).unwrap();
        db.todo_add("whenever", None).unwrap();
        assert!(db.todos_take_due(99).unwrap().is_empty());
        assert_eq!(texts(db.todos_take_due(200).unwrap()), ["drink water"]);
        assert!(db.todos_take_due(200).unwrap().is_empty());
        assert_eq!(db.todos_open().unwrap().len(), 3);
        db.todo_snooze(id, 300).unwrap();
        assert_eq!(texts(db.todos_take_due(300).unwrap()), ["drink water"]);
    }

    #[test]
    fn a_ticked_item_is_not_reminded() {
        let db = Db::in_memory();
        let id = db.todo_add("call mum", Some(100)).unwrap();
        assert!(db.todo_tick(id, true, 50).unwrap());
        assert!(!db.todo_tick(id, true, 60).unwrap(), "already ticked");
        assert!(db.todos_take_due(200).unwrap().is_empty());
        assert_eq!(db.todos_done().unwrap()[0].done_at, Some(50));
        // Put back after its time: overdue, but no surprise reminder.
        assert!(db.todo_tick(id, false, 300).unwrap());
        assert!(db.todos_take_due(400).unwrap().is_empty());
        assert_eq!(db.todos_open().unwrap()[0].due_at, Some(100));
    }

    #[test]
    fn a_new_time_reminds_again_but_new_words_do_not() {
        let db = Db::in_memory();
        let id = db.todo_add("essay", Some(100)).unwrap();
        db.todos_take_due(100).unwrap();
        db.todo_edit(id, "hand in the essay", Some(100)).unwrap();
        assert!(db.todos_take_due(150).unwrap().is_empty());
        db.todo_edit(id, "hand in the essay", Some(200)).unwrap();
        assert_eq!(texts(db.todos_take_due(200).unwrap()), ["hand in the essay"]);
        db.todo_edit(id, "hand in the essay", None).unwrap();
        assert!(db.todos_take_due(9999).unwrap().is_empty());
    }

    #[test]
    fn clearing_done_keeps_the_rest() {
        let db = Db::in_memory();
        let id = db.todo_add("a", None).unwrap();
        db.todo_add("b", None).unwrap();
        db.todo_tick(id, true, 1).unwrap();
        db.todos_clear_done().unwrap();
        assert!(db.todos_done().unwrap().is_empty());
        assert_eq!(texts(db.todos_open().unwrap()), ["b"]);
    }

    #[test]
    fn old_reminders_move_onto_the_list_once() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE reminders (id INTEGER PRIMARY KEY, text TEXT NOT NULL, due_at INTEGER NOT NULL, fired INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL);
             INSERT INTO reminders (text, due_at, fired, created_at) VALUES ('call mum', 500, 0, 10), ('over', 50, 1, 10), ('喝水', 400, 0, 20);",
        )
        .unwrap();
        create_table(&conn).unwrap();
        create_table(&conn).unwrap();
        let all: Vec<(String, i64, i64)> = conn
            .prepare("SELECT text, due_at, created_at FROM todos WHERE reminded = 0 AND done_at IS NULL ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(all, [("call mum".into(), 500, 10), ("喝水".into(), 400, 20)]);
        let left: i64 = conn.query_row("SELECT count(*) FROM reminders", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 1, "only the one that had already gone off stays behind");
    }
}
