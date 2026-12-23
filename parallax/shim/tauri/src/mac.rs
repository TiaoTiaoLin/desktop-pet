//! The real windows on macOS. All on the main thread.
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{class, msg_send};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use parallax::gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::window::{Monitor, PhysicalPosition, PhysicalRect, PhysicalSize};

const NIL: *mut AnyObject = std::ptr::null_mut();

pub fn of(window: &Window) -> usize {
    let Ok(RawWindowHandle::AppKit(h)) = HasWindowHandle::window_handle(window).map(|h| h.as_raw()) else { return 0 };
    let view = h.ns_view.as_ptr() as *mut AnyObject;
    // SAFETY: Parallax's own live view.
    let win: *mut AnyObject = unsafe { msg_send![view, window] };
    win as usize
}

/// SAFETY for every call below: `w` is an open window's (see WebviewWindow::native).
fn ns(w: usize) -> *mut AnyObject {
    w as *mut AnyObject
}

/// A floating window is only what's drawn in it: no shadow, border or round
/// corners, which show as a thin line around an empty one.
pub fn bare(w: usize) {
    const NONACTIVATING_PANEL: usize = 1 << 7;
    unsafe {
        let _: () = msg_send![ns(w), setStyleMask: NONACTIVATING_PANEL];
        let _: () = msg_send![ns(w), setHasShadow: false];
    }
}

pub fn show(w: usize, on: bool) {
    unsafe {
        if on {
            let _: () = msg_send![ns(w), orderFrontRegardless];
        } else {
            let _: () = msg_send![ns(w), orderOut: NIL];
        }
    }
}

pub fn unminimize(w: usize) {
    unsafe {
        let _: () = msg_send![ns(w), deminiaturize: NIL];
    }
}

pub fn focus(w: usize) {
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, activateIgnoringOtherApps: true];
        let _: () = msg_send![ns(w), makeKeyAndOrderFront: NIL];
    }
}

pub fn pass_clicks(w: usize, on: bool) {
    unsafe {
        let _: () = msg_send![ns(w), setIgnoresMouseEvents: on];
    }
}

fn screens() -> Vec<*mut AnyObject> {
    let class: &AnyClass = class!(NSScreen);
    unsafe {
        let list: *mut AnyObject = msg_send![class, screens];
        let n: usize = msg_send![list, count];
        (0..n).map(|i| msg_send![list, objectAtIndex: i]).collect()
    }
}

/// macOS measures up from the bottom of the first screen; Mochi, down from its top.
fn flip() -> f64 {
    screens().first().map_or(0.0, |&s| {
        let f: NSRect = unsafe { msg_send![s, frame] };
        f.size.height
    })
}

pub fn place(w: usize, (x, y): (f64, f64)) {
    let to = NSPoint::new(x, flip() - y);
    unsafe {
        let _: () = msg_send![ns(w), setFrameTopLeftPoint: to];
    }
}

pub fn resize(w: usize, (width, height): (f64, f64)) {
    unsafe {
        let f: NSRect = msg_send![ns(w), frame];
        let top = f.origin.y + f.size.height;
        let to = NSRect::new(NSPoint::new(f.origin.x, top - height), NSSize::new(width, height));
        let _: () = msg_send![ns(w), setFrame: to, display: true];
    }
}

pub fn monitors() -> Vec<Monitor> {
    let flip = flip();
    screens()
        .into_iter()
        .map(|s| unsafe {
            let scale: f64 = msg_send![s, backingScaleFactor];
            let name: *mut NSString = msg_send![s, localizedName];
            let rect = |r: NSRect| PhysicalRect {
                position: PhysicalPosition::new((r.origin.x * scale).round() as i32, ((flip - r.origin.y - r.size.height) * scale).round() as i32),
                size: PhysicalSize::new((r.size.width * scale).round() as u32, (r.size.height * scale).round() as u32),
            };
            Monitor {
                name: name.as_ref().map(|n| n.to_string()).unwrap_or_default(),
                full: rect(msg_send![s, frame]),
                work: rect(msg_send![s, visibleFrame]),
                scale,
            }
        })
        .collect()
}
