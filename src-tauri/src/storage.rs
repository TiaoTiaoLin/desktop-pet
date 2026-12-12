//! Settings → Storage: how much room Mochi's files take, removing an AI part
//! you don't use, and backing up or restoring Mochi itself (memories,
//! journal, gear, garden: everything in mochi.db).

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::brain::Brain;
use crate::db::{self, Db};
use crate::setup::{self, Part};

pub const DB_FILE: &str = "mochi.db";
/// A backup waiting to become mochi.db at the next start (see apply_pending_restore).
const PENDING: &str = "restore-pending.db";
/// What mochi.db was before the last restore, just in case.
const BEFORE: &str = "mochi.db.before-restore";
const BACKUP_EXT: &str = "mochi";

#[derive(Clone, Serialize)]
pub struct PartInfo {
    part: Part,
    installed: bool,
    /// On disk, where Mochi finds them.
    bytes: u64,
    /// The download size, for parts not installed.
    download_bytes: u64,
    /// Why it can't be removed here, if it can't.
    keep_reason: Option<&'static str>,
}

#[derive(Clone, Serialize)]
pub struct StorageStatus {
    parts: Vec<PartInfo>,
    /// Mochi's own data: chats, memories, reminders, journal, garden.
    data_bytes: u64,
    folder: String,
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

/// Where a part's files are, as Mochi finds them: folders to remove whole, and single files.
fn part_files(app: &AppHandle, part: Part) -> (Vec<PathBuf>, Vec<PathBuf>) {
    match part {
        Part::Chat => {
            let dirs = crate::llm::server_dir(app).into_iter().collect();
            (dirs, crate::llm::model_files(app))
        }
        Part::Voice => (crate::voice::voice_dir(app).into_iter().collect(), Vec::new()),
        // Lives inside the voice folder, so it's counted (and removed) with Voice.
        Part::Wake => (crate::voice::wake_model_dir(app).into_iter().collect(), Vec::new()),
        Part::Dict => (crate::words::dict_dir(app).filter(|d| d.is_dir()).into_iter().collect(), Vec::new()),
    }
}

fn size_of(path: &Path) -> u64 {
    let Ok(meta) = std::fs::metadata(path) else { return 0 };
    if meta.is_file() {
        return meta.len();
    }
    std::fs::read_dir(path)
        .map(|entries| entries.filter_map(|e| e.ok()).map(|e| size_of(&e.path())).sum())
        .unwrap_or(0)
}

/// A link (symlink or junction) to somewhere else: deleting through it would
/// delete files that aren't the app's own.
fn is_link(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return false };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 || meta.file_type().is_symlink()
    }
    #[cfg(not(windows))]
    meta.file_type().is_symlink()
}

/// Only the app's own copies may be removed: inside its data folder, with no
/// link anywhere on the way (a developer's setup links to the project's files).
fn keep_reason(root: &Path, paths: &[PathBuf]) -> Option<&'static str> {
    for p in paths {
        let Ok(rel) = p.strip_prefix(root) else {
            return Some("These files are outside Mochi's folder (a developer setup), so Mochi leaves them alone.");
        };
        let mut at = root.to_path_buf();
        for part in rel.components() {
            at.push(part);
            if is_link(&at) {
                return Some("These files are linked from another folder (a developer setup), so Mochi leaves them alone.");
            }
        }
    }
    None
}

pub fn status(app: &AppHandle) -> StorageStatus {
    let root = data_dir(app).unwrap_or_default();
    let parts = [Part::Chat, Part::Voice, Part::Dict]
        .into_iter()
        .map(|part| {
            let installed = match part {
                Part::Chat => crate::llm::chat_ready(app),
                Part::Voice => crate::voice::voice_ready(app),
                Part::Wake => crate::voice::wake_model_dir(app).is_some(),
                Part::Dict => crate::words::dict_ready(app),
            };
            let (dirs, files) = part_files(app, part);
            let all: Vec<PathBuf> = dirs.into_iter().chain(files).collect();
            PartInfo {
                part,
                installed,
                bytes: all.iter().map(|p| size_of(p)).sum(),
                download_bytes: setup::part_size(part),
                keep_reason: if installed { keep_reason(&root, &all) } else { None },
            }
        })
        .collect();
    let data_bytes = ["", "-wal"].iter().map(|s| size_of(&root.join(format!("{DB_FILE}{s}")))).sum();
    StorageStatus { parts, data_bytes, folder: root.display().to_string() }
}

