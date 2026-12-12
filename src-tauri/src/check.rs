//! "Check this": select some English you wrote in any app and press
//! Ctrl+Alt+M (or copy it and pick "Check copied text" from the hover bar).
//! Mochi reads just that text, at that moment, and the local AI marks real
//! mistakes and offers one natural way to say it.
//!
//! The selection is read through UI Automation, the interface screen readers
//! use: your clipboard is left alone, and password fields are never read.
//! Nothing watches your typing; the shortcut is the only trigger.

use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::notice::Notice;
use crate::settings::SettingsStore;
use crate::words::polish::{self, Mistake};

pub const SHORTCUT_LABEL: &str = "Ctrl+Alt+M";

/// What the bubble shows for a check.
#[derive(Clone, Debug, Serialize)]
pub struct CheckView {
    pub text: String,
    pub mistakes: Vec<Mistake>,
    pub corrected: String,
    pub rewrite: String,
}

/// Where the text comes from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum From {
    Selection,
    Clipboard,
}

/// Why there's nothing to check.
#[derive(Debug, PartialEq)]
pub enum ReadError {
    Password,
    Nothing,
    TooLong,
    Failed,
}

impl ReadError {
    fn message(&self, from: From) -> String {
        match (self, from) {
            (ReadError::Password, _) => "That's a password box, so I didn't read it.".into(),
            (ReadError::TooLong, _) => "That's a lot! Select a sentence or two and I'll check those.".into(),
            (ReadError::Nothing, From::Clipboard) => "There's no text on your clipboard. Copy what you wrote, then ask me again.".into(),
            (ReadError::Nothing | ReadError::Failed, From::Selection) => format!(
                "I couldn't see any selected text. Select what you wrote and press {SHORTCUT_LABEL}. \
                 Some apps (like WeChat) don't share it with me: copy it instead and pick “Check copied text” from my menu."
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

/// Picks the text to check from what's selected, or from the whole box when
/// nothing is selected and it's one short line (a chat box). Some apps
/// report an empty selection even when text is highlighted, so a longer or
/// multi-line box is never checked whole: that would check the wrong text.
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

/// A check is under way: another press waits for it.
static CHECKING: AtomicBool = AtomicBool::new(false);

/// Reads the text and checks it, telling you in Mochi's bubble.
pub fn start(app: &AppHandle, from: From) {
    if CHECKING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        run(&app, from).await;
        CHECKING.store(false, Ordering::SeqCst);
    });
}

async fn run(app: &AppHandle, from: From) {
    let read = tauri::async_runtime::spawn_blocking(move || match from {
        From::Selection => platform::selection(),
        From::Clipboard => platform::clipboard(),
    })
    .await
    .unwrap_or(Err(ReadError::Failed));
    let text = match read {
        Ok(t) => t,
        Err(e) => return say(app, Notice::new("check", "📝", e.message(from)).button("dismiss", "OK")),
    };
    say(app, Notice::new("check", "📝", "Reading what you wrote…").button("dismiss", "OK"));
    match polish::check_any(app, &text).await {
        Ok(f) => {
            let line = if f.mistakes.is_empty() { "Looks right to me!" } else { "Here's what I'd fix:" };
            let view = CheckView { text, mistakes: f.mistakes, corrected: f.corrected, rewrite: f.rewrite };
            // With a hop, like other notices: the check is ready.
            crate::notice::show(app, Notice::new("check", "📝", line).check(view).button("dismiss", "Thanks!"));
        }
        Err(e) => say(app, Notice::new("check", "📝", e).button("dismiss", "OK")),
    }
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
    platform::spawn_hotkey(move || start(&app2, From::Selection));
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
    pub fn spawn_hotkey(on_press: impl Fn() + Send + 'static) {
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

    /// The selected text in whatever has keyboard focus, via UI Automation.
    pub fn selection() -> Result<String, ReadError> {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
        use windows::Win32::UI::Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationTextPattern, IUIAutomationValuePattern, UIA_TextPatternId, UIA_ValuePatternId,
        };

        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let ua: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|_| ReadError::Failed)?;
            let el = ua.GetFocusedElement().map_err(|_| ReadError::Failed)?;
            if el.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(true) {
                return Err(ReadError::Password);
            }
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
                return choose(&selected, whole.as_deref());
            }
            if let Ok(vp) = el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
                let value = vp.CurrentValue().map(|b| b.to_string()).ok();
                return choose("", value.as_deref());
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
    pub fn copy(_: &str) -> Result<(), String> {
        Err("Copying is only supported on Windows for now.".into())
    }
    use super::ReadError;
    pub fn spawn_hotkey(_: impl Fn() + Send + 'static) {}
    pub fn set_hotkey(_: bool) {}
    pub fn hotkey_ok() -> bool {
        false
    }
    pub fn selection() -> Result<String, ReadError> {
        Err(ReadError::Failed)
    }
    pub fn clipboard() -> Result<String, ReadError> {
        Err(ReadError::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
