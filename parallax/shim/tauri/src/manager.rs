//! The app: its state, its paths and its events.
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, RwLock};

use futures::StreamExt;
use futures::channel::mpsc;
use parallax::gpui::{self, App as Gpui};
use serde::Serialize;
use serde_json::Value;

use crate::window::{WebviewWindow, WebviewWindowBuilder};
use crate::{ActivationPolicy, Context, Error, Image, Result, RunEvent, Setup, WebviewUrl};

pub(crate) enum Job {
    Do(Box<dyn FnOnce(&mut Gpui) + Send>),
    /// A window asked for on the main thread, which can't wait for it: what's
    /// asked of it next waits here in line behind it.
    Open(Box<WebviewWindowBuilder>, WebviewWindow),
}

struct Inner {
    states: RwLock<HashMap<TypeId, &'static (dyn Any + Send + Sync)>>,
    pub(crate) windows: Mutex<HashMap<String, WebviewWindow>>,
    main: mpsc::UnboundedSender<Job>,
    main_thread: std::thread::ThreadId,
    identifier: String,
    package: PackageInfo,
    icon: Option<Image>,
}

static APP: OnceLock<Inner> = OnceLock::new();

pub struct PackageInfo {
    pub name: String,
    pub version: String,
}

/// The one app there is.
#[derive(Clone)]
pub struct AppHandle(&'static Inner);

impl AppHandle {
    pub(crate) fn get() -> Self {
        Self(APP.get().expect("the app is built"))
    }

    /// Runs this on the main thread, soon.
    pub fn on_main(&self, job: impl FnOnce(&mut Gpui) + Send + 'static) {
        let _ = self.0.main.unbounded_send(Job::Do(Box::new(job)));
    }

    pub(crate) fn open_in_line(&self, builder: WebviewWindowBuilder, win: WebviewWindow) {
        let _ = self.0.main.unbounded_send(Job::Open(Box::new(builder), win));
    }

    pub(crate) fn is_main(&self) -> bool {
        std::thread::current().id() == self.0.main_thread
    }

    /// Asks the main thread something and waits. Not from the main thread.
    pub(crate) fn ask<T: Send + 'static>(&self, f: impl FnOnce(&mut Gpui) -> T + Send + 'static) -> Option<T> {
        assert!(!self.is_main(), "the main thread can't wait for itself");
        let (tx, rx) = std::sync::mpsc::channel();
        self.on_main(move |cx| {
            let _ = tx.send(f(cx));
        });
        rx.recv().ok()
    }

    pub fn run_on_main_thread(&self, job: impl FnOnce() + Send + 'static) -> Result<()> {
        self.on_main(|_| job());
        Ok(())
    }

    pub(crate) fn state_of<T: Send + Sync + 'static>(&self) -> State<'static, T> {
        let states = self.0.states.read().unwrap_or_else(|e| e.into_inner());
        let any = *states.get(&TypeId::of::<T>()).unwrap_or_else(|| panic!("no state {}", std::any::type_name::<T>()));
        State(any.downcast_ref().expect("filed by its type"))
    }

    pub(crate) fn windows(&self) -> std::sync::MutexGuard<'static, HashMap<String, WebviewWindow>> {
        self.0.windows.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn exit(&self, _code: i32) {
        self.on_main(|cx| cx.quit());
    }

    pub fn restart(&self) -> ! {
        self.on_main(|cx| {
            cx.restart();
            cx.quit();
        });
        loop {
            std::thread::park();
        }
    }
}

/// Mochi's state of one type.
pub struct State<'a, T: 'static>(pub(crate) &'a T);
impl<T> Deref for State<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.0
    }
}
impl<T> Clone for State<'_, T> {
    fn clone(&self) -> Self {
        Self(self.0)
    }
}
impl<'a, T> State<'a, T> {
    pub fn inner(&self) -> &'a T {
        self.0
    }
}

pub trait Manager {
    fn app_handle(&self) -> &AppHandle;

    fn state<T: Send + Sync + 'static>(&self) -> State<'_, T> {
        self.app_handle().state_of()
    }
    fn try_state<T: Send + Sync + 'static>(&self) -> Option<State<'_, T>> {
        let has = self.app_handle().0.states.read().unwrap_or_else(|e| e.into_inner()).contains_key(&TypeId::of::<T>());
        has.then(|| self.app_handle().state_of())
    }
    fn manage<T: Send + Sync + 'static>(&self, state: T) -> bool {
        // Kept until the app ends, like Tauri's.
        let state: &'static T = Box::leak(Box::new(state));
        self.app_handle().0.states.write().unwrap_or_else(|e| e.into_inner()).insert(TypeId::of::<T>(), state).is_none()
    }
    fn get_webview_window(&self, label: &str) -> Option<WebviewWindow> {
        self.app_handle().windows().get(label).cloned()
    }
    fn path(&self) -> PathResolver {
        PathResolver(self.app_handle().0.identifier.clone())
    }
    fn package_info(&self) -> &PackageInfo {
        &self.app_handle().0.package
    }
    fn default_window_icon(&self) -> Option<&Image> {
        self.app_handle().0.icon.as_ref()
    }
}

impl Manager for AppHandle {
    fn app_handle(&self) -> &AppHandle {
        self
    }
}
impl Manager for WebviewWindow {
    fn app_handle(&self) -> &AppHandle {
        &self.app
    }
}

pub trait Emitter: Manager {
    fn emit<S: Serialize>(&self, event: &str, payload: S) -> Result<()> {
        send(self.app_handle(), None, event, payload)
    }
    fn emit_to<S: Serialize>(&self, window: &str, event: &str, payload: S) -> Result<()> {
        send(self.app_handle(), Some(window.into()), event, payload)
    }
}
impl<M: Manager> Emitter for M {}

