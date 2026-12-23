//! Learning English: `LearnView.tsx`.
use parallax::gpui::{Context, IntoElement, Render, Window, div, prelude::*};

use crate::cake::{FONT, colours};

pub struct Learn;

impl Learn {
    pub fn new(_query: &str, _: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for Learn {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colours(cx);
        div().size_full().bg(c.bg).text_color(c.text).font_family(FONT)
    }
}
