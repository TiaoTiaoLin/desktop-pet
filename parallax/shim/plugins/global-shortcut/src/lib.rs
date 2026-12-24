//! The "check this" shortcut, by parallax-global-keyboard-shortcuts.
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use parallax_global_keyboard_shortcuts::{GlobalShortcut, register_global_shortcut};
use tauri::AppHandle;

pub struct Builder;
impl Builder {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self
    }
    pub fn build(self) {}
}

#[derive(Clone, Copy)]
pub struct Modifiers(u8);
impl Modifiers {
    pub const CONTROL: Self = Self(1);
    pub const ALT: Self = Self(2);
}
impl std::ops::BitOr for Modifiers {
    type Output = Self;
    fn bitor(self, o: Self) -> Self {
        Self(self.0 | o.0)
    }
}
pub enum Code {
    KeyM,
}
#[derive(Clone)]
pub struct Shortcut(String);
impl Shortcut {
    pub fn new(mods: Option<Modifiers>, key: Code) -> Self {
        let m = mods.map_or(0, |m| m.0);
        let mut s = String::new();
        if m & 1 != 0 {
            s += "Ctrl+";
        }
        if m & 2 != 0 {
            s += "Alt+";
        }
        s += match key {
            Code::KeyM => "M",
        };
        Self(s)
    }
}
#[derive(PartialEq, Eq, Clone, Copy)]
pub enum ShortcutState {
    Pressed,
}
pub struct ShortcutEvent {
    pub state: ShortcutState,
}

/// Mochi has one shortcut.
static ON: AtomicBool = AtomicBool::new(false);
thread_local! {
    static HELD: RefCell<Option<GlobalShortcut>> = const { RefCell::new(None) };
}

pub struct Shortcuts(AppHandle);
pub trait GlobalShortcutExt {
    fn global_shortcut(&self) -> Shortcuts;
}
impl GlobalShortcutExt for AppHandle {
    fn global_shortcut(&self) -> Shortcuts {
        Shortcuts(self.clone())
    }
}
impl Shortcuts {
    pub fn is_registered(&self, _: Shortcut) -> bool {
        ON.load(Ordering::SeqCst)
    }
    pub fn on_shortcut(&self, keys: Shortcut, f: impl Fn(&AppHandle, &Shortcut, ShortcutEvent) + Send + Sync + 'static) -> Result<(), String> {
        let (app, f) = (self.0.clone(), Arc::new(f));
        ON.store(true, Ordering::SeqCst);
        self.0.on_main(move |cx| {
            let k = keys.clone();
            let made = register_global_shortcut(&keys.0, "Check the selected text", move |_| f(&app, &k, ShortcutEvent { state: ShortcutState::Pressed }), cx);
            cx.spawn(async move |_| match made.await {
                Ok(s) => HELD.with(|h| *h.borrow_mut() = Some(s)),
                Err(e) => {
                    ON.store(false, Ordering::SeqCst);
                    eprintln!("[check] the shortcut isn't available: {e:?}");
                }
            })
            .detach();
        });
        Ok(())
    }
    pub fn unregister(&self, _: Shortcut) -> Result<(), String> {
        ON.store(false, Ordering::SeqCst);
        self.0.on_main(|_| HELD.with(|h| drop(h.borrow_mut().take())));
        Ok(())
    }
}
