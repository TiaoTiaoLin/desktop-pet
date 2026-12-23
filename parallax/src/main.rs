//! Mochi, drawn natively with Parallax over the same backend as the Tauri app.
mod art;
mod home;
mod pet;

use parallax::gpui::{AnyView, App, AppContext as _, Context, IntoElement, Render, Window, div, prelude::*};

/// A window whose view isn't drawn yet.
struct Blank;
impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

fn view(label: &str, _query: &str, window: &mut Window, cx: &mut App) -> AnyView {
    match label {
        "main" => cx.new(|cx| home::Stage::new(window, cx)).into(),
        _ => cx.new(|_| Blank).into(),
    }
}

fn main() {
    tauri::ui::set_views(|cx| parallax::widgets::init(cx), view);
    desktop_pet_lib::run();
}