fn send<S: Serialize>(app: &AppHandle, to: Option<String>, event: &str, payload: S) -> Result<()> {
    let payload: Value = serde_json::to_value(payload).map_err(|e| Error(e.to_string()))?;
    let event = event.to_owned();
    app.on_main(move |cx| crate::ui::tell(to.as_deref(), &event, &payload, cx));
    Ok(())
}

/// Where the app keeps its things.
pub struct PathResolver(String);

impl PathResolver {
    fn under(&self, base: Option<PathBuf>) -> Result<PathBuf> {
        base.map(|b| b.join(&self.0)).ok_or_else(|| Error("no home folder".into()))
    }
    pub fn app_data_dir(&self) -> Result<PathBuf> {
        self.under(data_dir(false))
    }
    pub fn app_local_data_dir(&self) -> Result<PathBuf> {
        self.under(data_dir(true))
    }
    pub fn app_log_dir(&self) -> Result<PathBuf> {
        if cfg!(target_os = "macos") {
            return self.under(std::env::home_dir().map(|h| h.join("Library/Logs")));
        }
        Ok(self.app_local_data_dir()?.join("logs"))
    }
    /// Beside the program, or in a Mac app's Resources.
    pub fn resource_dir(&self) -> Result<PathBuf> {
        let exe = std::env::current_exe().map_err(|e| Error(e.to_string()))?;
        let dir = exe.parent().map(PathBuf::from).unwrap_or_default();
        let resources = dir.join("../Resources");
        Ok(if resources.is_dir() { resources } else { dir })
    }
}

fn data_dir(local: bool) -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        var(if local { "LOCALAPPDATA" } else { "APPDATA" })
    } else if cfg!(target_os = "macos") {
        std::env::home_dir().map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|| std::env::home_dir().map(|h| h.join(".local/share")))
    }
}

pub struct App {
    handle: AppHandle,
    setup: Option<Setup>,
    jobs: mpsc::UnboundedReceiver<Job>,
    main: Value,
}

impl Manager for App {
    fn app_handle(&self) -> &AppHandle {
        &self.handle
    }
}

impl App {
    pub(crate) fn new(context: Context, setup: Option<Setup>) -> Result<Self> {
        let config: Value = serde_json::from_str(context.config).map_err(|e| Error(e.to_string()))?;
        let text = |k: &str| config[k].as_str().unwrap_or_default().to_owned();
        let icon = image::load_from_memory(context.icon).ok().map(|i| {
            let i = i.into_rgba8();
            Image { width: i.width(), height: i.height(), rgba: i.into_raw() }
        });
        let (main, jobs) = mpsc::unbounded();
        let inner = Inner {
            states: RwLock::default(),
            windows: Mutex::default(),
            main,
            main_thread: std::thread::current().id(),
            // Its own folder: the two apps must never share a database.
            // For developers: MOCHI_DATA=learn keeps a second Mochi's things apart.
            identifier: format!("{}.parallax{}", text("identifier"), std::env::var("MOCHI_DATA").map_or(String::new(), |v| format!(".{v}"))),
            package: PackageInfo { name: text("productName"), version: text("version") },
            icon,
        };
        APP.set(inner).map_err(|_| Error("the app is built once".into()))?;
        Ok(Self { handle: AppHandle::get(), setup, jobs, main: config["app"]["windows"][0].clone() })
    }

    pub fn handle(&self) -> &AppHandle {
        &self.handle
    }

    pub fn set_activation_policy(&mut self, _: ActivationPolicy) {
        self.handle.on_main(|cx| cx.set_activation_policy(gpui::ActivationPolicy::Accessory));
    }

    pub fn run(mut self, on_event: impl Fn(&AppHandle, RunEvent) + 'static) {
        let result = parallax::run(move |cx| {
            cx.set_quit_mode(gpui::QuitMode::Explicit);
            if let Some(launch) = crate::ui::LAUNCH.get() {
                launch(cx);
            }
            let handle = self.handle.clone();
            let on_event = std::rc::Rc::new(on_event);
            let ended = (handle.clone(), on_event.clone());
            cx.on_app_quit(move |_| {
                (ended.1)(&ended.0, RunEvent::Exit);
                async {}
            })
            .detach();
            let size = |k: &str| self.main[k].as_f64().unwrap_or(200.0);
            let opened = WebviewWindowBuilder::new(&handle, "main", WebviewUrl::App("index.html".into()))
                .title(self.main["title"].as_str().unwrap_or_default())
                .inner_size(size("width"), size("height"))
                .transparent(true)
                .decorations(false)
                .visible(false)
                .open(cx);
            cx.spawn(async move |cx| {
                opened.await;
                let setup = self.setup.take();
                cx.update(|_| {
                    if let Some(Err(e)) = setup.map(|f| f(&mut self)) {
                        eprintln!("[app] couldn't start: {e}");
                        std::process::exit(1);
                    }
                    on_event(&handle, RunEvent::Ready);
                    crate::ui::ready();
                });
                while let Some(job) = self.jobs.next().await {
                    match job {
                        Job::Do(f) => cx.update(|cx| f(cx)),
                        Job::Open(builder, win) => {
                            let opened = cx.update(|cx| builder.open_as(win, cx));
                            opened.await;
                        }
                    }
                }
            })
            .detach();
        });
        if let Err(e) = result {
            eprintln!("[app] {e}");
        }
    }
}
