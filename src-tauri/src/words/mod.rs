//! Learning English with Mochi: an offline dictionary, your word book with
//! spaced reviews, quizzes made from the dictionary, and the odd pop quiz
//! from Mochi (Settings → Learning; never during a focus session).

pub mod ai_written;
pub mod book;
pub mod chunks;
pub mod dict;
#[cfg(test)]
mod eval;
pub mod expansions;
pub mod polish;
pub mod quiz;
pub mod sentences;

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::db::Db;
use crate::notice::{self, Notice};
use crate::settings::SettingsStore;
use quiz::Question;

/// How often Mochi asks you a word on its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuizPops {
    Off,
    /// About every hour and a half.
    #[default]
    Sometimes,
    /// About every half hour.
    Often,
}

impl QuizPops {
    fn every(self) -> Option<Duration> {
        match self {
            QuizPops::Off => None,
            QuizPops::Sometimes => Some(Duration::from_secs(90 * 60)),
            QuizPops::Often => Some(Duration::from_secs(30 * 60)),
        }
    }
}

/// Where the dictionary lives: %APPDATA%\com.desktoppet.app\dict.
/// The dictionary's folder: wherever it's installed, else where it would go.
pub fn dict_dir(app: &AppHandle) -> Option<PathBuf> {
    let roots = crate::files::roots(app);
    roots
        .iter()
        .map(|r| r.join("dict"))
        .find(|d| d.join(dict::DB_NAME).is_file())
        .or_else(|| crate::files::ai_root(app).map(|r| r.join("dict")))
}

pub fn dict_ready(app: &AppHandle) -> bool {
    dict_dir(app).is_some_and(|d| d.join(dict::DB_NAME).is_file())
}

pub struct Words {
    /// The dictionary, opened read-only the first time it's needed.
    dict: Mutex<Option<Connection>>,
    /// The pop quiz on screen, waiting for an answer.
    pending: Mutex<Option<Question>>,
    last_pop: Mutex<Instant>,
    /// The local AI is writing speaking drills in the background.
    writing: std::sync::atomic::AtomicBool,
}

/// Drills and tasks not done for this long count as new again.
pub const FRESH_SECS: i64 = 21 * 24 * 3600;
/// One that didn't go well comes back after three days instead: it counts as
/// done this much earlier.
pub const SOONER_SECS: i64 = FRESH_SECS - 3 * 24 * 3600;

/// The real-life practice, apart from your words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Skill {
    /// Sentence expansion.
    Speak,
    /// Write & Polish.
    Write,
}

/// How much real-life practice there is in a scene.
#[derive(Clone, Debug, Serialize)]
pub struct SceneCount {
    pub scene: String,
    pub speak: usize,
    /// Speaking drills not done lately.
    pub speak_new: usize,
    pub write: usize,
    pub write_new: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct RealStatus {
    pub scenes: Vec<SceneCount>,
    /// Drills and tasks done in the last seven days.
    pub speak_week: usize,
    pub write_week: usize,
}

/// The scenes with their counts: the speaking scenes first, then the ones
/// only writing has (friends, the group chat, Marketplace).
pub fn real_status(db: &Db) -> RealStatus {
    let mut scenes: Vec<SceneCount> = expansions::counts(db)
        .into_iter()
        .map(|(scene, speak, speak_new)| SceneCount { scene, speak, speak_new, write: 0, write_new: 0 })
        .collect();
    for (scene, write, write_new) in polish::counts(db) {
        match scenes.iter_mut().find(|s| s.scene == scene) {
            Some(s) => {
                s.write = write;
                s.write_new = write_new;
            }
            None => scenes.push(SceneCount { scene, speak: 0, speak_new: 0, write, write_new }),
        }
    }
    RealStatus { scenes, speak_week: expansions::done_this_week(db), write_week: polish::done_this_week(db) }
}

/// Records a speaking drill or writing task you did (by its full sentence
/// or task), and whether it went well.
pub fn real_done(db: &Db, skill: Skill, key: &str, ok: bool) {
    match skill {
        Skill::Speak => db.expansion_done(key, ok),
        Skill::Write => polish::done(db, key, ok),
    }
}

/// A word Mochi picked off the screen, shown on the card in its paws.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WordCard {
    pub text: String,
    pub zh: String,
}

