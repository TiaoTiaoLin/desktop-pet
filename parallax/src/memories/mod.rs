//! What Mochi remembers: `MemoriesView.tsx`.
use parallax::gpui::{Context, IntoElement, Render, Window, div, prelude::*};

use crate::cake::{FONT, colours};

pub struct Memories;

impl Memories {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for Memories {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colours(cx);
        div().size_full().bg(c.bg).text_color(c.text).font_family(FONT)
    }
}
