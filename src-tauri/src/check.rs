//! "Help with this": select some text in any app and press Ctrl+Alt+M (or
//! copy it and pick "Help with copied text" from the hover bar). Mochi reads
//! just that text, at that moment, and helps the way it most likely fits:
//!
//! - one English word: a dictionary card (no AI);
//! - English you're writing (in a box you can type in): the local AI marks
//!   real mistakes and offers one natural way to say it;
//! - English you're reading (a page, an email): translated into Chinese;
//! - Chinese: translated into English.
//!
//! The bubble can always switch between checking and translating.
//!
//! The selection is read through UI Automation, the interface screen readers
//! use: your clipboard is left alone, and password fields are never read.
//! Nothing watches your typing; the shortcut is the only trigger.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::llm::Message;
use crate::notice::Notice;
use crate::settings::SettingsStore;
use crate::words::polish::{self, Mistake};

/// The shortcut as this computer writes it; empty where apps can't have one.
fn shortcut_label() -> &'static str {
    crate::desktop::platform_info().shortcut
}

/// What the bubble shows: a check of your writing, or a translation.
#[derive(Clone, Debug, Serialize)]
pub struct HelpView {
    /// "check" or "translate".
    pub kind: &'static str,
    /// The text Mochi read.
    pub text: String,
    pub mistakes: Vec<Mistake>,
    pub corrected: String,
    pub rewrite: String,
    pub translation: String,
    /// The English to read aloud (the rewrite, or the English side of a translation).
    pub english: String,
}

/// Where the text comes from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum From {
    Selection,
    Clipboard,
}

/// What Mochi does with the text.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Help {
    Check,
    Translate,
}

/// Why there's nothing to help with.
#[derive(Debug, PartialEq)]
pub enum ReadError {
    /// macOS hasn't allowed Mochi to read other apps' text (it has now been asked).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    NotAllowed,
    Password,
    Nothing,
    TooLong,
    Failed,
}

impl ReadError {
    fn message(&self, from: From) -> String {
        match (self, from) {
            (ReadError::NotAllowed, _) => "macOS needs your OK first: turn Mochi on in System Settings, Privacy & Security, Accessibility. Or copy the text and pick “Fix a text” from my menu.".into(),
            (ReadError::Password, _) => "That's a password box, so I didn't read it.".into(),
            (ReadError::TooLong, _) => "That's a lot! Select a paragraph or less and I'll help with that.".into(),
            (ReadError::Nothing, From::Clipboard) => "There's no text on your clipboard. Copy some, then ask me again.".into(),
            (ReadError::Nothing | ReadError::Failed, From::Selection) => format!(
                "I couldn't see any selected text. Select some and press {}. \
                 Some apps (like WeChat) don't share it with me: copy it instead and pick “Fix a text” from my menu.",
                shortcut_label()
            ),
            (ReadError::Failed, From::Clipboard) => "I couldn't read your clipboard just now.".into(),
        }
    }
}

/// Drops the placeholders apps put in for pictures and embedded objects.
fn clean(text: &str) -> String {
    text.chars().filter(|&c| c != '\u{fffc}' && c != '\u{fffd}' && (!c.is_control() || c.is_whitespace())).collect()
}

/// The most a whole box (nothing selected) may hold to be checked whole.
const WHOLE_MAX_CHARS: usize = 300;

/// Picks the text from what's selected, or from the whole box when nothing
/// is selected and it's one short line (a chat box). Some apps report an
/// empty selection even when text is highlighted, so a longer or multi-line
/// box is never taken whole: that would help with the wrong text.
pub fn choose(selected: &str, whole: Option<&str>) -> Result<String, ReadError> {
    let selected = clean(selected);
    let whole = whole.map(clean);
    let selected = selected.trim();
    if !selected.is_empty() {
        return Ok(selected.to_string());
    }
    match whole.as_deref().map(str::trim) {
        Some(w) if !w.is_empty() && !w.contains(['\n', '\r']) && w.chars().count() <= WHOLE_MAX_CHARS => Ok(w.to_string()),
        _ => Err(ReadError::Nothing),
    }
}

