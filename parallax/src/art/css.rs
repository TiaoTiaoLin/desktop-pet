//! The part of CSS that Mochi's drawings use: class rules, variables, calc,
//! transforms and keyframes.
use std::collections::HashMap;
use std::sync::Arc;

use super::geom::Affine;

pub type Vars = HashMap<String, String>;

#[derive(Debug, Default, Clone)]
struct Simple {
    tag: Option<String>,
    classes: Vec<String>,
    not: Vec<String>,
    /// (step, offset, only counting its own tag)
    nth: Option<(i32, i32, bool)>,
    last: bool,
    data: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Link {
    Inside,
    Child,
    Next,
    After,
}

#[derive(Debug)]
struct Rule {
    /// From the element itself outwards.
    parts: Vec<(Simple, Link)>,
    weight: (usize, usize),
    set: Arc<Vec<(String, String)>>,
}

#[derive(Default)]
pub struct Sheet {
    rules: Vec<Rule>,
    /// Rules by one class they need, so few are tried on each element.
    by_class: HashMap<String, Vec<usize>>,
    other: Vec<usize>,
    pub frames: HashMap<String, Arc<Vec<Frame>>>,
}

/// One stop of an animation.
#[derive(Debug, Clone)]
pub struct Frame {
    pub at: f32,
    pub ease: Option<Ease>,
    pub set: Vec<(String, String)>,
}

/// An element as selectors see it.
pub struct Element<'a> {
    pub tag: &'a str,
    pub classes: &'a [String],
    pub index: usize,
    pub index_of_tag: usize,
    pub last: bool,
    pub parent: Option<&'a Element<'a>>,
    pub before: Vec<(&'a str, &'a [String])>,
}

fn strip_comments(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        rest = rest[i..].find("*/").map_or("", |j| &rest[i + j + 2..]);
    }
    out + rest
}

/// Splits at the top level only: not inside brackets.
pub fn split(s: &str, at: impl Fn(char) -> bool) -> Vec<&str> {
    let (mut depth, mut from, mut out) = (0, 0, Vec::new());
    for (i, c) in s.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            c if depth == 0 && at(c) => {
                out.push(s[from..i].trim());
                from = i + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(s[from..].trim());
    out.retain(|p| !p.is_empty());
    out
}

pub fn declarations(body: &str) -> Vec<(String, String)> {
    split(body, |c| c == ';').into_iter().filter_map(|d| d.split_once(':')).map(|(k, v)| (k.trim().into(), v.trim().into())).collect()
}

/// The end of the block that opens at `open`.
fn block_end(s: &str, open: usize) -> usize {
    let mut depth = 0;
    for (i, c) in s[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return open + i;
                }
            }
            _ => {}
        }
    }
    s.len()
}

impl Sheet {
    pub fn read(files: &[&str], still: bool) -> Self {
        let mut me = Self::default();
        for f in files {
            me.add(&strip_comments(f), still);
        }
        for (i, r) in me.rules.iter().enumerate() {
            match r.parts[0].0.classes.first() {
                Some(c) => me.by_class.entry(c.clone()).or_default().push(i),
                None => me.other.push(i),
            }
        }
        me
    }

    fn add(&mut self, s: &str, still: bool) {
        let mut at = 0;
        while let Some(open) = s[at..].find('{').map(|i| at + i) {
            let head = s[at..open].rsplit(';').next().unwrap_or("").trim();
            let end = block_end(s, open);
            let body = &s[open + 1..end];
            at = (end + 1).min(s.len());
            if let Some(name) = head.strip_prefix("@keyframes") {
                self.frames.insert(name.trim().into(), Arc::new(keyframes(body)));
            } else if head.starts_with("@media") {
                let wanted = if head.contains("no-preference") { !still } else { head.contains("reduce") && still };
                if wanted {
                    self.add(body, still);
                }
            } else if !head.starts_with('@') {
                let set = Arc::new(declarations(body));
                for sel in split(head, |c| c == ',') {
                    if let Some(parts) = selector(sel) {
                        let classes = parts.iter().map(|(p, _)| p.classes.len() + p.not.len() + p.data.len() + usize::from(p.nth.is_some() || p.last)).sum();
                        let tags = parts.iter().filter(|(p, _)| p.tag.is_some()).count();
                        self.rules.push(Rule { parts, weight: (classes, tags), set: set.clone() });
                    }
                }
            }
        }
    }

