//! Notices: things Mochi tells you on its own (a reminder is due, a focus
//! session ended, time for a stretch). They appear in a bubble above Mochi
//! with a few buttons, without taking keyboard focus from what you are doing.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::pet::{Anim, Cmd, PetHandle};

#[derive(Clone, Serialize)]
pub struct Button {
    /// Sent back to `notice_action` when clicked, e.g. "snooze:12".
    pub action: String,
    pub label: String,
}

#[derive(Clone, Serialize)]
pub struct Notice {
    pub id: String,
    pub icon: String,
    pub text: String,
    pub buttons: Vec<Button>,
}

impl Notice {
    pub fn new(id: impl Into<String>, icon: &str, text: impl Into<String>) -> Self {
        Notice { id: id.into(), icon: icon.into(), text: text.into(), buttons: Vec::new() }
    }

    pub fn button(mut self, action: impl Into<String>, label: &str) -> Self {
        self.buttons.push(Button { action: action.into(), label: label.into() });
        self
    }
}

/// Wakes Mochi up, makes it hop, and shows the notice.
pub fn show(app: &AppHandle, notice: Notice) {
    let pet = app.state::<PetHandle>();
    let _ = pet.tx.send(Cmd::Attention);
    let _ = pet.tx.send(Cmd::Act(Anim::Happy));
    let _ = app.emit("notice", notice);
}
