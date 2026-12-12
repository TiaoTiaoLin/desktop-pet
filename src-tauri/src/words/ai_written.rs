//! The practice Mochi's AI wrote and kept (sentences for spelling and
//! dictation, word chunks, speaking drills), for Settings → Storage: to look
//! through, remove one by one, or clear. Removing one only means the AI may
//! write a new one when it's needed; the hand-written sets aren't here.

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::db::Db;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiKind {
    /// A sentence for spelling and dictation (practice_sentences).
    Sentence,
    /// A word chunk (practice_chunks).
    Chunk,
    /// A sentence expansion drill (practice_expansions).
    Drill,
}

#[derive(Clone, Debug, Serialize)]
pub struct AiItem {
    pub kind: AiKind,
    pub id: i64,
    /// What it's for: the word, or the drill's scene.
    pub label: String,
    /// The sentence, chunk or drill.
    pub text: String,
    /// The Chinese, if any.
    pub zh: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct AiWritten {
    pub sentences: usize,
    pub chunks: usize,
    pub drills: usize,
    /// The newest first, at most `LIST_MAX`.
    pub items: Vec<AiItem>,
}

const LIST_MAX: i64 = 300;

pub fn list(db: &Db) -> AiWritten {
    let c = db.conn();
    let count = |table: &str| c.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize;
    let (sentences, chunks, drills) = (count("practice_sentences"), count("practice_chunks"), count("practice_expansions"));
    let sql = "SELECT 'sentence', id, word, text, zh, created_at FROM practice_sentences
               UNION ALL SELECT 'chunk', id, word, chunk || ': ' || sentence, chunk_zh, created_at FROM practice_chunks
               UNION ALL SELECT 'drill', id, scene, core || ' → ' || full, zh, created_at FROM practice_expansions
               ORDER BY 6 DESC, 2 DESC LIMIT ?1";
    let items = c
        .prepare(sql)
        .and_then(|mut q| {
            q.query_map([LIST_MAX], |r| {
                let kind = match r.get::<_, String>(0)?.as_str() {
                    "sentence" => AiKind::Sentence,
                    "chunk" => AiKind::Chunk,
                    _ => AiKind::Drill,
                };
                Ok(AiItem { kind, id: r.get(1)?, label: r.get(2)?, text: r.get(3)?, zh: r.get(4)?, created_at: r.get(5)? })
            })
            .map(|rows| rows.flatten().collect())
        })
        .unwrap_or_default();
    AiWritten { sentences, chunks, drills, items }
}

/// Removes one item. A drill's history goes with it.
pub fn remove(db: &Db, kind: AiKind, id: i64) -> Result<(), String> {
    let c = db.conn();
    let res = match kind {
        AiKind::Sentence => c.execute("DELETE FROM practice_sentences WHERE id = ?1", params![id]),
        AiKind::Chunk => c.execute("DELETE FROM practice_chunks WHERE id = ?1", params![id]),
        AiKind::Drill => c
            .execute("DELETE FROM expansions_seen WHERE full IN (SELECT full FROM practice_expansions WHERE id = ?1)", params![id])
            .and_then(|_| c.execute("DELETE FROM practice_expansions WHERE id = ?1", params![id])),
    };
    res.map(|_| ()).map_err(|e| e.to_string())
}

/// Removes everything the AI wrote (and the AI drills' history).
pub fn clear(db: &Db) -> Result<(), String> {
    db.conn()
        .execute_batch(
            "BEGIN;
             DELETE FROM expansions_seen WHERE full IN (SELECT full FROM practice_expansions);
             DELETE FROM practice_expansions;
             DELETE FROM practice_chunks;
             DELETE FROM practice_sentences;
             COMMIT;",
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::chunks::{Chunk, GapType};
    use crate::words::expansions::Drill;
    use crate::words::sentences::{Sentence, Source};

    #[test]
    fn lists_removes_and_clears_what_the_ai_wrote() {
        let db = Db::in_memory();
        assert_eq!(list(&db).items.len(), 0);
        let s = Sentence { text: "The deadline is next Monday morning.".into(), zh: "截止日期是下周一上午。".into(), scene: "Assignment".into(), source: Source::Ai };
        db.sentence_add("deadline", &s).unwrap();
        let c = Chunk {
            chunk: "meet a deadline".into(),
            gap: "meet".into(),
            gap_type: GapType::Verb,
            wrong: vec!["do".into(), "take".into(), "have".into()],
            scene: "Assignment".into(),
            sentence: "We worked late to meet the deadline.".into(),
            chunk_zh: "按时完成".into(),
            sentence_zh: String::new(),
        };
        db.chunk_add("deadline", &c).unwrap();
        let d = Drill {
            scene: "Transit".into(),
            core: "The bus is late.".into(),
            detail: "again".into(),
            middle: "The bus is late again.".into(),
            connector: "so".into(),
            hint: "walk".into(),
            full: "The bus is late again, so I'm going to walk.".into(),
            zh: String::new(),
        };
        db.expansion_add(&d).unwrap();
        db.expansion_done(&d.full, true);

        let all = list(&db);
        assert_eq!((all.sentences, all.chunks, all.drills, all.items.len()), (1, 1, 1, 3));
        let drill = all.items.iter().find(|i| i.kind == AiKind::Drill).unwrap();
        assert_eq!((drill.label.as_str(), drill.text.as_str()), ("Transit", "The bus is late. → The bus is late again, so I'm going to walk."));

        remove(&db, AiKind::Drill, drill.id).unwrap();
        let left = db.conn().query_row("SELECT COUNT(*) FROM expansions_seen", [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!((list(&db).drills, left), (0, 0), "the drill and its history are gone");

        clear(&db).unwrap();
        let none = list(&db);
        assert_eq!((none.sentences, none.chunks, none.drills), (0, 0, 0));
    }
}