    /// Everything the rules say about this element, the strongest last.
    pub fn matching(&self, e: &Element) -> Vec<Arc<Vec<(String, String)>>> {
        let mut hits: Vec<usize> = e.classes.iter().filter_map(|c| self.by_class.get(c)).flatten().chain(&self.other).copied().collect();
        hits.sort_unstable();
        hits.dedup();
        hits.retain(|&i| fits(&self.rules[i].parts, e));
        hits.sort_by_key(|&i| (self.rules[i].weight, i));
        hits.into_iter().map(|i| self.rules[i].set.clone()).collect()
    }
}

fn keyframes(body: &str) -> Vec<Frame> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(open) = body[at..].find('{').map(|i| at + i) {
        let end = block_end(body, open);
        let mut set = declarations(&body[open + 1..end]);
        let ease = set.iter().position(|(k, _)| k == "animation-timing-function").and_then(|i| Ease::read(&set.remove(i).1));
        for stop in body[at..open].split(',') {
            let at = match stop.trim() {
                "from" => 0.,
                "to" => 1.,
                p => p.trim_end_matches('%').parse::<f32>().unwrap_or(0.) / 100.,
            };
            out.push(Frame { at, ease, set: set.clone() });
        }
        at = end + 1;
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

/// None if it uses something the drawings never do.
fn selector(s: &str) -> Option<Vec<(Simple, Link)>> {
    let mut spaced = String::new();
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 && matches!(c, '>' | '+' | '~') {
            spaced.extend([' ', c, ' ']);
        } else {
            spaced.push(c);
        }
    }
    let mut out: Vec<(Simple, Link)> = Vec::new();
    let mut link = Link::Inside;
    for word in split(&spaced, char::is_whitespace) {
        match word {
            ">" => link = Link::Child,
            "+" => link = Link::Next,
            "~" => link = Link::After,
            w => {
                out.push((simple(w)?, link));
                link = Link::Inside;
            }
        }
    }
    // `link` ties each part to the one before it; turned round, to the one after.
    out.reverse();
    (!out.is_empty()).then_some(out)
}

