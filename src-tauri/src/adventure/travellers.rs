//! Travellers: wanderers Mochi meets on the road. Unlike the critters they're
//! made up as they come (the chat model names them and gives them a life, or a
//! small hand-written pool does), and they come and go: they help Mochi, now
//! and then ask for a spare treasure, come back to say thank you, and one day
//! move on.
//!
//! The game decides what happens; the model only tells it. Nothing here can go
//! wrong for Mochi: asks have no deadline and giving is always a choice.

use rand::Rng;
use serde::{Deserialize, Serialize};

#[allow(unused_imports)]
use super::*;
use crate::season::Season;

/// How likely a trip that found something has a traveller moment.
const TRAVELLER_CHANCE: f64 = 0.4;
/// New travellers stop turning up at this many.
const ROSTER_FULL: usize = 3;
/// Recent news kept per traveller, so its story carries on.
const NOTES_KEPT: usize = 5;
const FAREWELLS_KEPT: usize = 8;
/// Open asks across all travellers, at most.
const ASKS_OPEN: usize = 2;
/// Meetings before a traveller may move on.
const FAREWELL_AFTER: u32 = 6;

/// What kind of traveller: a mix of animals, sprites and little machines.
/// None of them are critters, so they never get mixed up with Mochi's friends.
pub struct Folk {
    pub key: &'static str,
    pub icon: &'static str,
    pub noun: &'static str,
}

const fn folk(key: &'static str, icon: &'static str, noun: &'static str) -> Folk {
    Folk { key, icon, noun }
}

pub const FOLK: &[Folk] = &[
    folk("badger", "🦡", "badger"),
    folk("fox", "🦊", "fox"),
    folk("raccoon", "🦝", "raccoon"),
    folk("otter", "🦦", "otter"),
    folk("beaver", "🦫", "beaver"),
    folk("tortoise", "🐢", "tortoise"),
    folk("penguin", "🐧", "penguin"),
    folk("bear", "🐻", "bear cub"),
    folk("ghost", "👻", "little ghost"),
    folk("cloud", "☁️", "cloud sprite"),
    folk("fairy", "🧚", "fairy"),
    folk("star", "🌟", "star sprite"),
    folk("snow", "⛄", "snow sprite"),
    folk("robot", "🤖", "tin robot"),
];

pub fn folk_by_key(key: &str) -> &'static Folk {
    FOLK.iter().find(|f| f.key == key).unwrap_or(&FOLK[0])
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Ask {
    pub treasure: String,
    pub count: u32,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Traveller {
    pub id: String,
    pub folk: String,
    pub name: String,
    pub personality: String,
    /// What it's doing with its life, one sentence; it moves on as they meet.
    pub life: String,
    #[serde(default)]
    pub met: u32,
    /// Its news from recent meetings, oldest first.
    #[serde(default)]
    pub notes: Vec<String>,
    /// What it asked Mochi for, still open.
    #[serde(default)]
    pub ask: Option<Ask>,
    /// What Mochi gave it; it comes back with a thank-you gift.
    #[serde(default)]
    pub owed: Option<Ask>,
}

impl Traveller {
    pub fn folk(&self) -> &'static Folk {
        folk_by_key(&self.folk)
    }

    fn note(&mut self, news: &str) {
        if news.is_empty() {
            return;
        }
        self.notes.push(news.to_string());
        let excess = self.notes.len().saturating_sub(NOTES_KEPT);
        self.notes.drain(..excess);
    }

    /// Who it is, for the model and the chat.
    pub fn about(&self) -> String {
        let mut s = format!("{} the {} ({}). {}", self.name, self.folk().noun, self.personality, self.life);
        if !self.notes.is_empty() {
            s.push_str(&format!(" Lately: {}", self.notes.join(" ")));
        }
        s
    }
}

