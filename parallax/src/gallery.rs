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

/// MOCHI_GALLERY=scenery: four trails, a garden and the toys, with made-up news.
pub fn scenery(cx: &mut App) {
    use crate::scenery::{Garden, Hears as _, Toy, Trail};
    use serde_json::json;
    let season = std::env::var("MOCHI_SEASON").unwrap_or_else(|_| "autumn".into());
    let holiday = std::env::var("MOCHI_HOLIDAY").ok();
    let today = json!({ "season": season, "holiday": holiday, "snail": true, "visitor": { "id": "bunny", "icon": "🐰", "name": "Bunny" } });
    let places = std::env::var("MOCHI_PLACES").unwrap_or_else(|_| "the mossy woods,the mountain top,the crystal caves,the moonlit pond".into());
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1300.), px(500.)), cx))), ..Default::default() };
    cx.open_window(options, move |window, cx| {
        crate::cake::init(cx);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_secs_f64());
        let trails: Vec<_> = places
            .split(',')
            .enumerate()
            .map(|(i, place)| {
                cx.new(|cx| {
                    let mut t = Trail::new(cx);
                    t.hear("season", &today);
                    let critter = json!({ "id": "bunny", "name": "Bunny", "icon": "🐰", "companion": i % 2 == 0 });
                    t.hear("adventure-changed", &json!({ "trip": { "kind": "explore", "started_at": now - 1799., "ends_at": now + 1800., "place": place, "critter": critter }, "minutes_per_find": 5, "max_finds": 9 }));
                    t.hear("trail", &json!({ "walking": true, "mochi_x": 200 + 100 * i }));
                    t
                })
            })
            .collect();
        let garden = cx.new(|cx| {
            let mut g = Garden::new(cx);
            let plants: Vec<_> = ["strawberry", "blueberry", "mint", "sunflower", "moonflower", "pumpkin", "tulip", "watermelon", "grapes", "fir"]
                .iter()
                .enumerate()
                .map(|(i, k)| json!({ "id": i, "x": 300 + 80 * i, "kind": k, "stage": "fruit", "fruits": 1 + i % 3, "open": true, "dormant": i == 6 }))
                .collect();
            g.hear("season", &today);
            g.hear("home", &json!({ "placed": { "window": "lace_curtains", "lamp": "candle" }, "keepsakes": [] }));
            g.hear("settings-changed", &json!({ "cottage": true, "pet_size": "normal" }));
            g.hear("garden", &json!(plants));
            g
        });
        let toys = ["ball", "strawberry"].map(|k| {
            cx.new(|cx| {
                let mut t = Toy::new(cx);
                t.hear("toy-state", &json!([k, 25.0]));
                t
            })
        });
        let all = cx.new(|_| Scenes(trails, garden, toys));
        cx.new(|cx| parallax::widgets::Root::new(all, window, cx))
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}

struct Scenes(Vec<parallax::gpui::Entity<crate::scenery::Trail>>, parallax::gpui::Entity<crate::scenery::Garden>, [parallax::gpui::Entity<crate::scenery::Toy>; 2]);

impl Render for Scenes {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let trails = self.0.iter().map(|t| div().w(px(640.)).h(px(170.)).m(px(3.)).child(t.clone()));
        let toys = self.2.iter().map(|t| div().size(px(56.)).child(t.clone()));
        div().size_full().bg(rgb(0xa9c3d5)).child(div().flex().flex_wrap().children(trails)).child(div().flex().children(toys)).child(div().w(px(1300.)).h(px(60.)).child(self.1.clone()))
    }
}
