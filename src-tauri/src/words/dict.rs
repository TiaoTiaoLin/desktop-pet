//! The offline English dictionary: built once from ECDICT (English–Chinese,
//! with exam tags, word forms and frequency) and Open English WordNet
//! (English senses, examples, synonyms and antonyms) into one SQLite file.

use std::collections::HashMap;
use std::io::BufReader;
use std::path::Path;

use quick_xml::events::{BytesStart, Event};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

pub const DB_NAME: &str = "dictionary.sqlite";
pub const ECDICT: &str = "ecdict.csv";
pub const WORDNET: &str = "english-wordnet-2026.xml.gz";

/// Words longer than this are almost always junk rows.
const MAX_WORD: usize = 48;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// ---- building ----

/// Builds dictionary.sqlite in `dir` from the two downloaded files, then
/// deletes them. Writes to a temporary file first, so a half-built
/// dictionary is never mistaken for a finished one.
pub fn build(dir: &Path) -> Result<(), String> {
    let part = dir.join(format!("{DB_NAME}.part"));
    let _ = std::fs::remove_file(&part);
    {
        let conn = Connection::open(&part).map_err(err)?;
        conn.execute_batch("PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF;").map_err(err)?;
        create_tables(&conn)?;
        import_ecdict(&conn, &dir.join(ECDICT))?;
        import_wordnet(&conn, &dir.join(WORDNET))?;
        finish(&conn)?;
    }
    std::fs::rename(&part, dir.join(DB_NAME)).map_err(err)?;
    let _ = std::fs::remove_file(dir.join(ECDICT));
    let _ = std::fs::remove_file(dir.join(WORDNET));
    Ok(())
}

fn create_tables(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE entry (
             word TEXT NOT NULL COLLATE NOCASE,
             phonetic TEXT NOT NULL,
             zh TEXT NOT NULL,
             en TEXT NOT NULL,
             tags TEXT NOT NULL,
             collins INTEGER NOT NULL,
             oxford INTEGER NOT NULL,
             rank INTEGER NOT NULL,
             exchange TEXT NOT NULL
         );
         -- Common words for quizzes: their main part of speech and a short meaning.
         CREATE TABLE pool (
             word TEXT PRIMARY KEY,
             pos TEXT NOT NULL,
             rank INTEGER NOT NULL,
             zh TEXT NOT NULL,
             tags TEXT NOT NULL
         );
         CREATE TABLE wn_sense (lemma TEXT NOT NULL COLLATE NOCASE, pos TEXT NOT NULL, synset TEXT NOT NULL, ord INTEGER NOT NULL);
         CREATE TABLE wn_synset (id TEXT PRIMARY KEY, pos TEXT NOT NULL, gloss TEXT NOT NULL);
         CREATE TABLE wn_example (synset TEXT NOT NULL, text TEXT NOT NULL);
         CREATE TABLE wn_antonym (lemma TEXT NOT NULL COLLATE NOCASE, pos TEXT NOT NULL, other TEXT NOT NULL);
         CREATE TABLE wn_pron (lemma TEXT NOT NULL COLLATE NOCASE, variety TEXT NOT NULL, ipa TEXT NOT NULL);",
    )
    .map_err(err)
}

/// Letters first, then letters, spaces, hyphens, apostrophes and dots.
fn plausible_word(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && word.len() <= MAX_WORD
        && chars.all(|c| c.is_ascii_alphabetic() || matches!(c, ' ' | '-' | '\'' | '.'))
}

