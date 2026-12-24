//! Starting with the computer, as tauri-plugin-autostart does it.
use auto_launch::{AutoLaunch, AutoLaunchBuilder};
use tauri::{AppHandle, Manager};

pub enum MacosLauncher {
    LaunchAgent,
}
pub fn init(_: MacosLauncher, _: Option<Vec<&'static str>>) {}

pub struct Launcher(Result<AutoLaunch, String>);

pub trait ManagerExt {
    fn autolaunch(&self) -> Launcher;
}
impl ManagerExt for AppHandle {
    fn autolaunch(&self) -> Launcher {
        let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
        // Its own name, so it doesn't stand in for the Tauri app's.
        let name = format!("{} Parallax", self.package_info().name);
        Launcher(AutoLaunchBuilder::new().set_app_name(&name).set_app_path(&exe).build().map_err(|e| e.to_string()))
    }
}
impl Launcher {
    fn with<T>(&self, f: impl Fn(&AutoLaunch) -> auto_launch::Result<T>) -> Result<T, String> {
        f(self.0.as_ref().map_err(Clone::clone)?).map_err(|e| e.to_string())
    }
    pub fn is_enabled(&self) -> Result<bool, String> {
        self.with(AutoLaunch::is_enabled)
    }
    pub fn enable(&self) -> Result<(), String> {
        self.with(AutoLaunch::enable)
    }
    pub fn disable(&self) -> Result<(), String> {
        self.with(AutoLaunch::disable)
    }
}
