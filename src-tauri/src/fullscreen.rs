//! Is a fullscreen game, video or presentation up? Mochi steps aside then
//! (see pet.rs), and stops listening for "Hi Mochi" (wake.rs).
//!
//! Two signs, either is enough: Windows' own "busy" state (exclusive
//! fullscreen games, presentations), and the active window covering its
//! whole monitor (borderless games and fullscreen video, on any monitor).
//! A maximized window only fills the work area, so it doesn't count.

/// A window's or monitor's edges, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edges {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// The window covers the whole monitor (games often overhang it a little).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn covers(window: Edges, monitor: Edges) -> bool {
    window.left <= monitor.left && window.top <= monitor.top && window.right >= monitor.right && window.bottom >= monitor.bottom
}

/// Windows that fill the screen without being an app you're using.
#[cfg_attr(not(windows), allow(dead_code))]
fn is_desktop(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow")
}

#[cfg(windows)]
pub fn active() -> bool {
    busy() || foreground_fills_monitor().is_some()
}

#[cfg(target_os = "macos")]
pub fn active() -> bool {
    crate::mac_windows::fullscreen()
}

/// On Wayland a fullscreen app covers Mochi by itself (see desktop.rs).
#[cfg(target_os = "linux")]
pub fn active() -> bool {
    false
}

/// The screens with something fullscreen on them.
pub fn screens(screens: &[crate::screens::Screen]) -> Vec<bool> {
    use crate::screens::{Area, filled};
    #[allow(unused_mut)]
    let mut windows: Vec<Area> =
        crate::platforms::scan().iter().map(|r| Area { left: r.left, top: r.top, right: r.right, bottom: r.bottom }).collect();
    // A game may have no title or say it's fullscreen only to Windows.
    #[cfg(windows)]
    match foreground_fills_monitor() {
        Some(e) => windows.insert(0, Area { left: e.left as f64, top: e.top as f64, right: e.right as f64, bottom: e.bottom as f64 }),
        None if busy() => return vec![true; screens.len()],
        None => {}
    }
    filled(screens, &windows)
}

/// Windows says a fullscreen app (or presentation mode) is running.
#[cfg(windows)]
fn busy() -> bool {
    use windows_sys::Win32::UI::Shell::{
        QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    };
    let mut state = 0;
    // SAFETY: writes one integer.
    let ok = unsafe { SHQueryUserNotificationState(&mut state) } == 0;
    ok && matches!(state, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
}

/// The window you're using covers its whole monitor, and isn't the desktop
/// or one of Mochi's own.
#[cfg(windows)]
fn foreground_fills_monitor() -> Option<Edges> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONULL};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    };
    // SAFETY: plain queries on the foreground window, with buffers sized as passed.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == std::process::id() {
            return None;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        if n > 0 && is_desktop(&String::from_utf16_lossy(&class[..n as usize])) {
            return None;
        }
        let mut rect: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return None;
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL);
        if monitor.is_null() {
            return None;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        let edges = |r: RECT| Edges { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
        covers(edges(rect), edges(info.rcMonitor)).then(|| edges(info.rcMonitor))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Edges = Edges { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn a_window_filling_the_monitor_is_fullscreen() {
        assert!(covers(SCREEN, SCREEN));
        // Games often overhang the edges a little.
        assert!(covers(Edges { left: -8, top: -8, right: 1928, bottom: 1088 }, SCREEN));
    }

    #[test]
    fn a_maximized_window_leaves_the_taskbar_so_it_isnt() {
        assert!(!covers(Edges { left: 0, top: 0, right: 1920, bottom: 1032 }, SCREEN));
        assert!(!covers(Edges { left: 200, top: 100, right: 1200, bottom: 800 }, SCREEN));
    }

    #[test]
    fn on_a_second_monitor_too() {
        let second = Edges { left: 1920, top: 0, right: 4480, bottom: 1440 };
        assert!(covers(second, second));
        assert!(!covers(SCREEN, second));
    }

    #[test]
    fn the_desktop_itself_doesnt_count() {
        assert!(is_desktop("Progman") && is_desktop("WorkerW"));
        assert!(!is_desktop("UnityWndClass"));
    }

    /// Run with a game or video fullscreen to see what Mochi sees.
    #[test]
    #[ignore]
    fn diagnose_now() {
        #[cfg(windows)]
        println!("busy: {}, foreground fills its monitor: {:?}", busy(), foreground_fills_monitor());
    }
}