/// A traveller who moved on, remembered in the journal.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Farewell {
    pub name: String,
    pub folk: String,
    pub icon: String,
    /// Its goodbye.
    pub line: String,
    pub at: i64,
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Travellers {
    #[serde(default)]
    pub(super) roster: Vec<Traveller>,
    #[serde(default)]
    pub(super) farewells: Vec<Farewell>,
    /// For ids.
    #[serde(default)]
    pub(super) next: u32,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    /// A new traveller joins Mochi on the path.
    Arrive,
    /// It helps Mochi find something.
    Help,
    /// It asks for a spare treasure.
    Ask,
    /// It comes back with a thank-you gift.
    Thanks,
    /// Just a chat on the road.
    Chat,
    /// It moves on to faraway places.
    Farewell,
}

/// A traveller moment on a trip, kept in the journal entry.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Encounter {
    pub id: String,
    pub name: String,
    /// Its kind, for the journal's drawing (empty in older saves).
    #[serde(default)]
    pub folk: String,
    pub icon: String,
    pub noun: String,
    pub event: Event,
    /// What it gave Mochi, in plain words.
    #[serde(default)]
    pub gift: Option<String>,
    #[serde(default)]
    pub ask: Option<Ask>,
    /// For the notice and the journal.
    pub line: String,
    /// Its news, as the model (or the pool) told it.
    #[serde(default)]
    pub news: String,
}

impl Encounter {
    fn new(t: &Traveller, event: Event, gift: Option<String>, ask: Option<Ask>) -> Self {
        let f = t.folk();
        let mut e = Encounter {
            id: t.id.clone(),
            name: t.name.clone(),
            folk: t.folk.clone(),
            icon: f.icon.into(),
            noun: f.noun.into(),
            event,
            gift,
            ask,
            line: String::new(),
            news: String::new(),
        };
        e.line = e.make_line();
        e
    }

    fn make_line(&self) -> String {
        let (icon, name, noun) = (&self.icon, &self.name, &self.noun);
        let gift = self.gift.as_deref().unwrap_or("a little something");
        match self.event {
            Event::Arrive => format!("{icon} A new traveller: {name} the {noun}!"),
            Event::Help => format!("{icon} {name} the {noun} helped Mochi find {gift}."),
            Event::Ask => format!("{icon} {name} the {noun} asked if Mochi could spare {}.", self.ask.as_ref().map_or_else(String::new, ask_words)),
            Event::Thanks => format!("{icon} {name} came back to say thank you, with {gift}!"),
            Event::Chat => format!("{icon} Mochi bumped into {name} the {noun} again."),
            Event::Farewell => format!("{icon} {name} the {noun} waved goodbye and set off for faraway places."),
        }
    }

    /// While the model is still naming a newcomer, the first notice leaves the
    /// name out.
    pub fn teaser(&self) -> String {
        match self.event {
            Event::Arrive => format!("{} Mochi met a travelling {} on the way!", self.icon, self.noun),
            _ => self.line.clone(),
        }
    }

    /// For the AI's trip story.
    pub fn story(&self) -> String {
        let what = match self.event {
            Event::Arrive => "You met them for the first time.".to_string(),
            Event::Help => format!("They helped you find {}.", self.gift.as_deref().unwrap_or("something")),
            Event::Ask => format!("They asked if you could spare {} some day.", self.ask.as_ref().map_or_else(String::new, ask_words)),
            Event::Thanks => format!("They came back to thank you for your gift and gave you {}.", self.gift.as_deref().unwrap_or("something")),
            Event::Chat => "You stopped for a chat.".to_string(),
            Event::Farewell => "They said goodbye: they're setting off for faraway places.".to_string(),
        };
        format!("On the way you met {} the {}, a traveller. {what} {}", self.name, self.noun, self.news)
    }
}

/// "2 acorns", "a crystal".
pub fn ask_words(ask: &Ask) -> String {
    let name = treasure_by_id(&ask.treasure).map_or(ask.treasure.clone(), |t| t.name.to_lowercase());
    match ask.count {
        1 => a(&name),
        n => format!("{n} {}", plural(&name)),
    }
}

