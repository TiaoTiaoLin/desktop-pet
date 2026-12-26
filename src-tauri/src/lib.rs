mod actions;
mod adventure;
mod brain;
mod check;
mod db;
mod desktop;
mod files;
mod fullscreen;
mod focus;
mod garden;
mod greeting;
mod input;
mod jot;
mod llm;
#[cfg(target_os = "macos")]
mod mac_windows;
mod media;
mod mic;
mod mood;
mod notice;
mod numbers;
mod pet;
mod platforms;
mod play;
mod screen;
mod screens;
mod season;
mod settings;
mod setup;
mod storage;
mod tips;
mod todo;
mod toy;
mod update;
mod voice;
mod wake;
mod weather;
mod words;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use brain::{Brain, ChatEvent};
use chrono::{Local, TimeZone};
use db::Db;
use focus::Focus;
use notice::Notice;
use pet::{Cmd, PetHandle, Rect};
use settings::{Settings, SettingsStore};
use voice::Voice;
use weather::Weather;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder};

// ---- the pet window ----

#[tauri::command]
fn pointer_down(pet: State<PetHandle>) {
    let _ = pet.tx.send(Cmd::PointerDown);
}

// ---- toys and music ----

/// Brings out a toy ("ball" or "strawberry"), or puts it away if it's already out.
#[tauri::command]
fn toy_toggle(pet: State<PetHandle>, kind: toy::ToyKind) {
    let _ = pet.tx.send(Cmd::Toy(kind));
}

#[tauri::command]
fn toy_away(pet: State<PetHandle>) {
    let _ = pet.tx.send(Cmd::ToyAway);
}

#[tauri::command]
fn toy_pointer_down(pet: State<PetHandle>) {
    let _ = pet.tx.send(Cmd::ToyPointerDown);
}

#[tauri::command]
fn play_start(pet: State<PetHandle>) {
    let _ = pet.tx.send(Cmd::PlayStart);
}

#[tauri::command]
fn play_stop(pet: State<PetHandle>) {
    let _ = pet.tx.send(Cmd::PlayStop);
}

#[tauri::command]
fn media_now(media: State<media::Media>) -> Option<media::NowPlaying> {
    media.now()
}

/// "play_pause", "next" or "previous" for whatever is playing.
#[tauri::command]
async fn media_control(action: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || media::control(&action)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn pointer_up(pet: State<PetHandle>) {
    let _ = pet.tx.send(Cmd::PointerUp);
}

/// Whether Mochi's windows have started listening for events.
static LISTENING: AtomicBool = AtomicBool::new(false);

#[tauri::command]
fn pet_ready(pet: State<PetHandle>) {
    LISTENING.store(true, Ordering::Relaxed);
    let _ = pet.tx.send(Cmd::Resync);
}

/// The webview reports where the pet and panel are drawn, so clicks elsewhere pass through.
#[tauri::command]
fn set_hit_regions(app: AppHandle, hits: State<pet::HitRegions>, regions: Vec<Rect>) {
    #[cfg(target_os = "linux")]
    if let Some(w) = app.get_webview_window("main") {
        let rects: Vec<_> = regions.iter().map(|r| (r.x, r.y, r.w, r.h)).collect();
        desktop::linux::set_input_region(&w, &rects);
    }
    let _ = &app;
    if let Ok(mut r) = hits.0.lock() {
        *r = regions;
    }
}

/// Opens or closes the panel above the pet (chat and/or notices).
#[tauri::command]
fn set_panel(pet: State<PetHandle>, open: bool, focus: bool) {
    let _ = pet.tx.send(Cmd::Expand { open, focus });
}

/// Shows or hides the hover bar of icons above the pet.
#[tauri::command]
fn set_bar(pet: State<PetHandle>, show: bool) {
    let _ = pet.tx.send(Cmd::Bar(show));
}

fn forget_conversation(app: &AppHandle) {
    app.state::<Brain>().forget_conversation();
    let _ = app.emit("memories-changed", ());
}

// ---- chat ----

/// The chat panel's broom: forgets the conversation (not the memories).
#[tauri::command]
fn chat_forget(app: AppHandle) {
    forget_conversation(&app);
}

/// Starts loading the model, so it is ready by the time you finish typing.
#[tauri::command]
fn warm_up(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let _ = app.state::<Brain>().llm.ensure_ready(&app).await;
    });
}

#[tauri::command]
async fn chat_send(
    app: AppHandle,
    text: String,
    attach_look: bool,
    spoken: bool,
    on_event: Channel<ChatEvent>,
) -> Result<(), String> {
    tips::used(&app, "chat");
    app.state::<Brain>().chat(&app, text, attach_look, spoken, &on_event).await;
    Ok(())
}

/// Captures the window you were using (or the whole screen) and reads it.
/// Only ever runs when you press the Look button.
#[tauri::command]
async fn look(app: AppHandle, scope: screen::Scope) -> Result<screen::LookInfo, String> {
    tips::used(&app, "screen");
    let own = app.state::<PetHandle>().own_hwnd;
    let look = tauri::async_runtime::spawn_blocking(move || screen::look(own, scope))
        .await
        .map_err(|e| e.to_string())??;
    Ok(app.state::<Brain>().set_look(look))
}

#[tauri::command]
fn discard_look(brain: State<Brain>) {
    brain.discard_look();
}

#[tauri::command]
fn vision_available(app: AppHandle) -> bool {
    llm::vision_available(&app)
}

#[tauri::command]
fn brain_status(brain: State<Brain>) -> llm::Status {
    brain.llm.status()
}

// ---- memory ----

#[derive(Serialize)]
struct Memories {
    facts: Vec<db::Fact>,
    /// To-dos with a time, for the native Mac version (parallax/), which shows
    /// them in this window until it has a to-do window of its own.
    reminders: Vec<todo::Todo>,
    messages: i64,
}

