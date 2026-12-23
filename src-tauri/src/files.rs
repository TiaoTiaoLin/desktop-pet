//! Where Mochi keeps its big AI files (the llama runtime, the models, the
//! voice models and the dictionary), and moving them to a folder you choose.
//!
//! Your save (mochi.db) always stays in %APPDATA%\com.desktoppet.app. The AI
//! files go to the folder chosen in setup or Settings → Storage. With none
//! chosen they go to %LOCALAPPDATA%\com.desktoppet.app (4 GB doesn't belong
//! in a roaming profile), unless an older Mochi already put them in
//! %APPDATA%, in which case they stay there until you move them.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::settings::SettingsStore;

/// The folders inside the AI folder that hold AI files.
pub const AI_FOLDERS: [&str; 3] = ["llama", "models", "dict"];

/// Where an older Mochi kept the AI files: next to mochi.db.
fn legacy_root(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_data_dir().ok()
}

fn local_root(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_local_data_dir().ok()
}

/// Holds any AI files of its own (not just links to somewhere else).
fn has_ai_files(root: &Path) -> bool {
    AI_FOLDERS.iter().any(|f| root.join(f).is_dir())
}

/// Where new AI files go, and where Mochi looks first.
pub fn ai_root(app: &AppHandle) -> Option<PathBuf> {
    let chosen = app.state::<SettingsStore>().get().ai_folder;
    if !chosen.trim().is_empty() {
        return Some(PathBuf::from(chosen.trim()));
    }
    match legacy_root(app) {
        Some(old) if has_ai_files(&old) => Some(old),
        _ => local_root(app),
    }
}

/// Every place AI files may be, the chosen folder first.
pub fn roots(app: &AppHandle) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = Vec::new();
    for r in [ai_root(app), legacy_root(app), local_root(app)].into_iter().flatten() {
        if !all.contains(&r) {
            all.push(r);
        }
    }
    all
}

/// A folder you picked becomes "<picked>\Mochi", so the AI files never
/// spill loose into, say, D:\.
pub fn folder_for(picked: &Path) -> PathBuf {
    let named_mochi = picked.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("Mochi"));
    if named_mochi { picked.to_path_buf() } else { picked.join("Mochi") }
}

/// A link (symlink or junction) to somewhere else: moving or deleting
/// through it would touch files that aren't the app's own.
pub fn is_link(path: &Path) -> bool {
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

/// Free space on the drive holding `path` (or the nearest folder above it that exists).
pub fn free_space(path: &Path) -> Option<u64> {
    let mut at = path.to_path_buf();
    while !at.exists() {
        at = at.parent()?.to_path_buf();
    }
    platform::free_space(&at)
}

#[derive(Clone, Serialize)]
pub struct AiFolder {
    pub path: String,
    /// Chosen by you (false: Mochi's default).
    pub chosen: bool,
    pub free_bytes: Option<u64>,
}

pub fn info(app: &AppHandle) -> AiFolder {
    let path = ai_root(app).unwrap_or_default();
    AiFolder {
        free_bytes: free_space(&path),
        path: path.display().to_string(),
        chosen: !app.state::<SettingsStore>().get().ai_folder.trim().is_empty(),
    }
}

#[derive(Clone, Serialize)]
struct MoveProgress {
    done: u64,
    total: u64,
}

/// What would move to `to`: the AI folders found anywhere else, skipping
/// links (a developer's setup links to the project's own files).
fn to_move(app: &AppHandle, to: &Path) -> Vec<(PathBuf, PathBuf)> {
    let mut out = Vec::new();
    for root in roots(app) {
        if root == to {
            continue;
        }
        for f in AI_FOLDERS {
            let from = root.join(f);
            if from.is_dir() && !is_link(&root) && !is_link(&from) {
                out.push((from, to.join(f)));
            }
        }
    }
    out
}

fn size_of(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return 0 };
    if meta.is_file() {
        return meta.len();
    }
    if is_link(path) {
        return 0;
    }
    std::fs::read_dir(path).map(|e| e.filter_map(|e| e.ok()).map(|e| size_of(&e.path())).sum()).unwrap_or(0)
}

/// Checks `to` can hold the files: not inside a folder being moved, writable,
/// and with room on its drive.
fn check_target(to: &Path, moves: &[(PathBuf, PathBuf)], need: u64) -> Result<(), String> {
    if moves.iter().any(|(from, _)| to.starts_with(from)) {
        return Err("That folder is inside one Mochi is moving. Pick another.".into());
    }
    std::fs::create_dir_all(to).map_err(|e| format!("Mochi can't use that folder: {e}"))?;
    let probe = to.join(".mochi-write-test");
    std::fs::write(&probe, b"ok").map_err(|e| format!("Mochi can't write to that folder: {e}"))?;
    let _ = std::fs::remove_file(&probe);
    // Moving within one drive needs no room; to another drive, the files' size.
    let same_drive = platform::same_drive;
    let across: u64 = moves.iter().filter(|(from, _)| !same_drive(from, to)).map(|(from, _)| size_of(from)).sum();
    if let Some(free) = free_space(to) {
        if across.min(need) > free {
            return Err(format!("There isn't enough room there: Mochi's AI files need {} and the drive has {} free.", gb(across), gb(free)));
        }
    }
    Ok(())
}

fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

/// Makes `picked` (None: Mochi's default) the AI folder, moving the AI files
/// already downloaded there. Mochi's AI, voice and dictionary let go of
/// their files first; they start again the next time they're needed.
pub async fn set(app: &AppHandle, picked: Option<PathBuf>) -> Result<AiFolder, String> {
    if app.state::<crate::setup::Setup>().status(app).busy {
        return Err("A download is running. Wait for it to finish, or cancel it first.".into());
    }
    if MOVING.swap(true, Ordering::SeqCst) {
        return Err("Mochi is already moving its files.".into());
    }
    let out = move_to(app, picked).await;
    MOVING.store(false, Ordering::SeqCst);
    out
}

static MOVING: AtomicBool = AtomicBool::new(false);

/// True while the AI files are being moved.
pub fn moving() -> bool {
    MOVING.load(Ordering::SeqCst)
}

async fn move_to(app: &AppHandle, picked: Option<PathBuf>) -> Result<AiFolder, String> {
    let to = match &picked {
        Some(p) => folder_for(p),
        // Back to the default: where new installs keep them.
        None => local_root(app).ok_or("No folder for Mochi's files")?,
    };
    let moves = to_move(app, &to);
    let old_roots: Vec<PathBuf> = roots(app).into_iter().filter(|r| *r != to).collect();
    let total: u64 = moves.iter().map(|(from, _)| size_of(from)).sum();
    check_target(&to, &moves, total)?;

    // Let go of the files.
    app.state::<crate::brain::Brain>().llm.shutdown();
    app.state::<crate::voice::Voice>().unload();
    app.state::<crate::wake::Wake>().configure(app, false, 3);
    app.state::<crate::words::Words>().close();

    let app2 = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut done = 0u64;
        let mut last = Instant::now();
        let mut report = |n: u64| {
            done += n;
            if last.elapsed() > Duration::from_millis(200) || done == total {
                last = Instant::now();
                let _ = app2.emit("ai-folder-progress", MoveProgress { done, total });
            }
        };
        for (from, dest) in &moves {
            move_tree(from, dest, &mut report)?;
        }
        clear_downloads(&old_roots);
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| e.to_string())?;

    // Save the choice even after a partial move: Mochi still finds files left behind.
    let store = app.state::<SettingsStore>();
    let mut s = store.get();
    s.ai_folder = if picked.is_some() { to.display().to_string() } else { String::new() };
    let saved = store.set(&app.state::<std::sync::Arc<crate::db::Db>>(), s)?;
    let _ = app.emit("settings-changed", &saved);
    app.state::<crate::wake::Wake>().configure(app, saved.wake_word, saved.wake_sensitivity);
    result?;
    Ok(info(app))
}

/// Deletes half-finished downloads left in the old places (setup clears
/// the folder once an install finishes, so whatever is there is partial;
/// a new download starts over in the new folder). Never through a link.
fn clear_downloads(old_roots: &[PathBuf]) {
    for root in old_roots {
        let dir = root.join("downloads");
        if dir.is_dir() && !is_link(root) && !is_link(&dir) {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

/// Moves a folder: renamed in one step on the same drive, else copied
/// (reporting bytes as it goes) and then removed. Never follows links.
fn move_tree(from: &Path, to: &Path, report: &mut impl FnMut(u64)) -> Result<(), String> {
    if is_link(from) {
        return Ok(());
    }
    if !to.exists() {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        if std::fs::rename(from, to).is_ok() {
            report(size_of(to));
            return Ok(());
        }
    }
    let in_use = |e: std::io::Error| format!("Some files are in use ({e}). Restart Mochi and try again.");
    if from.is_file() {
        copy_file(from, to, report)?;
        std::fs::remove_file(from).map_err(in_use)?;
        return Ok(());
    }
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(from).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        move_tree(&entry.path(), &to.join(entry.file_name()), report)?;
    }
    // Empty now, unless a link was left in it.
    let _ = std::fs::remove_dir(from);
    Ok(())
}

fn copy_file(from: &Path, to: &Path, report: &mut impl FnMut(u64)) -> Result<(), String> {
    let mut src = std::fs::File::open(from).map_err(|e| e.to_string())?;
    let mut name = to.file_name().unwrap_or_default().to_os_string();
    name.push(".moving");
    let part = to.with_file_name(name);
    let mut dst = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 8 << 20];
    loop {
        let n = src.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        dst.write_all(&buf[..n]).map_err(|e| format!("Couldn't copy {}: {e}", from.display()))?;
        report(n as u64);
    }
    dst.flush().map_err(|e| e.to_string())?;
    drop(dst);
    let _ = std::fs::remove_file(to);
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}

/// Opens the AI folder in the file manager.
pub fn open(app: &AppHandle) -> Result<(), String> {
    let root = ai_root(app).ok_or("No folder for Mochi's files")?;
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    crate::desktop::open(root.as_os_str())
}

/// Asks you for a folder. None if you cancelled.
pub async fn pick(app: &AppHandle) -> Result<Option<AiFolder>, String> {
    use tauri_plugin_dialog::DialogExt;
    let dialog = app.dialog().file().set_title("Where should Mochi keep its AI files?");
    let Some(path) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_folder()).await.map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    let to = folder_for(&path.into_path().map_err(|e| e.to_string())?);
    Ok(Some(AiFolder { free_bytes: free_space(&to), path: to.display().to_string(), chosen: true }))
}