fn simple(w: &str) -> Option<Simple> {
    let mut out = Simple::default();
    let mut rest = w;
    let name_end = |s: &str| s.find(['.', ':', '[', '#']).unwrap_or(s.len());
    let tag = &rest[..name_end(rest)];
    if !tag.is_empty() && tag != "*" {
        out.tag = Some(tag.into());
    }
    rest = &rest[tag.len()..];
    while let Some(c) = rest.chars().next() {
        rest = &rest[1..];
        match c {
            '.' => {
                let n = name_end(rest);
                out.classes.push(rest[..n].into());
                rest = &rest[n..];
            }
            '[' => {
                let n = rest.find(']')?;
                let (k, v) = rest[..n].split_once('=')?;
                out.data.push((k.into(), v.trim_matches('"').into()));
                rest = &rest[n + 1..];
            }
            ':' => {
                let n = rest.find(['(', '.', ':', '[']).unwrap_or(rest.len());
                let (name, mut arg) = (&rest[..n], "");
                rest = &rest[n..];
                if rest.starts_with('(') {
                    let close = rest.find(')')?;
                    arg = &rest[1..close];
                    rest = &rest[close + 1..];
                }
                match name {
                    // Hovered things carry a class for it.
                    "hover" => out.classes.push("__hover".into()),
                    "root" => out.classes.push("__root".into()),
                    "first-child" => out.nth = Some((0, 1, false)),
                    "last-child" => out.last = true,
                    "nth-child" | "nth-of-type" => out.nth = Some({
                        let (a, b) = nth(arg)?;
                        (a, b, name == "nth-of-type")
                    }),
                    "not" if arg.starts_with('.') => out.not.push(arg[1..].into()),
                    "not" if arg == ":disabled" => out.not.push("__disabled".into()),
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
    Some(out)
}

fn nth(s: &str) -> Option<(i32, i32)> {
    match s.trim() {
        "odd" => Some((2, 1)),
        "even" => Some((2, 0)),
        s => match s.split_once('n') {
            Some((a, b)) => Some((if a.is_empty() { 1 } else { a.trim().parse().ok()? }, b.replace([' ', '+'], "").parse().unwrap_or(0))),
            None => Some((0, s.parse().ok()?)),
        },
    }
}

fn fits_one(p: &Simple, tag: &str, classes: &[String]) -> bool {
    p.tag.as_deref().is_none_or(|t| t == tag)
        && p.classes.iter().all(|c| classes.contains(c))
        && p.not.iter().all(|c| !classes.contains(c))
        && p.data.iter().all(|(k, v)| classes.contains(&format!("[{k}={v}]")))
}

fn fits(parts: &[(Simple, Link)], e: &Element) -> bool {
    let (p, link) = &parts[0];
    let counted = p.nth.is_none_or(|(a, b, own)| {
        let i = if own { e.index_of_tag } else { e.index } as i32 + 1 - b;
        if a == 0 { i == 0 } else { i % a == 0 && i / a >= 0 }
    });
    if !fits_one(p, e.tag, e.classes) || !counted || (p.last && !e.last) {
        return false;
    }
    let rest = &parts[1..];
    if rest.is_empty() {
        return true;
    }
    match link {
        Link::Child => e.parent.is_some_and(|up| fits(rest, up)),
        Link::Inside => std::iter::successors(e.parent, |up| up.parent).any(|up| fits(rest, up)),
        // Siblings are only ever tested by their own classes.
        Link::Next => rest.len() == 1 && e.before.last().is_some_and(|(t, c)| fits_one(&rest[0].0, t, c)),
        Link::After => rest.len() == 1 && e.before.iter().any(|(t, c)| fits_one(&rest[0].0, t, c)),
    }
}

/// Puts the variables' values in.
pub fn fill_in(s: &str, vars: &Vars) -> String {
    let mut s = s.to_owned();
    while let Some(i) = s.find("var(") {
        let mut depth = 0;
        let Some(end) = s[i..].char_indices().find_map(|(j, c)| match c {
            '(' => {
                depth += 1;
                None
            }
            ')' => {
                depth -= 1;
                (depth == 0).then_some(i + j)
            }
            _ => None,
        }) else {
            break;
        };
        let inner = &s[i + 4..end];
        let (name, other) = inner.split_once(',').unwrap_or((inner, ""));
        let value = vars.get(name.trim()).cloned().unwrap_or_else(|| other.trim().into());
        s.replace_range(i..=end, &value);
    }
    s
}

/// A length, number, angle (degrees) or time (seconds); `whole` is what 100% is.
pub fn number(s: &str, whole: f32) -> Option<f32> {
    let s = s.trim();
    if let Some(inner) = s.strip_prefix("calc").or(Some(s)).and_then(|s| s.trim().strip_prefix('(')).and_then(|s| s.strip_suffix(')')) {
        return sum(inner, whole);
    }
    let n = s.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))).unwrap_or(s.len());
    let v: f32 = s[..n].parse().ok()?;
    Some(match &s[n..] {
        "%" => v / 100. * whole,
        "ms" => v / 1000.,
        "turn" => v * 360.,
        "rad" => v.to_degrees(),
        "" | "px" | "deg" | "s" => v,
        _ => return None,
    })
}

fn sum(s: &str, whole: f32) -> Option<f32> {
    let mut total = 0.;
    let mut sign = 1.;
    let mut product: Option<f32> = None;
    let mut op = '*';
    for word in split(s, char::is_whitespace) {
        match word {
            "+" | "-" => {
                total += sign * product.take()?;
                sign = if word == "+" { 1. } else { -1. };
                op = '*';
            }
            "*" => op = '*',
            "/" => op = '/',
            w => {
                let v = number(w, whole)?;
                product = Some(match (product, op) {
                    (None, _) => v,
                    (Some(p), '/') => p / v,
                    (Some(p), _) => p * v,
                });
            }
        }
    }
    Some(total + sign * product?)
}

/// One transform function. Each kind blends with its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tf {
    Move(f32, f32),
    Scale(f32, f32),
    Turn(f32),
    Matrix(Affine),
}

/// A CSS transform; percentages are of the element's box.
pub fn transform(s: &str, (w, h): (f32, f32)) -> Vec<Tf> {
    let mut out = Vec::new();
    for f in split(s, char::is_whitespace) {
        let Some((name, args)) = f.strip_suffix(')').and_then(|f| f.split_once('(')) else { continue };
        let args = split(args, |c| c == ',');
        let n = |i: usize, whole: f32| args.get(i).and_then(|a| number(a, whole));
        out.push(match name.trim() {
            "translate" => Tf::Move(n(0, w).unwrap_or(0.), n(1, h).unwrap_or(0.)),
            "translateX" => Tf::Move(n(0, w).unwrap_or(0.), 0.),
            "translateY" => Tf::Move(0., n(0, h).unwrap_or(0.)),
            "scale" => {
                let x = n(0, 1.).unwrap_or(1.);
                Tf::Scale(x, n(1, 1.).unwrap_or(x))
            }
            "scaleX" => Tf::Scale(n(0, 1.).unwrap_or(1.), 1.),
            "scaleY" => Tf::Scale(1., n(0, 1.).unwrap_or(1.)),
            "rotate" => Tf::Turn(n(0, 1.).unwrap_or(0.)),
            _ => continue,
        });
    }
    out
}