#[tauri::command]
fn memories_list(db: State<Arc<Db>>) -> Result<Memories, String> {
    let mut reminders = db.todos_open()?;
    reminders.retain(|t| t.due_at.is_some());
    Ok(Memories { facts: db.facts()?, reminders, messages: db.message_count() })
}

#[tauri::command]
fn fact_add(app: AppHandle, db: State<Arc<Db>>, text: String) -> Result<(), String> {
    db.add_fact(&text)?;
    let _ = app.emit("memories-changed", ());
    Ok(())
}

#[tauri::command]
fn fact_delete(app: AppHandle, db: State<Arc<Db>>, id: i64) -> Result<(), String> {
    db.delete_fact(id)?;
    let _ = app.emit("memories-changed", ());
    Ok(())
}

#[tauri::command]
fn reminder_cancel(app: AppHandle, db: State<Arc<Db>>, id: i64) -> Result<(), String> {
    todo_delete(app, db, id)
}

#[tauri::command]
fn forget_everything(app: AppHandle, brain: State<Brain>) {
    brain.forget_everything();
    let _ = app.emit("memories-changed", ());
}

#[tauri::command]
fn open_memories(app: AppHandle) {
    show_memories_window(&app);
}

// ---- to-do list ----

/// Tells the windows that show to-dos to read them again.
pub(crate) fn todos_changed(app: &AppHandle) {
    let _ = app.emit("todos-changed", ());
    let _ = app.emit("memories-changed", ());
}

#[derive(Serialize)]
struct Todos {
    open: Vec<todo::Todo>,
    done: Vec<todo::Todo>,
}

#[tauri::command]
fn todos_list(db: State<Arc<Db>>) -> Result<Todos, String> {
    Ok(Todos { open: db.todos_open()?, done: db.todos_done()? })
}

