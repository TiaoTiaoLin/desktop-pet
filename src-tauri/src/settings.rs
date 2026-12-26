//! Your preferences: Mochi's language, voice and weather. Saved in the database.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::db::Db;

const KEY: &str = "settings";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// Follow whatever language you use.
    #[default]
    Auto,
    Zh,
    En,
}

/// The smallest and largest Mochi, times its normal size.
pub const SIZES: std::ops::RangeInclusive<f64> = 0.7..=1.5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The language Mochi listens for, replies in and speaks.
    pub language: Language,
    /// Kokoro speaker ids: a Chinese voice and an English voice.
    pub voice_zh: i32,
    pub voice_en: i32,
    /// Voice pitch: 1.0 is natural, higher sounds smaller and cuter.
    pub pitch: f32,
    /// Speaking speed: 1.0 is normal.
    pub speed: f32,
    /// Dress for the weather: the one thing Mochi goes online for. Off by default.
    pub weather: bool,
    /// Where you are, for the forecast: a city you typed, never looked up from your network.
    pub place: Option<Place>,
    /// Richer adventures that may use more CPU, like the live trip window. On by default.
    pub adventure_mode: bool,
    /// Mochi's little cottage at the garden's corner. On by default.
    pub cottage: bool,
    /// The garden strip along the bottom of the screen. Off: plants keep
    /// growing out of sight, and Mochi doesn't walk over to tend them. On by default.
    pub garden: bool,
    /// Which bottom corner the garden and cottage sit on. Left by default.
    pub garden_side: GardenSide,
    /// Compact garden mode: up to 3 plants, hides the desktop cottage,
    /// visitors and extra seasonal/holiday clutter. Off by default.
    pub garden_compact: bool,
    /// Mochi and everything it puts on the desktop step aside while a
    /// fullscreen game, video or presentation is up. On by default.
    pub hide_fullscreen: bool,
    /// With more than one screen, Mochi strolls between them. Off: it stays on
    /// the one you put it on. On by default.
    pub roam: bool,
    /// "Hi Mochi": keeps the microphone open for the wake word. Off by default.
    pub wake_word: bool,
    /// How easily the wake word is heard: 1 (strict) to 5 (eager).
    pub wake_sensitivity: u8,
    /// How often Mochi asks you a word on its own (once the dictionary is installed).
    pub quiz_pops: crate::words::QuizPops,
    /// The word list Mochi's quizzes draw new words from: an ECDICT exam tag
    /// like "cet4", or "" for everyday words.
    pub word_level: String,
    /// The English voice that reads words in Learn English, or -1 for Mochi's own English voice.
    pub word_voice: i32,
    /// Which meanings a looked-up word shows: Chinese, English or both.
    pub meanings: Meanings,
    /// Ask GitHub once a day whether a newer Mochi is out. Off unless you
    /// chose it (first-run setup offers it).
    pub update_check: bool,
    /// "Check this": Ctrl+Alt+M checks the English you selected. On by default.
    pub check_shortcut: bool,
    /// Where the AI files live ("" = Mochi's default; see files.rs).
    pub ai_folder: String,
    /// Now and then, a tip about something Mochi can do that you haven't tried. On by default.
    pub tips: bool,
    /// How big Mochi is on the desktop, with its toys, garden and trips: times
    /// its normal size.
    pub size: f64,
    /// The colours of Mochi's windows and bubbles.
    pub flavour: Flavour,
    /// How often Mochi shows off: spins, zoomies, hide and seek.
    pub playful: Playful,
    /// How long a focus session is.
    pub focus_minutes: u32,
}

/// Which bottom corner of the screen the garden and cottage anchor to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GardenSide {
    #[default]
    Left,
    Right,
}

/// Strawberry is light, Chocolate is dark; Auto follows the system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flavour {
    #[default]
    Auto,
    Strawberry,
    Chocolate,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Playful {
    Calm,
    #[default]
    Normal,
    Lively,
}

impl Playful {
    /// The chance that Mochi's next move is a playful one.
    pub fn chance(self) -> f64 {
        match self {
            Playful::Calm => 0.0,
            Playful::Normal => 0.1,
            Playful::Lively => 0.28,
        }
    }
}

/// How Learn English shows a word's meanings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Meanings {
    #[default]
    Both,
    /// Chinese meanings, plus the English examples and synonyms.
    Zh,
    /// English definitions only, for learning in English.
    En,
}

/// A city, as found by the weather service's place search.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// For display, e.g. "Shanghai, China".
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self { language: Language::Auto, voice_zh: 3, voice_en: 0, pitch: 1.3, speed: 1.0, weather: false, place: None, adventure_mode: true, cottage: true, garden: true, garden_side: GardenSide::Left, garden_compact: false, hide_fullscreen: true, roam: true, wake_word: false, wake_sensitivity: crate::wake::DEFAULT_SENSITIVITY, quiz_pops: Default::default(), word_level: String::new(), word_voice: -1, meanings: Meanings::Both, update_check: false, check_shortcut: true, ai_folder: String::new(), tips: true, size: 1.0, flavour: Flavour::Auto, playful: Playful::Normal, focus_minutes: 25 }
    }
}

/// Kokoro v1.1 speaker ids: 0–2 English, 3–57 Chinese female, 58–102 Chinese male.
pub const EN_VOICES: std::ops::RangeInclusive<i32> = 0..=2;
pub const ZH_VOICES: std::ops::RangeInclusive<i32> = 3..=102;