fn import_ecdict(conn: &Connection, path: &Path) -> Result<(), String> {
    let mut reader = csv::ReaderBuilder::new().has_headers(true).flexible(true).from_path(path).map_err(err)?;
    conn.execute_batch("BEGIN").map_err(err)?;
    {
        let mut insert = conn
            .prepare("INSERT INTO entry (word, phonetic, zh, en, tags, collins, oxford, rank, exchange) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)")
            .map_err(err)?;
        let mut pool = conn.prepare("INSERT OR IGNORE INTO pool (word, pos, rank, zh, tags) VALUES (?1, ?2, ?3, ?4, ?5)").map_err(err)?;
        for record in reader.records() {
            let Ok(r) = record else { continue };
            let field = |i: usize| r.get(i).unwrap_or("").trim().replace("\\n", "\n").replace('\r', "");
            let word = field(0);
            let zh = field(3);
            if !plausible_word(&word) || zh.is_empty() {
                continue;
            }
            let number = |i: usize| field(i).parse::<i64>().unwrap_or(0);
            let (collins, oxford, bnc, frq) = (number(5), number(6), number(8), number(9));
            // COCA frequency rank if known, else the BNC one.
            let rank = if frq > 0 { frq } else if bnc > 0 { bnc } else { 0 };
            let tags = field(7);
            insert
                .execute(params![word, field(1), zh, field(2), tags, collins, oxford, rank, field(10)])
                .map_err(err)?;
            let common = !tags.is_empty() || oxford > 0 || collins > 0;
            if common && rank > 0 && word.chars().all(|c| c.is_ascii_lowercase()) {
                if let Some((pos, short)) = short_zh(&zh) {
                    pool.execute(params![word, pos, rank, short, tags]).map_err(err)?;
                }
            }
        }
    }
    conn.execute_batch("COMMIT").map_err(err)
}

/// Pulls one attribute of an XML element.
fn attr(e: &BytesStart, name: &[u8]) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.as_ref() == name)
        .and_then(|a| a.unescape_value().ok().map(|v| v.into_owned()))
}

