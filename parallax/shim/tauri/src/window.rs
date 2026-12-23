//! Mochi's windows, opened by Parallax and moved through the OS.
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use parallax::gpui::{
    AnyView, App as Gpui, AppContext as _, Bounds, Context, IntoElement, Render, Task, TitlebarOptions, Window, WindowBackgroundAppearance,
    WindowBounds, WindowHandle, WindowKind, WindowOptions, point, px, size,
};

use crate::{AppHandle, Error, Manager, Result};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhysicalPosition<T> {
    pub x: T,
    pub y: T,
}
impl<T> PhysicalPosition<T> {
    pub fn new(x: T, y: T) -> Self {
        Self { x, y }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhysicalSize<T> {
    pub width: T,
    pub height: T,
}
impl<T> PhysicalSize<T> {
    pub fn new(width: T, height: T) -> Self {
        Self { width, height }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct LogicalPosition(f64, f64);
impl LogicalPosition {
    pub fn new(x: f64, y: f64) -> Self {
        Self(x, y)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct LogicalSize(f64, f64);
impl LogicalSize {
    pub fn new(w: f64, h: f64) -> Self {
        Self(w, h)
    }
}
pub enum Position {
    Logical(f64, f64),
    Physical(i32, i32),
}
impl From<LogicalPosition> for Position {
    fn from(p: LogicalPosition) -> Self {
        Self::Logical(p.0, p.1)
    }
}
impl From<PhysicalPosition<i32>> for Position {
    fn from(p: PhysicalPosition<i32>) -> Self {
        Self::Physical(p.x, p.y)
    }
}
pub enum Size {
    Logical(f64, f64),
    Physical(u32, u32),
}
impl From<LogicalSize> for Size {
    fn from(s: LogicalSize) -> Self {
        Self::Logical(s.0, s.1)
    }
}
impl From<PhysicalSize<u32>> for Size {
    fn from(s: PhysicalSize<u32>) -> Self {
        Self::Physical(s.width, s.height)
    }
}

pub struct PhysicalRect {
    pub position: PhysicalPosition<i32>,
    pub size: PhysicalSize<u32>,
}

/// A screen, measured as Tauri does: its place times its own scale.
pub struct Monitor {
    pub(crate) name: String,
    pub(crate) full: PhysicalRect,
    pub(crate) work: PhysicalRect,
    pub(crate) scale: f64,
}
impl Monitor {
    pub fn name(&self) -> Option<&String> {
        Some(&self.name)
    }
    pub fn position(&self) -> &PhysicalPosition<i32> {
        &self.full.position
    }
    pub fn size(&self) -> &PhysicalSize<u32> {
        &self.full.size
    }
    pub fn work_area(&self) -> &PhysicalRect {
        &self.work
    }
    pub fn scale_factor(&self) -> f64 {
        self.scale
    }
}

pub enum WebviewUrl {
    App(PathBuf),
}

/// What a window holds: the view made for it.
struct Holder(AnyView);
impl Render for Holder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.clone()
    }
}

#[derive(Default)]
struct Shared {
    handle: Option<WindowHandle<Holder>>,
    /// The NSWindow.
    native: usize,
    opening: bool,
    size: (f64, f64),
    at: (f64, f64),
}

#[derive(Clone)]
pub struct WebviewWindow {
    pub(crate) app: AppHandle,
    label: String,
    shared: Arc<Mutex<Shared>>,
}

impl WebviewWindow {
    fn shared(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Does something to the real window on the main thread, now if we're on it.
    fn native(&self, f: impl FnOnce(usize) + Send + 'static) -> Result<()> {
        let opening = {
            let s = self.shared();
            if s.native == 0 && !s.opening {
                return Err(Error("the window isn't open".into()));
            }
            s.opening
        };
        // A closed window's pointer would dangle: it's forgotten as it closes, also on the main thread.
        let me = self.clone();
        let run = move || {
            let native = me.shared().native;
            if native != 0 {
                f(native);
            }
        };
        if self.app.is_main() && !opening { run() } else { self.app.on_main(|_| run()) }
        Ok(())
    }

    pub fn label(&self) -> &str {
        &self.label
    }
    pub fn show(&self) -> Result<()> {
        self.native(|w| crate::native::show(w, true))
    }
    pub fn hide(&self) -> Result<()> {
        self.native(|w| crate::native::show(w, false))
    }
    pub fn unminimize(&self) -> Result<()> {
        self.native(crate::native::unminimize)
    }
    pub fn set_focus(&self) -> Result<()> {
        self.native(crate::native::focus)
    }
    pub fn set_position(&self, at: impl Into<Position>) -> Result<()> {
        let at = match at.into() {
            Position::Logical(x, y) => (x, y),
            Position::Physical(x, y) => {
                let k = self.scale_factor().unwrap_or(1.0);
                (x as f64 / k, y as f64 / k)
            }
        };
        self.shared().at = at;
        self.native(move |w| crate::native::place(w, at))
    }
    pub fn set_size(&self, size: impl Into<Size>) -> Result<()> {
        let size = match size.into() {
            Size::Logical(w, h) => (w, h),
            Size::Physical(w, h) => {
                let k = self.scale_factor().unwrap_or(1.0);
                (w as f64 / k, h as f64 / k)
            }
        };
        self.shared().size = size;
        self.native(move |w| crate::native::resize(w, size))?;
        // The window's own word of its new size is lost when the app is busy,
        // as it is whenever this is called on the main thread.
        let me = self.clone();
        self.app.on_main(move |cx| {
            let handle = me.shared().handle;
            if let Some(h) = handle {
                let _ = h.update(cx, |_, w, cx| w.bounds_changed(cx));
            }
        });
        Ok(())
    }
    pub fn set_ignore_cursor_events(&self, ignore: bool) -> Result<()> {
        self.native(move |w| crate::native::pass_clicks(w, ignore))
    }
    /// Floating windows always are.
    pub fn set_always_on_top(&self, _: bool) -> Result<()> {
        Ok(())
    }
    pub fn outer_size(&self) -> Result<PhysicalSize<u32>> {
        let k = self.scale_factor()?;
        let (w, h) = self.shared().size;
        Ok(PhysicalSize::new((w * k).round() as u32, (h * k).round() as u32))
    }
    /// The primary screen's: the pet loop measures everything in it.
    pub fn scale_factor(&self) -> Result<f64> {
        Ok(self.primary_monitor()?.map_or(1.0, |m| m.scale))
    }
    pub fn available_monitors(&self) -> Result<Vec<Monitor>> {
        if self.app.is_main() {
            return Ok(crate::native::monitors());
        }
        self.app.ask(|_| crate::native::monitors()).ok_or_else(|| Error("closing".into()))
    }
    pub fn primary_monitor(&self) -> Result<Option<Monitor>> {
        Ok(self.available_monitors()?.into_iter().next())
    }
    pub fn destroy(&self) -> Result<()> {
        let me = self.clone();
        self.app.on_main(move |cx| {
            let handle = me.shared().handle.take();
            me.forget();
            if let Some(h) = handle {
                let _ = h.update(cx, |_, w, _| w.remove_window());
            }
        });
        Ok(())
    }
    fn forget(&self) {
        self.shared().native = 0;
        self.app.windows().remove(&self.label);
    }
    #[cfg(target_os = "macos")]
    pub fn ns_window(&self) -> Result<*mut std::ffi::c_void> {
        match self.shared().native {
            0 => Err(Error("the window isn't open".into())),
            w => Ok(w as *mut _),
        }
    }
}

pub struct WebviewWindowBuilder {
    app: AppHandle,
    label: String,
    query: String,
    title: String,
    size: (f64, f64),
    min: Option<(f64, f64)>,
    float: bool,
    visible: bool,
}

/// Settings that floating windows always have here.
macro_rules! always {
    ($($name:ident)*) => { $(pub fn $name(self, _: bool) -> Self { self })* };
}

impl WebviewWindowBuilder {
    pub fn new(app: &AppHandle, label: impl Into<String>, WebviewUrl::App(url): WebviewUrl) -> Self {
        let url = url.to_string_lossy();
        Self {
            app: app.app_handle().clone(),
            label: label.into(),
            query: url.split_once('?').map_or("", |u| u.1).into(),
            title: String::new(),
            size: (800.0, 600.0),
            min: None,
            float: false,
            visible: true,
        }
    }
    pub fn title(mut self, t: &str) -> Self {
        self.title = t.into();
        self
    }
    pub fn inner_size(mut self, w: f64, h: f64) -> Self {
        self.size = (w, h);
        self
    }
    pub fn min_inner_size(mut self, w: f64, h: f64) -> Self {
        self.min = Some((w, h));
        self
    }
    pub fn center(self) -> Self {
        self
    }
    pub fn transparent(mut self, on: bool) -> Self {
        self.float = on;
        self
    }
    pub fn visible(mut self, on: bool) -> Self {
        self.visible = on;
        self
    }
    always!(decorations shadow always_on_top skip_taskbar resizable focused accept_first_mouse);

    pub fn build(self) -> Result<WebviewWindow> {
        let (tx, rx) = std::sync::mpsc::channel();
        if self.app.is_main() {
            let win = self.window();
            self.app.windows().insert(self.label.clone(), win.clone());
            self.app.clone().open_in_line(self, win.clone());
            return Ok(win);
        }
        self.app.clone().on_main(move |cx| {
            let opened = self.open(cx);
            cx.spawn(async move |_| {
                let _ = tx.send(opened.await);
            })
            .detach();
        });
        rx.recv().ok().flatten().ok_or_else(|| Error("the window didn't open".into()))
    }

    pub(crate) fn open(self, cx: &mut Gpui) -> Task<Option<WebviewWindow>> {
        let win = self.window();
        self.open_as(win, cx)
    }

    fn window(&self) -> WebviewWindow {
        let shared = Shared { size: self.size, opening: true, ..Default::default() };
        WebviewWindow { app: self.app.clone(), label: self.label.clone(), shared: Arc::new(Mutex::new(shared)) }
    }

    pub(crate) fn open_as(self, win: WebviewWindow, cx: &mut Gpui) -> Task<Option<WebviewWindow>> {
        let bounds = size(px(self.size.0 as f32), px(self.size.1 as f32));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(if self.float { Bounds::new(point(px(0.), px(0.)), bounds) } else { Bounds::centered(None, bounds, cx) })),
            titlebar: (!self.float).then(|| TitlebarOptions { title: Some(self.title.clone().into()), ..Default::default() }),
            focus: self.visible,
            show: self.visible,
            kind: if self.float { WindowKind::PopUp } else { WindowKind::Normal },
            is_resizable: !self.float,
            is_minimizable: !self.float,
            window_min_size: self.min.map(|(w, h)| size(px(w as f32), px(h as f32))),
            window_background: if self.float { WindowBackgroundAppearance::Transparent } else { WindowBackgroundAppearance::Opaque },
            ..Default::default()
        };
        let (label, query, float, inner) = (self.label, self.query, self.float, win.clone());
        let opened = cx.open_window(options, move |window, cx| {
            {
                let mut s = inner.shared();
                s.native = crate::native::of(window);
                s.opening = false;
            }
            if float {
                let _ = inner.native(crate::native::bare);
            }
            inner.app.windows().insert(label.clone(), inner.clone());
            let closing = inner.clone();
            window.on_window_should_close(cx, move |_, _| {
                closing.forget();
                true
            });
            let views = crate::ui::VIEWS.get().expect("ui::set_views comes first");
            let view = views(&label, &query, window, cx);
            cx.new(|_| Holder(view))
        });
        let visible = self.visible;
        cx.spawn(async move |cx| match opened.await {
            Ok(handle) => {
                win.shared().handle = Some(handle);
                if visible {
                    // An accessory app has to step forward itself.
                    cx.update(|cx| cx.activate(true));
                }
                Some(win)
            }
            Err(e) => {
                eprintln!("[window] {e:#}");
                None
            }
        })
    }
}
