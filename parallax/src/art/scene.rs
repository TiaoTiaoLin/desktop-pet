//! A drawing: SVG markup with its CSS worked out, ready to paint at any moment.
use std::collections::HashMap;
use std::rc::Rc;

use parallax::gpui::{Hsla, Rgba};

use super::css::{self, Ease, Element, Frame, Play, Sheet, Tf, Vars, fill_in, number};
use super::geom::{self, Affine, Bbox, P, Seg};

/// Markup as read.
#[derive(Debug, Default)]
struct Tag {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<Tag>,
    text: String,
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#x27;", "'").replace("&amp;", "&")
}

/// Text made safe to put in markup.
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn parse(s: &str) -> Vec<Tag> {
    let mut stack = vec![Tag::default()];
    let mut rest = s;
    while let Some(open) = rest.find('<') {
        let text = rest[..open].trim();
        if !text.is_empty() {
            stack.last_mut().expect("a root").text.push_str(&unescape(text));
        }
        let Some(close) = rest[open..].find('>').map(|i| open + i) else { break };
        let inner = &rest[open + 1..close];
        rest = &rest[close + 1..];
        if inner.starts_with('/') {
            if stack.len() > 1 {
                let done = stack.pop().expect("one is open");
                stack.last_mut().expect("a root").children.push(done);
            }
            continue;
        }
        if inner.starts_with('!') {
            continue;
        }
        let (inner, empty) = inner.strip_suffix('/').map_or((inner, false), |i| (i, true));
        let n = inner.find(char::is_whitespace).unwrap_or(inner.len());
        let mut tag = Tag { name: inner[..n].into(), ..Default::default() };
        let mut a = inner[n..].trim_start();
        while !a.is_empty() {
            let end = a.find(|c: char| c == '=' || c.is_whitespace()).unwrap_or(a.len());
            let key = a[..end].to_owned();
            a = a[end..].trim_start();
            let mut value = String::new();
            if let Some(v) = a.strip_prefix('=') {
                let v = v.trim_start();
                let q = v.chars().next().filter(|c| matches!(c, '"' | '\''));
                match q.and_then(|q| v[1..].find(q)) {
                    Some(e) => {
                        value = unescape(&v[1..1 + e]);
                        a = v[e + 2..].trim_start();
                    }
                    None => a = "",
                }
            }
            tag.attrs.push((key, value));
        }
        if empty {
            stack.last_mut().expect("a root").children.push(tag);
        } else {
            stack.push(tag);
        }
    }
    while stack.len() > 1 {
        let done = stack.pop().expect("one is open");
        stack.last_mut().expect("a root").children.push(done);
    }
    stack.pop().expect("a root").children
}

/// What children take from their parents.
#[derive(Clone)]
struct Inherited {
    fill: Option<Hsla>,
    stroke: Option<Hsla>,
    fill_opacity: f32,
    stroke_opacity: f32,
    width: f32,
    round: bool,
    join: bool,
    dash: Vec<f32>,
    font: f32,
    bold: bool,
    anchor: char,
    colour: Hsla,
    vars: Rc<Vars>,
}

pub struct Text {
    pub text: String,
    pub at: P,
    pub size: f32,
    pub bold: bool,
    /// s(tart), m(iddle) or e(nd).
    pub anchor: char,
}

/// One stop: when, how it eases on, and the transform, opacity and
/// `offset-distance` it says, if any.
struct Stop {
    at: f32,
    ease: Ease,
    tf: Option<Vec<Tf>>,
    opacity: Option<f32>,
    along: Option<f32>,
}

struct Moving {
    play: Play,
    stops: Vec<Stop>,
}

/// A line that something moves along (`offset-path`).
struct Track {
    points: Vec<P>,
    /// How far along each point is.
    far: Vec<f32>,
    /// It turns to where it's going.
    turns: bool,
}

impl Track {
    fn new(d: &str, turns: bool) -> Option<Self> {
        let points = geom::flatten(&geom::path(d), 24).into_iter().next()?.0;
        let mut far = vec![0.];
        for w in points.windows(2) {
            far.push(far.last()? + (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1));
        }
        Some(Self { points, far, turns })
    }

