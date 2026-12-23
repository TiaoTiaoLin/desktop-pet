//! For developers: MOCHI_GALLERY=1 shows every animation at once, held
//! MOCHI_AT seconds in, to compare with the web app.
use parallax::gpui::{App, AppContext as _, Bounds, Context, IntoElement, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size};

use crate::art::{Art, Scene};
use crate::home::sheet;
use crate::pet::{ART, Look, RESTING};

struct Gallery(Vec<(String, Art)>, f32);

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().bg(rgb(0xa9c3d5)).flex().flex_wrap().content_start().children(self.0.iter().map(|(name, art)| {
            div().relative().w(px(140.)).h(px(132.)).text_size(px(10.)).child(art.held((10., 22.), 1., self.1).absolute().size_full()).child(name.clone())
        }))
    }
}

pub fn show(cx: &mut App) {
    let mut names: Vec<&str> = ART.keys().filter_map(|k| k.strip_prefix("eyes/")).collect();
    names.sort_unstable();
    let at = std::env::var("MOCHI_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(1.);
    let all = names
        .into_iter()
        .map(|anim| {
            let look = Look { anim: anim.into(), word: Some(("curious".into(), "好奇的".into())), ..Default::default() };
            let classes = look.classes();
            (anim.to_owned(), Art::new(Scene::new(&look.markup(RESTING), sheet(false), &["stage", "hitbox", &classes], look.vars())))
        })
        .collect();
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1400.), px(930.)), cx))), ..Default::default() };
    cx.open_window(options, move |_, cx| cx.new(|_| Gallery(all, at))).detach_and_log_err(cx);
    cx.activate(true);
}