fn plural(noun: &str) -> String {
    if noun.ends_with('s') || noun.ends_with("sh") || noun.ends_with('x') { format!("{noun}es") } else { format!("{noun}s") }
}

/// Words the model writes for a traveller, checked before they're used.
#[derive(Default, Debug)]
pub struct Told {
    pub name: Option<String>,
    pub personality: Option<String>,
    pub life: Option<String>,
    pub news: Option<String>,
}

/// Plain text of a sane length, or nothing.
pub fn tidy(s: Option<&str>, max_chars: usize) -> Option<String> {
    let s = s?.trim().trim_matches('"').trim();
    let n = s.chars().count();
    (n > 0 && n <= max_chars && !s.contains(['\n', '{', '}', '[', ']', '<', '>', '*'])).then(|| s.to_string())
}

/// Ends like a finished sentence, so nothing cut off gets used.
pub fn sentence(s: &str) -> bool {
    s.trim_end_matches(['"', '\'', '”', '’', '」', ')']).ends_with(['.', '!', '?', '…', '。', '！', '？'])
}

// ---- the hand-written pool, for when there's no chat model ----

const NAMES: &[&str] = &[
    "Bramble", "Pip", "Clover", "Juniper", "Tumble", "Biscuit", "Fennel", "Marlowe", "Nib", "Sorrel", "Wren", "Pocket",
    "Moss", "Tansy", "Dot", "Quill", "Barley", "Fig", "Sprocket", "Hazel",
];

const PERSONALITIES: &[&str] = &[
    "cheerful and chatty",
    "shy but very kind",
    "grumpy on the outside, soft inside",
    "dreamy and a bit forgetful",
    "curious about everything",
    "proud of its tidy scarf",
    "always humming a tune",
    "calm and full of old stories",
];

/// After the name: "Bramble is …".
const LIVES: &[&str] = &[
    "is walking all the way to the sea, to see it for the first time.",
    "collects maps of places it hasn't been yet.",
    "is looking for the perfect spot to open a tiny tea shop.",
    "carries letters between the valleys.",
    "is knitting a scarf long enough to reach the moon.",
    "is learning the names of every star.",
    "is on its way to visit its grandma over the hills.",
    "is writing a book about the best napping spots.",
];

const REASONS: &[&str] = &[
    "a nest it's building for a friend",
    "a little gift for its grandma",
    "a wind chime it's making",
    "a game it plays by the river",
    "a collection it started long ago",
];

fn pool_news(t: &Traveller, event: Event, rng: &mut impl Rng) -> String {
    let name = &t.name;
    fn pick(rng: &mut impl Rng, name: &str, lines: &[&str]) -> String {
        lines[rng.random_range(0..lines.len())].replace("{name}", name)
    }
    match event {
        Event::Arrive => t.life.clone(),
        Event::Help => pick(rng, name, &[
            "{name} pointed Mochi to a good spot under some roots.",
            "{name} shared a map with a little X on it.",
            "{name} lifted a big leaf so Mochi could look underneath.",
        ]),
        Event::Ask => format!("{name} needs them for {}.", REASONS[rng.random_range(0..REASONS.len())]),
        Event::Thanks => pick(rng, name, &["{name} said the gift made its whole week.", "{name} hugged Mochi and couldn't stop smiling."]),
        Event::Chat => pick(rng, name, &[
            "{name} told Mochi about a hill that hums when the wind blows.",
            "{name} and Mochi shared a snack on a log.",
            "{name} showed Mochi a song it learned on the road.",
            "{name} said its journey is going well, one step at a time.",
        ]),
        Event::Farewell => format!("{name} promised to send a postcard from somewhere far away."),
    }
}