#[tauri::command]
fn todo_add(app: AppHandle, db: State<Arc<Db>>, text: String, due_at: Option<i64>) -> Result<(), String> {
    db.todo_add(&text, due_at)?;
    tips::used(&app, "todo");
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
fn todo_edit(app: AppHandle, db: State<Arc<Db>>, id: i64, text: String, due_at: Option<i64>) -> Result<(), String> {
    db.todo_edit(id, &text, due_at)?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
fn todo_tick(app: AppHandle, id: i64, done: bool) -> Result<(), String> {
    tick(&app, id, done)
}

/// Ticks a to-do (a little hop from Mochi) or puts it back.
fn tick(app: &AppHandle, id: i64, done: bool) -> Result<(), String> {
    if app.state::<Arc<Db>>().todo_tick(id, done, db::now())? && done {
        if let Ok(mut m) = app.state::<Brain>().mood.lock() {
            m.cheer(2.0);
        }
        send(app, Cmd::Act(pet::Anim::Happy));
    }
    todos_changed(app);
    Ok(())
}

#[tauri::command]
fn todo_delete(app: AppHandle, db: State<Arc<Db>>, id: i64) -> Result<(), String> {
    db.todo_delete(id)?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
fn todos_clear_done(app: AppHandle, db: State<Arc<Db>>) -> Result<(), String> {
    db.todos_clear_done()?;
    todos_changed(&app);
    Ok(())
}

#[tauri::command]
fn open_todo(app: AppHandle) {
    show_todo_window(&app);
}

// ---- adventures ----

#[tauri::command]
fn open_journal(app: AppHandle) {
    show_journal_window(&app);
}

#[tauri::command]
fn adventure_view(adventure: State<adventure::Adventure>) -> adventure::View {
    adventure.view()
}

/// Sends Mochi on a short walk (not during a focus session: it's already out).
#[tauri::command]
fn adventure_explore(app: AppHandle) -> Result<(), String> {
    let adventure = app.state::<adventure::Adventure>();
    if adventure.trip().is_some() {
        return Err("Mochi is already out exploring".into());
    }
    adventure.start(&app, adventure::TripKind::Explore, adventure::EXPLORE_MINUTES);
    Ok(())
}

/// Calls Mochi home early from a walk; it keeps what it found so far.
#[tauri::command]
fn adventure_recall(app: AppHandle) {
    app.state::<adventure::Adventure>().finish(&app, adventure::TripKind::Explore);
}

/// Mochi cooks a recipe from the pantry and extra treasures.
#[tauri::command]
fn adventure_cook(app: AppHandle, recipe: adventure::Recipe) -> Result<(), String> {
    app.state::<adventure::Adventure>().cook(&app, recipe)
}

/// Polishes gear with spare treasures.
#[tauri::command]
fn adventure_polish(app: AppHandle, id: String) -> Result<(), String> {
    app.state::<adventure::Adventure>().polish(&app, &id)
}

/// Makes a wish at the wishing well for the next trip, or takes it back with None.
#[tauri::command]
fn adventure_wish(app: AppHandle, wish: Option<adventure::Wish>) -> Result<(), String> {
    app.state::<adventure::Adventure>().wish(&app, wish)
}

/// Pulls up a plant from the garden (from the journal).
#[tauri::command]
fn garden_pull_up(app: AppHandle, id: i64) {
    send(&app, Cmd::PullUp(id));
}

/// Has Mochi plant this kind of seed next.
#[tauri::command]
fn garden_plant_next(app: AppHandle, kind: garden::Kind) {
    send(&app, Cmd::PlantNext(kind));
}

/// Trades extra treasures with Shelby the traveling snail.
#[tauri::command]
fn adventure_buy(app: AppHandle, id: String) -> Result<(), String> {
    app.state::<adventure::Adventure>().buy(&app, &id)
}

#[tauri::command]
fn adventure_delete_story(app: AppHandle, at: i64) -> Result<(), String> {
    app.state::<adventure::Adventure>().delete_story(&app, at)
}

#[tauri::command]
fn adventure_undo_delete(app: AppHandle) -> Result<(), String> {
    app.state::<adventure::Adventure>().undo_delete(&app)
}

#[tauri::command]
fn traveller_give(app: AppHandle, id: String) -> Result<(), String> {
    app.state::<adventure::Adventure>().give_traveller(&app, &id)
}

#[tauri::command]
fn home_make(app: AppHandle, id: String) -> Result<(), String> {
    app.state::<adventure::Adventure>().make_furniture(&app, &id)
}

#[tauri::command]
fn home_place(app: AppHandle, spot: adventure::Spot, id: Option<String>) -> Result<(), String> {
    app.state::<adventure::Adventure>().place_furniture(&app, spot, id.as_deref())
}

#[tauri::command]
fn home_look(app: AppHandle) -> adventure::HomeLook {
    app.state::<adventure::Adventure>().home_look()
}

#[tauri::command]
fn adventure_equip(app: AppHandle, slot: adventure::Slot, id: Option<String>) -> Result<(), String> {
    app.state::<adventure::Adventure>().equip(&app, slot, id)
}

// ---- settings ----

#[tauri::command]
fn settings_get(settings: State<SettingsStore>) -> Settings {
    settings.get()
}

#[tauri::command]
fn settings_set(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    let saved = app.state::<SettingsStore>().set(&app.state::<Arc<Db>>(), settings)?;
    let _ = app.emit("settings-changed", &saved);
    app.state::<Weather>().refresh_now();
    send(&app, Cmd::AdventureMode(saved.adventure_mode));
    send(&app, Cmd::Size(saved.size));
    send(&app, Cmd::Playful(saved.playful));
    send(
        &app,
        Cmd::Desktop {
            garden: saved.garden,
            cottage: saved.cottage,
            garden_side: saved.garden_side,
            garden_compact: saved.garden_compact,
            hide_fullscreen: saved.hide_fullscreen,
            roam: saved.roam,
        },
    );
    app.state::<wake::Wake>().configure(&app, saved.wake_word, saved.wake_sensitivity);
    check::apply_settings(&app);
    Ok(saved)
}

// ---- Mochi's menu ----

#[derive(Serialize)]
struct PetStatus {
    happiness: f64,
    energy: f64,
    /// Slices of cake baked by focus sessions, still to share.
    slices: u32,
}

/// How Mochi is, for its menu.
#[tauri::command]
fn pet_status(brain: State<Brain>, db: State<Arc<Db>>) -> PetStatus {
    let mood = brain.mood.lock().map(|m| *m).unwrap_or_default();
    PetStatus { happiness: mood.happiness, energy: mood.energy, slices: focus::slices(&db) }
}

/// Gives Mochi a slice of cake you baked.
#[tauri::command]
fn eat_slice(pet: State<PetHandle>) {
    let _ = pet.tx.send(Cmd::Slice);
}

// ---- "Check this" ----

/// Checks the English on the clipboard (the hover bar's "Check copied text").
#[tauri::command]
fn check_copied(app: AppHandle) {
    check::start(&app, check::From::Clipboard);
}

/// Copies text from the check bubble for you to paste.
#[tauri::command]
fn check_copy(text: String) -> Result<(), String> {
    check::copy(&text)
}

/// Whether Ctrl+Alt+M is working (it's off, or another app has it, if not).
#[tauri::command]
fn check_shortcut_ok() -> bool {
    check::shortcut_ok()
}

// ---- "Hi Mochi" (opt-in wake word) ----

#[tauri::command]
fn wake_state(app: AppHandle) -> wake::WakeState {
    app.state::<wake::Wake>().state(&app)
}

/// Pauses or resumes listening for the wake word (from the hover bar).
#[tauri::command]
fn wake_pause(app: AppHandle, paused: bool) {
    app.state::<wake::Wake>().pause(&app, paused);
}

/// The page tells us while Mochi's voice plays, so it never wakes itself.
#[tauri::command]
fn wake_speaking(wake: State<wake::Wake>, speaking: bool) {
    wake.speaking(speaking);
}

// ---- weather (opt-in, the only thing that goes online) ----

#[tauri::command]
fn weather_status(app: AppHandle) -> weather::WeatherStatus {
    app.state::<Weather>().status(&app)
}

#[tauri::command]
fn weather_outfit(app: AppHandle) -> Option<weather::Outfit> {
    app.state::<Weather>().outfit(&app)
}

/// Shows a kind of weather's outfit and moments for a minute.
#[tauri::command]
fn weather_preview(app: AppHandle, outfit: weather::Outfit) {
    app.state::<Weather>().preview(&app, outfit);
}

#[tauri::command]
async fn weather_find_place(app: AppHandle, name: String) -> Result<Vec<settings::Place>, String> {
    let chinese = app.state::<SettingsStore>().get().language == settings::Language::Zh;
    weather::find_place(&name, chinese).await
}

#[tauri::command]
fn open_settings(app: AppHandle) {
    show_settings_window(&app);
}

// ---- voice ----

#[tauri::command]
fn voice_status(app: AppHandle) -> voice::VoiceStatus {
    app.state::<Voice>().status(&app)
}

/// Listens until you pause, then returns what you said ("" if nothing).
/// `language` overrides the chat language (English for speaking practice).
#[tauri::command]
async fn voice_listen(
    app: AppHandle,
    id: u64,
    language: Option<settings::Language>,
    on_event: Channel<voice::ListenEvent>,
) -> Result<String, String> {
    let _ = app.state::<PetHandle>().tx.send(Cmd::Attention);
    tips::used(&app, "voice");
    let language = language.unwrap_or_else(|| app.state::<SettingsStore>().get().language);
    tauri::async_runtime::spawn_blocking(move || app.state::<Voice>().listen(&app, id, language, &on_event))
        .await
        .map_err(|e| e.to_string())?
}

/// Stops listening early; `cancel` discards what was recorded.
#[tauri::command]
fn voice_stop(voice: State<Voice>, id: u64, cancel: bool) {
    voice.stop_listening(id, cancel);
}

/// Reads text aloud, sending each sentence's audio as soon as it is ready.
/// `settings` previews a voice that isn't saved yet.
#[tauri::command]
async fn voice_speak(
    app: AppHandle,
    id: u64,
    text: String,
    settings: Option<Settings>,
    on_audio: Channel<String>,
) -> Result<(), String> {
    let settings = settings.unwrap_or_else(|| app.state::<SettingsStore>().get());
    tauri::async_runtime::spawn_blocking(move || app.state::<Voice>().speak(&app, id, &text, &settings, &on_audio))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn voice_hush(voice: State<Voice>, id: u64) {
    voice.hush(id);
}

// ---- focus and notices ----

#[tauri::command]
fn focus_start(app: AppHandle, minutes: u32) {
    app.state::<Focus>().start(&app, minutes.clamp(1, 180));
}

#[tauri::command]
fn focus_stop(app: AppHandle) {
    app.state::<Focus>().stop(&app);
}

#[tauri::command]
fn focus_state(focus: State<Focus>) -> Option<focus::Session> {
    focus.state()
}

/// This Mochi's version and any update found.
#[tauri::command]
fn update_status(app: AppHandle) -> update::UpdateStatus {
    app.state::<update::Updates>().status(&app)
}

/// Asks GitHub now whether a newer Mochi is out (you pressed "Check now").
#[tauri::command]
async fn update_check(app: AppHandle) -> update::UpdateStatus {
    app.state::<update::Updates>().check(&app).await
}

/// Installs the update found; Mochi closes and comes back as the new version.
#[tauri::command]
fn update_install(app: AppHandle) {
    app.state::<update::Updates>().install(&app);
}

/// A button on a notice was clicked.
/// You used something a tip is about (from the pet window, e.g. pinning the bar).
#[tauri::command]
fn tip_used(app: AppHandle, key: String) {
    tips::used(&app, &key);
}

#[tauri::command]
fn notice_action(app: AppHandle, action: String) -> Result<(), String> {
    let parts: Vec<&str> = action.split(':').collect();
    match parts.as_slice() {
        ["snooze", id] => {
            let id: i64 = id.parse().map_err(|_| "bad reminder id")?;
            app.state::<Arc<Db>>().todo_snooze(id, db::now() + 10 * 60)?;
            todos_changed(&app);
        }
        ["todo", "open"] => show_todo_window(&app),
        ["todo", "done", id] => tick(&app, id.parse().map_err(|_| "bad to-do id")?, true)?,
        ["focus", "start", minutes] => app.state::<Focus>().start(&app, minutes.parse().unwrap_or(25)),
        ["focus", "stop"] => app.state::<Focus>().stop(&app),
        ["play", "start"] => send(&app, Cmd::PlayStart),
        ["journal", "open"] => show_journal_window(&app),
        ["journal", tab] => show_journal_tab(&app, tab),
        ["nudge", "ok"] => app.state::<Focus>().nudge_answer(true),
        ["nudge", "later"] => app.state::<Focus>().nudge_answer(false),
        ["quiz", i] => app.state::<words::Words>().answer_pop(&app, i.parse().unwrap_or(usize::MAX)),
        ["quiz-save", word] => {
            app.state::<Arc<Db>>().word_save(word, "quiz")?;
            let _ = app.emit("words-changed", ());
        }
        ["learn", word] => show_learn_window(&app, Some(word)),
        ["pick-undo", word] => {
            app.state::<Arc<Db>>().word_remove(word)?;
            let _ = app.emit("words-changed", ());
        }
        ["help", "translate"] => check::switch(&app, check::Help::Translate),
        ["help", "check"] => check::switch(&app, check::Help::Check),
        ["word-save", word] => {
            app.state::<Arc<Db>>().word_save(word, "selection")?;
            let _ = app.emit("words-changed", ());
        }
        ["update", "install"] => app.state::<update::Updates>().install(&app),
        ["upgrade", "start"] => chat_upgrade(app.clone()),
        ["tip", "settings"] => show_settings_window(&app),
        ["tip", "learn"] => show_learn_window(&app, None),
        ["tip", "off"] => {
            let mut s = app.state::<SettingsStore>().get();
            s.tips = false;
            settings_set(app.clone(), s)?;
        }
        _ => {}
    }
    Ok(())
}

// ---- background clocks ----

/// Reminds you of to-dos whose time has come, including ones that came due
/// while the app was closed. They stay on the list until you tick them.
fn spawn_reminder_clock(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        // Each reminder is told once, so not before there's a window to show it.
        while !LISTENING.load(Ordering::Relaxed) {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
        loop {
            let db = app.state::<Arc<Db>>();
            let now = db::now();
            for t in db.todos_take_due(now).unwrap_or_default() {
                let mut text = t.text.clone();
                let due_at = t.due_at.unwrap_or(now);
                if now - due_at > 120 {
                    let due = Local.timestamp_opt(due_at, 0).single().map(|t| t.format("%a %H:%M").to_string());
                    text = format!("{text}\n(This was due {}; I was asleep, sorry!)", due.unwrap_or_default());
                }
                notice::show(
                    &app,
                    Notice::new(format!("reminder-{}", t.id), "⏰", text)
                        .button(format!("todo:done:{}", t.id), "Done")
                        .button(format!("snooze:{}", t.id), "In 10 min")
                        .button("dismiss", "Later"),
                );
                todos_changed(&app);
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });
}

/// Saves mood every minute so it survives restarts.
fn spawn_mood_saver(app: AppHandle, mood: mood::SharedMood) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            save_mood(&app, &mood);
        }
    });
}

fn save_mood(app: &AppHandle, mood: &mood::SharedMood) {
    if let Ok(m) = mood.lock() {
        let _ = app.state::<Arc<Db>>().set_state("mood", &m.to_json());
    }
}

// ---- windows and tray ----

fn show_memories_window(app: &AppHandle) {
    show_window(app, "memories", "What Mochi remembers", (440.0, 560.0));
}

fn show_todo_window(app: &AppHandle) {
    show_window(app, "todo", "To-do", (440.0, 560.0));
}

// ---- learning English ----

#[derive(Serialize)]
struct WordsStatus {
    ready: bool,
    /// A download (of any part) is running.
    busy: bool,
    download_bytes: u64,
    /// The local AI can write practice sentences (the Chat part is installed).
    writer: bool,
    /// Mochi can read aloud (the Voice part is installed).
    voice: bool,
    saved: usize,
    due: usize,
    /// The word lists to practise from: (tag, name).
    levels: Vec<(&'static str, &'static str)>,
}

#[tauri::command]
fn words_status(app: AppHandle, db: State<Arc<Db>>) -> WordsStatus {
    WordsStatus {
        ready: words::dict_ready(&app),
        busy: app.state::<setup::Setup>().status(&app).busy,
        download_bytes: setup::part_size(setup::Part::Dict),
        writer: llm::chat_ready(&app),
        voice: voice::voice_ready(&app),
        saved: db.words().len(),
        due: db.words_due(usize::MAX >> 1).len(),
        levels: words::dict::levels().to_vec(),
    }
}

#[derive(Serialize)]
struct WordView {
    entry: words::dict::Entry,
    saved: Option<words::book::Saved>,
    /// Word chunks Mochi knows for it ("meet a deadline").
    chunks: Vec<words::chunks::ChunkView>,
}

#[tauri::command]
fn words_lookup(app: AppHandle, db: State<Arc<Db>>, words: State<words::Words>, word: String) -> Option<WordView> {
    let (entry, forms) = words.with_dict(&app, |c| Some((words::dict::lookup(c, &word)?, words::quiz::forms(c, &word))))??;
    let saved = db.word_get(&entry.word);
    let chunks = forms.map(|f| words::chunks::views(&db, &f)).unwrap_or_default();
    Some(WordView { entry, saved, chunks })
}

#[tauri::command]
fn words_suggest(app: AppHandle, words: State<words::Words>, prefix: String) -> Vec<words::dict::Suggestion> {
    words.with_dict(&app, |c| words::dict::suggest(c, &prefix, 8)).unwrap_or_default()
}

#[derive(Serialize)]
struct BookRow {
    #[serde(flatten)]
    saved: words::book::Saved,
    zh: String,
}

/// Your saved words, newest first, with a short meaning each.
#[tauri::command]
fn words_book(app: AppHandle, db: State<Arc<Db>>, words: State<words::Words>) -> Vec<BookRow> {
    let saved = db.words();
    words
        .with_dict(&app, |c| {
            saved
                .iter()
                .map(|s| {
                    let zh = words::dict::suggest(c, &s.word, 1)
                        .into_iter()
                        .find(|x| x.word.eq_ignore_ascii_case(&s.word))
                        .map(|x| x.zh)
                        .unwrap_or_default();
                    BookRow { saved: s.clone(), zh }
                })
                .collect()
        })
        .unwrap_or_else(|| saved.iter().map(|s| BookRow { saved: s.clone(), zh: String::new() }).collect())
}

#[tauri::command]
fn words_save(app: AppHandle, db: State<Arc<Db>>, word: String) -> Result<bool, String> {
    let added = db.word_save(&word, "lookup")?;
    let _ = app.emit("words-changed", ());
    Ok(added)
}

/// The YouGlish page for a word: real videos of Canadian English speakers
/// saying it. Only a plain English word or phrase makes a link.
fn youglish_url(word: &str) -> Option<String> {
    let w = word.trim();
    let plain = !w.is_empty()
        && w.len() <= 60
        && w.chars().any(|c| c.is_ascii_alphabetic())
        && w.chars().all(|c| c.is_ascii_alphabetic() || " -'".contains(c));
    if !plain {
        return None;
    }
    let path: String = w.split_whitespace().collect::<Vec<_>>().join("%20").replace('\'', "%27");
    Some(format!("https://youglish.com/pronounce/{path}/english/ca"))
}

/// Opens the word on YouGlish in the default browser. You clicked the
/// button for it; only the word goes to the site.
#[tauri::command]
fn words_youglish(word: String) -> Result<(), String> {
    let url = youglish_url(&word).ok_or("Only English words can be looked up on YouGlish.")?;
    desktop::open(url.as_ref())
}

#[tauri::command]
fn words_remove(app: AppHandle, db: State<Arc<Db>>, word: String) -> Result<(), String> {
    db.word_remove(&word)?;
    let _ = app.emit("words-changed", ());
    Ok(())
}

/// A practice round of the chosen kinds (all pick-one kinds if none):
/// due saved words first, then words from `level` if given.
#[tauri::command]
async fn words_round(app: AppHandle, level: Option<String>, count: usize, kinds: Option<Vec<words::quiz::Kind>>) -> Vec<words::quiz::Question> {
    let kinds = kinds.unwrap_or_default();
    app.state::<words::Words>().practice_round(&app, level.as_deref(), count.clamp(1, 30), &kinds).await
}

/// How much real-life practice (speaking drills, writing tasks) there is per scene.
#[tauri::command]
fn words_real_status(db: State<Arc<Db>>) -> words::RealStatus {
    words::real_status(&db)
}

/// You did a speaking drill (`key` its full sentence) or a writing task (`key`
/// the task), well or not: ones that didn't go well come back sooner.
#[tauri::command]
fn words_real_done(db: State<Arc<Db>>, skill: words::Skill, key: String, ok: bool) {
    words::real_done(&db, skill, &key, ok);
}

/// What Mochi's AI wrote for practice and kept (Settings → Storage).
#[tauri::command]
fn words_ai_list(db: State<Arc<Db>>) -> words::ai_written::AiWritten {
    words::ai_written::list(&db)
}

/// Removes one AI-written item; returns what's left.
#[tauri::command]
fn words_ai_remove(db: State<Arc<Db>>, kind: words::ai_written::AiKind, id: i64) -> Result<words::ai_written::AiWritten, String> {
    words::ai_written::remove(&db, kind, id)?;
    Ok(words::ai_written::list(&db))
}

/// Removes everything Mochi's AI wrote for practice.
#[tauri::command]
fn words_ai_clear(db: State<Arc<Db>>) -> Result<words::ai_written::AiWritten, String> {
    words::ai_written::clear(&db)?;
    Ok(words::ai_written::list(&db))
}

/// A round of speaking drills or writing tasks, in one scene or any.
#[tauri::command]
async fn words_real_round(app: AppHandle, skill: words::Skill, scene: Option<String>, count: usize) -> Vec<words::quiz::Question> {
    let scene = scene.filter(|s| !s.is_empty());
    app.state::<words::Words>().real_round(&app, skill, scene.as_deref(), count.clamp(1, 10)).await
}

/// Records an answer: moves a saved word's next review (typed answers count
/// for more than picked ones), and saves a word you missed.
#[tauri::command]
fn words_answer(
    app: AppHandle,
    db: State<Arc<Db>>,
    word: String,
    right: bool,
    kind: Option<words::quiz::Kind>,
) -> Result<Option<words::book::Saved>, String> {
    // Typed answers count for more than picked ones; a missed word is saved.
    let how = kind.map(words::book::Answer::of).unwrap_or(words::book::Answer::Recognise);
    let (saved, _) = db.word_answered(&word, right, how, "practice")?;
    let _ = app.emit("words-changed", ());
    Ok(saved)
}

/// Write & Polish: the local AI's feedback on what you wrote for a task.
#[tauri::command]
async fn words_polish(app: AppHandle, task: words::polish::Task, text: String) -> Result<words::polish::Feedback, String> {
    words::polish::feedback(&app, &task, &text).await
}

#[tauri::command]
fn open_learn(app: AppHandle, word: Option<String>) {
    show_learn_window(&app, word.as_deref());
}

/// Opens the English-learning window, looking up `word` if given.
fn show_learn_window(app: &AppHandle, word: Option<&str>) {
    tips::used(app, "learn");
    if let Some(w) = app.get_webview_window("learn") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        if let Some(word) = word {
            let _ = app.emit_to("learn", "learn-word", word);
        }
        return;
    }
    let app = app.clone();
    let query = word.map(|w| format!("&word={}", w.replace(|c: char| !c.is_ascii_alphabetic() && c != '-', "%20"))).unwrap_or_default();
    let url = WebviewUrl::App(format!("index.html?view=learn{query}").into());
    tauri::async_runtime::spawn(async move {
        let _ = app_window(WebviewWindowBuilder::new(&app, "learn", url))
            .title("Learn English with Mochi")
            .inner_size(480.0, 640.0)
            .center()
            .min_inner_size(380.0, 460.0)
            .build();
    });
}

