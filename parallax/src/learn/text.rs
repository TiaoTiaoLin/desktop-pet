//! Comparing what you typed or said with what was wanted.

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub word: String,
    pub ok: bool,
}

#[derive(Clone, Debug)]
pub struct Compared {
    pub want: Vec<Mark>,
    pub got: Vec<Mark>,
    pub score: f32,
}

/// Numbers you might type as digits for a number read aloud: "2" = "two".
fn number(w: &str) -> Option<&'static str> {
    const SMALL: [&str; 21] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty",
    ];
    const TENS: [&str; 7] = ["thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    let n: usize = w.parse().ok().filter(|n: &usize| n.to_string() == w)?;
    match n {
        0..=20 => Some(SMALL[n]),
        30..=90 if n % 10 == 0 => Some(TENS[n / 10 - 3]),
        100 => Some("hundred"),
        _ => None,
    }
}

/// A word as typed or written, for comparing: lower case, without
/// punctuation or apostrophes ("I'm" = "Im").
pub fn norm(word: &str) -> String {
    let w: String = word.to_lowercase().chars().filter(char::is_ascii_alphanumeric).collect();
    number(&w).map_or(w, String::from)
}

/// Lines up what you typed with the sentence, word by word (a longest common
/// subsequence): which words you got, missed, or typed differently.
pub fn compare(expected: &str, typed: &str) -> Compared {
    // A hyphen counts as a space: "double-double" = "double double".
    let words = |t: &str| t.split(|c: char| c.is_whitespace() || c == '-').filter(|w| !norm(w).is_empty()).map(String::from).collect::<Vec<_>>();
    let (want, got) = (words(expected), words(typed));
    let a: Vec<_> = want.iter().map(|w| norm(w)).collect();
    let b: Vec<_> = got.iter().map(|w| norm(w)).collect();
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            dp[i][j] = if a[i] == b[j] { dp[i + 1][j + 1] + 1 } else { dp[i + 1][j].max(dp[i][j + 1]) };
        }
    }
    let (mut ok_a, mut ok_b) = (vec![false; a.len()], vec![false; b.len()]);
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            (ok_a[i], ok_b[j]) = (true, true);
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    let mark = |words: Vec<String>, ok: Vec<bool>| words.into_iter().zip(ok).map(|(word, ok)| Mark { word, ok }).collect();
    let score = if a.is_empty() { 0. } else { dp[0][0] as f32 / a.len() as f32 };
    Compared { want: mark(want, ok_a), got: mark(got, ok_b), score }
}

/// The text cut at its mistakes, in order, skipping any that overlap: each
/// piece, and whether it's a mistake.
pub fn marked(text: &str, wrong: &[&str]) -> Vec<Mark> {
    // Lower case can change a letter's length, so find by letters.
    let low = |s: &str| s.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect::<Vec<_>>();
    let (all, lower) = (text.chars().collect::<Vec<_>>(), low(text));
    let mut spans: Vec<(usize, usize)> = wrong
        .iter()
        .map(|w| low(w))
        .filter(|w| !w.is_empty())
        .filter_map(|w| lower.windows(w.len()).position(|x| x == w).map(|at| (at, w.len())))
        .collect();
    spans.sort_by_key(|s| s.0);
    let mut out = vec![];
    let mut put = |from: usize, to: usize, ok: bool| {
        if to > from {
            out.push(Mark { word: all[from..to].iter().collect(), ok });
        }
    };
    let mut pos = 0;
    for (at, len) in spans {
        if at < pos {
            continue;
        }
        put(pos, at, true);
        put(at, at + len, false);
        pos = at + len;
    }
    put(pos, all.len(), true);
    out
}

/// When a saved word comes up next, in words.
pub fn due(learned: bool, reps: i64, lapses: i64, due_at: f64, now: f64) -> String {
    if learned {
        return "learned".into();
    }
    if reps == 0 && lapses == 0 {
        return "new".into();
    }
    let secs = due_at - now;
    if secs <= 0. {
        return "to review".into();
    }
    match (secs / 86400.).round() as i64 {
        ..1 => "later today".into(),
        1 => "tomorrow".into(),
        days => format!("in {days} days"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(m: &[Mark], ok: bool) -> Vec<&str> {
        m.iter().filter(|m| m.ok == ok).map(|m| m.word.as_str()).collect()
    }

    #[test]
    fn ignores_case_punctuation_and_digits() {
        assert_eq!(norm("I'm,"), "im");
        assert_eq!(norm("2"), "two");
        assert_eq!(norm("90"), "ninety");
        assert_eq!(norm("100"), "hundred");
        assert_eq!(norm("21"), "21");
        assert_eq!(norm("007"), "007");
        let c = compare("I'd like 2 double-doubles, please.", "id like two double doubles please");
        assert_eq!(c.score, 1.);
    }

    #[test]
    fn marks_missed_and_extra_words() {
        let c = compare("The deadline is next Friday.", "the dead line is Friday");
        assert_eq!(words(&c.want, false), ["deadline", "next"]);
        assert_eq!(words(&c.got, false), ["dead", "line"]);
        assert!((c.score - 0.6).abs() < 1e-6);
        assert_eq!(compare("", "x").score, 0.);
    }

    #[test]
    fn cuts_a_text_at_its_mistakes() {
        let m = marked("He GO to school and forget bag.", &["forget", "go", "o to", "absent"]);
        assert_eq!(words(&m, false), ["GO", "forget"]);
        assert_eq!(m.iter().map(|m| m.word.as_str()).collect::<String>(), "He GO to school and forget bag.");
    }

    #[test]
    fn says_when_a_word_is_due() {
        assert_eq!(due(true, 3, 0, 0., 9.), "learned");
        assert_eq!(due(false, 0, 0, 0., 9.), "new");
        assert_eq!(due(false, 1, 0, 0., 9.), "to review");
        assert_eq!(due(false, 1, 0, 3600., 0.), "later today");
        assert_eq!(due(false, 1, 0, 86400., 0.), "tomorrow");
        assert_eq!(due(false, 0, 1, 3. * 86400., 0.), "in 3 days");
    }
}