impl Save {
    /// Decides the trip's traveller moment, if there is one. A gift is added to
    /// `loot` (so it's kept with the trip's finds).
    pub(super) fn meet_traveller(&mut self, rng: &mut impl Rng, loot: &mut Vec<Loot>, season: Option<Season>, now: i64) -> Option<Encounter> {
        if !rng.random_bool(TRAVELLER_CHANCE) {
            return None;
        }
        let roster = &self.travellers.roster;
        // Someone Mochi gave something to comes back first.
        if let Some(i) = roster.iter().position(|t| t.owed.is_some()) {
            return Some(self.thanks(i, rng, loot, season));
        }
        if roster.is_empty() || (roster.len() < ROSTER_FULL && rng.random_bool(0.4)) {
            return Some(self.arrive(rng));
        }
        let i = rng.random_range(0..roster.len());
        let t = &roster[i];
        let open = roster.iter().filter(|t| t.ask.is_some()).count();
        let event = if t.met >= FAREWELL_AFTER && t.ask.is_none() && roster.len() >= ROSTER_FULL && rng.random_bool(0.2) {
            Event::Farewell
        } else if t.ask.is_none() && open < ASKS_OPEN && rng.random_bool(0.35) {
            Event::Ask
        } else if rng.random_bool(0.6) {
            Event::Help
        } else {
            Event::Chat
        };
        let (gift, ask) = match event {
            Event::Help => {
                let gift = if rng.random_bool(0.7) { pick_treasure(rng, false, &[]) } else { None };
                let gift = gift.unwrap_or(Loot::Berries { count: 2 });
                let words = gift.words();
                loot.push(gift);
                (Some(words), None)
            }
            Event::Ask => match self.pick_ask(rng) {
                Some(ask) => (None, Some(ask)),
                None => return self.meet_again(i, Event::Chat, None, None, rng, now),
            },
            _ => (None, None),
        };
        self.meet_again(i, event, gift, ask, rng, now)
    }

    fn meet_again(&mut self, i: usize, event: Event, gift: Option<String>, ask: Option<Ask>, rng: &mut impl Rng, now: i64) -> Option<Encounter> {
        let t = &mut self.travellers.roster[i];
        t.met += 1;
        if ask.is_some() {
            t.ask = ask.clone();
        }
        let mut e = Encounter::new(t, event, gift, ask);
        e.news = pool_news(t, event, rng);
        t.note(&e.news);
        if event == Event::Farewell {
            let t = self.travellers.roster.remove(i);
            self.farewell(&t, &e.news, now);
        }
        Some(e)
    }

    fn farewell(&mut self, t: &Traveller, line: &str, at: i64) {
        let f = t.folk();
        self.travellers.farewells.push(Farewell { name: t.name.clone(), folk: t.folk.clone(), icon: f.icon.into(), line: line.into(), at });
        let excess = self.travellers.farewells.len().saturating_sub(FAREWELLS_KEPT);
        self.travellers.farewells.drain(..excess);
    }

    fn arrive(&mut self, rng: &mut impl Rng) -> Encounter {
        let roster = &self.travellers.roster;
        let folks: Vec<&Folk> = FOLK.iter().filter(|f| !roster.iter().any(|t| t.folk == f.key)).collect();
        let folk = folks[rng.random_range(0..folks.len())];
        let names: Vec<&str> = NAMES.iter().copied().filter(|n| !self.traveller_names().iter().any(|m| m == n)).collect();
        let name = if names.is_empty() { NAMES[rng.random_range(0..NAMES.len())] } else { names[rng.random_range(0..names.len())] };
        self.travellers.next += 1;
        let mut t = Traveller {
            id: format!("t{}", self.travellers.next),
            folk: folk.key.into(),
            name: name.into(),
            personality: PERSONALITIES[rng.random_range(0..PERSONALITIES.len())].into(),
            life: format!("{name} {}", LIVES[rng.random_range(0..LIVES.len())]),
            met: 1,
            notes: Vec::new(),
            ask: None,
            owed: None,
        };
        let mut e = Encounter::new(&t, Event::Arrive, None, None);
        e.news = t.life.clone();
        t.note(&e.news);
        self.travellers.roster.push(t);
        e
    }

