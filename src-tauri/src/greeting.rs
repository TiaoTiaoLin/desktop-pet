//! The daily hello: the first time you use the computer each day, Mochi waves
//! and greets you, mentions today's reminders, and may ask about something
//! from the last few days.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Local};
use tauri::{AppHandle, Manager};

use crate::brain::Brain;
use crate::db::Db;
use crate::focus::Focus;
use crate::input;
use crate::notice::{self, Notice};
use crate::pet::{Anim, Cmd, PetHandle};

/// A "day" runs from 5 am to 5 am, so a late night still counts as yesterday.
const DAY_STARTS_HOUR: i64 = 5;
const STATE_KEY: &str = "greeted_on";

/// Which day `now` belongs to, as YYYY-MM-DD.
pub fn day_key(now: DateTime<Local>) -> String {
    (now - chrono::Duration::hours(DAY_STARTS_HOUR)).format("%Y-%m-%d").to_string()
}

/// Mochi has already said hello today.
pub fn greeted_today(db: &Db) -> bool {
    db.get_state(STATE_KEY).as_deref() == Some(day_key(Local::now()).as_str())
}

/// Watches for the first activity of the day, for the life of the app.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            check(&app).await;
        }
    });
}

async fn check(app: &AppHandle) {
    let db = app.state::<Arc<Db>>();
    let today = day_key(Local::now());
    if db.get_state(STATE_KEY).as_deref() == Some(today.as_str()) {
        return;
    }
    // Wait until you're actually at the computer, and out of a focus session.
    if input::idle_seconds().unwrap_or(0) > 2 || app.state::<Focus>().state().is_some() {
        return;
    }
    let _ = db.set_state(STATE_KEY, &today);
    let _ = app.state::<PetHandle>().tx.send(Cmd::Act(Anim::Wave));
    let (icon, mut text) = app.state::<Brain>().greet(app).await;
    // On a holiday, a little keepsake for you, once a year.
    if let Some(holiday) = crate::season::today(app).holiday {
        let chinese = app.state::<crate::settings::SettingsStore>().get().language == crate::settings::Language::Zh;
        if let Some(gift) = app.state::<crate::adventure::Adventure>().holiday_gift(app, holiday, chinese) {
            text = format!("{text}\n{gift}");
        }
    }
    notice::show(app, Notice::new("greeting", icon, text).button("dismiss", "Hi!"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn late_nights_belong_to_the_day_before() {
        let at = |h| Local.with_ymd_and_hms(2026, 12, 10, h, 30, 0).unwrap();
        assert_eq!(day_key(at(2)), "2026-12-09");
        assert_eq!(day_key(at(5)), "2026-12-10");
        assert_eq!(day_key(at(23)), "2026-12-10");
    }
}