    fn at(&self, part: f32) -> Affine {
        let whole = self.far.last().copied().unwrap_or(0.);
        let d = part.clamp(0., 1.) * whole;
        let i = self.far.partition_point(|f| *f < d).clamp(1, self.points.len().max(2) - 1);
        let (Some(a), Some(b)) = (self.points.get(i - 1), self.points.get(i)) else { return Affine::ID };
        let k = (d - self.far[i - 1]) / (self.far[i] - self.far[i - 1]).max(0.0001);
        let spot = Affine::translate(a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
        if self.turns { spot.then(Affine::rotate((b.1 - a.1).atan2(b.0 - a.0).to_degrees())) } else { spot }
    }
}

pub struct Item {
    pub shape: Vec<Seg>,
    pub text: Option<Text>,
    pub fill: Option<Hsla>,
    pub stroke: Option<(f32, Hsla)>,
    pub round: bool,
    /// Round corners.
    pub join: bool,
    pub dash: Vec<f32>,
    /// The convex outline this is cut to.
    pub clip: Option<Rc<Vec<P>>>,
    opacity: f32,
    /// SVG's own transform, or the CSS one that takes its place.
    attr: Affine,
    css: Option<Vec<Tf>>,
    origin: P,
    moving: Vec<Moving>,
    track: Option<Track>,
    /// The same for the same part of the next drawing, so its animation goes on.
    key: String,
    pub children: Vec<Item>,
    bbox: Bbox,
}

/// When each part's animation began.
pub type Starts = HashMap<(String, String), f32>;

pub struct Scene {
    pub items: Vec<Item>,
    /// Something in it never stops moving.
    pub endless: bool,
    /// Seconds until everything that ends has ended.
    pub ends: f32,
}

pub fn colour(s: &str) -> Option<Hsla> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('#') {
        let full: String = if h.len() <= 4 { h.chars().flat_map(|c| [c, c]).collect() } else { h.into() };
        let n = |i: usize| u8::from_str_radix(full.get(i..i + 2)?, 16).ok().map(|v| f32::from(v) / 255.);
        return Some(Rgba { r: n(0)?, g: n(2)?, b: n(4)?, a: n(6).unwrap_or(1.) }.into());
    }
    if let Some(args) = s.strip_prefix("rgba(").or(s.strip_prefix("rgb(")).and_then(|s| s.strip_suffix(')')) {
        let v: Vec<f32> = args.split([',', ' ', '/']).filter(|p| !p.is_empty()).filter_map(|p| number(p, 1.)).collect();
        return Some(Rgba { r: v.first()? / 255., g: v.get(1)? / 255., b: v.get(2)? / 255., a: v.get(3).copied().unwrap_or(1.) }.into());
    }
    match s {
        "white" => colour("#fff"),
        "black" => colour("#000"),
        _ => None,
    }
}

impl Item {
    fn recolour(&mut self, f: &impl Fn(Hsla) -> Hsla) {
        self.fill = self.fill.map(f);
        self.stroke = self.stroke.map(|(w, c)| (w, f(c)));
        self.children.iter_mut().for_each(|c| c.recolour(f));
    }
}

impl Scene {
    /// Changes every colour in it.
    pub fn recolour(&mut self, f: impl Fn(Hsla) -> Hsla) {
        self.items.iter_mut().for_each(|i| i.recolour(&f));
    }

    /// Works out a drawing: `outside` are the classes around it (outermost first).
    pub fn new(markup: &str, sheet: &Sheet, outside: &[&str], vars: Vars) -> Self {
        let tags = parse(markup);
        let black = colour("#000").expect("black");
        let start = Inherited {
            fill: Some(black),
            stroke: None,
            fill_opacity: 1.,
            stroke_opacity: 1.,
            width: 1.,
            round: false,
            join: false,
            dash: vec![],
            font: 16.,
            bold: false,
            anchor: 's',
            colour: black,
            vars: Rc::new(vars),
        };
        let classes: Vec<Vec<String>> = outside.iter().map(|c| c.split_whitespace().map(String::from).collect()).collect();
        let mut clips = HashMap::new();
        find_clips(&tags, &mut clips);
        let mut me = Self { items: vec![], endless: false, ends: 0. };
        me.wrap(&tags, sheet, &classes, None, start, &clips);
        me
    }