/// Mostly Chinese (or Japanese/Korean) text.
fn mostly_cjk(text: &str) -> bool {
    let cjk = text.chars().filter(|&c| crate::screen::is_cjk(c)).count();
    let latin = text.chars().filter(|c| c.is_ascii_alphabetic()).count();
    cjk > 0 && cjk * 2 >= latin
}

/// One English word, punctuation trimmed ("deadline," → deadline).
pub fn single_word(text: &str) -> Option<&str> {
    let w = text.trim().trim_matches(|c: char| !c.is_ascii_alphabetic());
    let ok = w.len() >= 2 && w.len() <= 40 && w.chars().all(|c| c.is_ascii_alphabetic() || c == '-' || c == '\'');
    ok.then_some(w)
}

/// What to do: your writing is checked, what you're reading is translated.
pub fn decide(text: &str, editable: bool) -> Help {
    if !mostly_cjk(text) && editable { Help::Check } else { Help::Translate }
}

/// A help is under way: another press waits for it.
static BUSY: AtomicBool = AtomicBool::new(false);
/// The text helped with last, for "Translate instead" / "Check instead".
static LAST: Mutex<Option<String>> = Mutex::new(None);

/// Reads the text and helps with it, telling you in Mochi's bubble.
pub fn start(app: &AppHandle, from: From) {
    crate::tips::used(app, "check");
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        run(&app, from).await;
        BUSY.store(false, Ordering::SeqCst);
    });
}

/// Does the other kind of help with the last text (a button in the bubble).
pub fn switch(app: &AppHandle, help: Help) {
    let Some(text) = LAST.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        respond(&app, text, help).await;
        BUSY.store(false, Ordering::SeqCst);
    });
}

async fn run(app: &AppHandle, from: From) {
    let read = tauri::async_runtime::spawn_blocking(move || match from {
        From::Selection => platform::selection(),
        // Copied text is most often your own (from an app that hides its selection).
        From::Clipboard => platform::clipboard().map(|t| (t, true)),
    })
    .await
    .unwrap_or(Err(ReadError::Failed));
    let (text, editable) = match read {
        Ok(t) => t,
        Err(e) => return say(app, Notice::new("check", "📝", e.message(from)).button("dismiss", "OK")),
    };
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(text.clone());
    if let Some(card) = single_word(&text).and_then(|w| word_card(app, w)) {
        return crate::notice::show(app, card);
    }
    respond(app, text.clone(), decide(&text, editable)).await;
}

/// Checks or translates, and shows the result.
async fn respond(app: &AppHandle, text: String, help: Help) {
    match help {
        Help::Check => {
            say(app, Notice::new("check", "📝", "Reading what you wrote…").button("dismiss", "OK"));
            match polish::check_any(app, &text).await {
                Ok(f) => {
                    let line = if f.mistakes.is_empty() { "Looks right to me!" } else { "Here's what I'd fix:" };
                    let english = f.rewrite.clone();
                    let view = HelpView { kind: "check", text, mistakes: f.mistakes, corrected: f.corrected, rewrite: f.rewrite, translation: String::new(), english };
                    // With a hop, like other notices: it's ready.
                    crate::notice::show(
                        app,
                        Notice::new("check", "📝", line).help(view).button("dismiss", "Thanks!").button("help:translate", "Translate instead"),
                    );
                }
                Err(e) => say(app, Notice::new("check", "📝", e).button("dismiss", "OK")),
            }
        }
        Help::Translate => {
            say(app, Notice::new("check", "🌐", "Translating…").button("dismiss", "OK"));
            let to_english = mostly_cjk(&text);
            match translate(app, &text, to_english).await {
                Ok(translation) => {
                    let english = if to_english { translation.clone() } else { text.clone() };
                    let line = if to_english { "In English:" } else { "In Chinese:" };
                    let view = HelpView { kind: "translate", text, mistakes: Vec::new(), corrected: String::new(), rewrite: String::new(), translation, english };
                    let mut n = Notice::new("check", "🌐", line).help(view).button("dismiss", "Thanks!");
                    if !to_english {
                        n = n.button("help:check", "Check instead");
                    }
                    crate::notice::show(app, n);
                }
                Err(e) => say(app, Notice::new("check", "🌐", e).button("dismiss", "OK")),
            }
        }
    }
}

