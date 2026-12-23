//! Painting a scene, a few frames a second.
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

use parallax::gpui::{
    App, Bounds, Context, FillOptions, FillRule, FontWeight, IntoElement, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, StrokeOptions, Styled, Task, TextAlign, TextRun, Window, canvas, font, point, px,
};

use super::geom::{self, Affine, P, Seg};
use super::scene::{Item, Scene, Starts};

pub fn reduced_motion(cx: &App) -> bool {
    cx.reduce_motion()
}

/// A drawing that's playing: its scene, and when each part began to move.
pub struct Art {
    scene: Rc<Scene>,
    starts: Rc<RefCell<Starts>>,
    born: Instant,
    changed: Instant,
}

impl Art {
    pub fn new(scene: Scene) -> Self {
        Self { scene: Rc::new(scene), starts: Rc::default(), born: Instant::now(), changed: Instant::now() }
    }

    /// The next drawing: parts that were there already go on moving.
    pub fn show(&mut self, scene: Scene) {
        let mut names = HashSet::new();
        scene.items.iter().for_each(|i| i.names(&mut names));
        self.starts.borrow_mut().retain(|k, _| names.contains(k));
        self.scene = Rc::new(scene);
        self.changed = Instant::now();
    }

    /// Whether anything in it still moves.
    pub fn moving(&self) -> bool {
        self.scene.endless || self.changed.elapsed().as_secs_f32() < self.scene.ends + 0.1
    }

    /// The drawing, one unit to `scale` pixels, its (0, 0) at `origin` in the element.
    pub fn element(&self, origin: P, scale: f32) -> impl IntoElement + Styled + use<> {
        self.frame(origin, scale, self.starts.clone(), self.born.elapsed().as_secs_f32())
    }

    /// The same, as it is `secs` after it began.
    pub fn held(&self, origin: P, scale: f32, secs: f32) -> impl IntoElement + Styled + use<> {
        let starts: Rc<RefCell<Starts>> = Rc::default();
        self.scene.items.iter().for_each(|i| Brush { starts: &mut starts.borrow_mut(), now: 0. }.keep_time(i));
        self.frame(origin, scale, starts, secs)
    }

    fn frame(&self, origin: P, scale: f32, starts: Rc<RefCell<Starts>>, now: f32) -> impl IntoElement + Styled + use<> {
        let scene = self.scene.clone();
        canvas(
            |_, _, _| (),
            move |b: Bounds<Pixels>, (), window, cx| {
                let place = Affine::translate(f32::from(b.origin.x) + origin.0, f32::from(b.origin.y) + origin.1).then(Affine::scale(scale, scale));
                let mut brush = Brush { starts: &mut starts.borrow_mut(), now };
                for i in &scene.items {
                    brush.item(i, place, None, window, cx);
                }
            },
        )
    }
}

/// Paints a still drawing straight away, inside another element's painting.
pub fn stamp(scene: &Scene, at: P, scale: f32, opacity: f32, window: &mut Window, cx: &mut App) {
    let place = Affine::translate(at.0, at.1).then(Affine::scale(scale, scale));
    window.with_element_opacity(Some(opacity), |window| {
        let mut brush = Brush { starts: &mut Starts::new(), now: 0. };
        for i in &scene.items {
            brush.item(i, place, None, window, cx);
        }
    });
}

struct Brush<'a> {
    starts: &'a mut Starts,
    now: f32,
}

impl Brush<'_> {
    fn item(&mut self, i: &Item, outer: Affine, clip: Option<Rc<Vec<P>>>, window: &mut Window, cx: &mut App) {
        let (own, opacity) = i.pose(self.now, self.starts);
        if opacity <= 0.001 {
            // Its parts keep their time while it can't be seen.
            return i.children.iter().for_each(|c| self.keep_time(c));
        }
        let place = outer.then(own);
        let clip = match &i.clip {
            Some(c) => Some(Rc::new(c.iter().map(|p| place.at(*p)).collect::<Vec<_>>())),
            None => clip,
        };
        window.with_element_opacity((opacity < 0.999).then_some(opacity), |window| {
            paint(i, place, clip.as_deref(), window, cx);
            for c in &i.children {
                self.item(c, place, clip.clone(), window, cx);
            }
        });
    }

    fn keep_time(&mut self, i: &Item) {
        i.pose(self.now, self.starts);
        i.children.iter().for_each(|c| self.keep_time(c));
    }
}

