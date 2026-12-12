//! Quiz questions, made by code from the dictionary (no AI): the meaning in
//! Chinese, the word for a Chinese meaning, the word for a WordNet
//! definition, a synonym, and filling the blank in a WordNet example. Wrong
//! options are real words of the same part of speech and similar frequency.

use rand::Rng;
use rand::seq::{IndexedRandom, SliceRandom};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::dict::{self, exchange, short_zh_for};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// "What does 'glad' mean?" → Chinese options.
    Meaning,
    /// "Which word means 高兴的?" → English options.
    Word,
    /// "Which word means: feeling joy?" → English options.
    Definition,
    /// "Which word is closest in meaning to 'glad'?"
    Synonym,
    /// "She was ____ than ever." → forms of words.
    Blank,
    /// Hear and read a sentence with the word missing, and type the word.
    Spell,
    /// Hear a whole sentence, and type it.
    Listen,
    /// Pick the word that completes a chunk: "We had to ____ the deadline."
    Chunk,
    /// Say a short sentence, then longer versions of it (see expansions.rs).
    Expand,
    /// Write a short email or text, and get the AI's feedback (see polish.rs).
    Polish,
}

impl Kind {
    /// Answered by typing, from a practice sentence (see sentences.rs).
    pub fn typed(self) -> bool {
        matches!(self, Kind::Spell | Kind::Listen)
    }

    /// Made from a sentence or chunk rather than the dictionary alone.
    pub fn needs_material(self) -> bool {
        matches!(self, Kind::Spell | Kind::Listen | Kind::Chunk | Kind::Expand | Kind::Polish)
    }
}

/// The kinds answered by picking one of four.
pub const KINDS: [Kind; 5] = [Kind::Meaning, Kind::Word, Kind::Definition, Kind::Synonym, Kind::Blank];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Question {
    /// The word being practised.
    pub word: String,
    pub kind: Kind,
    pub prompt: String,
    /// The sentence or definition the prompt is about, shown on its own line.
    pub detail: Option<String>,
    pub options: Vec<String>,
    pub answer: usize,
    /// Shown after answering: "glad · a. 高兴的，乐意的".
    pub explain: String,
    /// Typed questions: what to type (the word's form, or the whole sentence).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer_text: Option<String>,
    /// Typed questions: what Mochi reads aloud.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<String>,
    /// A help shown with the question (the word's meaning, for spelling).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// The sentence in Chinese, shown after answering.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translation: Option<String>,
    /// Where the sentence happens: "Office hours", "Transit".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    /// Sentence expansion: the drill's steps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expand: Option<super::expansions::Drill>,
    /// Write & Polish: the writing task.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polish: Option<super::polish::Task>,
}

/// A word as practice sentences need it: its dictionary spelling, short
/// meaning, and every form it can take ("run", "ran", "running"...).
pub struct Forms {
    pub word: String,
    pub zh: String,
    pub forms: Vec<(char, String)>,
}

pub fn forms(conn: &Connection, word: &str) -> Option<Forms> {
    let w = word_info(conn, word)?;
    Some(Forms { forms: word_forms(&w), word: w.word, zh: w.zh })
}

fn word_forms(w: &Word) -> Vec<(char, String)> {
    let mut forms: Vec<(char, String)> = vec![('0', w.word.clone())];
    forms.extend(exchange(&w.exchange).into_iter().filter(|(c, _)| "pdi3rts".contains(*c)));
    forms
}

/// Where the word (in any of its forms) first appears in `text`: (start, the form as written).
pub fn locate<'a>(text: &'a str, forms: &[(char, String)]) -> Option<(usize, &'a str, char)> {
    tokens(text)
        .into_iter()
        .find_map(|(start, token)| forms.iter().find(|(_, f)| f.eq_ignore_ascii_case(token)).map(|(c, _)| (start, token, *c)))
}

/// A typed question from a practice sentence.
pub fn typed(f: &Forms, kind: Kind, sentence: &super::sentences::Sentence) -> Option<Question> {
    let explain = format!("{} · {}", f.word, f.zh);
    let base = Question {
        word: f.word.clone(),
        kind,
        prompt: String::new(),
        detail: None,
        options: Vec::new(),
        answer: 0,
        explain,
        answer_text: None,
        audio: Some(sentence.text.clone()),
        hint: None,
        translation: (!sentence.zh.is_empty()).then(|| sentence.zh.clone()),
        scene: (!sentence.scene.is_empty()).then(|| sentence.scene.clone()),
        expand: None,
        polish: None,
    };
    match kind {
        Kind::Spell => {
            let (start, token, _) = locate(&sentence.text, &f.forms)?;
            let blanked = format!("{}____{}", &sentence.text[..start], &sentence.text[start + token.len()..]);
            Some(Question {
                prompt: "Type the missing word.".into(),
                detail: Some(blanked),
                hint: Some(f.zh.clone()),
                answer_text: Some(token.to_string()),
                ..base
            })
        }
        Kind::Listen => Some(Question {
            prompt: "Type the sentence you hear.".into(),
            answer_text: Some(sentence.text.clone()),
            ..base
        }),
        _ => None,
    }
}

