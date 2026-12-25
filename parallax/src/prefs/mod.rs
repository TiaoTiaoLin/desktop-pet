//! The settings window, one section at a time (`SettingsView.tsx`), and first-run setup.
mod folder;
mod setup;
mod storage;

pub use setup::Setup;

use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::Duration;

use parallax::gpui::{AnyElement, App, ClickEvent, Context, Div, Entity, FontWeight, IntoElement, Render, ScrollHandle, SharedString, Stateful, Window, accesskit::Role, div, prelude::*, px};
use parallax::widgets::select::{SelectEvent, SelectState};
use parallax::widgets::text_field::{TextField, TextFieldEvent};
use parallax::widgets::SelectItem;
use serde_json::{Value, json};
use tauri::ui::{invoke, listen};

use crate::art::{Art, FpsClock, Scene, Sheet, Vars, reduced_motion};
use crate::cake::{FONT, Skin, Slid, Slider, Sprinkles, Tone, button, colours, field, field_box, icon, picker, plain, scroller, tabs, toggle_row};
use crate::pet::art;
use crate::voice::{Speaker, words};
use folder::Folder;
use storage::Storage;

/// Asks the backend, and tells `then` what it said.
fn ask<V: 'static>(name: &str, args: Value, cx: &mut Context<V>, then: impl FnOnce(&mut V, Result<Value, String>, &mut Context<V>) + 'static) {
    let answer = invoke(name, args);
    cx.spawn(async move |me, cx| {
        let v = answer.await.map_err(|e| words(&e));
        let _ = me.update(cx, |s, cx| {
            then(s, v, cx);
            cx.notify();
        });
    })
    .detach();
}

/// Hears `event` for as long as the view is there.
fn hear<V: 'static>(window: &str, event: &'static str, cx: &mut Context<V>, mut f: impl FnMut(&mut V, &Value, &mut Context<V>) + 'static) {
    let me = cx.weak_entity();
    listen(window, event, move |v, cx| {
        me.update(cx, |s, cx| {
            f(s, v, cx);
            cx.notify();
        })
        .is_ok()
    });
}

fn is_mac() -> bool {
    cfg!(target_os = "macos")
}
fn os_name() -> &'static str {
    if cfg!(windows) {
        "Windows"
    } else if is_mac() {
        "your Mac"
    } else {
        "your computer"
    }
}
fn files_name() -> &'static str {
    if cfg!(windows) {
        "File Explorer"
    } else if is_mac() {
        "Finder"
    } else {
        "your file manager"
    }
}

/// Mochi in the window's header, busy with what the window is about.
struct Portrait {
    name: String,
    art: Art,
}

impl Portrait {
    fn new(name: &str, cx: &App) -> Self {
        static SHEET: OnceLock<Sheet> = OnceLock::new();
        static STILL: OnceLock<Sheet> = OnceLock::new();
        let still = reduced_motion(cx);
        let sheet = if still { &STILL } else { &SHEET }.get_or_init(|| Sheet::read(&[include_str!("../../../src/MochiPortrait.css")], still));
        Self { name: name.into(), art: Art::new(Scene::new(art(&format!("portrait/{name}")), sheet, &[], Vars::new())) }
    }

    fn show(&mut self, name: String, cx: &App) {
        if name != self.name {
            *self = Self::new(&name, cx);
        }
    }

    /// Standing on whatever is `top` down: it goes over the page.
    fn standing(&self, bottom: f32) -> impl IntoElement + use<> {
        let k = 62. / 120.;
        self.art.element((0., 0.), k).absolute().right(px(18.)).top(px(bottom - 103. * k + 4.)).w(px(62.)).h(px(103. * k))
    }
}

/// How tall a window's header is.
const HEAD: f32 = 50.;

/// The window's title, with room for Mochi on the right.
fn head(title: &'static str) -> Div {
    div().h(px(HEAD)).pb(px(10.)).pr(px(90.)).flex().items_end().child(div().text_size(px(24.)).line_height(px(29.)).font_weight(FontWeight::SEMIBOLD).child(title))
}

/// A few small words under something.
fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_size(px(12.5)).line_height(px(17.5)).text_color(colours(cx).muted).child(text.into())
}

fn trouble(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_size(px(13.)).line_height(px(18.)).text_color(colours(cx).bad).child(text.into())
}

fn row_label(text: impl Into<SharedString>) -> Div {
    div().text_size(px(14.5)).line_height(px(19.6)).font_weight(FontWeight::MEDIUM).child(text.into())
}

/// One piece of fondant, for a few settings.
fn boxed(cx: &App) -> Div {
    div().relative().flex().flex_col().gap(px(2.)).px(px(14.)).pt(px(8.)).pb(px(13.)).child(Skin::piped('m', colours(cx).card).layer())
}

/// A named group of settings.
fn group(title: Option<&'static str>, content: Div) -> Div {
    div().mb(px(22.)).when_some(title, |s, t| s.child(heading(t))).child(content)
}

fn heading(title: &'static str) -> Div {
    div().mb(px(7.)).text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(title)
}

/// Something that's needed, and the button that gets it.
fn need_row(text: Div, button: impl IntoElement) -> Div {
    div().relative().flex().items_center().justify_between().gap(px(14.)).px(px(4.)).py(px(8.)).child(text.flex_1().min_w_0()).child(button)
}

