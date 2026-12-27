//! What each desktop does differently: how Mochi's windows float, what
//! passes clicks through, and what this computer can offer (see `info`).
//!
//! - Windows: layered always-on-top windows; the original.
//! - macOS: floating panels at three window levels, on every Space.
//! - Linux on Wayland: layer-shell surfaces (KDE Plasma, Sway, Hyprland,
//!   COSMIC and others). GNOME has no layer-shell, so there Mochi runs
//!   through XWayland, which GNOME does let float and be transparent.

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// What this computer offers, for the windows' wording and settings.
#[derive(Clone, Serialize)]
pub struct Info {
    pub os: &'static str,
    /// The "check this" shortcut's keys, or empty where apps can't have one.
    pub shortcut: &'static str,
    /// Mochi can look at the screen.
    pub look: bool,
    /// Mochi can read a word it's held over.
    pub pick_words: bool,
    /// Mochi can read the text selected in another app.
    pub selection: bool,
    /// Mochi can tell when a fullscreen app is up.
    pub fullscreen: bool,
    /// The webview must say where the pointer is: this desktop won't.
    pub pointer: bool,
}

#[tauri::command]
pub fn platform_info() -> Info {
    #[cfg(windows)]
    return Info { os: "windows", shortcut: "Ctrl+Alt+M", look: true, pick_words: true, selection: true, fullscreen: true, pointer: false };
    #[cfg(target_os = "macos")]
    return Info { os: "macos", shortcut: "⌃⌥M", look: true, pick_words: false, selection: true, fullscreen: true, pointer: false };
    #[cfg(target_os = "linux")]
    return Info {
        os: "linux",
        shortcut: if linux::kind() == linux::Kind::X11 { "Ctrl+Alt+M" } else { "" },
        look: crate::screen::can_look(),
        pick_words: false,
        selection: true,
        fullscreen: false,
        pointer: linux::kind() != linux::Kind::X11,
    };
}

/// Which of Mochi's floating windows this is, back to front.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    /// The garden and the trail scenery: drawn only, never clicked.
    Scenery,
    Toy,
    Pet,
}

/// Before anything else: picks how to draw on this desktop.
pub fn prepare() {
    #[cfg(target_os = "linux")]
    linux::prepare();
}

/// Makes a hidden window float the way this desktop wants. Call it on the
/// main thread, before the window first shows.
pub fn float(win: &WebviewWindow, layer: Layer) {
    #[cfg(target_os = "macos")]
    mac::float(win, layer);
    #[cfg(target_os = "linux")]
    linux::float(win, layer);
    #[cfg(windows)]
    let _ = (win, layer);
}

/// Makes one of Mochi's extra floating windows, hidden: the toy, the garden
/// or the trail. Each is a web page of its own (some 20 MB), so they're made
/// when first needed. Not for the main thread: it waits for it.
pub fn overlay(app: &AppHandle, label: &str, title: &str, (w, h): (f64, f64), layer: Layer) -> Option<WebviewWindow> {
    if let Some(win) = app.get_webview_window(label) {
        return Some(win);
    }
    let win = WebviewWindowBuilder::new(app, label, WebviewUrl::App(format!("index.html?view={label}").into()))
        .title(title)
        .inner_size(w, h)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .accept_first_mouse(true)
        .visible(false)
        .build()
        .map_err(|e| eprintln!("[desktop] no {label} window: {e}"))
        .ok()?;
    let w2 = win.clone();
    let _ = app.run_on_main_thread(move || float(&w2, layer));
    Some(win)
}

