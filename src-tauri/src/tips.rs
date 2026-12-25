//! Tips: now and then (at most once a day) Mochi points out something it can
//! do that you haven't tried yet. Each tip is shown once, tips you've already
//! acted on are skipped, and once they've all been covered they stop.
//! "No more tips", or the switch in Settings, turns them off.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Local;
use tauri::{AppHandle, Manager};

use crate::db::{self, Db};
use crate::focus::Focus;
use crate::notice::{self, Notice};
use crate::settings::SettingsStore;

/// Which tips have been shown, comma-separated.
const SHOWN_KEY: &str = "tips_shown";
/// The day (as greeting.rs counts days) the last tip was shown.
const DAY_KEY: &str = "tips_day";
/// Mochi has been running at least this long before a tip.
const SETTLED: Duration = Duration::from_secs(20 * 60);
/// No tip within this many seconds of a chat.
const AFTER_CHAT: i64 = 10 * 60;

/// When you last chatted (unix seconds), so a tip doesn't land mid-conversation.
static LAST_CHAT: AtomicI64 = AtomicI64::new(0);

pub struct Tip {
    pub key: &'static str,
    pub text: &'static str,
    /// The button that tries it: (action, label).
    pub try_it: Option<(&'static str, &'static str)>,
}

/// In the order Mochi shares them.
pub const TIPS: &[Tip] = &[
    Tip { key: "chat", text: "Double-click me any time to chat. I remember what you tell me!", try_it: Some(("reply", "Chat now")) },
    Tip { key: "pin", text: "Right-click me for my whole menu: everything I can do is in there.", try_it: None },
    Tip { key: "pet", text: "Rub me with your cursor to pet me. You can pick me up and toss me too… gently!", try_it: None },
    Tip { key: "voice", text: "Pick Talk in my menu to talk out loud, and I'll answer in my own voice.", try_it: None },
    Tip {
        key: "wake",
        text: "Want to talk hands-free? Turn on “Hi Mochi” in Settings, then just say it and I'll listen.",
        try_it: Some(("tip:settings", "Open Settings")),
    },
    Tip { key: "reminder", text: "Tell me “remind me at 3 to call mum” and I'll tap you on the shoulder when it's time.", try_it: None },
    Tip { key: "todo", text: "Lots to remember? Put it on your to-do list, or just tell me “add buy milk to my list”.", try_it: Some(("todo:open", "Open list")) },
    Tip { key: "focus", text: "Got work to do? Start a focus timer and I'll keep you company, then remind you to take a break.", try_it: Some(("focus:start:25", "Focus 25 min")) },
    Tip {
        key: "screen",
        text: "Stuck on something on screen? Pick My screen in my menu and I'll read it: translate, summarise or explain.",
        try_it: None,
    },
    Tip { key: "check", text: "Select some English anywhere and press Ctrl+Alt+M. I'll check it, or translate it for you.", try_it: None },
    Tip {
        key: "journal",
        text: "My journal keeps the stories of my trips, a sticker album of my finds, my garden and Shelby's shop.",
        try_it: Some(("journal:open", "Open journal")),
    },
    Tip { key: "learn", text: "Learning English? English in my menu has your words, practice and dictation.", try_it: Some(("tip:learn", "Open Learn")) },
    Tip {
        key: "tuck",
        text: "Watching a film? Drag me past the left or right edge of the screen and everything else hides until you bring me back.",
        try_it: None,
    },
    Tip {
        key: "weather",
        text: "I can dress for the weather if you tell me your city in Settings. It's the only thing I go online for, and it's up to you.",
        try_it: Some(("tip:settings", "Open Settings")),
    },
];

fn used_key(key: &str) -> String {
    format!("tip_used_{key}")
}

/// You did the thing a tip is about, so Mochi won't tell you about it.
pub fn used(app: &AppHandle, key: &str) {
    if key == "chat" {
        LAST_CHAT.store(db::now(), Ordering::Relaxed);
    }
    let db = app.state::<Arc<Db>>();
    let k = used_key(key);
    if db.get_state(&k).is_none() {
        let _ = db.set_state(&k, "1");
    }
}