fn show_journal_window(app: &AppHandle) {
    tips::used(app, "journal");
    show_window(app, "journal", "Mochi's adventure journal", (440.0, 580.0));
}

/// Opens the journal on one of its tabs.
fn show_journal_tab(app: &AppHandle, tab: &str) {
    tips::used(app, "journal");
    if let Some(w) = app.get_webview_window("journal") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = app.emit_to("journal", "journal-tab", tab);
        return;
    }
    let app = app.clone();
    let url = WebviewUrl::App(format!("index.html?view=journal&tab={tab}").into());
    tauri::async_runtime::spawn(async move {
        let _ = app_window(WebviewWindowBuilder::new(&app, "journal", url))
            .title("Mochi's adventure journal")
            .inner_size(440.0, 580.0)
            .center()
            .min_inner_size(360.0, 400.0)
            .build();
    });
}

fn show_settings_window(app: &AppHandle) {
    show_window(app, "settings", "Mochi settings", (580.0, 640.0));
}

fn show_setup_window(app: &AppHandle) {
    show_window(app, "setup", "Set up Mochi", (460.0, 560.0));
}

// ---- first-run setup and starting with the computer ----

#[tauri::command]
fn setup_status(app: AppHandle) -> setup::SetupStatus {
    app.state::<setup::Setup>().status(&app)
}

