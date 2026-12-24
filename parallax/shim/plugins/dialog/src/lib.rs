//! The system's file dialogs, by Parallax.
use std::path::PathBuf;
use std::sync::mpsc;

use parallax::gpui::{App, PathPromptOptions};
use tauri::AppHandle;

pub fn init() {}

pub struct Dialog(AppHandle);
pub trait DialogExt {
    fn dialog(&self) -> Dialog;
}
impl DialogExt for AppHandle {
    fn dialog(&self) -> Dialog {
        Dialog(self.clone())
    }
}
impl Dialog {
    pub fn file(&self) -> FileDialog {
        FileDialog { app: self.0.clone(), name: None, title: None }
    }
}

pub struct FilePath(PathBuf);
impl FilePath {
    pub fn into_path(self) -> Result<PathBuf, String> {
        Ok(self.0)
    }
}

pub struct FileDialog {
    app: AppHandle,
    name: Option<String>,
    title: Option<String>,
}

impl FileDialog {
    pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn set_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
    /// The backup is checked after it's chosen, so every file may be offered.
    pub fn add_filter(self, _: &str, _: &[&str]) -> Self {
        self
    }

    fn ask<F>(self, open: impl FnOnce(&mut App, Self) -> F + Send + 'static) -> Option<FilePath>
    where
        F: Future<Output = Option<PathBuf>> + 'static,
    {
        let (tx, rx) = mpsc::channel();
        self.app.clone().on_main(move |cx| {
            cx.activate(true);
            let chosen = open(cx, self);
            cx.spawn(async move |_| {
                let _ = tx.send(chosen.await);
            })
            .detach();
        });
        rx.recv().ok().flatten().map(FilePath)
    }

    pub fn blocking_save_file(self) -> Option<FilePath> {
        self.ask(|cx, me| {
            let home = std::env::home_dir().unwrap_or_default();
            let path = cx.prompt_for_new_path(&home, me.name.as_deref());
            async move { path.await.ok()?.ok()? }
        })
    }
    fn pick(self, directories: bool) -> Option<FilePath> {
        self.ask(move |cx, me| {
            let paths = cx.prompt_for_paths(PathPromptOptions { files: !directories, directories, multiple: false, prompt: me.title.map(Into::into) });
            async move { paths.await.ok()?.ok()??.into_iter().next() }
        })
    }
    pub fn blocking_pick_file(self) -> Option<FilePath> {
        self.pick(false)
    }
    pub fn blocking_pick_folder(self) -> Option<FilePath> {
        self.pick(true)
    }
}
