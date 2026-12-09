mod input;
mod pet;

use pet::{Cmd, PetHandle, Rect};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State};

#[tauri::command]
fn pointer_down(pet: State<PetHandle>) {
    let _ = pet.tx.send(Cmd::PointerDown);
}

#[tauri::command]
fn pointer_up(pet: State<PetHandle>) {
    let _ = pet.tx.send(Cmd::PointerUp);
}

#[tauri::command]
fn pet_ready(pet: State<PetHandle>) {
    let _ = pet.tx.send(Cmd::Resync);
}

/// The webview reports where the pet is drawn, so clicks elsewhere pass through.
#[tauri::command]
fn set_hit_regions(pet: State<PetHandle>, regions: Vec<Rect>) {
    if let Ok(mut r) = pet.hit_regions.lock() {
        *r = regions;
    }
}

fn send(app: &AppHandle, cmd: Cmd) {
    let _ = app.state::<PetHandle>().tx.send(cmd);
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let sleep = MenuItem::with_id(app, "sleep", "Sleep", true, None::<&str>)?;
    let wake = MenuItem::with_id(app, "wake", "Wake up", true, None::<&str>)?;
    let reset = MenuItem::with_id(app, "reset", "Reset position", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&sleep, &wake, &reset, &separator, &quit])?;

    let mut tray = TrayIconBuilder::with_id("pet-tray")
        .tooltip("Desktop Pet")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "sleep" => send(app, Cmd::Sleep),
            "wake" => send(app, Cmd::Wake),
            "reset" => send(app, Cmd::Reset),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = pet::spawn(app.handle())?;
            app.manage(handle);
            build_tray(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![pointer_down, pointer_up, pet_ready, set_hit_regions])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