fn at(p: P) -> parallax::gpui::Point<Pixels> {
    point(px(p.0), px(p.1))
}

fn trace(b: &mut PathBuilder, shape: &[Seg], m: Affine) {
    for s in shape {
        match *s {
            Seg::Move(p) => b.move_to(at(m.at(p))),
            Seg::Line(p) => b.line_to(at(m.at(p))),
            Seg::Cubic(c1, c2, p) => b.cubic_bezier_to(at(m.at(p)), at(m.at(c1)), at(m.at(c2))),
            Seg::Close => b.close(),
        }
    }
}

fn paint(i: &Item, m: Affine, clip: Option<&Vec<P>>, window: &mut Window, cx: &mut App) {
    let size = m.size();
    if size < 0.001 {
        return;
    }
    if !i.shape.is_empty() {
        // Cut to a convex outline, the shape becomes short lines.
        let lines = clip.map(|c| (c, geom::flatten(&i.shape, 14).into_iter().map(|(l, closed)| (l.into_iter().map(|p| m.at(p)).collect::<Vec<_>>(), closed)).collect::<Vec<_>>()));
        if let Some(fill) = i.fill {
            let mut b = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions { fill_rule: FillRule::NonZero }));
            match &lines {
                None => trace(&mut b, &i.shape, m),
                Some((c, lines)) => {
                    for (l, _) in lines {
                        let cut: Vec<_> = geom::clip_fill(l, c).into_iter().map(at).collect();
                        if cut.len() > 2 {
                            b.add_polygon(&cut, true);
                        }
                    }
                }
            }
            if let Ok(p) = b.build() {
                window.paint_path(p, fill);
            }
        }
        if let Some((width, colour)) = i.stroke {
            let style = StrokeOptions {
                line_width: width * size,
                line_cap: if i.round { LineCap::Round } else { LineCap::Butt },
                line_join: if i.join { LineJoin::Round } else { LineJoin::Miter },
                ..Default::default()
            };
            let mut b = PathBuilder::stroke(px(width * size)).with_style(PathStyle::Stroke(style));
            if !i.dash.is_empty() {
                b = b.dash_array(&i.dash.iter().map(|d| px(d * size)).collect::<Vec<_>>());
            }
            match lines {
                None => trace(&mut b, &i.shape, m),
                Some((c, lines)) => {
                    for (mut l, closed) in lines {
                        if closed {
                            l.push(l[0]);
                        }
                        for part in geom::clip_line(&l, c) {
                            b.add_polygon(&part.into_iter().map(at).collect::<Vec<_>>(), false);
                        }
                    }
                }
            }
            if let Ok(p) = b.build() {
                window.paint_path(p, colour);
            }
        }
    }
    if let (Some(t), Some(fill)) = (&i.text, i.fill) {
        let mut face = font(".SystemUIFont");
        face.weight = if t.bold { FontWeight::BOLD } else { FontWeight::NORMAL };
        let run = TextRun { len: t.text.len(), font: face, color: fill, background_color: None, underline: None, strikethrough: None };
        let line = window.text_system().shape_line(t.text.clone().into(), px(t.size * size), &[run], None);
        let (x, y) = m.at(t.at);
        let back = match t.anchor {
            'm' => line.width / 2.,
            'e' => line.width,
            _ => px(0.),
        };
        let height = line.ascent + line.descent;
        let _ = line.paint(point(px(x) - back, px(y) - line.ascent), height, TextAlign::Left, None, window, cx);
    }
}

/// Draws a view again so many times a second, for as long as it needs it.
pub struct FpsClock {
    fps: u32,
    task: Option<Task<()>>,
}

impl FpsClock {
    pub fn new() -> Self {
        Self { fps: 0, task: None }
    }

    /// 0 stops it.
    pub fn set<V: 'static>(&mut self, fps: u32, cx: &mut Context<V>) {
        if fps == self.fps {
            return;
        }
        self.fps = fps;
        self.task = (fps > 0).then(|| {
            cx.spawn(async move |view, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs_f32(1. / fps as f32)).await;
                    if view.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            })
        });
    }
}