/// Whether a tip makes sense on this computer right now: its feature is
/// installed and switched on, and you haven't already used it.
fn fits(app: &AppHandle, key: &str) -> bool {
    let db = app.state::<Arc<Db>>();
    if db.get_state(&used_key(key)).is_some() {
        return false;
    }
    let settings = app.state::<SettingsStore>().get();
    let chat = crate::llm::chat_ready(app);
    match key {
        "chat" | "reminder" => chat,
        "voice" => chat && app.state::<crate::voice::Voice>().status(app).listen,
        "wake" => app.state::<crate::voice::Voice>().status(app).listen && !settings.wake_word,
        "screen" => chat && crate::llm::vision_available(app),
        "check" => chat && settings.check_shortcut && crate::check::shortcut_ok(),
        "learn" => crate::words::dict_ready(app),
        // Tucked at least once (the state is "" after coming back out).
        "tuck" => db.get_state(crate::pet::TUCK_KEY).is_none(),
        "weather" => !settings.weather,
        _ => true,
    }
}

/// The first tip not shown yet that fits.
fn next<'a>(shown: &[&str], fits: impl Fn(&str) -> bool) -> Option<&'a Tip> {
    TIPS.iter().find(|t| !shown.contains(&t.key) && fits(t.key))
}

/// Shares a tip if it's a good moment: tips are on, none today yet, Mochi
/// has said hello today, and you're at the computer but not busy.
fn maybe_tip(app: &AppHandle, started: Instant) {
    if !app.state::<SettingsStore>().get().tips || started.elapsed() < SETTLED {
        return;
    }
    let db = app.state::<Arc<Db>>();
    let today = crate::greeting::day_key(Local::now());
    if db.get_state(DAY_KEY).as_deref() == Some(today.as_str()) || !crate::greeting::greeted_today(&db) {
        return;
    }
    let busy = app.state::<Focus>().state().is_some()
        // Away from the computer, or busy typing.
        || !(5..=300).contains(&crate::input::idle_seconds().unwrap_or(10))
        || db::now() - LAST_CHAT.load(Ordering::Relaxed) < AFTER_CHAT
        || crate::fullscreen::active()
        // Tucked into a screen edge: you asked for quiet.
        || db.get_state(crate::pet::TUCK_KEY).is_some_and(|s| !s.is_empty());
    if busy {
        return;
    }
    let shown_list = db.get_state(SHOWN_KEY).unwrap_or_default();
    let shown: Vec<&str> = shown_list.split(',').filter(|s| !s.is_empty()).collect();
    let Some(tip) = next(&shown, |key| fits(app, key)) else { return };
    let _ = db.set_state(DAY_KEY, &today);
    let mut all = shown.clone();
    all.push(tip.key);
    let _ = db.set_state(SHOWN_KEY, &all.join(","));
    let mut n = Notice::new("tip", "💡", tip.text.replace("Ctrl+Alt+M", crate::desktop::platform_info().shortcut));
    if let Some((action, label)) = tip.try_it {
        n = n.button(action, label);
    }
    notice::show(app, n.button("dismiss", "Got it").button("tip:off", "No more tips"));
}

/// The first time tips run (say, after an update), counts what you've
/// clearly done already, so an old friend isn't told to double-click to chat.
fn note_past_use(app: &AppHandle) {
    let db = app.state::<Arc<Db>>();
    if db.get_state(SHOWN_KEY).is_some() {
        return;
    }
    let has_rows = |table: &str| {
        db.conn()
            .query_row(&format!("SELECT EXISTS(SELECT 1 FROM {table})"), [], |r| r.get::<_, bool>(0))
            .unwrap_or(false)
    };
    let past = [("chat", has_rows("messages") || has_rows("facts")), ("reminder", has_rows("reminders") || has_rows("todos")), ("learn", has_rows("words"))];
    for (key, done) in past {
        if done {
            used(app, key);
        }
    }
    let _ = db.set_state(SHOWN_KEY, "");
}

/// Checks every minute whether it's a good moment for a tip.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let started = Instant::now();
        note_past_use(&app);
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            maybe_tip(&app, started);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tips_have_unique_keys() {
        let mut keys: Vec<_> = TIPS.iter().map(|t| t.key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), TIPS.len());
    }

    #[test]
    fn the_next_tip_skips_shown_and_unfitting_ones() {
        assert_eq!(next(&[], |_| true).map(|t| t.key), Some("chat"));
        assert_eq!(next(&["chat"], |k| k != "pin").map(|t| t.key), Some("pet"));
        let all: Vec<&str> = TIPS.iter().map(|t| t.key).collect();
        assert!(next(&all, |_| true).is_none());
        assert!(next(&[], |_| false).is_none());
    }
}
