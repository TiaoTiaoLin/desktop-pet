//! The Parallax version is a test build: it never finds an update.
use tauri::AppHandle;

pub struct Builder;
impl Builder {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self
    }
    pub fn build(self) {}
}

#[derive(Clone)]
pub struct Update {
    pub version: String,
}
impl Update {
    pub async fn download_and_install(&self, _: impl FnMut(usize, Option<u64>), _: impl FnOnce()) -> Result<(), String> {
        Err("this test build doesn't update itself".into())
    }
}

pub struct UpdaterBuilder;
pub struct Updater;
pub trait UpdaterExt {
    fn updater_builder(&self) -> UpdaterBuilder;
}
impl UpdaterExt for AppHandle {
    fn updater_builder(&self) -> UpdaterBuilder {
        UpdaterBuilder
    }
}
impl UpdaterBuilder {
    pub fn on_before_exit(self, _: impl Fn() + Send + Sync + 'static) -> Self {
        self
    }
    pub fn endpoints(self, _: Vec<url::Url>) -> Result<Self, String> {
        Ok(self)
    }
    pub fn version_comparator(self, _: impl Fn((), ()) -> bool + Send + Sync + 'static) -> Self {
        self
    }
    pub fn build(self) -> Result<Updater, String> {
        Ok(Updater)
    }
}
impl Updater {
    pub async fn check(&self) -> Result<Option<Update>, String> {
        Ok(None)
    }
}
