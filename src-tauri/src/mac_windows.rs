//! The windows on a Mac's screen, from the window server. Reading their
//! frames needs no permission (their titles and pictures would).

use core_foundation::base::{CFType, TCFType};
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use core_graphics::display::CGDisplay;
use core_graphics::geometry::CGRect;
use core_graphics::window::{
    copy_window_info, kCGNullWindowID, kCGWindowAlpha, kCGWindowBounds, kCGWindowIsOnscreen, kCGWindowLayer, kCGWindowListExcludeDesktopElements,
    kCGWindowListOptionIncludingWindow, kCGWindowListOptionOnScreenOnly, kCGWindowNumber, kCGWindowOwnerName, kCGWindowOwnerPID,
};

use crate::platforms::WinRect;

pub struct Window {
    pub id: u32,
    pub pid: i64,
    pub app: String,
    layer: i64,
    alpha: f64,
    shown: bool,
    /// In points, from the main screen's top left.
    pub frame: CGRect,
}

fn read(option: u32, relative_to: u32) -> Vec<Window> {
    let Some(list) = copy_window_info(option, relative_to) else { return Vec::new() };
    list.iter()
        .filter_map(|item| {
            // SAFETY: the window list is an array of dictionaries keyed by strings.
            let d: CFDictionary<CFString, CFType> = unsafe { TCFType::wrap_under_get_rule(*item as _) };
            let get = |key: CFStringRef| d.find(key).map(|v| v.clone());
            let num = |key: CFStringRef| get(key).and_then(|v| v.downcast::<CFNumber>()).and_then(|n| n.to_f64());
            let bounds = get(unsafe { kCGWindowBounds })?.downcast::<CFDictionary>()?;
            Some(Window {
                id: num(unsafe { kCGWindowNumber })? as u32,
                pid: num(unsafe { kCGWindowOwnerPID })? as i64,
                app: get(unsafe { kCGWindowOwnerName }).and_then(|v| v.downcast::<CFString>()).map(|s| s.to_string()).unwrap_or_default(),
                layer: num(unsafe { kCGWindowLayer }).unwrap_or(0.0) as i64,
                alpha: num(unsafe { kCGWindowAlpha }).unwrap_or(1.0),
                shown: get(unsafe { kCGWindowIsOnscreen }).is_some(),
                frame: CGRect::from_dict_representation(&bounds)?,
            })
        })
        .collect()
}

/// Other apps' ordinary windows, front to back.
pub fn apps() -> Vec<Window> {
    let own = std::process::id() as i64;
    read(kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID)
        .into_iter()
        .filter(|w| w.layer == 0 && w.pid != own && w.alpha > 0.05 && w.frame.size.width > 60.0 && w.frame.size.height > 40.0)
        .collect()
}

fn rect_of(w: &Window) -> WinRect {
    let s = crate::input::scale();
    let f = &w.frame;
    WinRect {
        hwnd: w.id as isize,
        left: f.origin.x * s,
        top: f.origin.y * s,
        right: (f.origin.x + f.size.width) * s,
        bottom: (f.origin.y + f.size.height) * s,
    }
}

pub fn scan() -> Vec<WinRect> {
    apps().iter().map(rect_of).collect()
}

/// The window's current frame, or None once it is closed, hidden or minimized.
pub fn rect(id: isize) -> Option<WinRect> {
    read(kCGWindowListOptionIncludingWindow, id as u32).iter().find(|w| w.id as isize == id && w.shown).map(rect_of)
}

/// The frontmost window covers a whole screen, menu bar and all.
pub fn fullscreen() -> bool {
    let windows = apps();
    let Some(front) = windows.first() else { return false };
    let f = &front.frame;
    CGDisplay::active_displays().unwrap_or_default().into_iter().any(|d| {
        let b = CGDisplay::new(d).bounds();
        f.origin.x <= b.origin.x
            && f.origin.y <= b.origin.y
            && f.origin.x + f.size.width >= b.origin.x + b.size.width
            && f.origin.y + f.size.height >= b.origin.y + b.size.height
    })
}