/// Deletes an AI part's files. Mochi keeps working without it, and it can be
/// downloaded again from "Set up Mochi".
pub fn remove(app: &AppHandle, part: Part) -> Result<(), String> {
    if app.state::<setup::Setup>().status(app).busy {
        return Err("A download is running. Wait for it to finish, or cancel it first.".into());
    }
    let root = data_dir(app)?;
    let (dirs, files) = part_files(app, part);
    let all: Vec<PathBuf> = dirs.iter().chain(&files).cloned().collect();
    if let Some(reason) = keep_reason(&root, &all) {
        return Err(reason.into());
    }
    // Let go of the files first.
    match part {
        Part::Chat => app.state::<Brain>().llm.shutdown(),
        Part::Voice => app.state::<crate::voice::Voice>().unload(),
        Part::Wake => {}
        Part::Dict => app.state::<crate::words::Words>().close(),
    }
    let in_use = |e: std::io::Error| format!("Some files are still in use ({e}). Restart Mochi and try again.");
    for f in &files {
        std::fs::remove_file(f).map_err(in_use)?;
    }
    for d in &dirs {
        std::fs::remove_dir_all(d).map_err(in_use)?;
    }
    // Half-finished downloads of it, too.
    for name in setup::download_names(part) {
        let _ = std::fs::remove_file(root.join("downloads").join(name));
    }
    Ok(())
}

/// Opens Mochi's folder in File Explorer.
pub fn open_folder(app: &AppHandle) -> Result<(), String> {
    let root = data_dir(app)?;
    std::process::Command::new("explorer").arg(&root).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Asks where to save a backup, and writes one there. None if you cancelled.
pub async fn backup(app: &AppHandle) -> Result<Option<String>, String> {
    let name = format!("Mochi backup {}.{BACKUP_EXT}", chrono::Local::now().format("%Y-%m-%d"));
    let dialog = app.dialog().file().set_file_name(name).add_filter("Mochi backup", &[BACKUP_EXT]);
    let Some(path) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    app.state::<std::sync::Arc<Db>>().backup_to(&path)?;
    Ok(Some(path.display().to_string()))
}

/// Asks for a backup, checks it, and restarts Mochi into it. False if you cancelled.
pub async fn restore(app: &AppHandle) -> Result<bool, String> {
    let dialog = app.dialog().file().add_filter("Mochi backup", &[BACKUP_EXT]);
    let Some(path) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_file())
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    db::check_backup(&path)?;
    let root = data_dir(app)?;
    std::fs::copy(&path, root.join(PENDING)).map_err(|e| format!("Couldn't copy the backup: {e}"))?;
    // The swap happens at the next start, before anything opens the database.
    app.restart();
}

/// At startup, before the database opens: a restored backup replaces
/// mochi.db, and the old one is kept beside it as mochi.db.before-restore.
pub fn apply_pending_restore(root: &Path) {
    let pending = root.join(PENDING);
    if !pending.is_file() {
        return;
    }
    if db::check_backup(&pending).is_err() {
        let _ = std::fs::remove_file(&pending);
        return;
    }
    for suffix in ["", "-wal", "-shm"] {
        let from = root.join(format!("{DB_FILE}{suffix}"));
        let to = root.join(format!("{BEFORE}{suffix}"));
        let _ = std::fs::remove_file(&to);
        if from.exists() {
            let _ = std::fs::rename(&from, &to);
        }
    }
    let _ = std::fs::rename(&pending, root.join(DB_FILE));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mochi-storage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_backup_restores_into_place_and_keeps_the_old_data() {
        let dir = temp_dir("restore");
        let live = Db::open(&dir.join(DB_FILE)).unwrap();
        live.add_fact("the user likes tea").unwrap();
        live.backup_to(&dir.join("b.mochi")).unwrap();
        live.add_fact("the user moved to Paris").unwrap();
        drop(live);

        std::fs::copy(dir.join("b.mochi"), dir.join(PENDING)).unwrap();
        apply_pending_restore(&dir);
        let restored = Db::open(&dir.join(DB_FILE)).unwrap();
        assert_eq!(restored.facts().unwrap().len(), 1);
        assert!(!dir.join(PENDING).exists());
        let before = Db::open(&dir.join(BEFORE)).unwrap();
        assert_eq!(before.facts().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_isnt_a_backup_is_refused() {
        let dir = temp_dir("refuse");
        std::fs::write(dir.join("notes.mochi"), "just some text").unwrap();
        assert!(db::check_backup(&dir.join("notes.mochi")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn files_reached_through_a_link_are_kept() {
        let root = temp_dir("links");
        let elsewhere = temp_dir("links-target");
        let inside = root.join("models");
        std::fs::create_dir_all(&inside).unwrap();
        assert_eq!(keep_reason(&root, &[inside.join("a.gguf")]), None);
        assert!(keep_reason(&root, &[elsewhere.join("a.gguf")]).is_some());
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&elsewhere);
    }
}