/// Reads Open English WordNet (WN-LMF XML, gzipped): every lexical entry's
/// senses, then every synset's definition and examples.
fn import_wordnet(conn: &Connection, path: &Path) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(err)?;
    let mut xml = quick_xml::Reader::from_reader(BufReader::new(flate2::read::GzDecoder::new(BufReader::new(file))));
    let mut buf = Vec::new();

    // Where we are in the document.
    let mut lemma = String::new();
    let mut pos = String::new();
    // Counts senses through the whole file: a word's entries sit together, in order.
    let mut ord = 0;
    let mut sense: Option<String> = None;
    let mut sense_synset = String::new();
    let mut synset: Option<(String, String)> = None;
    let mut gloss = String::new();
    // Which element's text we are collecting.
    let mut collecting: Option<&'static str> = None;
    let mut text = String::new();
    let mut variety = String::new();

    let mut sense_lemma: HashMap<String, (String, String)> = HashMap::new();
    let mut antonyms: Vec<(String, String, String)> = Vec::new();

    conn.execute_batch("BEGIN").map_err(err)?;
    let mut add_sense = conn.prepare("INSERT INTO wn_sense (lemma, pos, synset, ord) VALUES (?1, ?2, ?3, ?4)").map_err(err)?;
    let mut add_synset = conn.prepare("INSERT OR REPLACE INTO wn_synset (id, pos, gloss) VALUES (?1, ?2, ?3)").map_err(err)?;
    let mut add_example = conn.prepare("INSERT INTO wn_example (synset, text) VALUES (?1, ?2)").map_err(err)?;
    let mut add_pron = conn.prepare("INSERT INTO wn_pron (lemma, variety, ipa) VALUES (?1, ?2, ?3)").map_err(err)?;

    loop {
        let event = xml.read_event_into(&mut buf).map_err(|e| format!("WordNet file: {e}"))?;
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(event, Event::Empty(_));
                match e.name().as_ref() {
                    b"Lemma" => {
                        lemma = attr(e, b"writtenForm").unwrap_or_default();
                        // Adjective satellites ("s") are adjectives to a learner.
                        pos = attr(e, b"partOfSpeech").unwrap_or_default().replace('s', "a");
                    }
                    b"Pronunciation" if !empty => {
                        variety = attr(e, b"variety").unwrap_or_default();
                        collecting = Some("pron");
                        text.clear();
                    }
                    b"Sense" => {
                        let id = attr(e, b"id").unwrap_or_default();
                        sense_synset = attr(e, b"synset").unwrap_or_default();
                        ord += 1;
                        add_sense.execute(params![lemma, pos, sense_synset, ord]).map_err(err)?;
                        sense_lemma.insert(id.clone(), (lemma.clone(), pos.clone()));
                        sense = (!empty).then_some(id);
                    }
                    b"SenseRelation" if sense.is_some() => {
                        if attr(e, b"relType").as_deref() == Some("antonym") {
                            if let Some(target) = attr(e, b"target") {
                                antonyms.push((lemma.clone(), pos.clone(), target));
                            }
                        }
                    }
                    b"Synset" => {
                        synset = Some((attr(e, b"id").unwrap_or_default(), attr(e, b"partOfSpeech").unwrap_or_default().replace('s', "a")));
                        gloss.clear();
                    }
                    b"Definition" if !empty => {
                        collecting = Some("def");
                        text.clear();
                    }
                    b"Example" if !empty => {
                        collecting = Some("example");
                        text.clear();
                    }
                    _ => {}
                }
            }
            Event::Text(t) if collecting.is_some() => {
                text.push_str(&t.unescape().map_err(err)?);
            }
            Event::CData(t) if collecting.is_some() => {
                text.push_str(&String::from_utf8_lossy(&t));
            }
            Event::End(ref e) => match e.name().as_ref() {
                b"Pronunciation" => {
                    if collecting.take().is_some() && !text.trim().is_empty() {
                        add_pron.execute(params![lemma, variety, text.trim()]).map_err(err)?;
                    }
                }
                b"Definition" => {
                    collecting = None;
                    // Some synsets have more than one definition: keep the first.
                    if gloss.is_empty() {
                        gloss = text.trim().to_string();
                    }
                }
                b"Example" => {
                    collecting = None;
                    let owner = match (&synset, &sense) {
                        (Some((id, _)), _) => Some(id.clone()),
                        (None, Some(_)) => Some(sense_synset.clone()),
                        _ => None,
                    };
                    let example = clean_example(&text);
                    if let (Some(owner), false) = (owner, example.is_empty()) {
                        add_example.execute(params![owner, example]).map_err(err)?;
                    }
                }
                b"Sense" => sense = None,
                b"Synset" => {
                    if let Some((id, p)) = synset.take() {
                        add_synset.execute(params![id, p, gloss]).map_err(err)?;
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    let mut add_antonym = conn.prepare("INSERT INTO wn_antonym (lemma, pos, other) VALUES (?1, ?2, ?3)").map_err(err)?;
    for (lemma, pos, target) in antonyms {
        if let Some((other, _)) = sense_lemma.get(&target) {
            add_antonym.execute(params![lemma, pos, other]).map_err(err)?;
        }
    }
    drop((add_sense, add_synset, add_example, add_pron, add_antonym));
    conn.execute_batch("COMMIT").map_err(err)
}

/// WordNet examples come wrapped in quotes, sometimes with a source after.
fn clean_example(raw: &str) -> String {
    let s = raw.trim();
    let s = s.strip_prefix('"').unwrap_or(s);
    let s = match s.rfind('"') {
        Some(end) => &s[..end],
        None => s,
    };
    s.trim().to_string()
}

fn finish(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE INDEX entry_word ON entry (word);
         CREATE INDEX pool_pick ON pool (pos, rank);
         CREATE INDEX wn_sense_lemma ON wn_sense (lemma);
         CREATE INDEX wn_sense_synset ON wn_sense (synset);
         CREATE INDEX wn_example_synset ON wn_example (synset);
         CREATE INDEX wn_antonym_lemma ON wn_antonym (lemma);
         CREATE INDEX wn_pron_lemma ON wn_pron (lemma);
         ANALYZE;",
    )
    .map_err(err)
}

// ---- reading ECDICT's fields ----

/// The part of speech a line of Chinese meanings starts with ("n.", "vt."),
/// as WordNet's letters: n, v, a, r; or "x" for the rest.
fn pos_of(prefix: &str) -> &'static str {
    match prefix {
        "n" => "n",
        "v" | "vt" | "vi" | "aux" => "v",
        "a" | "adj" => "a",
        "ad" | "adv" => "r",
        _ => "x",
    }
}

/// Splits "vt. 喜欢, 爱" into ("vt", "喜欢, 爱").
fn split_pos(line: &str) -> (&str, &str) {
    let line = line.trim();
    if let Some(dot) = line.find(". ") {
        let head = &line[..dot];
        if !head.is_empty() && head.len() <= 5 && head.chars().all(|c| c.is_ascii_alphabetic()) {
            return (head, line[dot + 2..].trim());
        }
    }
    (" ", line)
}

/// Drops leading subject labels like "[计]" or "（美）".
fn strip_labels(mut s: &str) -> &str {
    loop {
        s = s.trim_start();
        let close = match s.chars().next() {
            Some('[') => ']',
            Some('(') => ')',
            Some('（') => '）',
            _ => return s,
        };
        match s.find(close) {
            Some(end) => s = &s[end + close.len_utf8()..],
            None => return s,
        }
    }
}