impl Default for Words {
    fn default() -> Self {
        Words { dict: Mutex::new(None), pending: Mutex::new(None), last_pop: Mutex::new(Instant::now()), writing: Default::default() }
    }
}

impl Words {
    /// Runs `f` with the dictionary, or returns None if it isn't installed.
    pub fn with_dict<T>(&self, app: &AppHandle, f: impl FnOnce(&Connection) -> T) -> Option<T> {
        let mut guard = self.dict.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            let path = dict_dir(app)?.join(dict::DB_NAME);
            if !path.is_file() {
                return None;
            }
            *guard = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok();
        }
        guard.as_ref().map(f)
    }

    /// The dictionary word for something read off the screen, as Mochi's
    /// little card shows it ("Deadlines" → deadline · 最后期限), or None if
    /// it isn't a word the dictionary knows.
    pub fn card(&self, app: &AppHandle, token: &str) -> Option<WordCard> {
        self.with_dict(app, |c| {
            let entry = dict::lookup(c, token)?;
            let word = entry.base.unwrap_or(entry.word);
            let f = quiz::forms(c, &word)?;
            Some(WordCard { text: f.word, zh: f.zh })
        })
        .flatten()
    }

    /// Lets go of the dictionary file, so it can be deleted or replaced.
    pub fn close(&self) {
        *self.dict.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// The words for a round: due saved words first, then (if `level` is
    /// given) words from that list that make a question, `count` in all.
    fn pick_words(&self, app: &AppHandle, level: Option<&str>, count: usize) -> Vec<String> {
        let db = app.state::<std::sync::Arc<Db>>();
        let mut words: Vec<String> = db.words_due(count).into_iter().map(|w| w.word).collect();
        if let Some(level) = level {
            // New words only: a saved word that isn't due yet would get an
            // early review that pushes it much too far out.
            let mut avoid: Vec<String> = db.words().into_iter().map(|w| w.word).collect();
            avoid.extend(words.iter().cloned());
            self.with_dict(app, |conn| {
                let mut rng = rand::rng();
                let mut tries = 0;
                while words.len() < count && tries < count * 4 {
                    tries += 1;
                    if let Some(w) = quiz::random_word(conn, level, &avoid, &mut rng) {
                        avoid.push(w.clone());
                        words.push(w);
                    }
                }
            });
        }
        words
    }

    /// A practice round of the chosen kinds. Typed kinds (spelling,
    /// listening) need a sentence for each word: from the bank, saved, newly
    /// written by the local AI, or WordNet; a word with none gets a pick-one
    /// question instead, if any of those kinds were chosen.
    pub async fn practice_round(&self, app: &AppHandle, level: Option<&str>, count: usize, kinds: &[quiz::Kind]) -> Vec<Question> {
        use rand::seq::IndexedRandom;
        let kinds: Vec<quiz::Kind> = if kinds.is_empty() { quiz::KINDS.to_vec() } else { kinds.to_vec() };
        let words = self.pick_words(app, level, count);
        let db = app.state::<std::sync::Arc<Db>>().inner().clone();

        // Give each word a kind, and find sentences for the typed ones.
        let plan: Vec<(String, quiz::Kind)> = {
            let mut rng = rand::rng();
            words.into_iter().map(|w| (w, *kinds.choose(&mut rng).unwrap_or(&quiz::Kind::Meaning))).collect()
        };
        let typed_words: Vec<String> = plan.iter().filter(|(_, k)| k.typed()).map(|(w, _)| w.clone()).collect();
        let chunk_words: Vec<String> = plan.iter().filter(|(_, k)| *k == quiz::Kind::Chunk).map(|(w, _)| w.clone()).collect();
        let mut found: std::collections::HashMap<String, sentences::Sentence> = Default::default();
        let mut missing: Vec<quiz::Forms> = Vec::new();
        let mut no_chunks: Vec<quiz::Forms> = Vec::new();
        self.with_dict(app, |conn| {
            let mut rng = rand::rng();
            for w in &typed_words {
                let Some(f) = quiz::forms(conn, w) else { continue };
                match sentences::from_bank(&f, &mut rng).or_else(|| sentences::from_saved(&db, &f, &mut rng)) {
                    Some(s) => {
                        found.insert(w.clone(), s);
                    }
                    None => missing.push(f),
                }
            }
            for w in &chunk_words {
                let Some(f) = quiz::forms(conn, w) else { continue };
                if chunks::from_known(conn, &db, &f, &mut rng).is_none() {
                    no_chunks.push(f);
                }
            }
        });
        // The local AI writes the rest, five words at a time.
        for batch in missing.chunks(5) {
            sentences::write(app, batch).await;
        }
        for batch in no_chunks.chunks(5) {
            chunks::write(app, batch).await;
        }
        // Speaking drills: once the hand-written ones (and earlier AI ones)
        // have all been done lately, the local AI writes some new ones.
        let expand_slots = plan.iter().filter(|(_, k)| *k == quiz::Kind::Expand).count();
        if expand_slots > 0 && expansions::fresh_count(&db, None) < expand_slots {
            expansions::write(app, expand_slots.max(4), None).await;
        }
        let polish_slots = plan.iter().filter(|(_, k)| *k == quiz::Kind::Polish).count();
        let (mut drills, mut tasks) = {
            let mut rng = rand::rng();
            (expansions::pick(&db, expand_slots, None, &mut rng), polish::pick(&db, polish_slots, None, &mut rng))
        };
        let missing_words: Vec<String> = missing.iter().map(|f| f.word.clone()).collect();

        self.with_dict(app, |conn| {
            let mut rng = rand::rng();
            plan.iter()
                .filter_map(|(w, kind)| {
                    if *kind == quiz::Kind::Polish {
                        if let Some(t) = tasks.pop() {
                            return Some(polish::question(t));
                        }
                    }
                    if *kind == quiz::Kind::Expand {
                        if let Some(d) = drills.pop() {
                            return Some(expansions::question(d));
                        }
                    }
                    if *kind == quiz::Kind::Chunk {
                        let f = quiz::forms(conn, w)?;
                        if let Some(q) = chunks::from_known(conn, &db, &f, &mut rng) {
                            return Some(q);
                        }
                    }
                    if kind.typed() {
                        let f = quiz::forms(conn, w)?;
                        let sentence = found.get(w).cloned().or_else(|| {
                            if missing_words.contains(&f.word) {
                                sentences::from_saved(&db, &f, &mut rng).or_else(|| sentences::from_wordnet(conn, &f, &mut rng))
                            } else {
                                None
                            }
                        });
                        if let Some(q) = sentence.and_then(|s| quiz::typed(&f, *kind, &s)) {
                            return Some(q);
                        }
                    }
                    quiz::make_from(conn, w, &kinds, &mut rng)
                })
                .collect()
        })
        .unwrap_or_default()
    }

    /// A round of real-life practice: speaking drills or writing tasks, in
    /// `scene` or any. Speaking drills run out of new ones in a scene after a
    /// while; then the local AI writes some for it.
    pub async fn real_round(&self, app: &AppHandle, skill: Skill, scene: Option<&str>, count: usize) -> Vec<Question> {
        let db = app.state::<std::sync::Arc<Db>>().inner().clone();
        match skill {
            Skill::Speak => {
                if scene.is_some_and(|s| !expansions::SCENES.contains(&s)) {
                    return Vec::new();
                }
                let round: Vec<Question> = {
                    let mut rng = rand::rng();
                    expansions::pick(&db, count, scene, &mut rng).into_iter().map(expansions::question).collect()
                };
                // Running low on new drills here: the local AI writes a few
                // while you practise, rather than making you wait now.
                if expansions::fresh_count(&db, scene) < count * 2 && !self.writing.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    let (app, scene) = (app.clone(), scene.map(str::to_string));
                    tauri::async_runtime::spawn(async move {
                        expansions::write(&app, 5, scene.as_deref()).await;
                        app.state::<Words>().writing.store(false, std::sync::atomic::Ordering::SeqCst);
                    });
                }
                round
            }
            Skill::Write => {
                let mut rng = rand::rng();
                polish::pick(&db, count, scene, &mut rng).into_iter().map(polish::question).collect()
            }
        }
    }

    /// Questions for a practice round: due saved words first, then (if
    /// `level` is given) words from that list, `count` in all.
    pub fn round(&self, app: &AppHandle, level: Option<&str>, count: usize) -> Vec<Question> {
        let db = app.state::<std::sync::Arc<Db>>();
        let due: Vec<String> = db.words_due(count).into_iter().map(|w| w.word).collect();
        // Saved words that aren't due stay out (an early review would push them too far).
        let mut avoid: Vec<String> = db.words().into_iter().map(|w| w.word).collect();
        self.with_dict(app, |conn| {
            let mut rng = rand::rng();
            let mut out: Vec<Question> = due.iter().filter_map(|w| quiz::make(conn, w, &mut rng)).collect();
            if let Some(level) = level {
                let mut tries = 0;
                while out.len() < count && tries < count * 4 {
                    tries += 1;
                    if let Some(w) = quiz::random_word(conn, level, &avoid, &mut rng) {
                        avoid.push(w.clone());
                        if let Some(q) = quiz::make(conn, &w, &mut rng) {
                            out.push(q);
                        }
                    }
                }
            }
            out
        })
        .unwrap_or_default()
    }

    /// Asks a word in a notice, if it's time and nothing is in the way.
    fn maybe_pop(&self, app: &AppHandle) {
        let settings = app.state::<SettingsStore>().get();
        let Some(every) = settings.quiz_pops.every() else { return };
        let mut last = self.last_pop.lock().unwrap_or_else(|e| e.into_inner());
        let busy = app.state::<crate::focus::Focus>().state().is_some()
            // Away from the computer, or busy typing.
            || !(5..=300).contains(&crate::input::idle_seconds().unwrap_or(10));
        if last.elapsed() < every || busy || !dict_ready(app) {
            return;
        }
        *last = Instant::now();
        drop(last);
        let level = settings.word_level.clone();
        let Some(q) = self.round(app, Some(&level), 1).into_iter().next() else { return };
        let mut text = q.prompt.clone();
        if let Some(detail) = &q.detail {
            text = format!("{text}\n{detail}");
        }
        let mut n = Notice::new("quiz", "✏️", format!("Quiz time!\n{text}")).style("quiz");
        for (i, option) in q.options.iter().enumerate() {
            n = n.button(format!("quiz:{i}"), option);
        }
        *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(q);
        notice::show(app, n.button("dismiss", "Not now"));
    }

    /// You picked option `i` of the pop quiz.
    pub fn answer_pop(&self, app: &AppHandle, i: usize) {
        let Some(q) = self.pending.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        let right = i == q.answer;
        let db = app.state::<std::sync::Arc<Db>>();
        let (saved, added) = db.word_answered(&q.word, right, book::Answer::Recognise, "quiz").unwrap_or((None, false));
        let saved = saved.is_some();
        let _ = app.emit("words-changed", ());
        let mut n = if right {
            Notice::new("quiz", "✏️", format!("Yes! That's it.\n{}", q.explain)).button("dismiss", "Yay!")
        } else if added {
            Notice::new("quiz", "✏️", format!("Not quite: it's “{}”.\n{}\nSaved to your words, so it comes back soon.", q.options[q.answer], q.explain))
                .button("dismiss", "OK")
        } else {
            Notice::new("quiz", "✏️", format!("Not quite: it's “{}”.\n{}", q.options[q.answer], q.explain)).button("dismiss", "OK")
        };
        if !saved {
            n = n.button(format!("quiz-save:{}", q.word), "Save word");
        }
        notice::show(app, n.button(format!("learn:{}", q.word), "Look it up"));
    }
}

/// Checks every minute whether Mochi should ask you a word.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            app.state::<Words>().maybe_pop(&app);
        }
    });
}
