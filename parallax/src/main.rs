//! Mochi, drawn natively with Parallax over the same backend as the Tauri app.
mod art;
mod cake;
mod gallery;
mod home;
mod journal;
mod learn;
mod memories;
mod pet;
mod prefs;
mod scenery;
mod voice;

use parallax::gpui::{AnyView, App, AppContext as _, Context, IntoElement, Render, Window, div, prelude::*};

/// A window whose view isn't drawn yet.
struct Blank;
impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

fn view(label: &str, query: &str, window: &mut Window, cx: &mut App) -> AnyView {
    match label {
        "main" => cx.new(|cx| home::Stage::new(window, cx)).into(),
        "journal" => cx.new(|cx| journal::Journal::new(query, window, cx)).into(),
        "learn" => cx.new(|cx| learn::Learn::new(query, window, cx)).into(),
        // No to-do window here yet: Memories shows the to-dos that have a time.
        "memories" | "todo" => cx.new(|cx| memories::Memories::new(window, cx)).into(),
        "settings" => cx.new(|cx| prefs::Settings::new(window, cx)).into(),
        "setup" => cx.new(|cx| prefs::Setup::new(window, cx)).into(),
        "garden" => cx.new(scenery::Garden::new).into(),
        "toy" => cx.new(scenery::Toy::new).into(),
        "trail" => cx.new(scenery::Trail::new).into(),
        _ => cx.new(|_| Blank).into(),
    }
}

fn main() {
    if let Ok(which) = std::env::var("MOCHI_GALLERY") {
        if let Err(e) = parallax::run(if which == "scenery" { gallery::scenery } else { gallery::show }) {
            eprintln!("{e}");
        }
        return;
    }
    tauri::ui::set_views(
        |cx| {
            cake::init(cx);
        },
        view,
    );
    desktop_pet_lib::run();
}