/// The word's main part of speech and its first few Chinese meanings, short
/// enough to fit on a quiz button: ("n", "苹果，苹果树").
pub fn short_zh(zh: &str) -> Option<(&'static str, String)> {
    zh.lines().map(str::trim).find(|l| !l.is_empty()).and_then(short_line)
}

/// Like short_zh, but from the line for part of speech `pos` if there is one.
pub fn short_zh_for(zh: &str, pos: &str) -> Option<(&'static str, String)> {
    zh.lines().filter_map(short_line).find(|(p, _)| *p == pos).or_else(|| short_zh(zh))
}

fn short_line(line: &str) -> Option<(&'static str, String)> {
    let (head, rest) = split_pos(line);
    let rest = strip_labels(rest);
    let mut meanings: Vec<&str> = Vec::new();
    for m in rest.split([',', '，', ';', '；']) {
        let m = strip_labels(m).trim();
        if m.is_empty() || meanings.contains(&m) {
            continue;
        }
        meanings.push(m);
        if meanings.len() == 3 || meanings.iter().map(|m| m.chars().count()).sum::<usize>() > 12 {
            break;
        }
    }
    if meanings.is_empty() {
        return None;
    }
    Some((pos_of(&head.to_lowercase()), meanings.join("，")))
}

/// ECDICT's exam tags, in the order a Chinese learner meets them.
const TAGS: &[(&str, &str)] = &[
    ("zk", "中考"),
    ("gk", "高考"),
    ("cet4", "CET-4"),
    ("cet6", "CET-6"),
    ("ky", "考研"),
    ("ielts", "IELTS"),
    ("toefl", "TOEFL"),
    ("gre", "GRE"),
];

pub fn tag_names(tags: &str) -> Vec<String> {
    TAGS.iter().filter(|(t, _)| tags.split_whitespace().any(|x| x == *t)).map(|(_, n)| n.to_string()).collect()
}

/// The word lists you can practise from, as (tag, name).
pub fn levels() -> &'static [(&'static str, &'static str)] {
    TAGS
}

/// ECDICT's "exchange" field: "p:liked/d:liked/i:liking/3:likes".
pub fn exchange(raw: &str) -> Vec<(char, String)> {
    raw.split('/')
        .filter_map(|part| {
            let (code, form) = part.split_once(':')?;
            let code = code.chars().next()?;
            (!form.is_empty()).then(|| (code, form.to_string()))
        })
        .collect()
}

fn form_label(code: char) -> Option<&'static str> {
    Some(match code {
        'p' => "past",
        'd' => "past participle",
        'i' => "-ing",
        '3' => "he/she/it",
        'r' => "comparative",
        't' => "superlative",
        's' => "plural",
        _ => return None,
    })
}

fn pos_name(pos: &str) -> &'static str {
    match pos {
        "n" => "noun",
        "v" => "verb",
        "a" | "s" => "adjective",
        "r" => "adverb",
        _ => "other",
    }
}

// ---- looking words up ----

#[derive(Clone, Serialize)]
pub struct Form {
    pub label: &'static str,
    pub word: String,
}

#[derive(Clone, Serialize)]
pub struct Sense {
    /// "noun", "verb", "adjective", "adverb".
    pub pos: &'static str,
    pub gloss: String,
    pub examples: Vec<String>,
    pub synonyms: Vec<String>,
}

#[derive(Clone, Serialize)]
pub struct Entry {
    pub word: String,
    pub phonetic: String,
    /// WordNet's IPA, if it has some: (variety, ipa), e.g. ("US", "ˈæpəl").
    pub ipa: Vec<(String, String)>,
    /// Chinese meanings, one line per part of speech.
    pub zh: Vec<String>,
    /// ECDICT's own English definitions, when WordNet has none.
    pub en: Vec<String>,
    pub tags: Vec<String>,
    /// Collins stars (0–5) and whether it is in the Oxford 3000.
    pub collins: i64,
    pub oxford: bool,
    pub forms: Vec<Form>,
    /// The word this is a form of ("went" → "go").
    pub base: Option<String>,
    pub senses: Vec<Sense>,
    pub antonyms: Vec<String>,
}

