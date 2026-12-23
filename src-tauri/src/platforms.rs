//! Window tops Mochi can stand on: the visible part of each app window's top
//! edge, in physical screen pixels.

/// An app window's visible frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WinRect {
    pub hwnd: isize,
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// A stretch of a window's top edge that nothing covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Platform {
    pub hwnd: isize,
    pub y: f64,
    pub left: f64,
    pub right: f64,
}

/// The uncovered parts of each window's top edge, at least `min_width` wide.
/// `windows` is in z-order, top-most first.
pub fn visible_tops(windows: &[WinRect], min_width: f64) -> Vec<Platform> {
    let mut out = Vec::new();
    for (i, w) in windows.iter().enumerate() {
        let mut spans = vec![(w.left, w.right)];
        for above in &windows[..i] {
            if above.top <= w.top && above.bottom > w.top {
                spans = subtract(&spans, above.left, above.right);
            }
        }
        out.extend(
            spans
                .into_iter()
                .filter(|(l, r)| r - l >= min_width)
                .map(|(left, right)| Platform { hwnd: w.hwnd, y: w.top, left, right }),
        );
    }
    out
}

/// Removes [cut_l, cut_r) from each span.
fn subtract(spans: &[(f64, f64)], cut_l: f64, cut_r: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for &(l, r) in spans {
        if cut_r <= l || cut_l >= r {
            out.push((l, r));
            continue;
        }
        if cut_l > l {
            out.push((l, cut_l));
        }
        if cut_r < r {
            out.push((cut_r, r));
        }
    }
    out
}

#[cfg(windows)]
pub use win::{rect, scan};

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};

    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GetClassNameW, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowThreadProcessId,
        IsIconic, IsWindow, IsWindowVisible, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    };

    use super::WinRect;

    /// The desktop, taskbars and similar shell surfaces are not windows to stand on.
    const SHELL_CLASSES: &[&str] = &["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

    /// Every visible app window except our own, top-most first.
    pub fn scan() -> Vec<WinRect> {
        let mut hwnds: Vec<HWND> = Vec::new();
        unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
            let list = unsafe { &mut *(data as *mut Vec<HWND>) };
            list.push(hwnd);
            1
        }
        unsafe {
            EnumWindows(Some(collect), &mut hwnds as *mut _ as LPARAM);
        }
        let own = unsafe { GetCurrentProcessId() };
        hwnds.into_iter().filter(|&h| is_app_window(h, own)).filter_map(|h| rect_of(h)).collect()
    }

    /// The window's current frame, or None once it is closed, hidden or minimized.
    pub fn rect(hwnd: isize) -> Option<WinRect> {
        let h = hwnd as HWND;
        let shown = unsafe { IsWindow(h) != 0 && IsWindowVisible(h) != 0 && IsIconic(h) == 0 };
        if shown { rect_of(h) } else { None }
    }

    fn is_app_window(h: HWND, own_pid: u32) -> bool {
        unsafe {
            if IsWindowVisible(h) == 0 || IsIconic(h) != 0 || GetWindowTextLengthW(h) == 0 {
                return false;
            }
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            if ex & (WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) != 0 {
                return false;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            if pid == own_pid {
                return false;
            }
            // Suspended or virtual-desktop-hidden apps are "visible" but cloaked.
            let mut cloaked: u32 = 0;
            let hr = DwmGetWindowAttribute(
                h,
                DWMWA_CLOAKED as u32,
                &mut cloaked as *mut _ as *mut c_void,
                size_of::<u32>() as u32,
            );
            if hr == 0 && cloaked != 0 {
                return false;
            }
            let mut class = [0u16; 64];
            let n = GetClassNameW(h, class.as_mut_ptr(), class.len() as i32);
            let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
            !SHELL_CLASSES.contains(&class.as_str())
        }
    }

    fn rect_of(h: HWND) -> Option<WinRect> {
        let mut r: RECT = unsafe { zeroed() };
        // The visible frame, without the invisible resize borders.
        let hr = unsafe {
            DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut r as *mut _ as *mut c_void, size_of::<RECT>() as u32)
        };
        (hr == 0 && r.right > r.left && r.bottom > r.top).then(|| WinRect {
            hwnd: h as isize,
            left: r.left as f64,
            top: r.top as f64,
            right: r.right as f64,
            bottom: r.bottom as f64,
        })
    }
}

#[cfg(target_os = "macos")]
pub use crate::mac_windows::{rect, scan};

/// Wayland keeps where windows are to itself, so on Linux Mochi stays on the floor.
#[cfg(target_os = "linux")]
pub fn scan() -> Vec<WinRect> {
    Vec::new()
}

#[cfg(target_os = "linux")]
pub fn rect(_: isize) -> Option<WinRect> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(hwnd: isize, left: f64, top: f64, right: f64, bottom: f64) -> WinRect {
        WinRect { hwnd, left, top, right, bottom }
    }

    #[test]
    fn a_window_in_front_hides_part_of_the_edge_behind() {
        // Window 1 in front covers x 300..600 across window 2's top edge (y 200).
        let wins = [w(1, 300.0, 100.0, 600.0, 500.0), w(2, 100.0, 200.0, 900.0, 700.0)];
        let tops = visible_tops(&wins, 50.0);
        assert_eq!(tops[0], Platform { hwnd: 1, y: 100.0, left: 300.0, right: 600.0 });
        assert_eq!(&tops[1..], &[
            Platform { hwnd: 2, y: 200.0, left: 100.0, right: 300.0 },
            Platform { hwnd: 2, y: 200.0, left: 600.0, right: 900.0 },
        ]);
    }

    #[test]
    fn windows_below_the_edge_or_slivers_dont_count() {
        // Window 1 starts below window 2's top edge, so it doesn't cover it.
        let wins = [w(1, 0.0, 300.0, 1000.0, 800.0), w(2, 100.0, 200.0, 900.0, 700.0)];
        assert_eq!(visible_tops(&wins, 50.0)[1], Platform { hwnd: 2, y: 200.0, left: 100.0, right: 900.0 });
        // A 20 px sliver left between two windows is too narrow to stand on.
        let wins = [w(1, 0.0, 0.0, 400.0, 900.0), w(2, 420.0, 0.0, 900.0, 900.0), w(3, 380.0, 200.0, 440.0, 700.0)];
        assert!(visible_tops(&wins, 50.0).iter().all(|p| p.hwnd != 3));
    }
}