/// The buttons of lists and forms.
fn small_button(id: impl Into<parallax::gpui::ElementId>, tone: Tone, label: impl Into<SharedString>, on: bool, cx: &App) -> Stateful<Div> {
    let label = label.into();
    let words = div().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(label.clone());
    plain(id, tone, label, words, (13., 6.), 13., cx).when(!on, |s| s.opacity(0.5).cursor_default())
}

/// The page under a window's header. It scrolls, with a bar that says so.
fn page(id: &'static str, scroll: &ScrollHandle, content: Div) -> Div {
    scroller(id, scroll, div().px(px(22.)).pt(px(14.)).pb(px(28.)).child(content))
}

fn base(cx: &App) -> Div {
    let c = colours(cx);
    div().relative().size_full().flex().bg(c.bg).text_color(c.text).font_family(FONT).text_size(px(14.)).line_height(px(21.))
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Mochi,
    Voice,
    Weather,
    Learning,
    System,
}
const SECTIONS: [(Section, &str, &str, &str); 5] = [
    (Section::Mochi, "Mochi", "ears", "away"),
    (Section::Voice, "Voice", "speaker", "voice"),
    (Section::Weather, "Weather", "cloud", "weather"),
    (Section::Learning, "Learning", "letters", "study"),
    (Section::System, "System", "cog", "box"),
];

const EN_VOICES: [&str; 3] = ["Maple (US)", "Sol (US)", "Vale (UK)"];
const PREVIEWS: [(&str, &str); 5] = [("rain", "Rain"), ("snow", "Snow"), ("cold", "Cold"), ("hot", "Hot"), ("sunny", "Sunny")];

/// Kokoro v1.1 speakers: 0–2 English, 3–57 Chinese female, 58–102 Chinese male.
fn zh_voices() -> Vec<SelectItem> {
    let voice = |id: i64, name: String| SelectItem::new(name).value(id.to_string());
    (0..55).map(|i| voice(3 + i, format!("女声 {}", i + 1))).chain((0..45).map(|i| voice(58 + i, format!("男声 {}", i + 1)))).collect()
}
fn en_voices() -> Vec<SelectItem> {
    EN_VOICES.iter().enumerate().map(|(i, name)| SelectItem::new(*name).value(i.to_string())).collect()
}

/// What's being played, to try a voice.
#[derive(Clone, Copy, PartialEq)]
enum Sample {
    Zh,
    En,
    Word,
}

pub struct Settings {
    section: Section,
    settings: Option<Value>,
    error: Option<String>,
    portrait: Portrait,
    clock: FpsClock,
    scroll: ScrollHandle,
    sprinkles: Sprinkles,
    platform: Value,
    can_listen: bool,
    can_speak: bool,
    speaker: Speaker,
    /// The explanations that are unfolded.
    open: HashSet<&'static str>,

    voice_zh: Entity<SelectState>,
    voice_en: Entity<SelectState>,
    word_voice: Entity<SelectState>,
    word_level: Entity<SelectState>,
    pitch: Entity<Slider>,
    speed: Entity<Slider>,
    sensitivity: Entity<Slider>,
    size: Entity<Slider>,

    wake: Value,
    /// The microphone, if it's a Bluetooth headset.
    bluetooth: Option<String>,
    /// How far the wake word's download is.
    progress: Option<f64>,
    problem: Option<String>,

    city: Entity<TextField>,
    found: Option<Vec<Value>>,
    searching: bool,
    city_error: Option<String>,
    weather: Value,

    words_ready: Option<bool>,
    /// The shortcut is really ours (another app may have it).
    shortcut_ok: bool,

    autostart: Option<bool>,
    update: Value,
    checking: bool,
    storage: Entity<Storage>,
}