#[derive(Clone, Serialize)]
pub struct Suggestion {
    pub word: String,
    pub zh: String,
}

/// Words starting with `prefix`, common ones first.
pub fn suggest(conn: &Connection, prefix: &str, limit: usize) -> Vec<Suggestion> {
    let prefix = prefix.trim();
    if prefix.is_empty() || !plausible_word(prefix) {
        return Vec::new();
    }
    let pattern = format!("{}%", prefix.replace(['%', '_'], ""));
    let Ok(mut q) = conn.prepare_cached(
        "SELECT word, zh FROM entry WHERE word LIKE ?1
         ORDER BY word = ?2 COLLATE NOCASE DESC, rank = 0, rank, length(word) LIMIT ?3",
    ) else {
        return Vec::new();
    };
    q.query_map(params![pattern, prefix, limit as i64], |r| {
        let word: String = r.get(0)?;
        let zh: String = r.get(1)?;
        Ok(Suggestion { word, zh: short_zh(&zh).map(|(_, s)| s).unwrap_or_default() })
    })
    .map(|rows| rows.flatten().collect())
    .unwrap_or_default()
}

/// Everything known about a word, or None if neither dictionary has it.
pub fn lookup(conn: &Connection, word: &str) -> Option<Entry> {
    let word = word.trim();
    if word.is_empty() || word.len() > MAX_WORD {
        return None;
    }
    // Prefer the exact spelling ("Polish" vs "polish") when both exist.
    let row = conn
        .query_row(
            "SELECT word, phonetic, zh, en, tags, collins, oxford, exchange FROM entry
             WHERE word = ?1 ORDER BY word = ?1 COLLATE BINARY DESC, rank = 0, rank LIMIT 1",
            params![word],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, String>(7)?,
                ))
            },
        )
        .optional()
        .ok()
        .flatten();
    let senses = senses(conn, row.as_ref().map(|r| r.0.as_str()).unwrap_or(word));
    if row.is_none() && senses.is_empty() {
        return None;
    }
    let (word, phonetic, zh, en, tags, collins, oxford, exchange_raw) =
        row.unwrap_or_else(|| (word.to_string(), String::new(), String::new(), String::new(), String::new(), 0, 0, String::new()));
    let forms = exchange(&exchange_raw);
    let base = forms.iter().find(|(c, _)| *c == '0').map(|(_, w)| w.clone()).filter(|b| !b.eq_ignore_ascii_case(&word));
    let lines = |s: &str| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect::<Vec<_>>();
    // ECDICT writes "v change location": make it "v. change location".
    let english = |s: &str| {
        lines(s)
            .into_iter()
            .take(6)
            .map(|l| match l.split_once(' ') {
                Some((p, rest)) if p.len() <= 3 && p.chars().all(|c| c.is_ascii_lowercase()) => format!("{p}. {rest}"),
                _ => l,
            })
            .collect::<Vec<_>>()
    };
    Some(Entry {
        ipa: pronunciations(conn, &word),
        antonyms: antonyms(conn, &word),
        phonetic,
        zh: lines(&zh),
        // A form like "went" points to its base word instead.
        en: if senses.is_empty() && base.is_none() { english(&en) } else { Vec::new() },
        tags: tag_names(&tags),
        collins,
        oxford: oxford > 0,
        forms: forms.into_iter().filter_map(|(c, w)| Some(Form { label: form_label(c)?, word: w })).collect(),
        base,
        senses,
        word,
    })
}

fn pronunciations(conn: &Connection, word: &str) -> Vec<(String, String)> {
    let Ok(mut q) = conn.prepare_cached("SELECT DISTINCT variety, ipa FROM wn_pron WHERE lemma = ?1 LIMIT 4") else { return Vec::new() };
    q.query_map(params![word], |r| Ok((r.get(0)?, r.get(1)?))).map(|rows| rows.flatten().collect()).unwrap_or_default()
}