/// What the quiz needs to know about a word.
struct Word {
    word: String,
    pos: &'static str,
    rank: i64,
    zh: String,
    exchange: String,
}

fn word_info(conn: &Connection, word: &str) -> Option<Word> {
    let (word, zh, rank, exchange): (String, String, i64, String) = conn
        .query_row(
            "SELECT word, zh, rank, exchange FROM entry WHERE word = ?1 ORDER BY word = ?1 COLLATE BINARY DESC, rank = 0, rank LIMIT 1",
            params![word.trim()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .ok()??;
    // The part of speech WordNet knows most senses of ("run": the verb), if any.
    let main: Option<String> = conn
        .query_row(
            "SELECT pos FROM wn_sense WHERE lemma = ?1 AND pos IN ('n', 'v', 'a', 'r') GROUP BY pos ORDER BY count(*) DESC LIMIT 1",
            params![word],
            |r| r.get(0),
        )
        .ok();
    let (pos, short) = short_zh_for(&zh, main.as_deref().unwrap_or(""))?;
    let pos = match main.as_deref() {
        Some("n") => "n",
        Some("v") => "v",
        Some("a") => "a",
        Some("r") => "r",
        _ => pos,
    };
    Some(Word { word, pos, rank: if rank > 0 { rank } else { 20_000 }, zh: short, exchange })
}

/// Common words like `w`, for wrong options: (word, short Chinese meaning, exchange).
fn neighbours(conn: &Connection, w: &Word, avoid: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let bands = [(w.rank / 2, w.rank * 2 + 1500), (0, i64::MAX)];
    for (lo, hi) in bands {
        let Ok(mut q) = conn.prepare_cached("SELECT word, zh FROM pool WHERE pos = ?1 AND rank BETWEEN ?2 AND ?3 ORDER BY random() LIMIT 40")
        else {
            break;
        };
        let rows: Vec<(String, String)> =
            q.query_map(params![w.pos, lo, hi], |r| Ok((r.get(0)?, r.get(1)?))).map(|r| r.flatten().collect()).unwrap_or_default();
        for (word, zh) in rows {
            let clash = word.eq_ignore_ascii_case(&w.word)
                || avoid.iter().any(|a| a.eq_ignore_ascii_case(&word))
                || zh == w.zh
                || out.iter().any(|(o, z)| o == &word || z == &zh);
            if !clash {
                out.push((word, zh));
            }
        }
        if out.len() >= 12 {
            break;
        }
    }
    out
}

/// The word's WordNet synsets in its main part of speech.
fn synsets(conn: &Connection, w: &Word) -> Vec<String> {
    let Ok(mut q) = conn.prepare_cached(
        "SELECT synset FROM wn_sense WHERE lemma = ?1 AND pos = ?2 ORDER BY ord LIMIT 6",
    ) else {
        return Vec::new();
    };
    q.query_map(params![w.word, w.pos], |r| r.get(0)).map(|r| r.flatten().collect()).unwrap_or_default()
}

fn all_synonyms(conn: &Connection, w: &Word) -> Vec<String> {
    let Ok(mut q) = conn.prepare_cached(
        "SELECT DISTINCT b.lemma FROM wn_sense a JOIN wn_sense b ON b.synset = a.synset WHERE a.lemma = ?1 AND b.lemma <> ?1",
    ) else {
        return Vec::new();
    };
    q.query_map(params![w.word], |r| r.get(0)).map(|r| r.flatten().collect()).unwrap_or_default()
}

/// Puts the right answer among three wrong ones; returns options and its index.
fn shuffle_in(right: String, wrong: Vec<String>, rng: &mut impl Rng) -> (Vec<String>, usize) {
    let mut options: Vec<String> = wrong.into_iter().take(3).collect();
    let at = rng.random_range(0..=options.len());
    options.insert(at, right);
    (options, at)
}

/// A question about `word`, of a random kind that works for it.
pub fn make(conn: &Connection, word: &str, rng: &mut impl Rng) -> Option<Question> {
    make_from(conn, word, &KINDS, rng)
}

/// A question about `word`, of a random kind among `kinds` (pick-one kinds only).
pub fn make_from(conn: &Connection, word: &str, kinds: &[Kind], rng: &mut impl Rng) -> Option<Question> {
    let mut kinds: Vec<Kind> = kinds.iter().copied().filter(|k| !k.needs_material()).collect();
    kinds.shuffle(rng);
    kinds.into_iter().find_map(|k| make_kind(conn, word, k, rng))
}

pub fn make_kind(conn: &Connection, word: &str, kind: Kind, rng: &mut impl Rng) -> Option<Question> {
    let w = word_info(conn, word)?;
    let explain = format!("{} · {}", w.word, w.zh);
    let synonyms = all_synonyms(conn, &w);
    let near = neighbours(conn, &w, &synonyms);
    if near.len() < 3 {
        return None;
    }
    let words = |near: &[(String, String)]| near.iter().map(|(w, _)| w.clone()).collect::<Vec<_>>();
    let (prompt, detail, (options, answer)) = match kind {
        Kind::Meaning => (
            format!("What does “{}” mean?", w.word),
            None,
            shuffle_in(w.zh.clone(), near.iter().map(|(_, z)| z.clone()).collect(), rng),
        ),
        Kind::Word => (format!("Which word means “{}”?", w.zh), None, shuffle_in(w.word.clone(), words(&near), rng)),
        Kind::Definition => {
            let gloss = synsets(conn, &w).into_iter().find_map(|s| {
                let gloss: String = conn.query_row("SELECT gloss FROM wn_synset WHERE id = ?1", params![s], |r| r.get(0)).ok()?;
                (!gloss.is_empty() && !mentions(&gloss, &w)).then_some(gloss)
            })?;
            ("Which word means this?".into(), Some(gloss), shuffle_in(w.word.clone(), words(&near), rng))
        }
        Kind::Synonym => {
            // A synonym common enough to be in the quiz pool, from the main sense.
            let pick = synsets(conn, &w).into_iter().take(2).find_map(|s| {
                dict::synonyms(conn, &s, &w.word).into_iter().find(|syn| {
                    !syn.contains(' ')
                        && !syn.eq_ignore_ascii_case(&w.word)
                        && conn.query_row("SELECT 1 FROM pool WHERE word = ?1", params![syn], |_| Ok(())).is_ok()
                })
            })?;
            (format!("Which word is closest in meaning to “{}”?", w.word), None, shuffle_in(pick, words(&near), rng))
        }
        Kind::Blank => {
            let (sentence, code, form) = synsets(conn, &w).into_iter().find_map(|s| {
                dict::examples(conn, &s).into_iter().find_map(|ex| blank(&ex, &w))
            })?;
            // The wrong options take the same form ("happier" → "sadder").
            let wrong: Vec<String> = near
                .iter()
                .filter_map(|(n, _)| {
                    if code == '0' {
                        return Some(n.clone());
                    }
                    let ex: String = conn.query_row("SELECT exchange FROM entry WHERE word = ?1", params![n], |r| r.get(0)).ok()?;
                    exchange(&ex).into_iter().find(|(c, _)| *c == code).map(|(_, f)| f)
                })
                .collect();
            if wrong.len() < 3 {
                return None;
            }
            ("Fill in the blank.".into(), Some(sentence), shuffle_in(form, wrong, rng))
        }
        // Typed kinds come from practice sentences: see `typed`.
        Kind::Spell | Kind::Listen | Kind::Chunk | Kind::Expand | Kind::Polish => return None,
    };
    if options.len() < 4 {
        return None;
    }
    Some(Question {
        word: w.word,
        kind,
        prompt,
        detail,
        options,
        answer,
        explain,
        answer_text: None,
        audio: None,
        hint: None,
        translation: None,
        scene: None,
        expand: None,
        polish: None,
    })
}

/// Whether a definition gives the word away ("happiness" in the gloss of "happy").
fn mentions(gloss: &str, w: &Word) -> bool {
    let len = w.word.len();
    let stem: String = w.word.to_lowercase().chars().take(if len <= 4 { len } else { (len - 2).max(4) }).collect();
    gloss.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|t| t.starts_with(&stem))
}

/// Blanks the word (or one of its forms) in an example: (sentence, form code, form).
fn blank(example: &str, w: &Word) -> Option<(String, char, String)> {
    let forms = word_forms(w);
    let (start, token, code) = locate(example, &forms)?;
    let form = forms.iter().find(|(c, _)| *c == code).map(|(_, f)| f.clone())?;
    let sentence = format!("{}____{}", &example[..start], &example[start + token.len()..]);
    let form = if token.chars().next().is_some_and(char::is_uppercase) { capitalize(&form) } else { form };
    Some((sentence, code, form))
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Words in a sentence, with where each starts. A hyphen between letters
/// stays inside the word ("co-op").
fn tokens(s: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = None;
    let bytes = s.as_bytes();
    for (i, c) in s.char_indices() {
        let joins = c == '-' && start.is_some() && bytes.get(i + 1).is_some_and(|b| b.is_ascii_alphabetic());
        if c.is_ascii_alphabetic() || joins {
            start.get_or_insert(i);
        } else if let Some(st) = start.take() {
            out.push((st, &s[st..i]));
        }
    }
    if let Some(st) = start {
        out.push((st, &s[st..]));
    }
    out
}

/// A word to practise from an exam list (or any common word if `tag` is
/// empty), skipping `avoid`.
pub fn random_word(conn: &Connection, tag: &str, avoid: &[String], rng: &mut impl Rng) -> Option<String> {
    let rows: Vec<String> = if tag.is_empty() {
        let Ok(mut q) = conn.prepare_cached("SELECT word FROM pool WHERE rank < 6000 ORDER BY random() LIMIT 20") else { return None };
        q.query_map([], |r| r.get(0)).map(|r| r.flatten().collect()).unwrap_or_default()
    } else {
        let Ok(mut q) = conn.prepare_cached("SELECT word FROM pool WHERE (' ' || tags || ' ') LIKE ?1 ORDER BY random() LIMIT 20") else {
            return None;
        };
        q.query_map(params![format!("% {tag} %")], |r| r.get(0)).map(|r| r.flatten().collect()).unwrap_or_default()
    };
    let fresh: Vec<&String> = rows.iter().filter(|w| !avoid.iter().any(|a| a.eq_ignore_ascii_case(w))).collect();
    fresh.choose(rng).map(|w| w.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::dict::tests::sample;

    #[test]
    fn every_kind_of_question_has_one_right_answer() {
        let conn = sample();
        let mut rng = rand::rng();
        for _ in 0..20 {
            let q = make_kind(&conn, "happy", Kind::Meaning, &mut rng).unwrap();
            assert_eq!(q.options.len(), 4);
            assert_eq!(q.options[q.answer], "快乐的，幸福的");
            let mut sorted = q.options.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), 4, "no repeated options: {:?}", q.options);
            assert!(!q.options.contains(&"高兴的，乐意的".to_string()), "a synonym's meaning is never a wrong option");
        }
        let q = make_kind(&conn, "happy", Kind::Word, &mut rng).unwrap();
        assert_eq!(q.options[q.answer], "happy");
        assert!(!q.options.contains(&"glad".to_string()), "a synonym is never a wrong option");

        let q = make_kind(&conn, "happy", Kind::Definition, &mut rng).unwrap();
        assert_eq!(q.detail.as_deref(), Some("enjoying or showing joy & pleasure"));

        let q = make_kind(&conn, "happy", Kind::Synonym, &mut rng).unwrap();
        assert_eq!(q.options[q.answer], "glad");

        let q = make_kind(&conn, "happy", Kind::Blank, &mut rng).unwrap();
        assert!(q.options[q.answer] == "happy" || q.options[q.answer] == "happier");
        assert!(q.detail.unwrap().contains("____"));
    }

    #[test]
    fn blanks_the_word_or_its_forms() {
        let w = Word { word: "happy".into(), pos: "a", rank: 1, zh: String::new(), exchange: "r:happier/t:happiest".into() };
        assert_eq!(blank("she was happier than ever", &w), Some(("she was ____ than ever".into(), 'r', "happier".into())));
        assert_eq!(blank("Happy days", &w), Some(("____ days".into(), '0', "Happy".into())));
        assert_eq!(blank("unhappy days", &w), None);
    }

    #[test]
    fn a_definition_that_gives_the_word_away_is_skipped() {
        let w = Word { word: "happy".into(), pos: "a", rank: 1, zh: String::new(), exchange: String::new() };
        assert!(mentions("marked by happiness", &w));
        assert!(!mentions("enjoying joy", &w));
    }

    #[test]
    fn picks_practice_words_from_a_list() {
        let conn = sample();
        let mut rng = rand::rng();
        let w = random_word(&conn, "cet4", &["happy".into(), "glad".into(), "sad".into()], &mut rng).unwrap();
        assert_eq!(w, "quick");
        assert!(random_word(&conn, "gre", &[], &mut rng).is_none());
    }

    /// Prints questions from the real dictionary at MOCHI_DICT_DB.
    #[test]
    #[ignore]
    fn questions_from_the_real_dictionary() {
        let conn = Connection::open(std::env::var("MOCHI_DICT_DB").unwrap()).unwrap();
        let mut rng = rand::rng();
        for word in ["happy", "run", "abandon", "curious", "river", "quickly", "negotiate", "ambiguous"] {
            for kind in KINDS {
                match make_kind(&conn, word, kind, &mut rng) {
                    Some(q) => eprintln!("{word} {kind:?}: {} {} {:?} -> {}", q.prompt, q.detail.unwrap_or_default(), q.options, q.answer),
                    None => eprintln!("{word} {kind:?}: -"),
                }
            }
        }
        for tag in ["", "cet4", "gre"] {
            let w = random_word(&conn, tag, &[], &mut rng);
            eprintln!("level {tag:?}: {w:?}");
        }
    }
}