/// A dictionary card for one word, or None if the dictionary doesn't know it.
fn word_card(app: &AppHandle, word: &str) -> Option<Notice> {
    let entry = app.state::<crate::words::Words>().with_dict(app, |c| crate::words::dict::lookup(c, word)).flatten()?;
    let mut text = entry.word.clone();
    if !entry.phonetic.is_empty() {
        text.push_str(&format!("  /{}/", entry.phonetic));
    }
    if let Some(base) = &entry.base {
        text.push_str(&format!("\n(a form of “{base}”)"));
    }
    for line in entry.zh.iter().take(3) {
        text.push('\n');
        text.push_str(line);
    }
    if entry.zh.is_empty() {
        for line in entry.en.iter().take(2) {
            text.push('\n');
            text.push_str(line);
        }
    }
    let saved_as = entry.base.clone().unwrap_or_else(|| entry.word.clone());
    let saved = app.state::<std::sync::Arc<crate::db::Db>>().word_get(&saved_as).is_some();
    let mut n = Notice::new("check", "📖", text);
    if !saved {
        n = n.button(format!("word-save:{saved_as}"), "Save to My words");
    }
    Some(n.button(format!("learn:{saved_as}"), "More").button("dismiss", "OK"))
}

/// The longest text translated: a paragraph.
const TRANSLATE_MAX_CHARS: usize = 600;

/// Translates with Mochi's own AI: English into Chinese, or into English.
async fn translate(app: &AppHandle, text: &str, to_english: bool) -> Result<String, String> {
    let text = polish::without_links(text);
    if text.is_empty() {
        return Err("That's only a link, so there's nothing to translate.".into());
    }
    if text.chars().count() > TRANSLATE_MAX_CHARS {
        return Err("That's a lot! Select a paragraph or less and I'll translate it.".into());
    }
    if !crate::llm::chat_ready(app) {
        return Err("Translating needs Mochi's AI (the Chat part).".into());
    }
    let target = if to_english { "natural English, the way people in Canada say it" } else { "natural Simplified Chinese (简体中文)" };
    let ask = format!(
        "Translate this text into {target}. Keep its meaning and tone, keep names, numbers and links as they are, \
         and don't add anything.\n\nText: {text}"
    );
    let schema = json!({ "type": "object", "properties": { "translation": { "type": "string" } }, "required": ["translation"] });
    let system = "You are a careful translator. Reply with JSON only.";
    let llm = &app.state::<crate::brain::Brain>().llm;
    let reply = llm
        .complete_json_with(app, &[Message::new("system", system), Message::new("user", ask)], schema, 0.1, 1200)
        .await
        .map_err(|_| "Mochi's AI couldn't translate it just now. Try again in a moment.".to_string())?;
    let out = reply["translation"].as_str().unwrap_or_default().trim().to_string();
    if out.is_empty() {
        return Err("Mochi's AI couldn't translate it just now. Try again in a moment.".into());
    }
    Ok(out)
}

fn say(app: &AppHandle, n: Notice) {
    let _ = app.emit("notice", n);
}

/// Turns the shortcut on or off to match the settings.
pub fn apply_settings(app: &AppHandle) {
    let on = app.state::<SettingsStore>().get().check_shortcut;
    platform::set_hotkey(on);
}

/// Copies a fixed or natural version for you to paste.
pub fn copy(text: &str) -> Result<(), String> {
    platform::copy(text)
}

/// Whether the shortcut is on and Windows gave it to us (another app may own it).
pub fn shortcut_ok() -> bool {
    platform::hotkey_ok()
}

/// Starts listening for the shortcut.
pub fn spawn(app: &AppHandle) {
    let app2 = app.clone();
    platform::spawn_hotkey(app, move || start(&app2, From::Selection));
    apply_settings(app);
}

