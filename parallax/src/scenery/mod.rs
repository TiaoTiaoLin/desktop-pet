//! Mochi's world outside its own window: the garden, the toys and the trail.
mod garden;
mod toy;
mod trail;

pub use garden::Garden;
pub use toy::Toy;
pub use trail::Trail;

use parallax::gpui::{App, Context, WeakEntity};
use serde_json::{Value, json};
use tauri::ui::{invoke, listen};

/// A view that hears of things as they change.
pub trait Hears: Sized + 'static {
    fn hear(&mut self, event: &str, v: &Value);
}

/// Hears `events`, and asks once for what's known already (event, command).
fn follow<V: Hears>(window: &'static str, events: &[&'static str], asks: &[(&'static str, &'static str)], cx: &mut Context<V>) {
    let tell = |me: &WeakEntity<V>, event: &'static str, v: &Value, cx: &mut App| {
        me.update(cx, |s, cx| {
            s.hear(event, v);
            cx.notify();
        })
        .is_ok()
    };
    for &event in events {
        let me = cx.weak_entity();
        listen(window, event, move |v, cx| tell(&me, event, v, cx));
    }
    for &(event, command) in asks {
        let answer = invoke(command, json!({}));
        cx.spawn(async move |me, cx| {
            if let Ok(v) = answer.await {
                cx.update(|cx| tell(&me, event, &v, cx));
            }
        })
        .detach();
    }
    drop(invoke("pet_ready", json!({})));
}

/// Times Mochi's normal size, from the settings.
fn size_of(settings: &Value) -> f32 {
    match settings["pet_size"].as_str() {
        Some("small") => 0.8,
        Some("large") => 1.25,
        _ => 1.,
    }
}

fn is_night() -> bool {
    let h = parallax_hour();
    !(6..19).contains(&h)
}

/// The hour on the clock, here.
fn parallax_hour() -> u32 {
    use chrono::Timelike as _;
    chrono::Local::now().hour()
}