impl Settings {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let slider = |id, label, range, format, key: &'static str, cx: &mut Context<Self>| {
            let slider = cx.new(|_| Slider::new(id, label, 1., range, format));
            cx.subscribe(&slider, move |s, _, e: &Slid, cx| {
                // The nearest step, without the crumbs.
                let v = (e.0 as f64 * 100.).round() / 100.;
                s.save(if key == "wake_sensitivity" { json!({ key: v as i64 }) } else { json!({ key: v }) }, cx);
            })
            .detach();
            slider
        };
        let natural = |v: f32| if v <= 1.02 { "natural".to_owned() } else { format!("+{}%", ((v - 1.) * 100.).round()) };
        let eager = |v: f32| ["strict", "careful", "normal", "eager", "very eager"][(v.round() as usize).clamp(1, 5) - 1].to_owned();
        let pitch = slider("cuteness", "Cuteness", (1., 1.6, 0.05), natural, "pitch", cx);
        let speed = slider("speed", "Speed", (0.7, 1.4, 0.05), |v| format!("{v:.2}×"), "speed", cx);
        let sensitivity = slider("sensitivity", "Sensitivity", (1., 5., 1.), eager, "wake_sensitivity", cx);
        let percent = |v: f32| if (v - 1.).abs() < 0.01 { "normal".to_owned() } else { format!("{}%", (v * 100.).round()) };
        let size = slider("size", "Size", (0.7, 1.5, 0.05), percent, "size", cx);

        let city = cx.new(|cx| field("city", "Your city, e.g. Sudbury, Ontario", cx));
        cx.subscribe(&city, |s, _, e: &TextFieldEvent, cx| match e {
            TextFieldEvent::Submit => s.search(cx),
            TextFieldEvent::Change => cx.notify(),
            _ => {}
        })
        .detach();

        let voice_zh = Self::pick(zh_voices(), "voice_zh", cx);
        let voice_en = Self::pick(en_voices(), "voice_en", cx);
        let mut own = vec![SelectItem::new("Mochi's English voice").value("-1")];
        own.extend(en_voices());
        let word_voice = Self::pick(own, "word_voice", cx);
        let word_level = Self::pick(vec![SelectItem::new("Everyday words").value("")], "word_level", cx);

        cx.observe_window_appearance(window, |_, _, cx| crate::cake::follow_system(cx)).detach();
        hear("settings", "wake-state", cx, |s, v, _| s.wake = v.clone());
        hear("settings", "weather-changed", cx, |s, v, _| s.weather = v.clone());
        hear("settings", "update-changed", cx, |s, v, _| s.update = v.clone());
        hear("settings", "setup-progress", cx, |s, v, cx| s.downloaded(v, cx));
        let me = cx.entity().downgrade();
        let settings = invoke("settings_get", json!({}));
        cx.spawn_in(window, async move |_, cx| {
            let v = settings.await;
            let _ = me.update_in(cx, |s, window, cx| {
                match v {
                    Ok(v) => {
                        if let Some(name) = v["place"]["name"].as_str() {
                            let short = name.split(',').next().unwrap_or("").to_owned();
                            s.city.update(cx, |c, cx| c.set_text(&short, window, cx));
                        }
                        s.take(v, cx);
                    }
                    Err(e) => s.error = Some(words(&e)),
                }
                cx.notify();
            });
        })
        .detach();
        ask("platform_info", json!({}), cx, |s, v, _| s.platform = v.unwrap_or_default());
        // For developers: MOCHI_SECTION=Voice opens there.
        let section = std::env::var("MOCHI_SECTION").ok().and_then(|w| SECTIONS.iter().find(|x| x.1 == w).map(|x| x.0)).unwrap_or(Section::Mochi);
        let mut s = Self {
            section,
            settings: None,
            error: None,
            portrait: Portrait::new("away", cx),
            clock: FpsClock::new(),
            scroll: ScrollHandle::new(),
            sprinkles: Sprinkles::default(),
            platform: json!({ "shortcut": "Ctrl+Alt+M", "selection": true, "fullscreen": true }),
            can_listen: false,
            can_speak: false,
            speaker: Speaker::default(),
            open: HashSet::new(),
            voice_zh,
            voice_en,
            word_voice,
            word_level,
            pitch,
            speed,
            sensitivity,
            size,
            wake: Value::Null,
            bluetooth: None,
            progress: None,
            problem: None,
            city,
            found: None,
            searching: false,
            city_error: None,
            weather: Value::Null,
            words_ready: None,
            shortcut_ok: true,
            autostart: None,
            update: Value::Null,
            checking: false,
            storage: cx.new(Storage::new),
        };
        s.go(section, cx);
        s
    }

    /// A picker that saves what's picked as the setting `key`.
    fn pick(items: Vec<SelectItem>, key: &'static str, cx: &mut Context<Self>) -> Entity<SelectState> {
        let state = cx.new(|cx| SelectState::new(items, Some(0), cx));
        cx.subscribe(&state, move |s, state, _: &SelectEvent, cx| {
            let Some(value) = state.read(cx).selected_value().cloned() else { return };
            let value = if key == "word_level" { json!(value.as_ref()) } else { json!(value.parse::<i64>().unwrap_or(0)) };
            s.save(json!({ key: value }), cx);
            // Heard at once, so you can browse by ear.
            match key {
                "voice_zh" => s.play(Sample::Zh, cx),
                "voice_en" => s.play(Sample::En, cx),
                "word_voice" => s.play(Sample::Word, cx),
                _ => {}
            }
        })
        .detach();
        state
    }

    /// Opens a section, and asks for what it shows.
    fn go(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        self.scroll.set_offset(Default::default());
        self.speaker.stop();
        self.problem = None;
        self.found = None;
        ask("voice_status", json!({}), cx, |s, v, _| {
            if let Ok(v) = v {
                (s.can_listen, s.can_speak) = (v["listen"] == true, v["speak"] == true);
            }
        });
        match section {
            Section::Mochi => {}
            Section::Voice => self.ask_wake(cx),
            Section::Weather => ask("weather_status", json!({}), cx, |s, v, _| s.weather = v.unwrap_or_default()),
            Section::Learning => {
                self.check_shortcut(cx);
                ask("words_status", json!({}), cx, |s, v, cx| {
                    let Ok(v) = v else { return };
                    s.words_ready = Some(v["ready"] == true);
                    let mut items = vec![SelectItem::new("Everyday words").value("")];
                    items.extend(v["levels"].as_array().into_iter().flatten().map(|l| SelectItem::new(l[1].as_str().unwrap_or("").to_owned()).value(l[0].as_str().unwrap_or("").to_owned())));
                    s.word_level = Self::pick(items, "word_level", cx);
                    s.show_choices(cx);
                });
            }
            Section::System => {
                ask("autostart_get", json!({}), cx, |s, v, _| s.autostart = v.ok().and_then(|v| v.as_bool()));
                ask("update_status", json!({}), cx, |s, v, _| s.update = v.unwrap_or_default());
                self.storage.update(cx, |s, cx| s.refresh(cx));
            }
        }
        cx.notify();
    }

    fn ask_wake(&mut self, cx: &mut Context<Self>) {
        ask("wake_state", json!({}), cx, |s, v, _| {
            s.wake = v.unwrap_or_default();
            s.bluetooth = s.wake["bluetooth"].as_str().map(Into::into);
        });
    }

    /// The shortcut is (un)registered a moment after the setting is saved.
    fn check_shortcut(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |me, cx| {
            cx.background_executor().timer(Duration::from_millis(400)).await;
            let _ = me.update(cx, |_, cx| ask("check_shortcut_ok", json!({}), cx, |s: &mut Self, v, _| s.shortcut_ok = v.ok().and_then(|v| v.as_bool()).unwrap_or(true)));
        })
        .detach();
    }

    /// These are the settings now.
    fn take(&mut self, v: Value, cx: &mut Context<Self>) {
        self.settings = Some(v);
        self.show_choices(cx);
    }

    fn show_choices(&mut self, cx: &mut Context<Self>) {
        let Some(v) = &self.settings else { return };
        let number = |k: &str| v[k].as_f64().unwrap_or(1.) as f32;
        for (slider, key) in [(&self.pitch, "pitch"), (&self.speed, "speed"), (&self.sensitivity, "wake_sensitivity"), (&self.size, "size")] {
            slider.update(cx, |s, cx| s.show(number(key), cx));
        }
        for (state, key) in [(&self.voice_zh, "voice_zh"), (&self.voice_en, "voice_en"), (&self.word_voice, "word_voice"), (&self.word_level, "word_level")] {
            let value = v[key].as_str().map_or_else(|| v[key].to_string(), Into::into);
            state.update(cx, |s, cx| s.set_selected_value(&value, cx));
        }
    }

    fn save(&mut self, change: Value, cx: &mut Context<Self>) {
        let Some(Value::Object(now)) = &mut self.settings else { return };
        if let Value::Object(change) = change {
            now.extend(change);
        }
        ask("settings_set", json!({ "settings": self.settings }), cx, |s, v, cx| match v {
            Ok(v) => s.take(v, cx),
            Err(e) => s.error = Some(e),
        });
        cx.notify();
    }

    /// Plays a voice exactly as it's picked, even before it's saved.
    fn play(&mut self, what: Sample, cx: &mut Context<Self>) {
        let Some(mut v) = self.settings.clone() else { return };
        self.error = None;
        v["language"] = json!(if what == Sample::Zh { "zh" } else { "en" });
        let text = match what {
            Sample::Zh => "你好呀！今天也要好好休息，记得多喝水哦。",
            Sample::En => "Hi there! Don't forget to drink some water and take a little break.",
            // The way Learn English will read it.
            Sample::Word => {
                (v["pitch"], v["speed"]) = (json!(1), json!(1));
                if v["word_voice"].as_i64().unwrap_or(-1) >= 0 {
                    v["voice_en"] = v["word_voice"].clone();
                }
                "serendipity"
            }
        };
        let me = cx.weak_entity();
        self.speaker.say(text, Some(v), cx, move |wrong, cx| {
            let _ = me.update(cx, |s, cx| {
                s.error = wrong;
                cx.notify();
            });
        });
        cx.notify();
    }

    fn play_or_stop(&mut self, what: Sample, cx: &mut Context<Self>) {
        if self.speaker.speaking() {
            self.speaker.stop();
            cx.notify();
        } else {
            self.play(what, cx);
        }
    }

    /// News of a download: the wake word's, or any part's.
    fn downloaded(&mut self, v: &Value, cx: &mut Context<Self>) {
        match v["kind"].as_str() {
            Some("downloading" | "preparing") => self.progress = Some(v["done"].as_f64().unwrap_or(0.) / v["total"].as_f64().unwrap_or(0.).max(1.)),
            kind => {
                self.progress = None;
                let finished = kind == Some("finished");
                if kind == Some("failed") {
                    self.problem = v["message"].as_str().map(Into::into);
                }
                ask("wake_state", json!({}), cx, move |s: &mut Self, v, cx| {
                    s.wake = v.unwrap_or_default();
                    // Downloaded to turn it on: turn it on.
                    if finished && s.section == Section::Voice && s.wake["ready"] == true {
                        s.save(json!({ "wake_word": true }), cx);
                    }
                });
            }
        }
    }

    fn search(&mut self, cx: &mut Context<Self>) {
        let name = self.city.read(cx).text().trim().to_owned();
        if name.is_empty() || self.searching {
            return;
        }
        self.city_error = None;
        self.searching = true;
        ask("weather_find_place", json!({ "name": name }), cx, |s, v, _| {
            s.searching = false;
            match v {
                Ok(v) => s.found = Some(v.as_array().cloned().unwrap_or_default()),
                Err(e) => s.city_error = Some(e),
            }
        });
        cx.notify();
    }

    fn check_now(&mut self, cx: &mut Context<Self>) {
        self.checking = true;
        ask("update_check", json!({}), cx, |s, v, _| {
            s.checking = false;
            if let Ok(v) = v {
                s.update = v;
            }
        });
        cx.notify();
    }

    fn on(&self, key: &str) -> bool {
        self.settings.as_ref().is_some_and(|s| s[key] == true)
    }

    fn is(&self, key: &str) -> String {
        self.settings.as_ref().and_then(|s| s[key].as_str()).unwrap_or("").to_owned()
    }

    /// A switch for the setting `key`.
    fn toggle(&self, key: &'static str, label: impl Into<SharedString>, note: impl Into<SharedString>, cx: &mut Context<Self>) -> Stateful<Div> {
        self.toggle_if(key, label, note, true, self.on(key), cx)
    }

    fn toggle_if(&self, key: &'static str, label: impl Into<SharedString>, note: impl Into<SharedString>, can: bool, on: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let me = cx.entity();
        toggle_row(key, on, label, Some(note.into()), !can, key == "cottage", cx, move |on, _, cx| {
            me.update(cx, |s, cx| {
                s.save(json!({ key: on }), cx);
                if key == "check_shortcut" {
                    s.check_shortcut(cx);
                }
            })
        })
    }

    /// A setting with a few choices (value, name, what it does).
    fn choice(&self, key: &'static str, label: &'static str, items: &[(&'static str, &'static str, &'static str)], cx: &mut Context<Self>) -> Div {
        let value = self.is(key);
        let hint = items.iter().find(|i| i.0 == value).map_or("", |i| i.2);
        let items: Vec<(SharedString, SharedString)> = items.iter().map(|i| (i.0.into(), i.1.into())).collect();
        let me = cx.entity();
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(4.))
            .py(px(8.))
            .child(row_label(label))
            .child(tabs(label, label, &items, &value, cx, move |v, _, cx| {
                let v = v.to_owned();
                me.update(cx, |s, cx| s.save(json!({ key: v }), cx));
            }))
            .when(!hint.is_empty(), |s| s.child(note(hint, cx)))
    }

    /// A name, a picker, and a button that plays it.
    fn voice_row(&self, name: &'static str, label: &'static str, id: &'static str, state: &Entity<SelectState>, play: Option<Sample>, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(4.))
            .py(px(6.))
            .child(row_label(name).w(px(84.)).flex_none())
            .child(picker(id, label, state, cx))
            .when_some(play, |s, what| {
                let id = match what {
                    Sample::Zh => "play-zh",
                    Sample::En => "play-en",
                    Sample::Word => "play-word",
                };
                let playing = self.speaker.speaking();
                s.child(button(id, Tone::Sponge, true, if playing { "Stop" } else { "Play" }, cx).on_click(cx.listener(move |s, _, _, cx| s.play_or_stop(what, cx))))
            })
    }

    /// The long explanation, folded away until you want it.
    fn how(&self, title: &'static str, text: impl Into<SharedString>, cx: &mut Context<Self>) -> Div {
        let open = self.open.contains(title);
        div()
            .px(px(4.))
            .pt(px(6.))
            .pb(px(4.))
            .text_size(px(12.5))
            .line_height(px(18.7))
            .child(
                div().flex().child(
                    div()
                        .id(title)
                        .role(Role::Button)
                        .aria_label(title)
                        .aria_expanded(open)
                        .tab_index(0)
                        .focus_visible(|s| s.text_color(colours(cx).cherry))
                        .cursor_pointer()
                        .font_weight(FontWeight::MEDIUM)
                        .child(format!("{} {title}", if open { "▾" } else { "▸" }))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if !s.open.remove(title) {
                                s.open.insert(title);
                            }
                            cx.notify();
                        })),
                ),
            )
            .when(open, |s| s.child(div().mt(px(5.)).max_w(px(420.)).text_color(colours(cx).muted).child(text.into())))
    }

    fn mochi(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let looks = boxed(cx)
            .child(self.size.clone())
            .child(self.choice(
                "playful",
                "Energy",
                &[("calm", "Calm", "Mostly sits, reads and naps."), ("normal", "Normal", "A stroll and a little show now and then."), ("lively", "Lively", "Zoomies, hide and seek, and plenty of showing off.")],
                cx,
            ))
            .child(self.choice("flavour", "Flavour", &[("auto", "Match system", ""), ("strawberry", "Strawberry", ""), ("chocolate", "Chocolate", "")], cx));
        let garden = self.on("garden");
        let desktop = boxed(cx)
            .child(self.toggle("garden", "Garden", "What Mochi plants grows along the bottom of the screen", cx))
            .child(self.toggle_if("cottage", "Cottage", "Mochi's home at the garden's left end", garden, garden && self.on("cottage"), cx))
            .child(self.toggle("adventure_mode", "Show trips", "Walk along with Mochi instead of leaving a signpost. Uses a little more CPU", cx))
            .when(self.platform["fullscreen"] != false, |s| s.child(self.toggle("hide_fullscreen", "Hide for games and videos", "Mochi steps aside while something fills the screen", cx)))
            .child(self.toggle("roam", "Visit other screens", "Mochi strolls between your screens. Off, it stays on the one you put it on", cx))
            .child(self.toggle("tips", "Tips", "Once a day at most, something you haven't tried yet", cx));
        vec![group(None, looks).into_any_element(), group(Some("On your desktop"), desktop).into_any_element()]
    }

    fn voice(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let language = self.is("language");
        let mut talk = boxed(cx).child(self.choice(
            "language",
            "Language",
            &[("auto", "Auto", "Follows whichever language you use."), ("zh", "中文", "只听中文，也只说中文。"), ("en", "English", "Listens for English only, and replies in English.")],
            cx,
        ));
        if self.can_speak {
            if language != "en" {
                talk = talk.child(self.voice_row("中文", "中文 voice", "voice-zh", &self.voice_zh, Some(Sample::Zh), cx));
            }
            if language != "zh" {
                talk = talk.child(self.voice_row("English", "English voice", "voice-en", &self.voice_en, Some(Sample::En), cx));
            }
            talk = talk.child(self.pitch.clone()).child(self.speed.clone());
        } else {
            let get = button("get-voice", Tone::Cherry, true, "Get it", cx).on_click(|_, _, _| drop(invoke("open_setup", json!({}))));
            talk = talk.child(need_row(note("Mochi's voice isn't downloaded yet.", cx), get));
        }
        vec![group(None, talk).into_any_element(), self.wake(cx).into_any_element()]
    }

    /// "Hi Mochi": the opt-in wake word.
    fn wake(&self, cx: &mut Context<Self>) -> Div {
        let w = &self.wake;
        let status: SharedString = if w["on"] != true {
            "Keeps the microphone on, and listens for that phrase only".into()
        } else if let Some(e) = w["error"].as_str() {
            e.to_owned().into()
        } else if w["paused"] == true {
            "Paused from Mochi's menu.".into()
        } else {
            let others: Vec<&str> = w["waiting_for"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            if !others.is_empty() {
                format!("Waiting while {} {} the microphone.", others.join(", "), if others.len() == 1 { "uses" } else { "use" }).into()
            } else if w["listening"] == true {
                "Listening for “Hi Mochi”.".into()
            } else {
                "Not listening right now (Mochi is talking or listening, or a fullscreen app is up).".into()
            }
        };
        let ready = w["ready"] == true;
        let mut b = boxed(cx).child(self.toggle_if("wake_word", "Wake Mochi by saying “Hi Mochi”", status, self.can_listen && ready, self.on("wake_word"), cx));
        if self.can_listen && w.is_object() && !ready {
            let label = self.progress.map_or("Download".to_owned(), |p| format!("{}%", (p * 100.).round()));
            let busy = self.progress.is_some();
            let get = button("get-wake", Tone::Cherry, true, label, cx).when(busy, |s| s.opacity(0.5)).when(!busy, |s| {
                s.on_click(cx.listener(|s, _, _, cx| {
                    (s.problem, s.progress) = (None, Some(0.));
                    drop(invoke("setup_start", json!({ "parts": ["wake"] })));
                    cx.notify();
                }))
            });
            b = b.child(need_row(note("Needs a small extra download (33 MB).", cx), get));
        }
        if let Some(p) = &self.problem {
            b = b.child(trouble(p.clone(), cx).m(px(4.)));
        }
        if let Some(name) = &self.bluetooth {
            b = b.child(
                trouble(format!("Your microphone is a Bluetooth headset ({name}). While “Hi Mochi” listens, music and videos will sound like a phone call. Use a built-in or wired microphone instead, or keep this off."), cx)
                    .mx(px(4.))
                    .my(px(6.)),
            );
        }
        if self.on("wake_word") {
            b = b.child(self.sensitivity.clone());
        }
        let os = os_name().replacen("your", "Your", 1);
        b = b.child(self.how(
            "How this works",
            format!("Say “Hi Mochi”, “Hey Mochi” or “你好 Mochi” and the chat opens, listening. A tiny model on your computer does this: nothing is recorded, saved or sent. {os} shows its microphone light while it's on. It steps aside while another app uses the microphone, while Mochi talks and while a fullscreen app is up. If Mochi misses you, raise the sensitivity; if it wakes by mistake, lower it."),
            cx,
        ));
        group(Some("Hi Mochi"), b)
    }

    /// Opt-in weather: the only thing Mochi goes online for.
    fn weather(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let c = *colours(cx);
        let mut b = boxed(cx).child(self.toggle("weather", "Dress for the weather", "Asks open-meteo.com about once an hour, sending only your city", cx));
        if self.on("weather") {
            let can = !self.searching && !self.city.read(cx).text().trim().is_empty();
            let find = button("find", Tone::Sponge, false, if self.searching { "Finding…" } else { "Find" }, cx).when(!can, |s| s.opacity(0.5)).on_click(cx.listener(|s, _, _, cx| s.search(cx)));
            b = b.child(div().flex().items_center().gap(px(10.)).px(px(4.)).py(px(8.)).child(field_box(&self.city, 37., cx)).child(find));
            match &self.found {
                Some(found) if found.is_empty() => b = b.child(note("No city by that name. Try adding the region or country.", cx).mt(px(4.))),
                Some(found) => {
                    b = b.children(found.iter().enumerate().map(|(i, p)| {
                        let (place, name) = (p.clone(), p["name"].as_str().unwrap_or("").to_owned());
                        div()
                            .id(("place", i))
                            .role(Role::Button)
                            .aria_label(name.clone())
                            .tab_index(0)
                            .relative()
                            .px(px(10.))
                            .py(px(7.))
                            .rounded(px(9.))
                            .cursor_pointer()
                            .hover(|s| s.bg(c.sweet).text_color(c.on_sweet))
                            .focus_visible(|s| s.bg(c.sweet).text_color(c.on_sweet))
                            .child(name.clone())
                            .on_click(cx.listener(move |s, _, window, cx| {
                                let short = name.split(',').next().unwrap_or("").to_owned();
                                s.city.update(cx, |c, cx| c.set_text(&short, window, cx));
                                s.found = None;
                                s.save(json!({ "place": place }), cx);
                            }))
                    }));
                }
                None => {
                    if let Some(name) = self.settings.as_ref().and_then(|s| s["place"]["name"].as_str()) {
                        let wearing = match self.weather["outfit"].as_str() {
                            Some("rain") => "a rain hat",
                            Some("snow") => "a snow hat and scarf",
                            Some("cold") => "a beanie and scarf",
                            Some("hot") => "sunglasses",
                            Some("sunny") => "nothing special (it's sunny)",
                            _ => "nothing special",
                        };
                        let now = self.weather["error"].as_str().map_or_else(|| format!("Mochi is wearing {wearing}."), Into::into);
                        b = b.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .mx(px(4.))
                                .my(px(6.))
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(name.to_owned()))
                                .children(self.weather["summary"].as_str().map(|s| div().child(s.to_owned())))
                                .child(note(now, cx)),
                        );
                    }
                }
            }
        }
        if let Some(e) = &self.city_error {
            b = b.child(trouble(e.clone(), cx).m(px(4.)));
        }
        let outfits = PREVIEWS.map(|(id, label)| {
            button(id, Tone::Sponge, true, label, cx).on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                s.sprinkles.shake(e.position(), 8, cx);
                drop(invoke("weather_preview", json!({ "outfit": id })));
                cx.notify();
            }))
        });
        let outfits = boxed(cx).child(div().flex().flex_wrap().gap(px(10.)).px(px(4.)).py(px(6.)).children(outfits));
        vec![group(None, b).into_any_element(), group(Some("Try an outfit"), outfits).into_any_element()]
    }

    /// How often Mochi asks a word, and from which list.
    fn learning(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut all = vec![];
        if self.words_ready == Some(false) {
            let c = colours(cx);
            let get = button("get-dict", Tone::Cherry, true, "Get it", cx).on_click(|_, _, _| drop(invoke("open_learn", json!({ "word": null }))));
            let row = need_row(note("Quizzes and look-ups need the dictionary.", cx).text_color(c.on_frost), get).px(px(14.)).pt(px(10.)).pb(px(14.));
            all.push(div().relative().mb(px(20.)).child(Skin::piped('m', c.frost).layer()).child(row).into_any_element());
        }
        let quizzes = boxed(cx)
            .child(self.choice(
                "quiz_pops",
                "Ask me a word",
                &[
                    ("off", "Never", "Only when you practise."),
                    ("sometimes", "Now and then", "About every hour and a half, never while you type or focus."),
                    ("often", "Often", "About every half hour, never while you type or focus."),
                ],
                cx,
            ))
            .child(self.voice_row("New words", "New words from", "level", &self.word_level, None, cx));
        all.push(group(Some("Pop quizzes"), quizzes).into_any_element());
        let look_up = boxed(cx)
            .child(self.choice(
                "meanings",
                "Meanings",
                &[
                    ("both", "Both", "Chinese meanings, then English definitions."),
                    ("zh", "中文", "Chinese meanings, with English examples."),
                    ("en", "English", "English definitions, and Chinese only when there are none."),
                ],
                cx,
            ))
            .when(self.can_speak, |s| s.child(self.voice_row("Read by", "Voice for words", "wordvoice", &self.word_voice, Some(Sample::Word), cx)));
        all.push(group(Some("Looking up a word"), look_up).into_any_element());
        if self.platform["selection"] != false {
            let shortcut = self.platform["shortcut"].as_str().unwrap_or("").to_owned();
            let b = boxed(cx)
                .child(self.toggle("check_shortcut", format!("{shortcut} helps with selected text"), "Checks English you wrote, translates what you read, explains one word", cx))
                .when(self.on("check_shortcut") && !self.shortcut_ok, |s| {
                    s.child(trouble(format!("Another app is using {shortcut}, so it won't reach Mochi. “Fix a text” in Mochi's menu still works."), cx).mx(px(4.)).my(px(6.)))
                })
                .child(self.how("What Mochi reads", "Only the text you selected, only when you press the shortcut, and never password boxes. It's handled by Mochi's own AI on this computer.", cx));
            all.push(group(Some("Selected text"), b).into_any_element());
        }
        all
    }

    fn system(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let me = cx.entity();
        let starts = match self.autostart {
            None => "Only in the installed app".to_owned(),
            Some(_) => format!("Mochi is here when {} starts", os_name()),
        };
        let mut b = boxed(cx)
            .child(toggle_row("autostart", self.autostart == Some(true), "Start with the computer", Some(starts.into()), self.autostart.is_none(), false, cx, move |on, _, cx| {
                me.update(cx, |_, cx| ask("autostart_set", json!({ "on": on }), cx, |s: &mut Self, v, _| s.autostart = v.ok().and_then(|v| v.as_bool())));
            }))
            .child(self.toggle("update_check", "Tell me about new versions", "Asks GitHub once a day. Nothing about you is sent", cx));
        let u = &self.update;
        if u.is_object() {
            let current = u["current"].as_str().unwrap_or("");
            let checked = u["checked_at"].as_i64().and_then(|t| chrono::DateTime::from_timestamp(t, 0)).map(|t| t.with_timezone(&chrono::Local).format("%b %-d, %Y, %-I:%M %p"));
            let available = u["available"].as_str();
            let news = if let Some(e) = u["error"].as_str() {
                trouble(e.to_owned(), cx)
            } else {
                note(
                    match (available, checked) {
                        (Some(v), _) => format!("Mochi {v} is ready. It closes for a moment to install; your things stay."),
                        (_, Some(t)) => format!("Mochi {current} is the newest. Checked {t}."),
                        _ => format!("This is Mochi {current}."),
                    },
                    cx,
                )
            };
            let installing = u["installing"] == true;
            let act = if available.is_some() {
                let b = button("update", Tone::Cherry, true, if installing { "Updating…" } else { "Update" }, cx);
                if installing { b.opacity(0.5) } else { b.on_click(|_, _, _| drop(invoke("update_install", json!({})))) }
            } else {
                let b = button("check-update", Tone::Sponge, true, if self.checking { "Checking…" } else { "Check now" }, cx);
                if self.checking || installing { b.opacity(0.5) } else { b.on_click(cx.listener(|s, _, _, cx| s.check_now(cx))) }
            };
            b = b.child(need_row(news, act));
        }
        vec![group(Some("Starting and updating"), b).into_any_element(), self.storage.clone().into_any_element()]
    }

    fn sidebar(&self, narrow: bool, cx: &mut Context<Self>) -> Div {
        let c = *colours(cx);
        let mut side = div().flex_none().flex().flex_col().gap(px(4.)).h_full().w(px(if narrow { 58. } else { 132. })).py(px(if narrow { 14. } else { 18. })).px(px(if narrow { 7. } else { 10. })).bg(c.frost).border_r(px(2.4)).border_color(c.ink);
        for (section, name, picture, _) in SECTIONS {
            let on = section == self.section;
            side = side.child(
                div()
                    .id(name)
                    .role(Role::Tab)
                    .aria_label(name)
                    .aria_selected(on)
                    .tab_index(0)
                    .group(name)
                    .relative()
                    .h(px(40.))
                    .pb(px(3.))
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .rounded(px(10.))
                    .border_2()
                    .border_color(c.frost)
                    .focus_visible(|s| s.border_color(c.cherry))
                    .cursor_pointer()
                    .map(|s| if narrow { s.justify_center() } else { s.px(px(8.)) })
                    .text_color(if on { c.text } else { c.on_frost })
                    .font_weight(FontWeight::MEDIUM)
                    .when(on, |s| s.font_weight(FontWeight::SEMIBOLD).child(Skin::piped('s', c.card).layer()))
                    .child(div().relative().when(!on, |s| s.group_hover(name, |s| s.top(px(-1.5)))).child(icon(picture, 21., cx)))
                    .when(!narrow, |s| s.child(div().relative().child(name)))
                    .on_click(cx.listener(move |s, _, _, cx| s.go(section, cx))),
            );
        }
        side
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.settings.is_none() {
            return base(cx).p(px(20.)).child(self.error.clone().unwrap_or("Loading…".into())).into_any_element();
        }
        let &(section, title, _, pose) = SECTIONS.iter().find(|x| x.0 == self.section).unwrap_or(&SECTIONS[0]);
        let talking = self.speaker.speaking();
        self.portrait.show(format!("{pose}{}", if talking { "/talking" } else { "" }), cx);
        self.clock.set(if self.portrait.art.moving() && window.is_window_active() { 10 } else { 0 }, cx);
        let parts = match section {
            Section::Mochi => self.mochi(cx),
            Section::Voice => self.voice(cx),
            Section::Weather => self.weather(cx),
            Section::Learning => self.learning(cx),
            Section::System => self.system(cx),
        };
        let narrow = window.viewport_size().width <= px(460.);
        let content = div()
            .relative()
            .child(head(title))
            .children(self.error.clone().map(|e| trouble(e, cx).mb(px(8.))))
            .children(parts)
            .child(self.portrait.standing(HEAD));
        base(cx)
            .child(self.sidebar(narrow, cx))
            .child(page(title, &self.scroll, content))
            .children(self.sprinkles.layer(window, cx))
            .into_any_element()
    }
}
