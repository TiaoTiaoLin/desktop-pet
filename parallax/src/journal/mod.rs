//! The adventure journal and Mochi's home: `JournalView.tsx`, `Home.tsx`.
use parallax::gpui::{Context, IntoElement, Render, Window, div, prelude::*};

use crate::cake::{FONT, colours};

pub struct Journal;

impl Journal {
    pub fn new(_query: &str, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for Journal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colours(cx);
        div().size_full().bg(c.bg).text_color(c.text).font_family(FONT)
    }
}