    fn wrap(&mut self, tags: &[Tag], sheet: &Sheet, outside: &[Vec<String>], parent: Option<&Element>, mut from: Inherited, clips: &HashMap<String, Rc<Vec<P>>>) {
        let Some((first, rest)) = outside.split_first() else {
            let items = self.all(tags, sheet, parent, &from, "", clips);
            self.items.extend(items);
            return;
        };
        let tag = if first.iter().any(|c| c.starts_with("[data-")) { "html" } else { "div" };
        let e = Element { tag, classes: first, index: 0, index_of_tag: 0, last: true, parent, before: vec![] };
        let mut props = HashMap::new();
        for set in sheet.matching(&e) {
            props.extend(set.iter().cloned());
        }
        inherit(&mut from, &props);
        self.wrap(tags, sheet, rest, Some(&e), from, clips);
    }

    fn all(&mut self, tags: &[Tag], sheet: &Sheet, parent: Option<&Element>, from: &Inherited, key: &str, clips: &HashMap<String, Rc<Vec<P>>>) -> Vec<Item> {
        let classes: Vec<Vec<String>> = tags
            .iter()
            .map(|t| t.attrs.iter().filter(|(k, _)| k == "class" || k == "className").flat_map(|(_, v)| v.split_whitespace()).map(String::from).collect())
            .collect();
        let mut seen: HashMap<String, usize> = HashMap::new();
        tags.iter()
            .enumerate()
            .filter(|(_, t)| !matches!(t.name.as_str(), "clipPath" | "defs" | "title"))
            .map(|(i, t)| {
                let e = Element {
                    tag: &t.name,
                    classes: &classes[i],
                    index: i,
                    index_of_tag: tags[..i].iter().filter(|o| o.name == t.name).count(),
                    last: i + 1 == tags.len(),
                    parent,
                    before: tags[..i].iter().zip(&classes).map(|(t, c)| (t.name.as_str(), c.as_slice())).collect(),
                };
                let name = format!("{}.{}", t.name, classes[i].join("."));
                let n = seen.entry(name.clone()).or_default();
                *n += 1;
                let key = format!("{key}/{name}{n}");
                self.one(t, &e, sheet, from, key, clips)
            })
            .collect()
    }

