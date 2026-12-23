//! Focus sessions (pomodoro) and break nudges.
//!
//! Focus: Mochi heads off on an adventure while a signpost shows the timer;
//! when time is up it comes home with what it found and a short break starts,
//! and when the break ends it offers another round.
//! Break nudges: after a long stretch of continuous keyboard/mouse activity
//! (no pause of 5 minutes or more), Mochi suggests getting up for a bit.

use std::sync::Mutex;
use std::time::Duration;

use chrono::{Local, NaiveDate};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::adventure::{Adventure, TripKind};
use crate::db;
use crate::input;
use crate::mood::SharedMood;
use crate::notice::{self, Notice};
use crate::pet::{Cmd, PetHandle};

const BREAK_MINUTES: u32 = 5;
/// A pause this long counts as having taken a break.
const PAUSE_SECS: u64 = 5 * 60;
/// Continuous activity before Mochi suggests a stretch.
const NUDGE_AFTER_SECS: i64 = 2 * 60 * 60;
/// How long "Not now" holds off the next nudge.
const NUDGE_SNOOZE_SECS: i64 = 30 * 60;

#[derive(Clone, Copy, Serialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Focus,
    Break,
}

#[derive(Clone, Serialize, Debug)]
pub struct Session {
    pub phase: Phase,
    /// Unix time (seconds) when this phase ends.
    pub ends_at: i64,
    pub focus_minutes: u32,
}

#[derive(Default)]
struct Activity {
    /// When the current stretch of activity began (unix seconds).
    active_since: Option<i64>,
    /// No nudges before this time.
    quiet_until: i64,
}

#[derive(Default)]
pub struct Focus {
    session: Mutex<Option<Session>>,
    activity: Mutex<Activity>,
    /// Focus rounds finished today.
    rounds: Mutex<Option<(NaiveDate, u32)>>,
}

impl Focus {
    pub fn state(&self) -> Option<Session> {
        self.session.lock().ok().and_then(|s| s.clone())
    }

    fn set(&self, app: &AppHandle, session: Option<Session>) {
        let calm = matches!(session, Some(Session { phase: Phase::Focus, .. }));
        if let Ok(mut s) = self.session.lock() {
            *s = session.clone();
        }
        let _ = app.state::<PetHandle>().tx.send(Cmd::Calm(calm));
        let _ = app.emit("focus-state", session);
    }

    pub fn start(&self, app: &AppHandle, minutes: u32) {
        crate::tips::used(app, "focus");
        self.set(
            app,
            Some(Session { phase: Phase::Focus, ends_at: db::now() + minutes as i64 * 60, focus_minutes: minutes }),
        );
        app.state::<Adventure>().start(app, TripKind::Focus, minutes);
    }

    /// Counts a finished round and returns today's total.
    fn finish_round(&self) -> u32 {
        let today = Local::now().date_naive();
        let mut rounds = self.rounds.lock().unwrap_or_else(|e| e.into_inner());
        let count = match *rounds {
            Some((day, n)) if day == today => n + 1,
            _ => 1,
        };
        *rounds = Some((today, count));
        count
    }

    /// Ends the session; stopped mid-focus, Mochi comes home early with what
    /// it found so far.
    pub fn stop(&self, app: &AppHandle) {
        self.set(app, None);
        app.state::<Adventure>().finish(app, TripKind::Focus);
    }

    /// Ends a nudge: "ok" counts as taking a break, "later" snoozes.
    pub fn nudge_answer(&self, taking_break: bool) {
        if let Ok(mut a) = self.activity.lock() {
            if taking_break {
                a.active_since = None;
            }
            a.quiet_until = db::now() + NUDGE_SNOOZE_SECS;
        }
    }

    /// Advances the timer and watches activity. Called about once a second.
    fn tick(&self, app: &AppHandle, mood: &SharedMood) {
        let now = db::now();
        if let Some(session) = self.state() {
            if now >= session.ends_at {
                match session.phase {
                    Phase::Focus => {
                        if let Ok(mut m) = mood.lock() {
                            m.cheer(8.0);
                        }
                        let rounds_done = self.finish_round();
                        self.set(
                            app,
                            Some(Session {
                                phase: Phase::Break,
                                ends_at: now + BREAK_MINUTES as i64 * 60,
                                focus_minutes: session.focus_minutes,
                            }),
                        );
                        add_slices(&app.state::<std::sync::Arc<db::Db>>(), 1);
                        let text = format!(
                            "Focus done, and the cake's ready! That's {rounds_done} round{} today. Take a {BREAK_MINUTES}-minute break. (There's a slice in my menu to share.)",
                            if rounds_done == 1 { "" } else { "s" }
                        );
                        notice::show(
                            app,
                            Notice::new("focus", "🍰", text).button("dismiss", "OK").button("focus:stop", "Stop timer"),
                        );
                        app.state::<Adventure>().finish(app, TripKind::Focus);
                    }
                    Phase::Break => {
                        self.set(app, None);
                        let minutes = session.focus_minutes;
                        notice::show(
                            app,
                            Notice::new("focus", "🍅", "Break's over. Another round?")
                                .button(format!("focus:start:{minutes}"), &format!("Focus {minutes} min"))
                                .button("dismiss", "I'm done"),
                        );
                    }
                }
            }
        }

        // Break nudges (not during a focus session: the timer already plans breaks).
        // Some Linux desktops don't say when you're away: no nudges there,
        // rather than one for hours you spent elsewhere.
        let Some(idle) = input::idle_seconds() else { return };
        let mut a = match self.activity.lock() {
            Ok(a) => a,
            Err(_) => return,
        };
        if idle >= PAUSE_SECS {
            a.active_since = None;
            return;
        }
        let since = *a.active_since.get_or_insert(now - idle as i64);
        let in_focus = self.state().is_some();
        if !in_focus && now - since >= NUDGE_AFTER_SECS && now >= a.quiet_until {
            a.quiet_until = now + NUDGE_SNOOZE_SECS;
            let hours = (now - since) as f64 / 3600.0;
            drop(a);
            notice::show(
                app,
                Notice::new(
                    "nudge",
                    "🌿",
                    format!("You've been going for {hours:.1} hours. Stand up, stretch, drink some water?"),
                )
                .button("nudge:ok", "OK, break time")
                .button("nudge:later", "Not now"),
            );
        }
    }
}

/// Slices of cake baked by finished focus sessions, still to be eaten.
pub fn slices(db: &db::Db) -> u32 {
    db.get_state("cake_slices").and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// Bakes (or eats) slices. False if there aren't that many to eat.
pub fn add_slices(db: &db::Db, n: i32) -> bool {
    let Some(left) = slices(db).checked_add_signed(n) else { return false };
    db.set_state("cake_slices", &left.min(99).to_string()).is_ok()
}

/// Runs the focus/activity clock for the life of the app.
pub fn spawn(app: AppHandle, mood: SharedMood) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            app.state::<Focus>().tick(&app, &mood);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slices_are_counted_and_never_go_below_none() {
        let db = db::Db::in_memory();
        assert!(!add_slices(&db, -1), "nothing baked yet");
        assert!(add_slices(&db, 1) && add_slices(&db, 1) && add_slices(&db, -1));
        assert_eq!(slices(&db), 1);
    }
}
