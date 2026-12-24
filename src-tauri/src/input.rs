//! Global mouse state that the webview cannot see once the cursor leaves the window.

use std::sync::atomic::{AtomicU64, Ordering};

/// The scale factor of the screen Mochi is on. macOS and Wayland speak in
/// logical pixels; the pet loop works in physical ones.
static SCALE: AtomicU64 = AtomicU64::new(0x3FF0_0000_0000_0000); // 1.0

pub fn set_scale(dpi: f64) {
    SCALE.store(dpi.to_bits(), Ordering::Relaxed);
}

#[cfg_attr(windows, allow(dead_code))]
pub fn scale() -> f64 {
    f64::from_bits(SCALE.load(Ordering::Relaxed))
}

pub use os::{cursor_position, idle_seconds, left_button_down};

#[cfg(windows)]
mod os {
    pub fn left_button_down() -> bool {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
        // The high bit is set while the button is held.
        unsafe { (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0 }
    }

    /// Where the cursor is, in physical screen pixels. Asked of Windows directly:
    /// going through the app would wake its window thread on every frame.
    pub fn cursor_position() -> Option<(f64, f64)> {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut p = POINT { x: 0, y: 0 };
        (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x as f64, p.y as f64))
    }

    /// Seconds since the last keyboard or mouse input anywhere on the system.
    pub fn idle_seconds() -> Option<u64> {
        use windows_sys::Win32::System::SystemInformation::GetTickCount;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
        let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        unsafe {
            if GetLastInputInfo(&mut info) == 0 {
                return None;
            }
            // Both are millisecond tick counts; wrapping_sub survives the 49-day rollover.
            Some((GetTickCount().wrapping_sub(info.dwTime) / 1000) as u64)
        }
    }
}

/// CoreGraphics answers all three from any thread, with no permission needed.
#[cfg(target_os = "macos")]
mod os {
    use core_graphics::geometry::CGPoint;

    type Ref = *const std::ffi::c_void;

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreate(source: Ref) -> Ref;
        fn CGEventGetLocation(event: Ref) -> CGPoint;
        fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
        fn CGEventSourceSecondsSinceLastEventType(state: i32, event: u32) -> f64;
        fn CFRelease(what: Ref);
    }
    /// The state of the whole login session, whoever made the events.
    const SESSION: i32 = 0;
    const LEFT: u32 = 0;
    const ANY_INPUT: u32 = !0;

    pub fn left_button_down() -> bool {
        unsafe { CGEventSourceButtonState(SESSION, LEFT) }
    }

    pub fn cursor_position() -> Option<(f64, f64)> {
        // SAFETY: the event is ours, and released once read.
        let p = unsafe {
            let event = CGEventCreate(std::ptr::null());
            if event.is_null() {
                return None;
            }
            let p = CGEventGetLocation(event);
            CFRelease(event);
            p
        };
        let s = super::scale();
        Some((p.x * s, p.y * s))
    }

    pub fn idle_seconds() -> Option<u64> {
        let secs = unsafe { CGEventSourceSecondsSinceLastEventType(SESSION, ANY_INPUT) };
        (secs.is_finite() && secs >= 0.0).then_some(secs as u64)
    }
}

#[cfg(target_os = "linux")]
mod os {
    use crate::desktop::linux;

    pub fn left_button_down() -> bool {
        linux::button_down()
    }
    pub fn cursor_position() -> Option<(f64, f64)> {
        linux::cursor()
    }
    pub fn idle_seconds() -> Option<u64> {
        linux::idle_seconds()
    }
}