fn antonyms(conn: &Connection, word: &str) -> Vec<String> {
    let Ok(mut q) = conn.prepare_cached("SELECT DISTINCT other FROM wn_antonym WHERE lemma = ?1 LIMIT 8") else { return Vec::new() };
    q.query_map(params![word], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
}

/// WordNet's senses of a word: grouped by part of speech, the one with the
/// most senses first (usually the word's main use: "run" the verb before the
/// noun), most usual first within each, at most 5 each and 12 in all.
pub fn senses(conn: &Connection, word: &str) -> Vec<Sense> {
    let Ok(mut q) = conn.prepare_cached(
        "SELECT s.synset, s.pos, y.gloss FROM wn_sense s JOIN wn_synset y ON y.id = s.synset
         WHERE s.lemma = ?1
         ORDER BY (SELECT count(*) FROM wn_sense t WHERE t.lemma = s.lemma AND t.pos = s.pos) DESC, s.pos, s.ord
         LIMIT 80",
    ) else {
        return Vec::new();
    };
    let rows: Vec<(String, String, String)> =
        q.query_map(params![word], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map(|rows| rows.flatten().collect()).unwrap_or_default();
    let mut per_pos: HashMap<String, usize> = HashMap::new();
    let rows: Vec<_> = rows
        .into_iter()
        .filter(|(_, pos, _)| {
            let n = per_pos.entry(pos.clone()).or_default();
            *n += 1;
            *n <= 5
        })
        .take(12)
        .collect();
    rows.into_iter()
        .map(|(synset, pos, gloss)| Sense {
            pos: pos_name(&pos),
            gloss,
            examples: examples(conn, &synset),
            synonyms: synonyms(conn, &synset, word),
        })
        .collect()
}

pub fn examples(conn: &Connection, synset: &str) -> Vec<String> {
    let Ok(mut q) = conn.prepare_cached("SELECT text FROM wn_example WHERE synset = ?1 LIMIT 3") else { return Vec::new() };
    q.query_map(params![synset], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
}

pub fn synonyms(conn: &Connection, synset: &str, word: &str) -> Vec<String> {
    let Ok(mut q) = conn.prepare_cached("SELECT DISTINCT lemma FROM wn_sense WHERE synset = ?1 AND lemma <> ?2 LIMIT 8") else {
        return Vec::new();
    };
    q.query_map(params![synset, word], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A tiny dictionary in the same shape as the real one.
    pub fn sample() -> Connection {
        let dir = std::env::temp_dir().join(format!("mochi-dict-{}-{}", std::process::id(), rand::random::<u32>()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut csv = String::from("word,phonetic,definition,translation,pos,collins,oxford,tag,bnc,frq,exchange,detail,audio\n");
        let rows = [
            ("happy", "'hæpi", "n. a feeling", "a. 快乐的, 幸福的", "zk gk cet4", "5", "1", "900", "800", "r:happier/t:happiest"),
            ("glad", "glæd", "", "a. 高兴的, 乐意的", "zk gk cet4", "4", "1", "1500", "1400", "r:gladder/t:gladdest"),
            ("sad", "sæd", "", "a. 悲伤的, 难过的", "zk gk cet4", "4", "1", "1600", "1500", "r:sadder/t:saddest"),
            ("quick", "kwik", "", "a. 快的, 迅速的", "zk gk cet4", "5", "1", "700", "650", ""),
            ("tall", "tɔ:l", "", "a. 高的", "zk gk", "4", "1", "1200", "1100", ""),
            ("green", "gri:n", "", "a. 绿色的", "zk gk", "4", "1", "1000", "950", ""),
            ("apple", "'æpl", "", "n. 苹果, 苹果树", "zk gk", "3", "1", "3000", "2800", "s:apples"),
            ("pear", "pɛə", "", "n. 梨, 梨树", "zk gk", "2", "1", "8000", "7500", "s:pears"),
            ("table", "'teibl", "", "n. 桌子, 表格", "zk gk", "5", "1", "600", "550", "s:tables"),
            ("river", "'rivə", "", "n. 河, 江", "zk gk", "4", "1", "1300", "1250", "s:rivers"),
            ("happier", "", "", "a. 更快乐的", "", "0", "0", "0", "0", "0:happy/1:r"),
        ];
        for (w, ph, en, zh, tag, c, o, bnc, frq, ex) in rows {
            csv.push_str(&format!("{w},{ph},\"{en}\",\"{zh}\",,{c},{o},{tag},{bnc},{frq},{ex},,\n"));
        }
        std::fs::write(dir.join(ECDICT), csv).unwrap();
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<LexicalResource><Lexicon id="oewn">
<LexicalEntry id="oewn-happy-a"><Lemma writtenForm="happy" partOfSpeech="a"><Pronunciation variety="US">ˈhæpi</Pronunciation></Lemma>
  <Sense id="oewn-happy__a1" synset="oewn-1-a"><SenseRelation relType="antonym" target="oewn-sad__a1"/></Sense></LexicalEntry>
<LexicalEntry id="oewn-glad-a"><Lemma writtenForm="glad" partOfSpeech="a"/><Sense id="oewn-glad__a1" synset="oewn-1-a"/></LexicalEntry>
<LexicalEntry id="oewn-sad-a"><Lemma writtenForm="sad" partOfSpeech="a"/><Sense id="oewn-sad__a1" synset="oewn-2-a"/></LexicalEntry>
<LexicalEntry id="oewn-apple-n"><Lemma writtenForm="apple" partOfSpeech="n"/><Sense id="oewn-apple__n1" synset="oewn-3-n"/></LexicalEntry>
<Synset id="oewn-1-a" partOfSpeech="a"><Definition>enjoying or showing joy &amp; pleasure</Definition><Example>"a happy smile"</Example><Example>"she was happier than ever"</Example></Synset>
<Synset id="oewn-2-a" partOfSpeech="a"><Definition>experiencing sorrow</Definition></Synset>
<Synset id="oewn-3-n" partOfSpeech="n"><Definition>fruit with red or yellow or green skin</Definition><Example>"an apple a day"</Example></Synset>
</Lexicon></LexicalResource>"#;
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        std::io::Write::write_all(&mut gz, xml.as_bytes()).unwrap();
        std::fs::write(dir.join(WORDNET), gz.finish().unwrap()).unwrap();
        build(&dir).unwrap();
        assert!(!dir.join(ECDICT).exists(), "the downloads are deleted once built");
        Connection::open(dir.join(DB_NAME)).unwrap()
    }

    #[test]
    fn builds_and_looks_up_a_word() {
        let conn = sample();
        let e = lookup(&conn, "Happy").unwrap();
        assert_eq!(e.word, "happy");
        assert_eq!(e.zh, vec!["a. 快乐的, 幸福的"]);
        assert_eq!(e.tags, vec!["中考", "高考", "CET-4"]);
        assert_eq!(e.ipa, vec![("US".to_string(), "ˈhæpi".to_string())]);
        assert_eq!(e.senses[0].gloss, "enjoying or showing joy & pleasure");
        assert_eq!(e.senses[0].examples, vec!["a happy smile", "she was happier than ever"]);
        assert_eq!(e.senses[0].synonyms, vec!["glad"]);
        assert_eq!(e.antonyms, vec!["sad"]);
        assert_eq!(e.forms[0].word, "happier");
        assert_eq!(lookup(&conn, "happier").unwrap().base.as_deref(), Some("happy"));
        assert!(lookup(&conn, "zzz").is_none());
    }

    #[test]
    fn suggests_common_words_first() {
        let conn = sample();
        let words: Vec<String> = suggest(&conn, "ha", 5).into_iter().map(|s| s.word).collect();
        assert_eq!(words, vec!["happy", "happier"]);
        assert!(suggest(&conn, "%", 5).is_empty());
    }

    #[test]
    fn short_meanings_fit_on_a_button() {
        assert_eq!(short_zh("vt. 喜欢, 爱\nn. 爱"), Some(("v", "喜欢，爱".to_string())));
        assert_eq!(short_zh("n. [计] 程序, 计划, 节目, 大纲"), Some(("n", "程序，计划，节目".to_string())));
        assert_eq!(short_zh("苹果"), Some(("x", "苹果".to_string())));
        assert_eq!(short_zh(""), None);
    }

    /// Builds the real dictionary from files in MOCHI_DICT_DIR (copies: they are deleted).
    #[test]
    #[ignore]
    fn builds_the_real_dictionary() {
        let dir = std::path::PathBuf::from(std::env::var("MOCHI_DICT_DIR").unwrap());
        let start = std::time::Instant::now();
        build(&dir).unwrap();
        eprintln!("built in {:?}", start.elapsed());
        let conn = Connection::open(dir.join(DB_NAME)).unwrap();
        for w in ["happy", "run", "went", "serendipity", "give up"] {
            let e = lookup(&conn, w).unwrap();
            eprintln!("{}", serde_json::to_string(&e).unwrap());
        }
    }
}
