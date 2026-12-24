//! The toy's own little window: `ToyView.tsx`. Rust moves it; this draws it spinning.
use std::sync::OnceLock;

use parallax::gpui::{ClickEvent, Context, IntoElement, MouseButton, Render, Window, div, prelude::*, px};
use serde_json::{Value, json};
use tauri::ui::invoke;

use super::{Hears, follow, size_of};
use crate::art::{Art, Scene, Sheet, Vars};
use crate::cake::tip;
use crate::pet::art;

pub struct Toy {
    kind: String,
    angle: f32,
    size: f32,
    art: Art,
}

fn sheet() -> &'static Sheet {
    static SHEET: OnceLock<Sheet> = OnceLock::new();
    SHEET.get_or_init(|| Sheet::read(&[include_str!("../../../src/Toy.css"), include_str!("../../../src/Strawberry.css")], false))
}

impl Toy {
    pub fn new(cx: &mut Context<Self>) -> Self {
        follow("toy", &["toy-state", "settings-changed"], &[("settings-changed", "settings_get")], cx);
        let mut s = Self { kind: "ball".into(), angle: 0., size: 1., art: Art::new(Scene { items: vec![], endless: false, ends: 0. }) };
        s.draw();
        s
    }

    fn draw(&mut self) {
        let markup = format!(r#"<g transform="rotate({})">{}</g>"#, self.angle, art(&format!("toy/{}", self.kind)));
        self.art.show(Scene::new(&markup, sheet(), &["toy"], Vars::new()));
    }
}

impl Hears for Toy {
    fn hear(&mut self, event: &str, v: &Value) {
        if event == "toy-state" {
            self.kind = v[0].as_str().unwrap_or("ball").into();
            self.angle = v[1].as_f64().unwrap_or(0.) as f32;
            self.draw();
        } else {
            self.size = size_of(v);
        }
    }
}

impl Render for Toy {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let v = window.viewport_size();
        let middle = (f32::from(v.width) / 2., f32::from(v.height) / 2.);
        div()
            .id("toy")
            .size_full()
            .cursor_grab()
            .tooltip(tip("Drag to throw · double-click to put away"))
            .on_mouse_down(MouseButton::Left, |_, _, _| drop(invoke("toy_pointer_down", json!({}))))
            .on_click(|e: &ClickEvent, _, _| {
                if e.click_count() == 2 {
                    drop(invoke("toy_away", json!({})));
                }
            })
            .child(self.art.element(middle, self.size).absolute().left(px(0.)).top(px(0.)).size_full())
    }
}
