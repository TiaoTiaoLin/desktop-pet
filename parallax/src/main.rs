//! Mochi, drawn natively with Parallax over the same backend as the Tauri app.
mod art;
mod cake;
mod gallery;
mod home;
mod journal;
mod learn;
mod memories;
mod pet;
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
        "memories" => cx.new(|cx| memories::Memories::new(window, cx)).into(),
        _ => cx.new(|_| Blank).into(),
    }
}

fn main() {
    if std::env::var_os("MOCHI_GALLERY").is_some() {
        if let Err(e) = parallax::run(gallery::show) {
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