    fn thanks(&mut self, i: usize, rng: &mut impl Rng, loot: &mut Vec<Loot>, season: Option<Season>) -> Encounter {
        let t = &mut self.travellers.roster[i];
        let owed = t.owed.take();
        let asked_rare = owed.as_ref().and_then(|a| treasure_by_id(&a.treasure)).is_some_and(|tr| tr.rare);
        let gift = if asked_rare || rng.random_bool(0.5) {
            pick_treasure(rng, true, &[]).unwrap_or(Loot::Berries { count: 3 })
        } else {
            pick_seed(rng, true, season)
        };
        let words = gift.words();
        loot.push(gift);
        t.met += 1;
        let mut e = Encounter::new(t, Event::Thanks, Some(words), None);
        e.news = pool_news(t, Event::Thanks, rng);
        t.note(&e.news);
        e
    }

    /// Something Mochi knows: two or three of a common treasure it has found,
    /// now and then one rare one.
    fn pick_ask(&self, rng: &mut impl Rng) -> Option<Ask> {
        let asked: Vec<&str> = self.travellers.roster.iter().filter_map(|t| t.ask.as_ref()).map(|a| a.treasure.as_str()).collect();
        let known = |rare: bool| -> Vec<&'static Treasure> {
            TREASURES.iter().filter(|t| t.everyday() && t.rare == rare && self.found(t.id) && !asked.contains(&t.id)).collect()
        };
        let rare = known(true);
        if !rare.is_empty() && rng.random_bool(0.2) {
            return Some(Ask { treasure: rare[rng.random_range(0..rare.len())].id.into(), count: 1 });
        }
        let common = known(false);
        (!common.is_empty()).then(|| Ask { treasure: common[rng.random_range(0..common.len())].id.into(), count: rng.random_range(2..=3) })
    }

    pub(super) fn traveller_names(&self) -> Vec<String> {
        self.travellers.roster.iter().map(|t| t.name.clone()).chain(self.travellers.farewells.iter().map(|f| f.name.clone())).collect()
    }

    /// Mochi gives a traveller what it asked for, from spare treasures.
    pub(super) fn give_traveller(&mut self, id: &str) -> Result<String, String> {
        let t = self.travellers.roster.iter().find(|t| t.id == id).ok_or("That traveller has moved on")?;
        let ask = t.ask.clone().ok_or("Nothing to give right now")?;
        if self.spare(&ask.treasure) < ask.count {
            return Err(format!("Mochi needs {} spare to give", ask_words(&ask)));
        }
        if let Some(n) = self.finds.get_mut(&ask.treasure) {
            *n -= ask.count;
        }
        let t = self.travellers.roster.iter_mut().find(|t| t.id == id).ok_or("That traveller has moved on")?;
        t.ask = None;
        t.note(&format!("Mochi sent {} {}.", t.name, ask_words(&ask)));
        t.owed = Some(ask);
        Ok(t.name.clone())
    }

    /// Takes what the model wrote, if it's usable. A newcomer's name is
    /// replaced too, unless it clashes with someone Mochi knows.
    pub(super) fn apply_told(&mut self, e: &mut Encounter, told: Told) {
        let taken = self.traveller_names();
        let in_roster = self.travellers.roster.iter_mut().find(|t| t.id == e.id);
        let fallback_news = e.news.clone();
        if e.event == Event::Arrive {
            if let Some(t) = in_roster {
                if let Some(name) = told.name.filter(|n| !taken.iter().any(|m| m.eq_ignore_ascii_case(n) && *m != t.name)) {
                    t.name = name;
                }
                if let Some(p) = told.personality {
                    t.personality = p;
                }
                if let Some(l) = told.life {
                    t.life = l;
                }
                e.name = t.name.clone();
                e.news = told.news.unwrap_or_else(|| t.life.clone());
                t.notes.clear();
                t.note(&e.news);
            }
        } else if let Some(news) = told.news {
            e.news = news;
            if let Some(t) = in_roster {
                if let Some(l) = told.life {
                    t.life = l;
                }
                if t.notes.last() == Some(&fallback_news) {
                    t.notes.pop();
                }
                t.note(&e.news);
            } else if e.event == Event::Farewell {
                if let Some(f) = self.travellers.farewells.iter_mut().rev().find(|f| f.name == e.name) {
                    f.line = e.news.clone();
                }
            }
        }
        e.line = e.make_line();
    }

    /// For the chat: who Mochi knows from the road.
    pub(super) fn travellers_line(&self) -> Option<String> {
        let known: Vec<String> = self.travellers.roster.iter().map(|t| {
            let mut s = format!("{} the {} ({}): {}", t.name, t.folk().noun, t.personality, t.life);
            if let Some(ask) = &t.ask {
                s.push_str(&format!(" It asked you for {}.", ask_words(ask)));
            }
            s
        }).collect();
        (!known.is_empty()).then(|| format!("Travellers you've met on your trips: {}", known.join(" ")))
    }
}