pub fn affine(list: &[Tf]) -> Affine {
    list.iter().fold(Affine::ID, |m, t| {
        m.then(match *t {
            Tf::Move(x, y) => Affine::translate(x, y),
            Tf::Scale(x, y) => Affine::scale(x, y),
            Tf::Turn(d) => Affine::rotate(d),
            Tf::Matrix(m) => m,
        })
    })
}

/// Part of the way (0 to 1) from one transform to another.
pub fn blend(a: &[Tf], b: &[Tf], k: f32) -> Vec<Tf> {
    let mix = |x: f32, y: f32| x + (y - x) * k;
    let nothing = |t: &Tf| match t {
        Tf::Move(..) => Tf::Move(0., 0.),
        Tf::Scale(..) => Tf::Scale(1., 1.),
        Tf::Turn(_) => Tf::Turn(0.),
        Tf::Matrix(_) => Tf::Matrix(Affine::ID),
    };
    let mut out = Vec::with_capacity(a.len().max(b.len()));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = match (a.get(i), b.get(i)) {
            (Some(x), Some(y)) => (*x, *y),
            (Some(x), None) => (*x, nothing(x)),
            (None, Some(y)) => (nothing(y), *y),
            (None, None) => break,
        };
        out.push(match (x, y) {
            (Tf::Move(a, b), Tf::Move(c, d)) => Tf::Move(mix(a, c), mix(b, d)),
            (Tf::Scale(a, b), Tf::Scale(c, d)) => Tf::Scale(mix(a, c), mix(b, d)),
            (Tf::Turn(a), Tf::Turn(b)) => Tf::Turn(mix(a, b)),
            // Different lists: blend the rest as matrices, as CSS does.
            _ => {
                let (m, n) = (affine(&a[i..]).0, affine(&b[i..]).0);
                out.push(Tf::Matrix(Affine(std::array::from_fn(|j| mix(m[j], n[j])))));
                break;
            }
        });
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ease {
    Linear,
    Bezier(f32, f32, f32, f32),
    /// Steps, and whether each jumps at its start.
    Steps(f32, bool),
}

impl Ease {
    pub const EASE: Self = Self::Bezier(0.25, 0.1, 0.25, 1.);

    pub fn read(s: &str) -> Option<Self> {
        Some(match s.trim() {
            "linear" => Self::Linear,
            "ease" => Self::EASE,
            "ease-in" => Self::Bezier(0.42, 0., 1., 1.),
            "ease-out" => Self::Bezier(0., 0., 0.58, 1.),
            "ease-in-out" => Self::Bezier(0.42, 0., 0.58, 1.),
            "step-end" => Self::Steps(1., false),
            "step-start" => Self::Steps(1., true),
            s => {
                let (name, args) = s.strip_suffix(')')?.split_once('(')?;
                let args: Vec<&str> = args.split(',').map(str::trim).collect();
                let n = |i: usize| args.get(i)?.parse::<f32>().ok();
                match name {
                    "cubic-bezier" => Self::Bezier(n(0)?, n(1)?, n(2)?, n(3)?),
                    "steps" => Self::Steps(n(0)?, args.get(1).is_some_and(|a| a.contains("start"))),
                    _ => return None,
                }
            }
        })
    }

    pub fn at(self, x: f32) -> f32 {
        match self {
            Self::Linear => x,
            Self::Steps(n, start) => ((x * n).floor() + f32::from(u8::from(start && x < 1.))).min(n) / n,
            Self::Bezier(x1, y1, x2, y2) => {
                if x <= 0. || x >= 1. {
                    return x.clamp(0., 1.);
                }
                let b = |t: f32, a: f32, b: f32| 3. * (1. - t).powi(2) * t * a + 3. * (1. - t) * t * t * b + t * t * t;
                let (mut lo, mut hi) = (0., 1.);
                for _ in 0..18 {
                    let t = (lo + hi) / 2.;
                    if b(t, x1, x2) < x { lo = t } else { hi = t }
                }
                b((lo + hi) / 2., y1, y2)
            }
        }
    }
}

/// One running animation, as the shorthand says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    pub name: String,
    pub secs: f32,
    pub delay: f32,
    pub times: f32,
    pub ease: Ease,
    pub reverse: bool,
    pub alternate: bool,
    pub before: bool,
    pub after: bool,
}