#[tauri::command]
fn setup_progress(setup: State<setup::Setup>) -> Option<setup::Progress> {
    setup.last_progress()
}

/// Downloads the chosen parts in the background; progress arrives as "setup-progress".
#[tauri::command]
fn setup_start(app: AppHandle, parts: Vec<setup::Part>) {
    tauri::async_runtime::spawn(async move {
        app.state::<setup::Setup>().run(&app, parts).await;
    });
}

#[tauri::command]
fn setup_cancel(setup: State<setup::Setup>) {
    setup.cancel();
}

#[tauri::command]
fn open_setup(app: AppHandle) {
    show_setup_window(&app);
}

/// Downloads the newer chat model, with the setup window showing how it's
/// going. The old model keeps working until the new one is in place.
#[tauri::command]
fn chat_upgrade(app: AppHandle) {
    show_setup_window(&app);
    setup_start(app, vec![setup::Part::Chat]);
}

/// After an update brings a newer model: mentions it once, a couple of
/// minutes in, and not during a focus session. Settings → Storage and the
/// setup window offer it any time.
fn spawn_upgrade_offer(app: AppHandle) {
    const OFFERED: &str = "model_upgrade_offered";
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(120)).await;
        loop {
            let db = app.state::<Arc<Db>>();
            if db.get_state(OFFERED).is_some() || !llm::upgrade_available(&app) {
                return;
            }
            let busy = app.state::<setup::Setup>().status(&app).busy;
            if app.state::<Focus>().state().is_none() && !busy {
                let _ = db.set_state(OFFERED, "1");
                notice::show(
                    &app,
                    Notice::new(
                        "upgrade",
                        "✨",
                        format!(
                            "Mochi has a smarter brain ready: better at Learn English and at reading your screen. It's a {:.1} GB download, and I keep working while it comes. Once it's in, the old one is removed.",
                            setup::upgrade_size() as f64 / 1e9
                        ),
                    )
                    .button("upgrade:start", "Upgrade")
                    .button("dismiss", "Later"),
                );
                return;
            }
            tokio::time::sleep(Duration::from_secs(300)).await;
        }
    });
}