    fn one(&mut self, t: &Tag, e: &Element, sheet: &Sheet, from: &Inherited, key: String, clips: &HashMap<String, Rc<Vec<P>>>) -> Item {
        let mut props: HashMap<String, String> = HashMap::new();
        for (k, v) in &t.attrs {
            // React's names and SVG's.
            let k = match k.as_str() {
                "strokeWidth" => "stroke-width",
                "strokeLinecap" => "stroke-linecap",
                "strokeLinejoin" => "stroke-linejoin",
                "strokeOpacity" => "stroke-opacity",
                "fillOpacity" => "fill-opacity",
                "strokeDasharray" => "stroke-dasharray",
                "textAnchor" => "text-anchor",
                "fontSize" => "font-size",
                "style" | "class" | "transform" => continue,
                k => k,
            };
            props.insert(k.into(), v.clone());
        }
        for set in sheet.matching(e) {
            props.extend(set.iter().cloned());
        }
        let attr = |k: &str| t.attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        if let Some(style) = attr("style") {
            props.extend(css::declarations(style));
        }
        let mut own = from.clone();
        inherit(&mut own, &props);
        let get = |k: &str| props.get(k).map(|v| fill_in(v, &own.vars));
        let n = |k: &str| attr(k).and_then(|v| number(v, 1.)).unwrap_or(0.);

        let shape = match t.name.as_str() {
            "path" => geom::path(attr("d").unwrap_or("")),
            "circle" => geom::ellipse(n("cx"), n("cy"), n("r"), n("r")),
            "ellipse" => geom::ellipse(n("cx"), n("cy"), n("rx"), n("ry")),
            "rect" => geom::rect(n("x"), n("y"), n("width"), n("height"), n("rx")),
            "line" => vec![Seg::Move((n("x1"), n("y1"))), Seg::Line((n("x2"), n("y2")))],
            _ => vec![],
        };
        let text = (t.name == "text" && !t.text.is_empty()).then(|| Text { text: t.text.clone(), at: (n("x"), n("y")), size: own.font, bold: own.bold, anchor: own.anchor });
        let children = self.all(&t.children, sheet, Some(e), &own, &key, clips);

        let mut bbox = geom::bbox(&shape);
        if let Some(t) = &text {
            // Near enough for turning and growing about its middle.
            let w = t.text.chars().count() as f32 * t.size * 0.55;
            let x = t.at.0 - if t.anchor == 'm' { w / 2. } else { 0. };
            bbox = Bbox(x, t.at.1 - t.size * 0.9, x + w, t.at.1 + t.size * 0.25);
        }
        for c in &children {
            let (b, m) = (c.bbox, c.still());
            if b.0 <= b.2 {
                for p in [(b.0, b.1), (b.2, b.1), (b.2, b.3), (b.0, b.3)] {
                    bbox.add(m.at(p));
                }
            }
        }
        let own_box = get("transform-box").as_deref() == Some("fill-box");
        let whole = if own_box { bbox.size() } else { (120., 100.) };
        let corner = if own_box && bbox.0 <= bbox.2 { (bbox.0, bbox.1) } else { (0., 0.) };
        let at = get("transform-origin").map_or(if own_box && t.name == "svg" { (0.5, 0.5) } else { (0., 0.) }, |o| origin(&o, whole));
        let origin = (corner.0 + at.0, corner.1 + at.1);

        let mut list = get("animation").map(|a| css::plays(&a)).unwrap_or_default();
        let longhand = |k: &str| get(k).map(|v| v.split(',').map(|s| s.trim().to_owned()).collect::<Vec<_>>());
        for (i, p) in list.iter_mut().enumerate() {
            let pick = |v: &Option<Vec<String>>| v.as_ref().and_then(|v| v.get(i % v.len()).cloned());
            if let Some(v) = pick(&longhand("animation-name")) {
                p.name = v;
            }
            if let Some(v) = pick(&longhand("animation-duration")).and_then(|v| number(&v, 1.)) {
                p.secs = v;
            }
            if let Some(v) = pick(&longhand("animation-delay")).and_then(|v| number(&v, 1.)) {
                p.delay = v;
            }
        }
        let moving: Vec<Moving> = list.into_iter().filter_map(|play| sheet.frames.get(&play.name).map(|f| Moving { stops: stops(f, &play, &own.vars, whole), play })).collect();
        for m in &moving {
            if m.play.times.is_infinite() {
                self.endless = true;
            } else {
                self.ends = self.ends.max(m.play.delay + m.play.secs * m.play.times);
            }
        }
        let see = |c: Option<Hsla>, o: f32| c.map(|c| Hsla { a: c.a * o, ..c }).filter(|c| c.a > 0.);
        let hidden = get("display").as_deref() == Some("none") || get("visibility").as_deref() == Some("hidden");
        Item {
            clip: attr("clip-path").or(attr("clipPath")).and_then(|c| c.strip_prefix("url(#")?.strip_suffix(')')).and_then(|c| clips.get(c).cloned()),
            fill: see(own.fill, own.fill_opacity),
            stroke: see(own.stroke, own.stroke_opacity).map(|c| (own.width, c)).filter(|s| s.0 > 0.),
            round: own.round,
            join: own.join,
            dash: own.dash.clone(),
            opacity: if hidden { 0. } else { get("opacity").and_then(|o| number(&o, 1.)).unwrap_or(1.) },
            attr: attr("transform").map_or(Affine::ID, attribute),
            css: get("transform").map(|t| css::transform(&t, whole)),
            origin,
            moving,
            track: get("offset-path").and_then(|p| Track::new(p.split('"').nth(1)?, get("offset-rotate").is_none_or(|r| r.starts_with("auto")))),
            key,
            shape,
            text,
            children,
            bbox,
        }
    }
}

fn origin(s: &str, (w, h): P) -> P {
    let mut at = (w / 2., h / 2.);
    for (i, word) in s.split_whitespace().enumerate() {
        match word {
            "left" => at.0 = 0.,
            "right" => at.0 = w,
            "top" => at.1 = 0.,
            "bottom" => at.1 = h,
            "center" => {}
            v if i == 0 => at.0 = number(v, w).unwrap_or(0.),
            v => at.1 = number(v, h).unwrap_or(0.),
        }
    }
    at
}

fn find_clips(tags: &[Tag], out: &mut HashMap<String, Rc<Vec<P>>>) {
    for t in tags {
        if t.name == "clipPath" {
            let id = t.attrs.iter().find(|a| a.0 == "id").map(|a| a.1.clone()).unwrap_or_default();
            let shape = t.children.first().map(|c| {
                let get = |k: &str| c.attrs.iter().find(|a| a.0 == k).map_or("", |a| a.1.as_str());
                let n = |k: &str| number(get(k), 1.).unwrap_or(0.);
                if c.name == "rect" { geom::rect(n("x"), n("y"), n("width"), n("height"), n("rx")) } else { geom::path(get("d")) }
            });
            if let Some(line) = shape.and_then(|s| geom::flatten(&s, 10).into_iter().next()) {
                out.insert(id, Rc::new(line.0));
            }
        }
        find_clips(&t.children, out);
    }
}