#[cfg(windows)]
mod platform {
    use std::path::Path;

    pub fn same_drive(a: &Path, b: &Path) -> bool {
        a.components().next() == b.components().next()
    }

    pub fn free_space(path: &Path) -> Option<u64> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let mut free = 0u64;
        let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
        (ok != 0).then_some(free)
    }
}

#[cfg(not(windows))]
mod platform {
    use std::path::Path;

    /// On the same filesystem (each mounted drive has its own device number).
    pub fn same_drive(a: &Path, b: &Path) -> bool {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::metadata(a), std::fs::metadata(b)) {
            (Ok(a), Ok(b)) => a.dev() == b.dev(),
            _ => false,
        }
    }

    pub fn free_space(path: &Path) -> Option<u64> {
        use std::os::unix::ffi::OsStrExt;
        let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
        // SAFETY: a valid path, and a struct the call fills in.
        unsafe {
            let mut s: libc::statvfs = std::mem::zeroed();
            #[allow(clippy::unnecessary_cast)]
            (libc::statvfs(path.as_ptr(), &mut s) == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mochi-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_picked_folder_gets_its_own_mochi_folder() {
        let root = Path::new(if cfg!(windows) { "D:\\" } else { "/data" });
        assert_eq!(folder_for(root), root.join("Mochi"));
        assert_eq!(folder_for(&root.join("AI").join("mochi")), root.join("AI").join("mochi"));
        assert_eq!(folder_for(&root.join("AI")), root.join("AI").join("Mochi"));
    }

    #[test]
    fn moving_copies_every_file_and_leaves_nothing_behind() {
        let root = temp_dir("move");
        let from = root.join("old").join("models");
        std::fs::create_dir_all(from.join("voice/kws")).unwrap();
        std::fs::write(from.join("a.gguf"), vec![7u8; 3000]).unwrap();
        std::fs::write(from.join("voice/kws/tokens.txt"), b"hi").unwrap();
        let to = root.join("new").join("models");
        // Force the copy path by making the target exist already.
        std::fs::create_dir_all(&to).unwrap();
        let mut moved = 0;
        move_tree(&from, &to, &mut |n| moved += n).unwrap();
        assert_eq!(std::fs::read(to.join("a.gguf")).unwrap().len(), 3000);
        assert_eq!(std::fs::read(to.join("voice/kws/tokens.txt")).unwrap(), b"hi");
        assert_eq!(moved, 3002);
        assert!(!from.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn a_junction_stays_put_and_what_it_points_to_is_untouched() {
        let root = temp_dir("link");
        let real = root.join("project-models");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::write(real.join("a.gguf"), b"keep me").unwrap();
        let from = root.join("old").join("models");
        std::fs::create_dir_all(&from).unwrap();
        let link = from.join("linked");
        let ok = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&link).arg(&real).output().unwrap();
        assert!(ok.status.success() && is_link(&link));
        std::fs::write(from.join("own.txt"), b"mine").unwrap();

        let to = root.join("new").join("models");
        std::fs::create_dir_all(&to).unwrap();
        move_tree(&from, &to, &mut |_| {}).unwrap();
        assert_eq!(std::fs::read(to.join("own.txt")).unwrap(), b"mine");
        assert!(!to.join("linked").exists());
        assert!(is_link(&link), "the junction is left where it was");
        assert_eq!(std::fs::read(real.join("a.gguf")).unwrap(), b"keep me");

        // A junction as the whole folder isn't moved either.
        move_tree(&link, &root.join("new").join("whole"), &mut |_| {}).unwrap();
        assert!(is_link(&link) && !root.join("new").join("whole").exists());

        std::fs::remove_dir(&link).unwrap(); // the link only, never its target
        assert!(real.join("a.gguf").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn half_finished_downloads_are_cleared_from_the_old_folder() {
        let root = temp_dir("downloads");
        let old = root.join("old");
        std::fs::create_dir_all(old.join("downloads")).unwrap();
        std::fs::write(old.join("downloads").join("model.gguf"), b"half").unwrap();
        std::fs::write(old.join("mochi.db"), b"yours").unwrap();
        clear_downloads(&[old.clone()]);
        assert!(!old.join("downloads").exists());
        assert!(old.join("mochi.db").is_file(), "only the downloads folder goes");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_inside_what_moves_is_refused() {
        let root = temp_dir("inside");
        let models = root.join("models");
        std::fs::create_dir_all(&models).unwrap();
        let moves = vec![(models.clone(), root.join("x").join("models"))];
        assert!(check_target(&models.join("sub"), &moves, 0).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
