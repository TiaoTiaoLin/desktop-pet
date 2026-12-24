//! Stands in for the `tauri` crate, on Parallax, so Mochi's backend
//! (../../src-tauri) compiles as it is. Only what it uses is here. The windows
//! draw natively: `ui::set_views` says what goes in each.

pub mod async_runtime;
pub mod ipc;
pub mod menu;
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod native;
mod manager;
pub mod tray;
pub mod ui;
mod window;

pub use manager::{App, AppHandle, Emitter, Manager, PackageInfo, PathResolver, State};
pub use parallax;
pub use tauri_macros::{command, generate_handler};
pub use window::{LogicalPosition, LogicalSize, Monitor, PhysicalPosition, PhysicalRect, PhysicalSize, Position, Size, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use std::error::Error as StdError;

#[derive(Debug)]
pub struct Error(pub String);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl StdError for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self(e.to_string())
    }
}
pub type Result<T> = std::result::Result<T, Error>;

/// An icon: RGBA.
#[derive(Clone)]
pub struct Image {
    pub(crate) rgba: Vec<u8>,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// What `generate_context!` reads from the app being built.
pub struct Context {
    pub config: &'static str,
    pub icon: &'static [u8],
}

#[macro_export]
macro_rules! generate_context {
    () => {
        $crate::Context {
            config: include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tauri.conf.json")),
            icon: include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/icons/32x32.png")),
        }
    };
}

pub enum ActivationPolicy {
    Accessory,
}

pub enum RunEvent {
    Ready,
    Exit,
}

type Setup = Box<dyn FnOnce(&mut App) -> std::result::Result<(), Box<dyn StdError>>>;

#[derive(Default)]
pub struct Builder {
    setup: Option<Setup>,
}

impl Builder {
    /// The stand-in plugins need no setting up.
    pub fn plugin<P>(self, _: P) -> Self {
        self
    }
    pub fn setup(mut self, f: impl FnOnce(&mut App) -> std::result::Result<(), Box<dyn StdError>> + 'static) -> Self {
        self.setup = Some(Box::new(f));
        self
    }
    pub fn invoke_handler(self, find: fn(&str) -> Option<ipc::Command>) -> Self {
        let _ = ipc::COMMANDS.set(find);
        self
    }
    pub fn build(self, context: Context) -> Result<App> {
        App::new(context, self.setup)
    }
}