fn inherit(own: &mut Inherited, props: &HashMap<String, String>) {
    if props.keys().any(|k| k.starts_with("--")) {
        let mut vars = (*own.vars).clone();
        for (k, v) in props.iter().filter(|(k, _)| k.starts_with("--")) {
            // A value may lean on the outer one of the same name.
            let v = fill_in(v, &own.vars);
            vars.insert(k.clone(), v);
        }
        own.vars = Rc::new(vars);
    }
    let vars = own.vars.clone();
    let get = |k: &str| props.get(k).map(|v| fill_in(v, &vars)).filter(|v| v != "inherit");
    let current = get("color").and_then(|c| colour(&c)).unwrap_or(own.colour);
    own.colour = current;
    let paint = |v: String| if v == "currentColor" || v == "currentcolor" { Some(current) } else { colour(&v) };
    let n = |k: &str| get(k).and_then(|v| number(&v, 1.));
    if let Some(v) = get("fill") {
        own.fill = paint(v);
    }
    if let Some(v) = get("stroke") {
        own.stroke = paint(v);
    }
    own.fill_opacity = n("fill-opacity").unwrap_or(own.fill_opacity);
    own.stroke_opacity = n("stroke-opacity").unwrap_or(own.stroke_opacity);
    own.width = n("stroke-width").unwrap_or(own.width);
    if let Some(v) = get("stroke-linecap") {
        own.round = v == "round";
    }
    if let Some(v) = get("stroke-linejoin") {
        own.join = v == "round";
    }
    if let Some(v) = get("stroke-dasharray") {
        own.dash = v.split([' ', ',']).filter_map(|p| number(p, 1.)).collect();
    }
    if let Some(v) = get("text-anchor") {
        own.anchor = v.chars().next().unwrap_or('s');
    }
    // `font: bold 14px/1.2 system-ui`.
    if let Some(v) = get("font") {
        own.bold = v.starts_with("bold") || v.starts_with(['6', '7', '8']);
        own.font = v.split_whitespace().find_map(|w| number(w.split('/').next()?.strip_suffix("px")?, 1.)).unwrap_or(own.font);
    }
    own.font = n("font-size").unwrap_or(own.font);
    if let Some(v) = get("font-weight") {
        own.bold = v == "bold" || v.parse().is_ok_and(|w: f32| w >= 600.);
    }
}

/// An SVG `transform` attribute.
fn attribute(s: &str) -> Affine {
    let mut m = Affine::ID;
    for f in s.split_inclusive(')') {
        let Some((name, args)) = f.trim().trim_start_matches(',').trim().strip_suffix(')').and_then(|f| f.split_once('(')) else { continue };
        let a: Vec<f32> = args.split([' ', ',']).filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect();
        let n = |i: usize, or: f32| a.get(i).copied().unwrap_or(or);
        m = m.then(match name.trim() {
            "translate" => Affine::translate(n(0, 0.), n(1, 0.)),
            "scale" => Affine::scale(n(0, 1.), n(1, n(0, 1.))),
            "rotate" => Affine::rotate(n(0, 0.)).about((n(1, 0.), n(2, 0.))),
            "matrix" => Affine([n(0, 1.), n(1, 0.), n(2, 0.), n(3, 1.), n(4, 0.), n(5, 0.)]),
            _ => Affine::ID,
        });
    }
    m
}

fn stops(frames: &[Frame], play: &Play, vars: &Vars, whole: P) -> Vec<Stop> {
    frames
        .iter()
        .map(|f| {
            let get = |k: &str| f.set.iter().find(|(n, _)| n == k).map(|(_, v)| fill_in(v, vars));
            let tf = get("transform").map(|t| css::transform(&t, whole)).or_else(|| {
                // `translate: x y`, the property.
                get("translate").map(|t| css::transform(&format!("translate({})", t.split_whitespace().collect::<Vec<_>>().join(",")), whole))
            });
            Stop {
                at: f.at,
                ease: f.ease.unwrap_or(play.ease),
                tf,
                opacity: get("opacity").and_then(|o| number(&o, 1.)),
                along: get("offset-distance").and_then(|o| number(&o, 1.)),
            }
        })
        .collect()
}