/// Opens a folder or a web page in the usual app for it.
pub fn open(what: &std::ffi::OsStr) -> Result<(), String> {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut child = std::process::Command::new(program).arg(what).spawn().map_err(|e| e.to_string())?;
    // Collect it when it ends, so it doesn't linger as a zombie.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Where the webview says the pointer is (see `Info::pointer`): its place in
/// the window in logical pixels, and whether the left button is down. None
/// once it leaves.
#[tauri::command]
pub fn pointer_at(app: AppHandle, window: WebviewWindow, at: Option<(f64, f64)>, down: bool) {
    #[cfg(target_os = "linux")]
    linux::pointer_at(window.label(), at, down);
    let _ = (&app, &window, at, down);
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use tauri::WebviewWindow;

    use super::Layer;

    /// An NSRect.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect([f64; 4]);

    extern "C-unwind" fn anywhere(_: *mut AnyObject, _: Sel, frame: Rect, _screen: *mut AnyObject) -> Rect {
        frame
    }

    /// macOS pushes a window that reaches over the menu bar back down. Mochi's
    /// has empty room over its head, so Mochi itself would never get near the
    /// top of the screen: its windows go exactly where they're put.
    fn unconstrain(ns: *mut AnyObject) {
        // SAFETY: the method has the signature AppKit declares for it,
        // -[NSWindow constrainFrameRect:toScreen:]. It's added to Tauri's own
        // window class (not AppKit's), and only the first call does anything.
        unsafe {
            let class: *mut AnyClass = msg_send![ns, class];
            let imp: Imp = std::mem::transmute::<extern "C-unwind" fn(*mut AnyObject, Sel, Rect, *mut AnyObject) -> Rect, Imp>(anywhere);
            let types = c"{CGRect={CGPoint=dd}{CGSize=dd}}@:{CGRect={CGPoint=dd}{CGSize=dd}}@";
            objc2::ffi::class_addMethod(class, objc2::sel!(constrainFrameRect:toScreen:), imp, types.as_ptr());
        }
    }

    /// NSFloatingWindowLevel is 3: above ordinary windows, below the Dock.
    pub fn float(win: &WebviewWindow, layer: Layer) {
        let level: isize = match layer {
            Layer::Scenery => 3,
            Layer::Toy => 4,
            Layer::Pet => 5,
        };
        // On every Space, and staying put in Mission Control. Fullscreen
        // apps have Spaces of their own, which Mochi keeps out of.
        const CAN_JOIN_ALL_SPACES: usize = 1 << 0;
        const STATIONARY: usize = 1 << 4;
        const IGNORES_CYCLE: usize = 1 << 6;
        if let Ok(ns) = win.ns_window() {
            let ns = ns as *mut AnyObject;
            unconstrain(ns);
            // SAFETY: a live NSWindow, and we're on the main thread.
            unsafe {
                let _: () = msg_send![ns, setLevel: level];
                let _: () = msg_send![ns, setCollectionBehavior: CAN_JOIN_ALL_SPACES | STATIONARY | IGNORES_CYCLE];
                let _: () = msg_send![ns, setHidesOnDeactivate: false];
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub mod linux {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use gtk::cairo::{RectangleInt, Region};
    use gtk::prelude::*;
    use tauri::{Manager, WebviewWindow};

    use super::Layer;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Kind {
        /// A real X11 desktop.
        X11,
        /// X11 windows on a Wayland desktop without layer-shell (GNOME).
        XWayland,
        /// Wayland layer-shell surfaces.
        Layer,
    }

    static KIND: AtomicU8 = AtomicU8::new(0);

    pub fn kind() -> Kind {
        match KIND.load(Ordering::Relaxed) {
            1 => Kind::XWayland,
            2 => Kind::Layer,
            _ => Kind::X11,
        }
    }

    /// The few calls Mochi needs from gtk-layer-shell (the C library), loaded
    /// when it runs: without it installed, Mochi goes through XWayland.
    struct LayerShell {
        is_supported: unsafe extern "C" fn() -> i32,
        init_for_window: unsafe extern "C" fn(Window),
        set_namespace: unsafe extern "C" fn(Window, *const libc::c_char),
        set_layer: unsafe extern "C" fn(Window, i32),
        set_anchor: unsafe extern "C" fn(Window, i32, i32),
        set_margin: unsafe extern "C" fn(Window, i32, i32),
        set_keyboard_mode: unsafe extern "C" fn(Window, i32),
        set_monitor: unsafe extern "C" fn(Window, *mut std::ffi::c_void),
    }

    /// A GtkWindow.
    type Window = *mut std::ffi::c_void;

    // GtkLayerShellLayer, …Edge and …KeyboardMode, from gtk-layer-shell.h.
    const LAYER_TOP: i32 = 2;
    const EDGE_LEFT: i32 = 0;
    const EDGE_BOTTOM: i32 = 3;
    const KEYBOARD_NONE: i32 = 0;
    const KEYBOARD_ON_DEMAND: i32 = 2;

    fn layer_shell() -> Option<&'static LayerShell> {
        static LIB: OnceLock<Option<LayerShell>> = OnceLock::new();
        LIB.get_or_init(|| {
            // SAFETY: the symbols have these signatures in every 0.x release
            // (the last came with 0.6), and the library is never unloaded.
            unsafe {
                let lib = libc::dlopen(c"libgtk-layer-shell.so.0".as_ptr(), libc::RTLD_NOW);
                if lib.is_null() {
                    return None;
                }
                macro_rules! symbol {
                    ($name:literal) => {{
                        let f = libc::dlsym(lib, $name.as_ptr());
                        if f.is_null() {
                            return None;
                        }
                        std::mem::transmute(f)
                    }};
                }
                Some(LayerShell {
                    is_supported: symbol!(c"gtk_layer_is_supported"),
                    init_for_window: symbol!(c"gtk_layer_init_for_window"),
                    set_namespace: symbol!(c"gtk_layer_set_namespace"),
                    set_layer: symbol!(c"gtk_layer_set_layer"),
                    set_anchor: symbol!(c"gtk_layer_set_anchor"),
                    set_margin: symbol!(c"gtk_layer_set_margin"),
                    set_keyboard_mode: symbol!(c"gtk_layer_set_keyboard_mode"),
                    set_monitor: symbol!(c"gtk_layer_set_monitor"),
                })
            }
        })
        .as_ref()
    }

    /// Runs `f` with the window's GtkWindow, on the main thread.
    fn with_window(win: &WebviewWindow, f: impl FnOnce(&'static LayerShell, Window) + Send + 'static) {
        let w2 = win.clone();
        let _ = win.app_handle().run_on_main_thread(move || {
            if let (Ok(w), Some(shell)) = (w2.gtk_window(), layer_shell()) {
                f(shell, w.as_ptr() as Window);
            }
        });
    }

    /// Desktops known to have no layer-shell: they get XWayland.
    fn lacks_layer_shell(desktop: &str) -> bool {
        desktop.split(':').any(|d| matches!(d.to_ascii_lowercase().as_str(), "gnome" | "unity" | "pantheon" | "x-cinnamon"))
    }

    pub fn prepare() {
        let set = |k: &str, v: &str| {
            // SAFETY: called first thing in main, before any other thread starts.
            unsafe { std::env::set_var(k, v) }
        };
        // WebKitGTK draws nothing on many NVIDIA setups with this left on.
        if std::path::Path::new("/proc/driver/nvidia").exists() && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            set("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
        let asked = std::env::var("GDK_BACKEND").unwrap_or_default();
        let kind = if !wayland {
            0
        } else if asked.starts_with("x11") || lacks_layer_shell(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default()) || layer_shell().is_none() {
            set("GDK_BACKEND", "x11");
            1
        } else {
            2
        };
        KIND.store(kind, Ordering::Relaxed);
    }

    /// The compositor turned out to have no layer-shell: start again through XWayland.
    fn restart_on_x11() {
        use std::os::unix::process::CommandExt;
        if let Ok(exe) = std::env::current_exe() {
            let e = std::process::Command::new(exe).args(std::env::args_os().skip(1)).env("GDK_BACKEND", "x11").exec();
            eprintln!("[desktop] couldn't restart on XWayland: {e}");
        }
    }

    pub fn float(win: &WebviewWindow, layer: Layer) {
        let Ok(w) = win.gtk_window() else { return };
        if kind() != Kind::Layer {
            if layer == Layer::Scenery {
                pass_clicks(win);
            }
            return;
        }
        let Some(shell) = layer_shell() else { return };
        let g = w.as_ptr() as Window;
        // SAFETY: a live GtkWindow that hasn't been shown, on the main thread.
        unsafe {
            if (shell.is_supported)() == 0 {
                return restart_on_x11();
            }
            (shell.init_for_window)(g);
            (shell.set_namespace)(g, c"mochi".as_ptr());
            // Top, not Overlay: a fullscreen app covers it, so Mochi steps aside by itself.
            (shell.set_layer)(g, LAYER_TOP);
            (shell.set_anchor)(g, EDGE_LEFT, 1);
            (shell.set_anchor)(g, EDGE_BOTTOM, 1);
            (shell.set_keyboard_mode)(g, KEYBOARD_NONE);
        }
        if layer == Layer::Scenery {
            pass_clicks(win);
        }
    }

    /// Nothing in this window takes the pointer.
    fn pass_clicks(win: &WebviewWindow) {
        set_input_region(win, &[]);
    }

    /// Only these parts of the window (logical px) take the pointer; the rest
    /// of it lets clicks through. Wayland can't tell us where the pointer is
    /// elsewhere, so this replaces switching the whole window on and off.
    pub fn set_input_region(win: &WebviewWindow, rects: &[(f64, f64, f64, f64)]) {
        let rects: Vec<RectangleInt> = rects
            .iter()
            .map(|&(x, y, w, h)| RectangleInt::new(x.floor() as i32, y.floor() as i32, w.ceil() as i32, h.ceil() as i32))
            .collect();
        let w2 = win.clone();
        let _ = win.app_handle().run_on_main_thread(move || {
            let Ok(w) = w2.gtk_window() else { return };
            w.input_shape_combine_region(Some(&Region::create_rectangles(&rects)));
        });
    }

    /// Takes or lets go of the keyboard (for the chat box and the menu).
    pub fn take_keyboard(win: &WebviewWindow, on: bool) {
        if kind() != Kind::Layer {
            return;
        }
        // SAFETY: with_window gives a live GtkWindow on the main thread.
        with_window(win, move |shell, g| unsafe {
            (shell.set_keyboard_mode)(g, if on { KEYBOARD_ON_DEMAND } else { KEYBOARD_NONE });
        });
    }

    /// Where each layer surface is, in physical px on the desktop, and when it
    /// was last moved.
    static PLACED: Mutex<Option<HashMap<String, ((f64, f64), Instant)>>> = Mutex::new(None);

    /// Puts a layer surface's top left at `at` on the desktop, where the
    /// output `on` has its usable area's bottom left at `floor`, and the
    /// surface is `height` high (physical px).
    pub fn place(win: &WebviewWindow, at: (f64, f64), height: f64, on: usize, floor: (f64, f64), dpi: f64) {
        static OUTPUT: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);
        {
            let mut placed = PLACED.lock().unwrap_or_else(|e| e.into_inner());
            let placed = placed.get_or_insert_default();
            if placed.get(win.label()).map(|p| p.0) != Some(at) {
                placed.insert(win.label().into(), (at, Instant::now()));
            }
        }
        let moved = OUTPUT.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(win.label().into(), on) != Some(on);
        let l = ((at.0 - floor.0) / dpi).round() as i32;
        let b = ((floor.1 - at.1 - height) / dpi).round() as i32;
        // SAFETY: as above; the monitor is the display's own, alive for the call.
        with_window(win, move |shell, g| unsafe {
            if moved {
                // Tauri lists the screens in this order too.
                if let Some(m) = gtk::gdk::Display::default().and_then(|d| d.monitor(on as i32)) {
                    (shell.set_monitor)(g, m.as_ptr() as *mut _);
                }
            }
            (shell.set_margin)(g, EDGE_LEFT, l);
            (shell.set_margin)(g, EDGE_BOTTOM, b);
        });
    }

    /// Sizes a layer surface (logical px).
    pub fn resize(win: &WebviewWindow, w: f64, h: f64) {
        let w2 = win.clone();
        let (w, h) = (w.round() as i32, h.round() as i32);
        let _ = win.app_handle().run_on_main_thread(move || {
            if let Ok(g) = w2.gtk_window() {
                g.set_size_request(w, h);
                g.resize(w, h);
            }
        });
    }

    #[derive(Default)]
    struct Pointer {
        /// Where it is on the screen (physical px).
        at: Option<(f64, f64)>,
        down: bool,
        /// The window it was last seen over.
        over: Option<String>,
        /// Where the surface was, and where in it the pointer was, when pressed.
        pressed: Option<((f64, f64), (f64, f64))>,
    }

    /// How long a moved surface takes to show in its new place, and more.
    const SETTLE: Duration = Duration::from_millis(45);

    static POINTER: Mutex<Pointer> = Mutex::new(Pointer { at: None, down: false, over: None, pressed: None });
    static INSIDE: AtomicBool = AtomicBool::new(false);

    /// While you hold a surface, some compositors (Sway) keep measuring the
    /// pointer from where the surface was when you pressed, and others from
    /// where it is now. The first kind of measure grows as the surface is
    /// moved along; the second stays near the grip.
    fn measured_from_press(pointer: (f64, f64), surface: (f64, f64)) -> bool {
        pointer.0 * surface.0 + pointer.1 * surface.1 > 0.5 * (surface.0 * surface.0 + surface.1 * surface.1)
    }

    pub fn pointer_at(label: &str, at: Option<(f64, f64)>, down: bool) {
        let mut p = POINTER.lock().unwrap_or_else(|e| e.into_inner());
        if !still_counts(p.over.as_deref(), label, at.is_some()) {
            return;
        }
        p.over = at.is_some().then(|| label.to_owned());
        INSIDE.store(at.is_some(), Ordering::Relaxed);
        let dragging = p.down && down;
        p.down = down;
        let dpi = crate::input::scale();
        let origin = PLACED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(label).copied());
        let at = at.map(|(x, y)| (x * dpi, y * dpi));
        if !dragging {
            p.pressed = origin.map(|o| o.0).zip(at).filter(|_| down);
        }
        let Some(((x, y), (now, moved))) = at.zip(origin) else {
            p.at = None;
            return;
        };
        let from = match p.pressed {
            Some((then, grip)) if measured_from_press((x - grip.0, y - grip.1), (now.0 - then.0, now.1 - then.1)) => then,
            // The surface is still on its way to where we put it: until it's
            // there, the pointer's place in it says nothing.
            _ if dragging && moved.elapsed() < SETTLE => return,
            _ => now,
        };
        p.at = Some((from.0 + x, from.1 + y));
    }

    /// Whether to believe a window about the pointer. Each window reports for
    /// itself, so the one it left may speak up after the one it's now over.
    fn still_counts(over: Option<&str>, label: &str, inside: bool) -> bool {
        inside || over.is_none_or(|o| o == label)
    }

    /// Closes a window that takes the pointer. It may go while the button is
    /// down on it, and then it never says the button came up.
    pub fn close(win: WebviewWindow) {
        let app = win.app_handle().clone();
        let _ = win.destroy();
        let _ = app.run_on_main_thread(move || {
            let mut p = POINTER.lock().unwrap_or_else(|e| e.into_inner());
            if p.over.as_deref() == Some(win.label()) {
                *p = Pointer::default();
                INSIDE.store(false, Ordering::Relaxed);
            }
        });
    }

    /// The X server's pointer: its place and whether the left button is down.
    fn x11_pointer() -> Option<((f64, f64), bool)> {
        use x11rb::connection::Connection;
        use x11rb::protocol::xproto::{ConnectionExt, KeyButMask};
        static X: OnceLock<Option<(x11rb::rust_connection::RustConnection, u32)>> = OnceLock::new();
        let (conn, root) = X
            .get_or_init(|| {
                let (conn, screen) = x11rb::connect(None).ok()?;
                let root = conn.setup().roots.get(screen)?.root;
                Some((conn, root))
            })
            .as_ref()?;
        let p = conn.query_pointer(*root).ok()?.reply().ok()?;
        Some(((p.root_x as f64, p.root_y as f64), p.mask.contains(KeyButMask::BUTTON1)))
    }

    pub fn cursor() -> Option<(f64, f64)> {
        match kind() {
            Kind::X11 => x11_pointer().map(|p| p.0),
            // XWayland only hears about the pointer over its own windows.
            Kind::XWayland => x11_pointer().filter(|(_, down)| *down || INSIDE.load(Ordering::Relaxed)).map(|p| p.0),
            Kind::Layer => POINTER.lock().ok().and_then(|p| p.at),
        }
    }

    pub fn button_down() -> bool {
        match kind() {
            Kind::Layer => POINTER.lock().is_ok_and(|p| p.down),
            _ => x11_pointer().is_some_and(|(_, down)| down),
        }
    }

    /// Seconds since the last input, where the desktop says (GNOME does).
    pub fn idle_seconds() -> Option<u64> {
        static CACHE: Mutex<Option<(Instant, Option<u64>)>> = Mutex::new(None);
        static BUS: OnceLock<Option<zbus::blocking::Connection>> = OnceLock::new();
        let mut cache = CACHE.lock().ok()?;
        if let Some((at, idle)) = *cache {
            if at.elapsed().as_secs() < 2 {
                return idle;
            }
        }
        let bus = BUS.get_or_init(|| zbus::blocking::Connection::session().ok());
        let idle = bus.as_ref().and_then(|bus| {
            let reply = bus
                .call_method(
                    Some("org.gnome.Mutter.IdleMonitor"),
                    "/org/gnome/Mutter/IdleMonitor/Core",
                    Some("org.gnome.Mutter.IdleMonitor"),
                    "GetIdletime",
                    &(),
                )
                .ok()?;
            reply.body().deserialize::<u64>().ok().map(|ms| ms / 1000)
        });
        *cache = Some((Instant::now(), idle));
        idle
    }

    #[cfg(test)]
    mod tests {
        use super::{lacks_layer_shell, measured_from_press, still_counts};

        #[test]
        fn a_window_the_pointer_left_cant_speak_for_the_next_one() {
            // Off the score window and onto Mochi, with the news out of order.
            assert!(still_counts(Some("play_hud"), "main", true));
            assert!(!still_counts(Some("main"), "play_hud", false));
            assert!(still_counts(Some("main"), "main", false));
            assert!(still_counts(None, "main", false));
        }

        #[test]
        fn tells_how_a_held_pointer_is_measured() {
            // Dragged 200 right and 100 up, the window following.
            assert!(measured_from_press((200.0, -100.0), (190.0, -95.0)));
            assert!(!measured_from_press((12.0, -6.0), (190.0, -95.0)));
            // Not moved yet: both are the same place.
            assert!(!measured_from_press((0.0, 0.0), (0.0, 0.0)));
        }

        #[test]
        fn gnome_goes_through_xwayland_and_the_rest_dont() {
            assert!(lacks_layer_shell("ubuntu:GNOME") && lacks_layer_shell("GNOME"));
            assert!(!lacks_layer_shell("KDE") && !lacks_layer_shell("sway") && !lacks_layer_shell("Hyprland") && !lacks_layer_shell(""));
        }
    }
}