pub fn plays(s: &str) -> Vec<Play> {
    split(s, |c| c == ',')
        .into_iter()
        .filter_map(|one| {
            let mut p = Play { name: String::new(), secs: 0., delay: 0., times: 1., ease: Ease::EASE, reverse: false, alternate: false, before: false, after: false };
            let mut timed = false;
            for w in split(one, char::is_whitespace) {
                let time = w.ends_with('s').then(|| number(w, 1.)).flatten().filter(|_| !w.contains('('));
                match w {
                    "infinite" => p.times = f32::INFINITY,
                    "reverse" => p.reverse = true,
                    "alternate" => p.alternate = true,
                    "alternate-reverse" => (p.alternate, p.reverse) = (true, true),
                    "forwards" => p.after = true,
                    "backwards" => p.before = true,
                    "both" => (p.before, p.after) = (true, true),
                    "normal" | "running" => {}
                    "none" => return None,
                    _ if time.is_some() && !timed => (p.secs, timed) = (time?, true),
                    _ if time.is_some() => p.delay = time?,
                    _ if Ease::read(w).is_some() => p.ease = Ease::read(w)?,
                    _ if w.parse::<f32>().is_ok() => p.times = w.parse().ok()?,
                    _ => p.name = w.into(),
                }
            }
            (!p.name.is_empty()).then_some(p)
        })
        .collect()
}

impl Play {
    /// How far through its keyframes it is after `t` seconds, if it shows then.
    pub fn progress(&self, t: f32) -> Option<f32> {
        let t = t - self.delay;
        if t < 0. {
            return self.before.then_some(if self.reverse { 1. } else { 0. });
        }
        let turns = if self.secs > 0. { t / self.secs } else { self.times };
        let (round, k) = if turns >= self.times {
            if !self.after {
                return None;
            }
            let whole = self.times.fract() == 0.;
            (if whole { self.times - 1. } else { self.times.floor() }, if whole { 1. } else { self.times.fract() })
        } else {
            (turns.floor(), turns.fract())
        };
        let back = self.reverse != (self.alternate && round as i64 % 2 == 1);
        Some(if back { 1. - k } else { k })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates() {
        assert_eq!(number("calc(-1 * 3px)", 1.), Some(-3.));
        assert_eq!(number("calc(100% - 4px + 2 * 3px)", 50.), Some(52.));
        assert_eq!(number("1.5s", 1.), Some(1.5));
        let vars = Vars::from([("--gx".into(), "2".into())]);
        assert_eq!(fill_in("translate(calc(var(--gx, 0) * 1px), var(--no, 4px))", &vars), "translate(calc(2 * 1px), 4px)");
    }

    #[test]
    fn reads_an_animation() {
        let p = &plays("dance-arm 0.5s ease-in-out infinite reverse")[0];
        assert_eq!((p.name.as_str(), p.secs, p.times, p.reverse), ("dance-arm", 0.5, f32::INFINITY, true));
        assert_eq!(p.progress(0.125), Some(0.75));
        let p = &plays("tuck-bookmark 1.5s ease-out 0.35s forwards")[0];
        assert_eq!((p.delay, p.progress(0.1), p.progress(9.)), (0.35, None, Some(1.)));
    }

    #[test]
    fn matches_like_a_browser() {
        let sheet = Sheet::read(&[".a .b:nth-child(2) { x: 1 } .b { x: 0; y: 2 } .a > .c .b { x: 9 } @media (prefers-reduced-motion: reduce) { .b { x: 7 } }"], false);
        let (a, b) = ([String::from("a")], [String::from("b")]);
        let up = Element { tag: "g", classes: &a, index: 0, index_of_tag: 0, last: true, parent: None, before: vec![] };
        let mut e = Element { tag: "path", classes: &b, index: 1, index_of_tag: 0, last: true, parent: Some(&up), before: vec![] };
        let x = |e: &Element| sheet.matching(e).iter().flat_map(|s| s.iter()).filter(|(k, _)| k == "x").next_back().map(|(_, v)| v.clone());
        assert_eq!(x(&e).as_deref(), Some("1"));
        e.index = 0;
        assert_eq!(x(&e).as_deref(), Some("0"));
    }
}