/// Between the stops around `k` that say something.
fn between<T>(stops: &[Stop], k: f32, get: impl Fn(&Stop) -> Option<T>, own: impl Fn() -> T, mix: impl Fn(T, T, f32) -> T) -> Option<T> {
    if stops.iter().all(|s| get(s).is_none()) {
        return None;
    }
    let before = stops.iter().rfind(|s| s.at <= k && get(s).is_some());
    let after = stops.iter().find(|s| s.at > k && get(s).is_some());
    let (from, ease, a) = before.and_then(|s| Some((s.at, s.ease, get(s)?))).unwrap_or_else(|| (0., Ease::EASE, own()));
    if from >= 1. {
        return Some(a);
    }
    let (to, b) = after.and_then(|s| Some((s.at, get(s)?))).unwrap_or_else(|| (1., own()));
    let t = if to > from { (k - from) / (to - from) } else { 1. };
    Some(mix(a, b, ease.at(t)))
}

impl Item {
    /// Its place when nothing moves.
    fn still(&self) -> Affine {
        match &self.css {
            Some(t) => css::affine(t).about(self.origin),
            None => self.attr,
        }
    }

    /// Its place and opacity at `now` (seconds), noting when its animations began.
    pub fn pose(&self, now: f32, starts: &mut Starts) -> (Affine, f32) {
        let (mut place, mut opacity, mut along) = (None, self.opacity, 0.);
        let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
        for m in &self.moving {
            let began = *starts.entry((self.key.clone(), m.play.name.clone())).or_insert(now);
            let Some(k) = m.play.progress(now - began) else { continue };
            let own = || self.css.clone().unwrap_or_default();
            if let Some(t) = between(&m.stops, k, |s| s.tf.clone(), own, |a, b, k| css::blend(&a, &b, k)) {
                place = Some(t);
            }
            if let Some(o) = between(&m.stops, k, |s| s.opacity, || self.opacity, mix) {
                opacity = o;
            }
            if let Some(o) = between(&m.stops, k, |s| s.along, || 0., mix) {
                along = o;
            }
        }
        let own = place.map_or_else(|| self.still(), |t| css::affine(&t).about(self.origin));
        (self.track.as_ref().map_or(own, |t| t.at(along).then(own)), opacity)
    }

    /// Everything moving in it, to forget what's gone.
    pub fn names(&self, out: &mut std::collections::HashSet<(String, String)>) {
        out.extend(self.moving.iter().map(|m| (self.key.clone(), m.play.name.clone())));
        self.children.iter().for_each(|c| c.names(out));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works_out_a_drawing() {
        let sheet = Sheet::read(
            &[".pet.anim-walk .leg { animation: swing 1s linear infinite; transform-origin: 5px 0 } .leg { fill: #ff0000 } @keyframes swing { 0%, 100% { transform: rotate(0) } 50% { transform: rotate(90deg) } }"],
            false,
        );
        let s = Scene::new(r##"<g transform="translate(10 0)"><path class="leg" d="M5 0 V 5" stroke="#fff"/></g>"##, &sheet, &["pet anim-walk"], Vars::new());
        assert!(s.endless);
        let leg = &s.items[0].children[0];
        assert_eq!(leg.fill, colour("#f00"));
        let mut starts = Starts::new();
        assert_eq!(leg.pose(3., &mut starts).0.at((5., 5.)), (5., 5.));
        let (x, y) = leg.pose(3.5, &mut starts).0.at((5., 5.));
        assert!((x - 0.).abs() < 0.01 && y.abs() < 0.01, "{x} {y}");
    }

    #[test]
    fn a_missing_stop_is_the_things_own_look() {
        let sheet = Sheet::read(&[".a { opacity: 0.4; animation: in 1s linear } @keyframes in { from { opacity: 0 } }"], false);
        let s = Scene::new(r#"<circle class="a" r="3"/>"#, &sheet, &[], Vars::new());
        let mut starts = Starts::new();
        s.items[0].pose(0., &mut starts);
        assert!((s.items[0].pose(0.5, &mut starts).1 - 0.2).abs() < 0.001);
        assert_eq!(s.items[0].pose(2., &mut starts).1, 0.4);
    }
}