/// Starting with the computer only makes sense for the installed app: a dev build
/// would register the debug executable.
#[tauri::command]
fn autostart_get(app: AppHandle) -> Option<bool> {
    use tauri_plugin_autostart::ManagerExt;
    if cfg!(debug_assertions) {
        return None;
    }
    app.autolaunch().is_enabled().ok()
}

// ---- storage: AI file sizes, removing a part, backup and restore ----

#[tauri::command]
fn storage_status(app: AppHandle) -> storage::StorageStatus {
    storage::status(&app)
}

#[tauri::command]
fn storage_remove(app: AppHandle, part: setup::Part) -> Result<storage::StorageStatus, String> {
    storage::remove(&app, part)?;
    Ok(storage::status(&app))
}

/// Where the AI files are, and the room left on that drive.
#[tauri::command]
fn ai_folder_info(app: AppHandle) -> files::AiFolder {
    files::info(&app)
}

/// Asks you for a folder for the AI files (nothing moves yet). None if you cancelled.
#[tauri::command]
async fn ai_folder_pick(app: AppHandle) -> Result<Option<files::AiFolder>, String> {
    files::pick(&app).await
}

/// Makes a folder (None: Mochi's default) the AI folder, moving the files already there.
#[tauri::command]
async fn ai_folder_set(app: AppHandle, path: Option<String>) -> Result<files::AiFolder, String> {
    files::set(&app, path.map(std::path::PathBuf::from)).await
}