#[cfg(windows)]
mod platform {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP, WM_HOTKEY};

    use super::{ReadError, choose};

    const HOTKEY_ID: i32 = 0x4d43; // "MC"
    const VK_M: u32 = 0x4D;
    const SET: u32 = WM_APP + 1;

    static THREAD: AtomicU32 = AtomicU32::new(0);
    static REGISTERED: AtomicBool = AtomicBool::new(false);
    static WANTED: OnceLock<std::sync::Mutex<Option<bool>>> = OnceLock::new();

    fn wanted() -> &'static std::sync::Mutex<Option<bool>> {
        WANTED.get_or_init(|| std::sync::Mutex::new(None))
    }

    /// A thread with a message queue that owns the hotkey (Windows sends
    /// WM_HOTKEY to the thread that registered it).
    pub fn spawn_hotkey(_: &tauri::AppHandle, on_press: impl Fn() + Send + Sync + 'static) {
        std::thread::spawn(move || unsafe {
            let mut msg: MSG = std::mem::zeroed();
            // Make the queue exist before anyone posts to it.
            PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
            THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
            // A setting chosen before the thread was ready.
            if let Some(on) = *wanted().lock().unwrap_or_else(|e| e.into_inner()) {
                set_here(on);
            }
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                match msg.message {
                    WM_HOTKEY if msg.wParam as i32 == HOTKEY_ID => on_press(),
                    SET => set_here(msg.wParam != 0),
                    _ => {}
                }
            }
        });
    }

    unsafe fn set_here(on: bool) {
        let now = REGISTERED.load(Ordering::SeqCst);
        if on && !now {
            let ok = unsafe { RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_M) } != 0;
            REGISTERED.store(ok, Ordering::SeqCst);
        } else if !on && now {
            unsafe { UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID) };
            REGISTERED.store(false, Ordering::SeqCst);
        }
    }

    pub fn set_hotkey(on: bool) {
        *wanted().lock().unwrap_or_else(|e| e.into_inner()) = Some(on);
        let t = THREAD.load(Ordering::SeqCst);
        if t != 0 {
            unsafe { PostThreadMessageW(t, SET, on as usize, 0) };
        }
    }

    pub fn hotkey_ok() -> bool {
        REGISTERED.load(Ordering::SeqCst)
    }

    /// The selected text in whatever has keyboard focus, and whether it's in
    /// a box you can type in (your own writing) rather than a page you read.
    pub fn selection() -> Result<(String, bool), ReadError> {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
        use windows::Win32::UI::Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationTextPattern, IUIAutomationValuePattern, UIA_EditControlTypeId, UIA_TextPatternId,
            UIA_ValuePatternId,
        };

        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let ua: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|_| ReadError::Failed)?;
            let el = ua.GetFocusedElement().map_err(|_| ReadError::Failed)?;
            if el.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(true) {
                return Err(ReadError::Password);
            }
            let value = el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok();
            let editable = match &value {
                Some(v) => !v.CurrentIsReadOnly().map(|b| b.as_bool()).unwrap_or(true),
                None => el.CurrentControlType().is_ok_and(|t| t == UIA_EditControlTypeId),
            };
            if let Ok(tp) = el.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
                let mut selected = String::new();
                if let Ok(ranges) = tp.GetSelection() {
                    for i in 0..ranges.Length().unwrap_or(0) {
                        if let Ok(text) = ranges.GetElement(i).and_then(|r| r.GetText(-1)) {
                            selected.push_str(&text.to_string());
                            selected.push(' ');
                        }
                    }
                }
                // Only peek at the whole box when nothing is selected; a
                // little past the limit is enough to know it's too long.
                let whole = if selected.trim().is_empty() {
                    tp.DocumentRange().and_then(|r| r.GetText(super::WHOLE_MAX_CHARS as i32 + 1)).ok().map(|b| b.to_string())
                } else {
                    None
                };
                return choose(&selected, whole.as_deref()).map(|t| (t, editable));
            }
            if let Some(vp) = value {
                let value = vp.CurrentValue().map(|b| b.to_string()).ok();
                return choose("", value.as_deref()).map(|t| (t, editable));
            }
            Err(ReadError::Nothing)
        }
    }

    /// Puts text on the clipboard (when you press Copy in the bubble).
    pub fn copy(text: &str) -> Result<(), String> {
        use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
        use windows_sys::Win32::Foundation::GlobalFree;
        use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
        use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return Err("The clipboard is busy. Try again.".into());
            }
            EmptyClipboard();
            let mem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
            let mut ok = false;
            if !mem.is_null() {
                let ptr = GlobalLock(mem) as *mut u16;
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                    GlobalUnlock(mem);
                    // The clipboard owns the memory once this succeeds.
                    ok = !SetClipboardData(CF_UNICODETEXT as u32, mem).is_null();
                }
                if !ok {
                    GlobalFree(mem);
                }
            }
            CloseClipboard();
            if ok { Ok(()) } else { Err("Couldn't copy it.".into()) }
        }
    }

    /// The text on the clipboard (only when you pick "Check copied text").
    pub fn clipboard() -> Result<String, ReadError> {
        use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard};
        use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
        use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

        unsafe {
            if IsClipboardFormatAvailable(CF_UNICODETEXT as u32) == 0 {
                return Err(ReadError::Nothing);
            }
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return Err(ReadError::Failed);
            }
            let handle = GetClipboardData(CF_UNICODETEXT as u32);
            let mut text = None;
            if !handle.is_null() {
                let ptr = GlobalLock(handle) as *const u16;
                if !ptr.is_null() {
                    let mut len = 0;
                    // Stop a little past the limit: enough to know it's too long.
                    while len < 4 * super::polish::CHECK_MAX_CHARS && *ptr.add(len) != 0 {
                        len += 1;
                    }
                    text = Some(String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len)));
                    GlobalUnlock(handle);
                }
            }
            CloseClipboard();
            let text = text.ok_or(ReadError::Failed)?;
            choose(&text, None).and_then(|t| if t.chars().count() > super::polish::CHECK_MAX_CHARS { Err(ReadError::TooLong) } else { Ok(t) })
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use std::sync::OnceLock;

    use tauri::AppHandle;
    use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

    use super::{ReadError, choose};

    static APP: OnceLock<AppHandle> = OnceLock::new();
    static ON_PRESS: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

    fn keys() -> Shortcut {
        Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyM)
    }

    pub fn spawn_hotkey(app: &AppHandle, on_press: impl Fn() + Send + Sync + 'static) {
        let _ = ON_PRESS.set(Box::new(on_press));
        let _ = APP.set(app.clone());
    }

    pub fn set_hotkey(on: bool) {
        // Wayland gives no app a shortcut of its own.
        let Some(app) = APP.get().filter(|_| !super::shortcut_label().is_empty()) else { return };
        let shortcuts = app.global_shortcut();
        let now = shortcuts.is_registered(keys());
        let done = match (on, now) {
            (true, false) => shortcuts.on_shortcut(keys(), |_, _, event| {
                if let (ShortcutState::Pressed, Some(press)) = (event.state, ON_PRESS.get()) {
                    press();
                }
            }),
            (false, true) => shortcuts.unregister(keys()),
            _ => Ok(()),
        };
        if let Err(e) = done {
            eprintln!("[check] the shortcut isn't available: {e}");
        }
    }

    pub fn hotkey_ok() -> bool {
        APP.get().is_some_and(|app| !super::shortcut_label().is_empty() && app.global_shortcut().is_registered(keys()))
    }

    pub fn copy(text: &str) -> Result<(), String> {
        let mut board = arboard::Clipboard::new().map_err(|e| e.to_string())?;
        #[cfg(target_os = "linux")]
        {
            // On Linux the app that copied has to keep the text until it's pasted.
            use arboard::SetExtLinux;
            let text = text.to_string();
            std::thread::spawn(move || board.set().wait().text(text));
            Ok(())
        }
        #[cfg(not(target_os = "linux"))]
        board.set_text(text).map_err(|_| "Couldn't copy it.".to_string())
    }

    pub fn clipboard() -> Result<String, ReadError> {
        let text = arboard::Clipboard::new().map_err(|_| ReadError::Failed)?.get_text().map_err(|_| ReadError::Nothing)?;
        let text = choose(&text, None)?;
        if text.chars().count() > super::polish::CHECK_MAX_CHARS { Err(ReadError::TooLong) } else { Ok(text) }
    }

    /// On Linux, what's selected anywhere is on the "primary" clipboard (the
    /// one the middle button pastes). It doesn't say whether it's your writing.
    #[cfg(target_os = "linux")]
    pub fn selection() -> Result<(String, bool), ReadError> {
        use arboard::{GetExtLinux, LinuxClipboardKind};
        let text = arboard::Clipboard::new()
            .map_err(|_| ReadError::Failed)?
            .get()
            .clipboard(LinuxClipboardKind::Primary)
            .text()
            .map_err(|_| ReadError::Nothing)?;
        choose(&text, None).map(|t| (t, false))
    }

    /// Asks the focused element through the accessibility interface, as
    /// screen readers do. macOS asks you to allow that the first time.
    #[cfg(target_os = "macos")]
    pub fn selection() -> Result<(String, bool), ReadError> {
        use core_foundation::base::{CFType, CFTypeRef, TCFType};
        use core_foundation::boolean::CFBoolean;
        use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
        use core_foundation::string::{CFString, CFStringRef};

        #[link(name = "ApplicationServices", kind = "framework")]
        unsafe extern "C" {
            fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
            fn AXUIElementCreateSystemWide() -> CFTypeRef;
            fn AXUIElementCopyAttributeValue(el: CFTypeRef, name: CFStringRef, value: *mut CFTypeRef) -> i32;
            fn AXUIElementIsAttributeSettable(el: CFTypeRef, name: CFStringRef, out: *mut u8) -> i32;
        }
        let get = |el: &CFType, name: &'static str| -> Option<CFType> {
            let mut out: CFTypeRef = std::ptr::null();
            let name = CFString::from_static_string(name);
            // SAFETY: a live element, and a value we own once it's returned.
            unsafe {
                let ok = AXUIElementCopyAttributeValue(el.as_CFTypeRef(), name.as_concrete_TypeRef(), &mut out) == 0;
                (ok && !out.is_null()).then(|| CFType::wrap_under_create_rule(out))
            }
        };
        let text = |el: &CFType, name| get(el, name).and_then(|v| v.downcast::<CFString>()).map(|s| s.to_string());

        let ask = CFDictionary::from_CFType_pairs(&[(
            CFString::from_static_string("AXTrustedCheckOptionPrompt").as_CFType(),
            CFBoolean::true_value().as_CFType(),
        )]);
        // SAFETY: plain calls with objects that live through them.
        unsafe {
            if !AXIsProcessTrustedWithOptions(ask.as_concrete_TypeRef()) {
                return Err(ReadError::NotAllowed);
            }
            let system = CFType::wrap_under_create_rule(AXUIElementCreateSystemWide());
            let el = get(&system, "AXFocusedUIElement").ok_or(ReadError::Failed)?;
            if text(&el, "AXSubrole").as_deref() == Some("AXSecureTextField") {
                return Err(ReadError::Password);
            }
            let mut settable = 0u8;
            let value = CFString::from_static_string("AXValue");
            let editable = AXUIElementIsAttributeSettable(el.as_CFTypeRef(), value.as_concrete_TypeRef(), &mut settable) == 0 && settable != 0;
            let selected = text(&el, "AXSelectedText").unwrap_or_default();
            let whole = if selected.trim().is_empty() && editable { text(&el, "AXValue") } else { None };
            choose(&selected, whole.as_deref()).map(|t| (t, editable))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_writing_and_translates_reading() {
        assert_eq!(decide("I has a car.", true), Help::Check);
        assert_eq!(decide("The lease ends on May 1.", false), Help::Translate);
        assert_eq!(decide("我想租一个房间", true), Help::Translate);
        assert_eq!(single_word(" deadline, "), Some("deadline"));
        assert_eq!(single_word("meet the deadline"), None);
        assert_eq!(single_word("2024"), None);
    }

    #[test]
    fn uses_the_selection_or_a_short_field() {
        assert_eq!(choose("  I has a car. ", Some("whatever")).unwrap(), "I has a car.");
        assert_eq!(choose("", Some("see you tmr, i will bring the book")).unwrap(), "see you tmr, i will bring the book");
        assert_eq!(choose("", Some(&"word ".repeat(200))), Err(ReadError::Nothing));
        // A note of several lines with nothing selected: maybe the app hid the selection.
        assert_eq!(choose("", Some("https://house.51.ca/rental/693146\nleave it as is")), Err(ReadError::Nothing));
        assert_eq!(choose("", Some("   ")), Err(ReadError::Nothing));
        assert_eq!(choose("", None), Err(ReadError::Nothing));
        assert_eq!(choose("\u{fffc}", None), Err(ReadError::Nothing));
    }

    /// Waits until a window whose title contains MOCHI_WAIT_FOR is in front,
    /// gives you 4 seconds to select something, then prints everything UI
    /// Automation reports about the focused element. Run with:
    /// MOCHI_WAIT_FOR=Typora cargo test -- --ignored diagnose_focus --nocapture
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn diagnose_focus() {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
        use windows::Win32::UI::Accessibility::*;
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};

        let want = std::env::var("MOCHI_WAIT_FOR").unwrap_or_default();
        let title = || unsafe {
            let mut buf = [0u16; 256];
            let n = GetWindowTextW(GetForegroundWindow(), buf.as_mut_ptr(), 256);
            String::from_utf16_lossy(&buf[..n.max(0) as usize])
        };
        let start = std::time::Instant::now();
        while !title().contains(&want) {
            assert!(start.elapsed().as_secs() < 600, "the window never came to the front");
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        println!("front: {}", title());
        std::thread::sleep(std::time::Duration::from_secs(4));
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let ua: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            let el = ua.GetFocusedElement().unwrap();
            println!(
                "focused: type {:?} class {:?} framework {:?} name {:?}",
                el.CurrentControlType().map(|t| t.0),
                el.CurrentClassName().map(|b| b.to_string()),
                el.CurrentFrameworkId().map(|b| b.to_string()),
                el.CurrentName().map(|b| b.to_string().chars().take(80).collect::<String>())
            );
            match el.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
                Ok(tp) => {
                    let ranges = tp.GetSelection().unwrap();
                    let n = ranges.Length().unwrap_or(0);
                    println!("selection ranges: {n}");
                    for i in 0..n {
                        let r = ranges.GetElement(i).unwrap();
                        println!("  [{i}] {:?}", r.GetText(-1).map(|b| b.to_string()));
                        if let Ok(e) = r.GetEnclosingElement() {
                            println!("      enclosing: type {:?} name {:?}", e.CurrentControlType().map(|t| t.0), e.CurrentName().map(|b| b.to_string().chars().take(60).collect::<String>()));
                        }
                    }
                    println!("document: {:?}", tp.DocumentRange().and_then(|r| r.GetText(400)).map(|b| b.to_string()));
                }
                Err(e) => println!("no TextPattern: {e}"),
            }
            if let Ok(vp) = el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
                println!("value: {:?}", vp.CurrentValue().map(|b| b.to_string().chars().take(200).collect::<String>()));
            }
            println!("reads as: {:?}", platform::selection());
        }
    }

    /// Reads whatever is selected in the focused app after 3 seconds. Run with:
    /// cargo test -- --ignored live_selection --nocapture
    #[test]
    #[ignore]
    fn live_selection() {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let t = std::time::Instant::now();
        println!("{:?} in {} ms", platform::selection(), t.elapsed().as_millis());
    }
}
