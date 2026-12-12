//! Updates. If you chose it (first-run setup offers it, Settings → Startup
//! turns it on or off), Mochi asks GitHub once a day whether a newer version
//! is out: a request for one small file, latest.json, and nothing about you.
//! A new version shows up as a notice once, never during a focus session,
//! and installs only when you press Update. Each installer is checked against
//! Mochi's signing key before it runs.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterBuilder, UpdaterExt};

use crate::db::{self, Db};
use crate::notice::{self, Notice};
use crate::settings::SettingsStore;

/// When Mochi last asked (unix seconds).
const CHECKED_KEY: &str = "update_checked_at";
/// The version Mochi last told you about, so each one is mentioned once.
const NOTICED_KEY: &str = "update_noticed";
const CHECK_EVERY_SECS: i64 = 24 * 3600;

#[derive(Default)]
pub struct Updates {
    found: Mutex<Option<Update>>,
    installing: AtomicBool,
    error: Mutex<Option<String>>,
}

#[derive(Clone, Serialize)]
pub struct UpdateStatus {
    /// This Mochi's version.
    pub current: String,
    /// A newer version that's ready to install.
    pub available: Option<String>,
    pub checked_at: Option<i64>,
    pub installing: bool,
    pub error: Option<String>,
}

impl Updates {
    pub fn status(&self, app: &AppHandle) -> UpdateStatus {
        UpdateStatus {
            current: app.package_info().version.to_string(),
            available: self.found.lock().ok().and_then(|f| f.as_ref().map(|u| u.version.clone())),
            checked_at: app.state::<std::sync::Arc<Db>>().get_state(CHECKED_KEY).and_then(|s| s.parse().ok()),
            installing: self.installing.load(Ordering::SeqCst),
            error: self.error.lock().ok().and_then(|e| e.clone()),
        }
    }

    /// Asks whether a newer Mochi is out; returns the status afterwards.
    pub async fn check(&self, app: &AppHandle) -> UpdateStatus {
        let result = match builder(app).and_then(|b| b.build().map_err(|e| e.to_string())) {
            Ok(updater) => updater.check().await.map_err(|e| e.to_string()),
            Err(e) => Err(e),
        };
        let _ = app.state::<std::sync::Arc<Db>>().set_state(CHECKED_KEY, &db::now().to_string());
        match result {
            Ok(found) => {
                if let Ok(mut f) = self.found.lock() {
                    *f = found;
                }
                self.set_error(None);
            }
            Err(e) => self.set_error(Some(format!("Couldn't check for updates ({e}).")))
        }
        self.publish(app)
    }

    /// Downloads the update, checks its signature and runs its installer,
    /// which closes Mochi and opens the new version.
    pub fn install(&self, app: &AppHandle) {
        let Some(update) = self.found.lock().ok().and_then(|f| f.clone()) else {
            return;
        };
        if self.installing.swap(true, Ordering::SeqCst) {
            return;
        }
        self.set_error(None);
        self.publish(app);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let result = update.download_and_install(|_, _| {}, || {}).await;
            // On Windows a successful install has already closed Mochi; anything
            // that comes back here went wrong.
            let me = app.state::<Updates>();
            me.installing.store(false, Ordering::SeqCst);
            if let Err(e) = result {
                me.set_error(Some(format!("Couldn't install the update ({e}). Try again later.")));
            }
            me.publish(&app);
        });
    }

    fn set_error(&self, error: Option<String>) {
        if let Ok(mut e) = self.error.lock() {
            *e = error;
        }
    }

    fn publish(&self, app: &AppHandle) -> UpdateStatus {
        let status = self.status(app);
        let _ = app.emit("update-changed", status.clone());
        status
    }

    /// Mentions a found update once per version, when you're not focusing.
    fn maybe_notice(&self, app: &AppHandle) {
        let Some(version) = self.status(app).available else { return };
        if app.state::<crate::focus::Focus>().state().is_some() {
            return;
        }
        let db = app.state::<std::sync::Arc<Db>>();
        if db.get_state(NOTICED_KEY).as_deref() == Some(version.as_str()) {
            return;
        }
        let _ = db.set_state(NOTICED_KEY, &version);
        notice::show(
            app,
            Notice::new("update", "✨", format!("A new Mochi ({version}) is ready. Update now? Mochi closes for a moment and comes right back."))
                .button("update:install", "Update")
                .button("dismiss", "Later"),
        );
    }
}

/// The updater, from the config: your GitHub releases. A debug build can be
/// pointed at a test server with MOCHI_UPDATE_URL, and then takes whatever it
/// offers as newer. Signatures are checked either way.
fn builder(app: &AppHandle) -> Result<UpdaterBuilder, String> {
    let handle = app.clone();
    // Let go of the AI and voice before the installer replaces Mochi.
    #[allow(unused_mut)]
    let mut b = app.updater_builder().on_before_exit(move || {
        handle.state::<crate::brain::Brain>().llm.shutdown();
        handle.state::<crate::voice::Voice>().unload();
    });
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("MOCHI_UPDATE_URL") {
        let url = url.parse().map_err(|e| format!("MOCHI_UPDATE_URL: {e}"))?;
        b = b.endpoints(vec![url]).map_err(|e| e.to_string())?.version_comparator(|_, _| true);
    }
    Ok(b)
}

/// Whether a daily check is due.
fn due(checked_at: Option<i64>, now: i64) -> bool {
    checked_at.is_none_or(|at| now - at >= CHECK_EVERY_SECS || at > now)
}

/// Checks once a day while you have it on, a couple of minutes after Mochi
/// starts and then about every half hour to see whether a day has passed.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(120)).await;
        loop {
            if app.state::<SettingsStore>().get().update_check {
                let updates = app.state::<Updates>();
                if due(updates.status(&app).checked_at, db::now()) {
                    updates.check(&app).await;
                }
                updates.maybe_notice(&app);
            }
            tokio::time::sleep(Duration::from_secs(30 * 60)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_once_a_day() {
        let now = 1_000_000;
        assert!(due(None, now));
        assert!(!due(Some(now - 3600), now));
        assert!(due(Some(now - CHECK_EVERY_SECS), now));
        assert!(due(Some(now + 3600), now), "a clock that went backwards doesn't block checks");
    }
}