/// A traveller, for the journal.
#[derive(Clone, Serialize)]
pub struct TravellerView {
    id: String,
    name: String,
    folk: String,
    icon: &'static str,
    noun: &'static str,
    personality: String,
    life: String,
    met: u32,
    /// Its latest news.
    news: Option<String>,
    ask: Option<AskView>,
    /// Mochi gave it something; it'll come back to say thanks.
    thanking: bool,
}

#[derive(Clone, Serialize)]
pub struct AskView {
    treasure: String,
    icon: &'static str,
    words: String,
    count: u32,
    /// Spare ones Mochi has.
    spare: u32,
}

#[derive(Clone, Serialize)]
pub struct TravellersView {
    roster: Vec<TravellerView>,
    /// Newest first.
    farewells: Vec<Farewell>,
}

impl Save {
    pub(super) fn travellers_view(&self) -> TravellersView {
        TravellersView {
            roster: self
                .travellers
                .roster
                .iter()
                .map(|t| TravellerView {
                    id: t.id.clone(),
                    name: t.name.clone(),
                    folk: t.folk.clone(),
                    icon: t.folk().icon,
                    noun: t.folk().noun,
                    personality: t.personality.clone(),
                    life: t.life.clone(),
                    met: t.met,
                    news: t.notes.last().cloned(),
                    ask: t.ask.as_ref().map(|a| AskView {
                        treasure: a.treasure.clone(),
                        icon: treasure_by_id(&a.treasure).map_or("", |t| t.icon),
                        words: ask_words(a),
                        count: a.count,
                        spare: self.spare(&a.treasure),
                    }),
                    thanking: t.owed.is_some(),
                })
                .collect(),
            farewells: self.travellers.farewells.iter().rev().cloned().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use super::*;

    fn save() -> Save {
        let mut s: Save = serde_json::from_str("{}").unwrap();
        s.finds.insert("acorn".into(), 5);
        s.finds.insert("pebble".into(), 1);
        s
    }

    #[test]
    fn the_first_meeting_is_always_a_newcomer() {
        let mut rng = StdRng::seed_from_u64(1);
        let mut s = save();
        let e = loop {
            if let Some(e) = s.meet_traveller(&mut rng, &mut Vec::new(), None, 0) {
                break e;
            }
        };
        assert_eq!(e.event, Event::Arrive);
        assert_eq!(s.travellers.roster.len(), 1);
        assert_eq!(s.travellers.roster[0].id, e.id);
        assert!(!e.news.is_empty());
    }

    #[test]
    fn many_trips_stay_small_and_varied() {
        let mut rng = StdRng::seed_from_u64(7);
        let mut s = save();
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..2000 {
            let mut loot = Vec::new();
            if let Some(e) = s.meet_traveller(&mut rng, &mut loot, None, i) {
                match e.event {
                    Event::Help | Event::Thanks => assert_eq!(loot.len(), 1, "{e:?}"),
                    _ => assert!(loot.is_empty()),
                }
                if e.event == Event::Ask {
                    // Mochi gives when it can.
                    *s.finds.entry(e.ask.clone().unwrap().treasure).or_default() += 3;
                    s.give_traveller(&e.id).unwrap();
                }
                seen.insert(format!("{:?}", e.event));
            }
            assert!(s.travellers.roster.len() <= ROSTER_FULL + 1);
            assert!(s.travellers.roster.iter().filter(|t| t.ask.is_some()).count() <= ASKS_OPEN);
            assert!(s.travellers.roster.iter().all(|t| t.notes.len() <= NOTES_KEPT));
            // Never two of a kind on the road at once.
            let mut folks: Vec<_> = s.travellers.roster.iter().map(|t| &t.folk).collect();
            folks.sort();
            folks.dedup();
            assert_eq!(folks.len(), s.travellers.roster.len());
        }
        for ev in ["Arrive", "Help", "Ask", "Thanks", "Chat", "Farewell"] {
            assert!(seen.contains(ev), "{ev} never happened");
        }
        assert!(s.travellers.farewells.len() <= FAREWELLS_KEPT);
    }

    #[test]
    fn asks_are_for_known_treasures_and_spend_only_spares() {
        let mut rng = StdRng::seed_from_u64(3);
        let mut s = save();
        s.arrive(&mut rng);
        let ask = s.pick_ask(&mut rng).unwrap();
        assert!(["acorn", "pebble"].contains(&ask.treasure.as_str()));
        let id = s.travellers.roster[0].id.clone();
        s.travellers.roster[0].ask = Some(Ask { treasure: "pebble".into(), count: 2 });
        assert!(s.give_traveller(&id).is_err(), "the only pebble is a keepsake");
        assert_eq!(s.finds["pebble"], 1);
        s.travellers.roster[0].ask = Some(Ask { treasure: "acorn".into(), count: 3 });
        s.give_traveller(&id).unwrap();
        assert_eq!(s.finds["acorn"], 2);
        assert!(s.travellers.roster[0].ask.is_none());
        assert!(s.travellers.roster[0].owed.is_some());
        // The next meeting is its thank-you.
        let mut loot = Vec::new();
        let e = loop {
            if let Some(e) = s.meet_traveller(&mut rng, &mut loot, None, 0) {
                break e;
            }
        };
        assert_eq!(e.event, Event::Thanks);
        assert!(is_rare(&loot[0]));
        assert!(s.travellers.roster[0].owed.is_none());
    }

    #[test]
    fn the_model_names_newcomers_but_never_twice() {
        let mut rng = StdRng::seed_from_u64(4);
        let mut s = save();
        let mut first = s.arrive(&mut rng);
        s.apply_told(&mut first, Told { name: Some("Marigold".into()), personality: Some("bouncy".into()), life: Some("Marigold sells kites.".into()), news: Some("Marigold waved hello.".into()) });
        assert_eq!(s.travellers.roster[0].name, "Marigold");
        assert!(first.line.contains("Marigold"));
        assert_eq!(s.travellers.roster[0].notes, vec!["Marigold waved hello.".to_string()]);
        let mut second = s.arrive(&mut rng);
        let before = second.name.clone();
        s.apply_told(&mut second, Told { name: Some("marigold".into()), ..Told::default() });
        assert_eq!(s.travellers.roster[1].name, before);
    }

    #[test]
    fn tidy_rejects_odd_text() {
        assert_eq!(tidy(Some("  \"Pip\" "), 20).as_deref(), Some("Pip"));
        assert!(tidy(Some(""), 20).is_none());
        assert!(tidy(Some("a\nb"), 20).is_none());
        assert!(tidy(Some("way too long a name for a traveller"), 20).is_none());
        assert!(sentence("Pip waved hello."));
        assert!(sentence("小狐狸挥了挥手。"));
        assert!(sentence("Pip said \"hi!\""));
        assert!(!sentence("his paws thw"));
    }
}
