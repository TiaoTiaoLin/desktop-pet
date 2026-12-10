//! Spells out numbers in English text before it is spoken ("15:30" → "fifteen
//! thirty"). The voice has no English number rules of its own, and its
//! Chinese rules would otherwise read the digits in Chinese.

const ONES: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const SCALES: [(u64, &str); 3] = [(1_000_000_000, "billion"), (1_000_000, "million"), (1_000, "thousand")];

/// Whole numbers in words, e.g. 1234 → "one thousand two hundred thirty-four".
fn cardinal(n: u64) -> String {
    if n < 20 {
        return ONES[n as usize].to_string();
    }
    if n < 100 {
        let (t, o) = (n / 10, n % 10);
        return if o == 0 { TENS[t as usize].to_string() } else { format!("{}-{}", TENS[t as usize], ONES[o as usize]) };
    }
    if n < 1000 {
        let rest = n % 100;
        let head = format!("{} hundred", ONES[(n / 100) as usize]);
        return if rest == 0 { head } else { format!("{head} {}", cardinal(rest)) };
    }
    for (size, name) in SCALES {
        if n >= size {
            let rest = n % size;
            let head = format!("{} {name}", cardinal(n / size));
            return if rest == 0 { head } else { format!("{head} {}", cardinal(rest)) };
        }
    }
    unreachable!("numbers of a billion or more are handled by the first scale")
}

/// "twenty-one" → "twenty-first".
fn ordinal(n: u64) -> String {
    let words = cardinal(n);
    let split = words.rfind([' ', '-']).map_or(0, |i| i + 1);
    let (head, last) = words.split_at(split);
    let last = match last {
        "one" => "first".to_string(),
        "two" => "second".to_string(),
        "three" => "third".to_string(),
        "five" => "fifth".to_string(),
        "eight" => "eighth".to_string(),
        "nine" => "ninth".to_string(),
        "twelve" => "twelfth".to_string(),
        w if w.ends_with('y') => format!("{}ieth", &w[..w.len() - 1]),
        w => format!("{w}th"),
    };
    format!("{head}{last}")
}

fn digits(s: &str) -> String {
    s.chars().filter_map(|c| c.to_digit(10)).map(|d| ONES[d as usize]).collect::<Vec<_>>().join(" ")
}

/// Reads one run of digits (with any `,` `.` `:` inside it).
fn spell(run: &str, ordinal_suffix: bool) -> String {
    // A clock time: 9:05, 15:30.
    if let Some((h, m)) = run.split_once(':') {
        if let (Ok(h), Ok(mins)) = (h.parse::<u64>(), m.parse::<u64>()) {
            if h < 24 && m.len() == 2 && mins < 60 {
                return match mins {
                    0 => format!("{} o'clock", cardinal(h)),
                    1..=9 => format!("{} oh {}", cardinal(h), cardinal(mins)),
                    _ => format!("{} {}", cardinal(h), cardinal(mins)),
                };
            }
        }
        return run.split(':').map(|p| spell(p, false)).collect::<Vec<_>>().join(" ");
    }
    // A decimal: 3.14 → "three point one four".
    if let Some((whole, frac)) = run.split_once('.') {
        if !frac.contains('.') {
            return format!("{} point {}", spell(whole, false), digits(frac));
        }
        return run.split('.').map(|p| spell(p, false)).collect::<Vec<_>>().join(" point ");
    }
    let plain: String = run.chars().filter(|c| *c != ',').collect();
    match plain.parse::<u64>() {
        // "007", or numbers too long to read naturally: digit by digit.
        _ if plain.len() > 1 && plain.starts_with('0') => digits(&plain),
        Ok(n) if n < 1_000_000_000_000 => {
            if ordinal_suffix {
                ordinal(n)
            } else {
                cardinal(n)
            }
        }
        _ => digits(&plain),
    }
}

/// Replaces every number in `text` with English words.
pub fn english_numbers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 16);
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        // The run: digits, plus , . : when a digit follows them.
        let start = i;
        while i < chars.len()
            && (chars[i].is_ascii_digit()
                || (matches!(chars[i], ',' | '.' | ':') && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit())))
        {
            i += 1;
        }
        let run: String = chars[start..i].iter().collect();
        let currency = out.ends_with('$');
        if currency {
            out.pop();
        }
        let suffix: String = chars[i..].iter().take(2).collect::<String>().to_lowercase();
        let ordinal = matches!(suffix.as_str(), "st" | "nd" | "rd" | "th")
            && !chars.get(i + 2).is_some_and(|c| c.is_alphanumeric());
        if ordinal {
            i += 2;
        }
        if out.chars().last().is_some_and(|c| c.is_alphanumeric()) {
            out.push(' ');
        }
        out.push_str(&spell(&run, ordinal));
        if currency {
            out.push_str(if run == "1" { " dollar" } else { " dollars" });
        }
        if chars.get(i) == Some(&'%') {
            out.push_str(" percent");
            i += 1;
        } else if chars.get(i).is_some_and(|c| c.is_alphanumeric()) {
            out.push(' ');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_numbers() {
        assert_eq!(english_numbers("I have 3 cats"), "I have three cats");
        assert_eq!(english_numbers("42"), "forty-two");
        assert_eq!(english_numbers("1,234 steps"), "one thousand two hundred thirty-four steps");
        assert_eq!(english_numbers("2026"), "two thousand twenty-six");
        assert_eq!(english_numbers("1000000"), "one million");
    }

    #[test]
    fn times_decimals_percent_money_ordinals() {
        assert_eq!(english_numbers("at 15:30."), "at fifteen thirty.");
        assert_eq!(english_numbers("9:05 or 10:00"), "nine oh five or ten o'clock");
        assert_eq!(english_numbers("3.5 hours"), "three point five hours");
        assert_eq!(english_numbers("50% done"), "fifty percent done");
        assert_eq!(english_numbers("$5 or $1"), "five dollars or one dollar");
        assert_eq!(english_numbers("the 21st and 3rd"), "the twenty-first and third");
        assert_eq!(english_numbers("on Dec 9th"), "on Dec ninth");
    }

    #[test]
    fn odd_cases() {
        assert_eq!(english_numbers("Phase 4."), "Phase four.");
        assert_eq!(english_numbers("v2 is out"), "v two is out");
        assert_eq!(english_numbers("code 007"), "code zero zero seven");
        assert_eq!(english_numbers("25 minutes, 10 seconds"), "twenty-five minutes, ten seconds");
        assert_eq!(english_numbers("No numbers here."), "No numbers here.");
    }
}