impl Settings {
    /// Keeps values in the ranges the voice can handle.
    fn clamped(mut self) -> Self {
        if !ZH_VOICES.contains(&self.voice_zh) {
            self.voice_zh = Settings::default().voice_zh;
        }
        if !EN_VOICES.contains(&self.voice_en) {
            self.voice_en = Settings::default().voice_en;
        }
        self.pitch = if self.pitch.is_finite() { self.pitch.clamp(1.0, 1.6) } else { 1.3 };
        self.speed = if self.speed.is_finite() { self.speed.clamp(0.7, 1.4) } else { 1.0 };
        // Whole steps of 5%, as on the slider.
        self.size = if self.size.is_finite() { (self.size.clamp(*SIZES.start(), *SIZES.end()) * 20.0).round() / 20.0 } else { 1.0 };
        self.focus_minutes = self.focus_minutes.clamp(5, 120);
        self.wake_sensitivity = self.wake_sensitivity.clamp(1, 5);
        if self.word_voice != -1 && !EN_VOICES.contains(&self.word_voice) {
            self.word_voice = -1;
        }
        if !crate::words::dict::levels().iter().any(|(tag, _)| *tag == self.word_level) {
            self.word_level.clear();
        }
        self
    }

    /// The instruction added to Mochi's prompt, if the language is fixed.
    pub fn reply_rule(&self) -> Option<&'static str> {
        match self.language {
            Language::Auto => None,
            Language::Zh => Some(
                "Always reply in Simplified Chinese (简体中文), even when your human writes in another language. \
                 Translations are the exception: write those in the language you are asked for.",
            ),
            Language::En => Some(
                "Always reply in English, even when your human writes in another language. \
                 Translations are the exception: write those in the language you are asked for.",
            ),
        }
    }
}

pub struct SettingsStore(Mutex<Settings>);

/// Reads saved settings. Up to v0.9.1, Mochi's size was one of three names.
/// The number has a name of its own, so those versions can still read the rest.
fn read(saved: &str) -> Option<Settings> {
    let mut v: serde_json::Value = serde_json::from_str(saved).ok()?;
    if v.get("size").is_none() {
        let size = match v["pet_size"].as_str() {
            Some("small") => 0.8,
            Some("large") => 1.25,
            _ => 1.0,
        };
        v.as_object_mut()?.insert("size".into(), size.into());
    }
    serde_json::from_value(v).ok()
}

impl SettingsStore {
    pub fn load(db: &Db) -> Self {
        let saved = db.get_state(KEY).and_then(|s| read(&s)).unwrap_or_default();
        Self(Mutex::new(saved.clamped()))
    }

    pub fn get(&self) -> Settings {
        self.0.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Saves new settings and returns them (as stored, after clamping).
    pub fn set(&self, db: &Db, new: Settings) -> Result<Settings, String> {
        let new = new.clamped();
        db.set_state(KEY, &serde_json::to_string(&new).map_err(|e| e.to_string())?)?;
        if let Ok(mut s) = self.0.lock() {
            *s = new.clone();
        }
        Ok(new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_round_trip_and_bad_values_are_fixed() {
        let db = Db::in_memory();
        let store = SettingsStore::load(&db);
        assert_eq!(store.get(), Settings::default());
        let saved = store
            .set(&db, Settings { language: Language::Zh, voice_zh: 500, voice_en: 1, pitch: 9.0, speed: 1.1, ..Settings::default() })
            .unwrap();
        assert_eq!(saved.voice_zh, 3);
        assert_eq!(saved.pitch, 1.6);
        assert_eq!(SettingsStore::load(&db).get(), saved);
    }

    #[test]
    fn the_old_sizes_carry_over() {
        for (old, size) in [(r#""pet_size":"small","#, 0.8), (r#""pet_size":"normal","#, 1.0), (r#""pet_size":"large","#, 1.25), ("", 1.0)] {
            let db = Db::in_memory();
            db.set_state(KEY, &format!(r#"{{{old}"pitch":1.1,"focus_minutes":45}}"#)).unwrap();
            let s = SettingsStore::load(&db).get();
            assert_eq!((s.size, s.pitch, s.focus_minutes), (size, 1.1, 45), "{old}");
        }
        // A size picked since wins over an old name.
        assert_eq!(read(r#"{"pet_size":"small","size":1.4}"#).unwrap().size, 1.4);
        for (given, kept) in [(0.1, 0.7), (9.0, 1.5), (1.13, 1.15), (f64::NAN, 1.0)] {
            assert_eq!(Settings { size: given, ..Settings::default() }.clamped().size, kept);
        }
    }

    #[test]
    fn missing_fields_take_defaults() {
        let s: Settings = serde_json::from_str(r#"{"language":"en"}"#).unwrap();
        assert_eq!(s.language, Language::En);
        assert_eq!(s.pitch, 1.3);
        assert_eq!(s.garden_side, GardenSide::Left);
        assert!(!s.garden_compact);
    }

    #[test]
    fn garden_corner_and_compact_round_trip() {
        let db = Db::in_memory();
        let store = SettingsStore::load(&db);
        let saved = store
            .set(&db, Settings { garden_side: GardenSide::Right, garden_compact: true, ..Settings::default() })
            .unwrap();
        assert_eq!(saved.garden_side, GardenSide::Right);
        assert!(saved.garden_compact);
        assert_eq!(SettingsStore::load(&db).get(), saved);
    }
}
