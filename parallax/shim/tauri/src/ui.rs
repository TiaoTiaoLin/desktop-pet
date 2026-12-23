//! For the native views: what goes in each window, calling the backend's
//! commands, and hearing its events.
use std::cell::RefCell;
use std::sync::{Arc, OnceLock};

use futures::FutureExt;
use futures::channel::oneshot;
use parallax::gpui::{AnyView, App, Window};
use serde_json::Value;

use crate::{AppHandle, Manager as _};
use crate::ipc::{Answer, COMMANDS, Call, Reply};

/// Makes the view of window `label`, opened with this query ("view=journal&tab=garden").
pub type Views = fn(label: &str, query: &str, &mut Window, &mut App) -> AnyView;
pub(crate) static VIEWS: OnceLock<Views> = OnceLock::new();
/// Runs once at the start: fonts, theme and keys.
pub(crate) static LAUNCH: OnceLock<fn(&mut App)> = OnceLock::new();

pub fn set_views(launch: fn(&mut App), views: Views) {
    let _ = LAUNCH.set(launch);
    let _ = VIEWS.set(views);
}

thread_local! {
    /// Calls made before the app is set up; None once it is. A page's calls
    /// can't come that early, so the backend isn't ready for them.
    static EARLY: RefCell<Option<Vec<Box<dyn FnOnce()>>>> = const { RefCell::new(Some(Vec::new())) };
}

/// The app is set up: makes the calls that were waiting.
pub(crate) fn ready() {
    for call in EARLY.with(|e| e.borrow_mut().take()).unwrap_or_default() {
        call();
    }
}

type Hear = Box<dyn FnMut(&Value, &mut App) -> bool>;
struct Ear {
    window: String,
    event: &'static str,
    hear: Hear,
}
thread_local! {
    static EARS: RefCell<Vec<Ear>> = const { RefCell::new(Vec::new()) };
}

/// Hears `event` in window `window` until `hear` returns false. On the main thread.
pub fn listen(window: &str, event: &'static str, hear: impl FnMut(&Value, &mut App) -> bool + 'static) {
    EARS.with(|e| e.borrow_mut().push(Ear { window: window.into(), event, hear: Box::new(hear) }));
}

pub(crate) fn tell(to: Option<&str>, event: &str, payload: &Value, cx: &mut App) {
    // Taken out while they run: hearing one thing may start listening for another.
    let mut ears = EARS.with(|e| std::mem::take(&mut *e.borrow_mut()));
    ears.retain_mut(|ear| ear.event != event || to.is_some_and(|w| w != ear.window) || (ear.hear)(payload, cx));
    EARS.with(|e| {
        let mut now = e.borrow_mut();
        ears.append(&mut now);
        *now = ears;
    });
}

fn call(name: &str, args: Value, channel: Option<Arc<dyn Fn(Value) + Send + Sync>>) -> Result<Answer, String> {
    let find = COMMANDS.get().ok_or("Mochi isn't up yet")?;
    let command = find(name).ok_or_else(|| format!("no command {name}"))?;
    command(Call { app: AppHandle::get(), args, channel })
}

/// Calls a command, as a page's `invoke` does. It starts at once, whether or
/// not you wait for the answer.
pub fn invoke(name: &str, args: Value) -> impl Future<Output = Reply> + use<> {
    invoke_with(name, args, None)
}

/// The same, with a channel the command sends events through (from any thread).
pub fn invoke_with(name: &str, args: Value, channel: Option<Arc<dyn Fn(Value) + Send + Sync>>) -> impl Future<Output = Reply> + use<> {
    let (tx, rx) = oneshot::channel();
    let name = name.to_owned();
    let start = move || match call(&name, args, channel) {
        Ok(Answer::Now(r)) => {
            let _ = tx.send(r);
        }
        Ok(Answer::Later(f)) => {
            crate::async_runtime::spawn(async move {
                let _ = tx.send(f.await);
            });
        }
        Err(e) => {
            eprintln!("[ui] {name}: {e}");
            let _ = tx.send(Err(Value::String(e)));
        }
    };
    let now = EARLY.with(|e| match e.borrow_mut().as_mut() {
        Some(waiting) => {
            waiting.push(Box::new(start));
            None
        }
        None => Some(start),
    });
    if let Some(start) = now {
        start();
    }
    rx.map(|r| r.unwrap_or_else(|_| Err(Value::String("Mochi is closing".into()))))
}

/// A page's `localStorage`: small things a view remembers, in `web-storage.json`.
fn storage() -> Option<(std::path::PathBuf, serde_json::Map<String, Value>)> {
    let file = AppHandle::get().path().app_data_dir().ok()?.join("web-storage.json");
    let kept = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    Some((file, kept))
}

pub fn stored(key: &str) -> Option<String> {
    storage()?.1.get(key)?.as_str().map(String::from)
}

/// Keeps `value` under `key`, or forgets it.
pub fn store(key: &str, value: Option<&str>) {
    let Some((file, mut kept)) = storage() else { return };
    match value {
        Some(v) => kept.insert(key.into(), v.into()),
        None => kept.remove(key),
    };
    if let Err(e) = std::fs::write(&file, Value::Object(kept).to_string()) {
        eprintln!("[ui] {}: {e}", file.display());
    }
}
