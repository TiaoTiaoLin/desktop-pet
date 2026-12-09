mod actions;
mod brain;
mod input;
mod llm;
mod mood;
mod pet;
mod screen;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use brain::{Brain, ChatEvent};
use pet::{Cmd, PetHandle, Rect};
use tauri::ipc::Channel;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};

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

/// The webview reports where the pet and chat are drawn, so clicks elsewhere pass through.
#[tauri::command]
fn set_hit_regions(pet: State<PetHandle>, regions: Vec<Rect>) {
    if let Ok(mut r) = pet.hit_regions.lock() {
        *r = regions;
    }
}

/// Opening the chat also starts loading the model, so it is ready by the time you finish typing.
#[tauri::command]
fn chat_open(app: AppHandle, open: bool) {
    let _ = app.state::<PetHandle>().tx.send(Cmd::ChatOpen(open));
    if open {
        tauri::async_runtime::spawn(async move {
            let _ = app.state::<Brain>().llm.ensure_ready(&app).await;
        });
    }
}

#[tauri::command]
async fn chat_send(app: AppHandle, text: String, attach_look: bool, on_event: Channel<ChatEvent>) -> Result<(), String> {
    app.state::<Brain>().chat(&app, text, attach_look, &on_event).await;
    Ok(())
}

/// Captures the window you were using (or the whole screen) and reads it.
/// Only ever runs when you press the Look button.
#[tauri::command]
async fn look(app: AppHandle, scope: screen::Scope) -> Result<screen::LookInfo, String> {
    let own = app.state::<PetHandle>().own_hwnd;
    let look = tauri::async_runtime::spawn_blocking(move || screen::look(own, scope))
        .await
        .map_err(|e| e.to_string())??;
    Ok(app.state::<Brain>().set_look(look))
}

#[tauri::command]
fn discard_look(brain: State<Brain>) {
    brain.discard_look();
}

#[tauri::command]
fn vision_available(app: AppHandle) -> bool {
    llm::vision_available(&app)
}

#[tauri::command]
fn brain_status(brain: State<Brain>) -> llm::Status {
    brain.llm.status()
}

fn send(app: &AppHandle, cmd: Cmd) {
    let _ = app.state::<PetHandle>().tx.send(cmd);
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let talk = MenuItem::with_id(app, "talk", "Talk to Mochi", true, None::<&str>)?;
    let sleep = MenuItem::with_id(app, "sleep", "Sleep", true, None::<&str>)?;
    let wake = MenuItem::with_id(app, "wake", "Wake up", true, None::<&str>)?;
    let reset = MenuItem::with_id(app, "reset", "Reset position", true, None::<&str>)?;
    let forget = MenuItem::with_id(app, "forget", "Forget conversation", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&talk, &sep1, &sleep, &wake, &reset, &forget, &sep2, &quit])?;

    let mut tray = TrayIconBuilder::with_id("pet-tray")
        .tooltip("Mochi")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "talk" => {
                let _ = app.emit("open-chat", ());
            }
            "sleep" => send(app, Cmd::Sleep),
            "wake" => send(app, Cmd::Wake),
            "reset" => send(app, Cmd::Reset),
            "forget" => app.state::<Brain>().forget(),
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
    let app = tauri::Builder::default()
        .setup(|app| {
            let mood = Arc::new(Mutex::new(mood::Mood::default()));
            let handle = pet::spawn(app.handle(), mood.clone())?;
            app.manage(handle);
            app.manage(Brain::new(app.handle(), mood));
            build_tray(app.handle())?;

            // Free the GPU when nobody has chatted for a while.
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                    app_handle.state::<Brain>().llm.unload_if_idle(&app_handle).await;
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            pointer_down,
            pointer_up,
            pet_ready,
            set_hit_regions,
            chat_open,
            chat_send,
            brain_status,
            look,
            discard_look,
            vision_available
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            app.state::<Brain>().llm.shutdown();
        }
    });
}