#[tauri::command]
fn ai_folder_open(app: AppHandle) -> Result<(), String> {
    files::open(&app)
}

#[tauri::command]
fn storage_open_folder(app: AppHandle) -> Result<(), String> {
    storage::open_folder(&app)
}

/// The backup's path, or None if you cancelled.
#[tauri::command]
async fn storage_backup(app: AppHandle) -> Result<Option<String>, String> {
    storage::backup(&app).await
}

/// Restarts into the chosen backup; false if you cancelled.
#[tauri::command]
async fn storage_restore(app: AppHandle) -> Result<bool, String> {
    storage::restore(&app).await
}

#[tauri::command]
fn autostart_set(app: AppHandle, on: bool) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    if cfg!(debug_assertions) {
        return Err("Starting with your computer works in the installed app, not in dev mode.".into());
    }
    let launcher = app.autolaunch();
    if on { launcher.enable() } else { launcher.disable() }.map_err(|e| e.to_string())?;
    launcher.is_enabled().map_err(|e| e.to_string())
}

/// Shows one of the ordinary windows (index.html?view=<label>), creating it if needed.
fn show_window(app: &AppHandle, label: &'static str, title: &'static str, size: (f64, f64)) {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    // Build off the main thread: creating a window from a menu handler can deadlock on Windows.
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let url = WebviewUrl::App(format!("index.html?view={label}").into());
        let _ = app_window(WebviewWindowBuilder::new(&app, label, url))
            .title(title)
            .inner_size(size.0, size.1)
            .center()
            .min_inner_size(360.0, 400.0)
            .build();
    });
}

/// The frame of Mochi's ordinary windows (the journal, settings, Learn,
/// memories and setup), which draw Mochi's own title bar (cake/TitleBar.tsx).
/// Windows: no system frame (the bar has its own buttons); the system still
/// gives it rounded corners, a shadow and resizable edges. macOS: the
/// system's title bar turns see-through over the page, keeping its traffic
/// lights, moved to sit in the middle of Mochi's taller bar. Linux: the
/// system's own frame, since a frameless window there can't always resize.
fn app_window(builder: WebviewWindowBuilder<'_, tauri::Wry, AppHandle>) -> WebviewWindowBuilder<'_, tauri::Wry, AppHandle> {
    #[cfg(windows)]
    let builder = builder.decorations(false).shadow(true);
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(tauri::LogicalPosition::new(16.0, 17.0));
    builder
}

fn send(app: &AppHandle, cmd: Cmd) {
    let _ = app.state::<PetHandle>().tx.send(cmd);
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, label: &str| MenuItem::with_id(app, id, label, true, None::<&str>);
    let talk = item("talk", "Talk to Mochi")?;
    let focus = item("focus", "Start focusing")?;
    let focus_stop = item("focus_stop", "Stop focus timer")?;
    let todo = item("todo", "To-do list…")?;
    let memories = item("memories", "What Mochi remembers…")?;
    let journal = item("journal", "Adventure journal…")?;
    let learn = item("learn", "Learn English…")?;
    let settings = item("settings", "Settings…")?;
    let setup = item("setup", "Download AI files…")?;
    let reset = item("reset", "Bring Mochi back")?;
    let forget = item("forget", "Forget conversation")?;
    let quit = item("quit", "Quit")?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[&talk, &todo, &journal, &learn, &memories, &settings, &setup, &sep1, &focus, &focus_stop, &sep2, &reset, &forget, &sep3, &quit],
    )?;

    let mut tray = TrayIconBuilder::with_id("pet-tray")
        .tooltip("Mochi")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "talk" => {
                let _ = app.emit("open-chat", ());
            }
            "todo" => show_todo_window(app),
            "memories" => show_memories_window(app),
            "journal" => show_journal_window(app),
            "learn" => show_learn_window(app, None),
            "settings" => show_settings_window(app),
            "setup" => show_setup_window(app),
            "focus" => app.state::<Focus>().start(app, app.state::<SettingsStore>().get().focus_minutes),
            "focus_stop" => app.state::<Focus>().stop(app),
            "reset" => send(app, Cmd::Reset),
            "forget" => forget_conversation(app),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    desktop::prepare();
    let builder = tauri::Builder::default();
    #[cfg(not(windows))]
    let builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    let app = builder
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            // A backup you chose to restore takes its place before anything reads it.
            storage::apply_pending_restore(&data_dir);
            let db = Arc::new(Db::open(&data_dir.join(storage::DB_FILE)).map_err(|e| e.to_string())?);
            // Plain state first: the windows' pages may ask for it as soon as they load.
            app.manage(db.clone());
            app.manage(SettingsStore::load(&db));
            app.manage(Weather::load(&db));
            app.manage(media::Media::default());
            app.manage(Focus::default());
            app.manage(Voice::default());
            app.manage(wake::Wake::default());
            app.manage(setup::Setup::default());
            app.manage(words::Words::default());
            app.manage(update::Updates::default());
            let hits = pet::HitRegions::default();
            app.manage(hits.clone());
            let saved = db.get_state("mood");
            let mood = Arc::new(Mutex::new(mood::Mood::restore(saved.as_deref())));
            app.manage(adventure::Adventure::load(db.clone(), mood.clone()));
            app.manage(Brain::new(app.handle(), mood.clone(), db.clone()));

            // Mochi lives on the desktop, not in the Dock.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            if let Some(w) = app.get_webview_window("main") {
                desktop::float(&w, desktop::Layer::Pet);
            }

            let handle = pet::spawn(app.handle(), mood.clone(), hits)?;
            app.manage(handle);
            build_tray(app.handle())?;

            focus::spawn(app.handle().clone(), mood.clone());
            words::spawn(app.handle().clone());
            spawn_reminder_clock(app.handle().clone());
            greeting::spawn(app.handle().clone());
            tips::spawn(app.handle().clone());
            season::spawn(app.handle().clone());
            adventure::spawn(app.handle().clone());
            weather::spawn(app.handle().clone());
            media::spawn(app.handle().clone());
            update::spawn(app.handle().clone());
            check::spawn(app.handle());
            {
                let s = app.state::<SettingsStore>().get();
                app.state::<wake::Wake>().configure(app.handle(), s.wake_word, s.wake_sensitivity);
            }
            wake::spawn(app.handle().clone());

            // First launch without the AI files: offer to download them, once.
            let ready = llm::chat_ready(app.handle()) && voice::voice_ready(app.handle());
            if !ready && db.get_state("setup_offered").is_none() {
                let _ = db.set_state("setup_offered", "1");
                // A new install: the setup window offers update checks, ticked.
                let store = app.state::<SettingsStore>();
                let _ = store.set(&db, Settings { update_check: true, ..store.get() });
                show_setup_window(app.handle());
            }
            spawn_upgrade_offer(app.handle().clone());
            spawn_mood_saver(app.handle().clone(), mood);

            // Free the GPU when nobody has chatted for a while.
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                    app_handle.state::<Brain>().llm.unload_if_idle(&app_handle).await;
                    app_handle.state::<Voice>().unload_if_idle();
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            pointer_down,
            pointer_up,
            pet_ready,
            set_hit_regions,
            set_panel,
            set_bar,
            warm_up,
            chat_send,
            brain_status,
            look,
            discard_look,
            vision_available,
            memories_list,
            fact_add,
            fact_delete,
            reminder_cancel,
            forget_everything,
            open_memories,
            todos_list,
            todo_add,
            todo_edit,
            todo_tick,
            todo_delete,
            todos_clear_done,
            open_todo,
            open_journal,
            adventure_view,
            adventure_explore,
            adventure_recall,
            adventure_equip,
            home_make,
            traveller_give,
            home_place,
            home_look,
            adventure_delete_story,
            adventure_undo_delete,
            adventure_polish,
            adventure_cook,
            adventure_wish,
            adventure_buy,
            garden_pull_up,
            garden_plant_next,
            season::season_today,
            settings_get,
            settings_set,
            open_settings,
            focus_start,
            focus_stop,
            focus_state,
            notice_action,
            tip_used,
            update_status,
            update_check,
            update_install,
            voice_status,
            voice_listen,
            voice_stop,
            voice_speak,
            voice_hush,
            wake_state,
            wake_pause,
            wake_speaking,
            weather_status,
            weather_outfit,
            weather_preview,
            toy_toggle,
            toy_away,
            toy_pointer_down,
            play_start,
            play_stop,
            media_now,
            media_control,
            setup_status,
            setup_progress,
            setup_start,
            setup_cancel,
            open_setup,
            chat_upgrade,
            autostart_get,
            autostart_set,
            storage_status,
            storage_remove,
            storage_open_folder,
            storage_backup,
            storage_restore,
            weather_find_place,
            words_status,
            words_lookup,
            words_suggest,
            words_book,
            words_save,
            words_remove,
            words_youglish,
            words_round,
            words_answer,
            words_polish,
            check_copied,
            ai_folder_info,
            ai_folder_pick,
            ai_folder_set,
            ai_folder_open,
            chat_forget,
            check_copy,
            check_shortcut_ok,
            words_real_status,
            words_real_round,
            words_real_done,
            words_ai_list,
            words_ai_remove,
            words_ai_clear,
            open_learn,
            pet_status,
            eat_slice,
            desktop::platform_info,
            desktop::pointer_at
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            save_mood(app, &app.state::<Brain>().mood);
            app.state::<Brain>().llm.shutdown();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::youglish_url;

    #[test]
    fn makes_youglish_links_only_for_plain_words() {
        assert_eq!(youglish_url(" cure ").as_deref(), Some("https://youglish.com/pronounce/cure/english/ca"));
        assert_eq!(youglish_url("run into").as_deref(), Some("https://youglish.com/pronounce/run%20into/english/ca"));
        assert_eq!(youglish_url("o'clock").as_deref(), Some("https://youglish.com/pronounce/o%27clock/english/ca"));
        assert_eq!(youglish_url("well-known").as_deref(), Some("https://youglish.com/pronounce/well-known/english/ca"));
        for bad in ["", "  ", "--", "a/b", "x?y=1", "a&b", "café", "治疗", "a\"b"] {
            assert!(youglish_url(bad).is_none(), "{bad}");
        }
    }
}
