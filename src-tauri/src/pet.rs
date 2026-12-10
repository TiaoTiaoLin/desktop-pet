//! The pet's body: physics, behaviour state machine, dragging and click-through.
//!
//! The pet lives in a small transparent window. A background loop moves that
//! window around the screen and tells the webview which animation to play.
//! All positions here are physical pixels in screen space; speeds are given in
//! logical pixels and multiplied by the monitor's scale factor.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use rand::Rng;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewWindow};

use crate::input;
use crate::mood::SharedMood;

const TICK: Duration = Duration::from_millis(16);
const GRAVITY: f64 = 2600.0; // logical px/s²
const WALK_SPEED: f64 = 32.0; // logical px/s: a slow, heavy waddle
const MAX_THROW: f64 = 3500.0; // logical px/s
const BOUNCE_MIN: f64 = 900.0; // landing speed above which the pet bounces
const DRAG_THRESHOLD: f64 = 5.0; // logical px of movement before a press counts as a drag
/// Landing this hard (logical px/s) leaves the pet dizzy.
const DIZZY_SPEED: f64 = 1900.0;
/// No keyboard or mouse input this long means you've stepped away...
const AWAY_SECS: u64 = 5 * 60;
/// ...and this long, Mochi gets bored and naps.
const LONELY_NAP_SECS: u64 = 10 * 60;
/// How far (logical px) the eyes look for the cursor before resting.
const GAZE_RANGE: f64 = 260.0;
/// Petting: this many back-and-forth strokes over Mochi, each at least
/// STROKE_MIN logical px, within PET_WINDOW.
const STROKES_NEEDED: usize = 4;
const STROKE_MIN: f64 = 10.0;
const PET_WINDOW: Duration = Duration::from_millis(1600);
/// Window sizes (logical px): the pet (with room above it for the hover bar,
/// so showing the bar never resizes the window, which flickers), or the pet
/// with a chat/notice panel above it.
const PET_SIZE: (f64, f64) = (200.0, 160.0);
const CHAT_SIZE: (f64, f64) = (300.0, 400.0);

/// A window-relative rectangle in logical pixels where the pet can be clicked.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub enum Cmd {
    PointerDown,
    PointerUp,
    Sleep,
    Wake,
    Reset,
    /// The webview (re)loaded and needs the current state.
    Resync,
    /// The panel above the pet (chat or notices) opened or closed. `focus`
    /// takes keyboard focus, which only the chat should do.
    Expand { open: bool, focus: bool },
    /// The hover bar of icons above the pet showed or hid: the pet holds still.
    Bar(bool),
    /// Stay quiet and put (during a focus session).
    Calm(bool),
    /// Someone is talking to the pet: wake up.
    Attention,
    /// An action chosen by the AI, such as a hop.
    Act(Anim),
}

/// Managed Tauri state: how commands talk to the pet loop.
pub struct PetHandle {
    pub tx: mpsc::Sender<Cmd>,
    pub hit_regions: Arc<Mutex<Vec<Rect>>>,
    /// The pet window's native handle (0 if unknown), so Look can skip it.
    pub own_hwnd: isize,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Anim {
    Idle,
    Walk,
    Sit,
    Sleep,
    Fall,
    Drag,
    Happy,
    /// A big sleepy yawn.
    Yawn,
    /// Glancing left and right.
    LookAround,
    /// Hello! You came back.
    Wave,
    /// Thrown too hard.
    Dizzy,
    /// Being petted.
    Loved,
}

/// How Mochi feels, shown on its face.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Debug)]
#[serde(rename_all = "snake_case")]
enum Feel {
    Happy,
    Content,
    Lonely,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
struct PetState {
    anim: Anim,
    facing: i8,
    feel: Feel,
    tired: bool,
}

/// Tracks the cursor rubbing back and forth over Mochi.
#[derive(Default)]
struct Petting {
    last_x: Option<f64>,
    /// Where the current stroke started and its direction.
    anchor: f64,
    dir: f64,
    strokes: VecDeque<Instant>,
}

impl Petting {
    /// Feeds a cursor x (logical px) while it is over Mochi; true once the
    /// movement adds up to petting.
    fn feed(&mut self, x: f64, now: Instant) -> bool {
        let Some(last) = self.last_x.replace(x) else {
            self.anchor = x;
            return false;
        };
        let step = x - last;
        if step == 0.0 {
            return false;
        }
        let dir = step.signum();
        if dir != self.dir {
            // Turned around: count the stroke just finished if it was long enough.
            if self.dir != 0.0 && (last - self.anchor).abs() >= STROKE_MIN {
                self.strokes.push_back(now);
            }
            self.dir = dir;
            self.anchor = last;
        }
        while self.strokes.front().is_some_and(|t| now.duration_since(*t) > PET_WINDOW) {
            self.strokes.pop_front();
        }
        if self.strokes.len() >= STROKES_NEEDED {
            self.strokes.clear();
            return true;
        }
        false
    }

    fn reset(&mut self) {
        *self = Petting::default();
    }
}

/// Late at night Mochi is extra sleepy.
fn is_night() -> bool {
    use chrono::Timelike;
    let h = chrono::Local::now().hour();
    h >= 23 || h < 6
}

struct Drag {
    /// Cursor position minus window position at grab time.
    offset: (f64, f64),
    start: (f64, f64),
    moved: bool,
    was_grounded: bool,
    trail: VecDeque<(Instant, f64, f64)>,
}

enum Mode {
    Grounded { anim: Anim, until: Instant },
    Airborne,
    Dragging(Drag),
}

#[derive(Clone, Copy)]
struct Area {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

struct Pet {
    app: AppHandle,
    win: WebviewWindow,
    regions: Arc<Mutex<Vec<Rect>>>,
    mood: SharedMood,
    expanded: bool,
    bar: bool,
    calm: bool,
    own_hwnd: isize,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    facing: i8,
    w: f64,
    h: f64,
    scale: f64,
    area: Area,
    mode: Mode,
    ticks: u64,
    ignoring: Option<bool>,
    hovering: Option<bool>,
    last_pos: Option<(i32, i32)>,
    last_sent: Option<PetState>,
    /// You dropped or threw it (not the drop-in at start), and whether it
    /// then landed hard enough to be dizzy.
    thrown: bool,
    hard_landing: bool,
    /// You stepped away from the computer (no input for AWAY_SECS).
    away: bool,
    /// Asleep because you were away, so coming back wakes it.
    lonely_nap: bool,
    petting: Petting,
    last_gaze: Option<(i8, i8)>,
}

pub fn spawn(app: &AppHandle, mood: SharedMood) -> tauri::Result<PetHandle> {
    let win = app
        .get_webview_window("main")
        .expect("the main window is declared in tauri.conf.json");
    let (tx, rx) = mpsc::channel();
    let regions = Arc::new(Mutex::new(Vec::new()));
    #[cfg(windows)]
    let own_hwnd = win.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    #[cfg(not(windows))]
    let own_hwnd = 0;

    let mut pet = Pet {
        app: app.clone(),
        win,
        regions: regions.clone(),
        mood,
        expanded: false,
        bar: false,
        calm: false,
        own_hwnd,
        x: 0.0,
        y: 0.0,
        vx: 0.0,
        vy: 0.0,
        facing: -1,
        w: 160.0,
        h: 160.0,
        scale: 1.0,
        area: Area { left: 0.0, top: 0.0, right: 1920.0, bottom: 1080.0 },
        mode: Mode::Airborne,
        ticks: 0,
        ignoring: None,
        hovering: None,
        last_pos: None,
        last_sent: None,
        thrown: false,
        hard_landing: false,
        away: false,
        lonely_nap: false,
        petting: Petting::default(),
        last_gaze: None,
    };
    pet.refresh_metrics();
    pet.place_at_start();
    pet.apply_position();
    pet.win.show()?;

    thread::Builder::new().name("pet-loop".into()).spawn(move || {
        let mut last = Instant::now();
        loop {
            let frame_start = Instant::now();
            let dt = frame_start.duration_since(last).as_secs_f64().min(0.05);
            last = frame_start;

            while let Ok(cmd) = rx.try_recv() {
                pet.handle(cmd);
            }
            pet.tick(dt);

            if let Some(rest) = TICK.checked_sub(frame_start.elapsed()) {
                thread::sleep(rest);
            }
        }
    })?;

    Ok(PetHandle { tx, hit_regions: regions, own_hwnd })
}

impl Pet {
    fn cursor(&self) -> Option<(f64, f64)> {
        self.app.cursor_position().ok().map(|p| (p.x, p.y))
    }

    fn ground(&self) -> f64 {
        self.area.bottom - self.h
    }

    /// Re-reads scale factor, window size and the work area (screen minus taskbar).
    fn refresh_metrics(&mut self) {
        if let Ok(s) = self.win.scale_factor() {
            self.scale = s;
        }
        if let Ok(size) = self.win.outer_size() {
            self.w = size.width as f64;
            self.h = size.height as f64;
        }
        let monitor = self
            .win
            .current_monitor()
            .ok()
            .flatten()
            .or_else(|| self.win.primary_monitor().ok().flatten());
        if let Some(m) = monitor {
            let wa = m.work_area();
            self.area = Area {
                left: wa.position.x as f64,
                top: wa.position.y as f64,
                right: wa.position.x as f64 + wa.size.width as f64,
                bottom: wa.position.y as f64 + wa.size.height as f64,
            };
        }
    }

    /// Drops the pet in from near the top right of the screen.
    fn place_at_start(&mut self) {
        self.x = self.area.right - self.w - 120.0 * self.scale;
        self.y = self.area.top + 40.0 * self.scale;
        self.vx = 0.0;
        self.vy = 0.0;
        self.thrown = false;
        self.hard_landing = false;
        self.mode = Mode::Airborne;
    }

    fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::PointerDown => {
                if let Some((cx, cy)) = self.cursor() {
                    let was_grounded = matches!(self.mode, Mode::Grounded { .. });
                    self.hard_landing = false;
                    self.mode = Mode::Dragging(Drag {
                        offset: (cx - self.x, cy - self.y),
                        start: (cx, cy),
                        moved: false,
                        was_grounded,
                        trail: VecDeque::new(),
                    });
                }
            }
            Cmd::PointerUp => {
                if let Mode::Dragging(_) = self.mode {
                    let Mode::Dragging(d) = std::mem::replace(&mut self.mode, Mode::Airborne) else {
                        unreachable!()
                    };
                    self.mode = self.release(d);
                }
            }
            Cmd::Sleep => {
                if let Mode::Grounded { .. } = self.mode {
                    self.mode = Mode::Grounded {
                        anim: Anim::Sleep,
                        until: Instant::now() + Duration::from_secs(600),
                    };
                }
            }
            Cmd::Wake => {
                if let Mode::Grounded { anim: Anim::Sleep, .. } = self.mode {
                    self.mode = self.happy();
                }
            }
            Cmd::Reset => self.place_at_start(),
            Cmd::Resync => {
                self.last_sent = None;
                self.hovering = None;
                self.last_gaze = None;
            }
            Cmd::Expand { open, focus } => self.set_expanded(open, focus),
            Cmd::Bar(show) => self.bar = show,
            Cmd::Calm(calm) => {
                self.calm = calm;
                if calm {
                    if let Mode::Grounded { anim: Anim::Walk, .. } = self.mode {
                        self.mode = Mode::Grounded { anim: Anim::Sit, until: Instant::now() + Duration::from_secs(8) };
                    }
                }
            }
            Cmd::Attention => {
                if let Mode::Grounded { anim: Anim::Sleep, .. } = self.mode {
                    self.mode = Mode::Grounded { anim: Anim::Idle, until: Instant::now() + Duration::from_secs(4) };
                }
            }
            Cmd::Act(anim) => {
                if let Mode::Grounded { .. } = self.mode {
                    self.mode = match anim {
                        Anim::Happy => self.happy(),
                        Anim::Sit => Mode::Grounded { anim, until: Instant::now() + Duration::from_secs(5) },
                        Anim::Sleep => Mode::Grounded { anim, until: Instant::now() + Duration::from_secs(40) },
                        _ => return,
                    };
                }
            }
        }
    }

    /// Grows the window to make room for the panel, keeping the pet's feet
    /// where they are, and holds the pet still while it is open.
    fn set_expanded(&mut self, open: bool, focus: bool) {
        if open && focus {
            let _ = self.win.set_focus();
        }
        if self.expanded == open {
            return;
        }
        self.expanded = open;
        self.resize();
        if open {
            if let Mode::Grounded { anim: Anim::Walk | Anim::Sleep, .. } = self.mode {
                self.mode = Mode::Grounded { anim: Anim::Idle, until: Instant::now() + Duration::from_secs(4) };
            }
        }
    }

    /// Sizes the window for what is showing, keeping the pet's feet in place.
    fn resize(&mut self) {
        let (lw, lh) = if self.expanded { CHAT_SIZE } else { PET_SIZE };
        let (nw, nh) = (lw * self.scale, lh * self.scale);
        self.x += (self.w - nw) / 2.0;
        self.y += self.h - nh;
        self.w = nw;
        self.h = nh;
        self.x = self.x.clamp(self.area.left, (self.area.right - nw).max(self.area.left));
        self.y = self.y.max(self.area.top);
        let _ = self.win.set_size(LogicalSize::new(lw, lh));
        self.apply_position();
    }

    fn tick(&mut self, dt: f64) {
        self.ticks += 1;
        if self.ticks % 30 == 0 {
            self.refresh_metrics();
        }
        let cursor = self.cursor();
        crate::screen::note_foreground(self.own_hwnd);
        if self.ticks % 30 == 0 {
            self.watch_presence();
        }
        let asleep = matches!(self.mode, Mode::Grounded { anim: Anim::Sleep, .. });
        if let Ok(mut mood) = self.mood.lock() {
            mood.tick(dt, asleep);
        }

        let mode = std::mem::replace(&mut self.mode, Mode::Airborne);
        self.mode = match mode {
            Mode::Dragging(d) => self.step_drag(d, cursor),
            Mode::Airborne => self.step_air(dt),
            Mode::Grounded { anim, until } => self.step_ground(anim, until, dt),
        };

        self.update_click_through(cursor);
        self.apply_position();
        self.emit_state();
        if self.ticks % 3 == 0 {
            self.emit_gaze(cursor);
        }
    }

    /// Notices you leaving and coming back. Called twice a second.
    fn watch_presence(&mut self) {
        let idle = input::idle_seconds();
        let Mode::Grounded { anim, .. } = self.mode else {
            return;
        };
        if anim != Anim::Sleep {
            self.lonely_nap = false;
        }
        if !self.away {
            if idle >= AWAY_SECS {
                self.away = true;
            }
            return;
        }
        if idle < 2 {
            // You're back: wake up (if bored-asleep) and say hello.
            self.away = false;
            if anim != Anim::Sleep || self.lonely_nap {
                self.lonely_nap = false;
                self.mode = Mode::Grounded { anim: Anim::Wave, until: Instant::now() + Duration::from_millis(2400) };
                if let Ok(mut mood) = self.mood.lock() {
                    mood.cheer(4.0);
                }
            }
        } else if idle >= LONELY_NAP_SECS && anim != Anim::Sleep && !self.expanded && !self.calm {
            self.lonely_nap = true;
            self.mode = Mode::Grounded { anim: Anim::Sleep, until: Instant::now() + Duration::from_secs(3600) };
            // Left alone for a while: a little lonely until you pet it or chat.
            if let Ok(mut mood) = self.mood.lock() {
                mood.cheer(-15.0);
            }
        }
    }

    /// Where the eyes look: toward the cursor when it's near, else ahead.
    /// Sent as tenths in -10..=10, and only when it changes.
    fn emit_gaze(&mut self, cursor: Option<(f64, f64)>) {
        let awake = matches!(
            self.mode,
            Mode::Grounded { anim: Anim::Idle | Anim::Sit | Anim::Walk | Anim::Happy | Anim::Wave, .. }
        );
        let gaze = match (awake, cursor) {
            (true, Some((cx, cy))) => {
                // The eyes sit about 52 logical px above the window's bottom.
                let ex = self.x + self.w / 2.0;
                let ey = self.y + self.h - 52.0 * self.scale;
                let (dx, dy) = ((cx - ex) / self.scale, (cy - ey) / self.scale);
                if dx.hypot(dy) > GAZE_RANGE * 3.0 {
                    (0, 0)
                } else {
                    // Standing about: turn to face you.
                    let still = matches!(self.mode, Mode::Grounded { anim: Anim::Idle | Anim::Sit | Anim::Wave, .. });
                    if still && dx.abs() > 80.0 {
                        self.facing = dx.signum() as i8;
                    }
                    let q = |v: f64| ((v / GAZE_RANGE).clamp(-1.0, 1.0) * 10.0).round() as i8;
                    (q(dx), q(dy))
                }
            }
            _ => (0, 0),
        };
        if self.last_gaze != Some(gaze) && self.app.emit("pet-gaze", gaze).is_ok() {
            self.last_gaze = Some(gaze);
        }
    }

    fn step_drag(&mut self, mut d: Drag, cursor: Option<(f64, f64)>) -> Mode {
        if let Some((cx, cy)) = cursor {
            self.x = cx - d.offset.0;
            self.y = cy - d.offset.1;
            if !d.moved && (cx - d.start.0).hypot(cy - d.start.1) > DRAG_THRESHOLD * self.scale {
                d.moved = true;
            }
            let now = Instant::now();
            d.trail.push_back((now, cx, cy));
            while d.trail.len() > 2 && now.duration_since(d.trail[0].0) > Duration::from_millis(100) {
                d.trail.pop_front();
            }
        }
        // The webview can miss the mouse-up when the cursor outruns the window,
        // so the real button state decides when the drag ends.
        if !input::left_button_down() {
            return self.release(d);
        }
        Mode::Dragging(d)
    }

    fn release(&mut self, d: Drag) -> Mode {
        if !d.moved {
            // A click, not a drag: the pet reacts to being poked.
            if let Ok(mut mood) = self.mood.lock() {
                mood.cheer(3.0);
            }
            return if d.was_grounded { self.happy() } else { Mode::Airborne };
        }
        let (mut vx, mut vy) = (0.0, 0.0);
        if let (Some(first), Some(last)) = (d.trail.front(), d.trail.back()) {
            let span = last.0.duration_since(first.0).as_secs_f64();
            if span > 0.005 {
                vx = (last.1 - first.1) / span;
                vy = (last.2 - first.2) / span;
            }
        }
        let speed = vx.hypot(vy);
        let max = MAX_THROW * self.scale;
        if speed > max {
            vx *= max / speed;
            vy *= max / speed;
        }
        self.vx = vx;
        self.vy = vy;
        self.thrown = true;
        Mode::Airborne
    }

    fn step_air(&mut self, dt: f64) -> Mode {
        self.vy += GRAVITY * self.scale * dt;
        self.vx *= (1.0 - 0.3 * dt).max(0.0);
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        if self.vx.abs() > 30.0 * self.scale {
            self.facing = self.vx.signum() as i8;
        }

        if self.x < self.area.left {
            self.x = self.area.left;
            self.vx = -self.vx * 0.5;
        }
        if self.x + self.w > self.area.right {
            self.x = self.area.right - self.w;
            self.vx = -self.vx * 0.5;
        }
        if self.y < self.area.top {
            self.y = self.area.top;
            if self.vy < 0.0 {
                self.vy = -self.vy * 0.4;
            }
        }

        let ground = self.ground();
        if self.y < ground {
            return Mode::Airborne;
        }
        self.y = ground;
        if self.thrown && (self.vy > DIZZY_SPEED * self.scale || self.vx.abs() > 2.0 * DIZZY_SPEED * self.scale) {
            self.hard_landing = true;
        }
        if self.vy > BOUNCE_MIN * self.scale {
            self.vy = -self.vy * 0.25;
            self.vx *= 0.5;
            return Mode::Airborne;
        }
        self.vx = 0.0;
        self.vy = 0.0;
        self.thrown = false;
        if std::mem::take(&mut self.hard_landing) {
            return Mode::Grounded { anim: Anim::Dizzy, until: Instant::now() + Duration::from_millis(2600) };
        }
        // Sit for a moment after landing.
        Mode::Grounded { anim: Anim::Sit, until: Instant::now() + Duration::from_millis(1500) }
    }

    fn step_ground(&mut self, anim: Anim, until: Instant, dt: f64) -> Mode {
        let ground = self.ground();
        if self.y < ground - 2.0 {
            // The floor moved away (taskbar hidden, monitor changed): fall.
            return Mode::Airborne;
        }
        self.y = ground;

        if anim == Anim::Walk && (self.expanded || self.bar || self.calm) {
            return Mode::Grounded { anim: Anim::Idle, until };
        }
        if anim == Anim::Walk {
            let energy = self.mood.lock().map(|m| m.energy).unwrap_or(70.0) / 100.0;
            let speed = WALK_SPEED * (0.7 + 0.5 * energy);
            self.x += self.facing as f64 * speed * self.scale * dt;
            if self.x <= self.area.left {
                self.x = self.area.left;
                self.facing = 1;
            }
            if self.x + self.w >= self.area.right {
                self.x = self.area.right - self.w;
                self.facing = -1;
            }
        }

        if Instant::now() >= until {
            return self.next_action(anim);
        }
        Mode::Grounded { anim, until }
    }

    fn next_action(&mut self, previous: Anim) -> Mode {
        let mut rng = rand::rng();
        let energy = self.mood.lock().map(|m| m.energy).unwrap_or(70.0) / 100.0;
        // Tired pets nap more and walk less; while chatting the pet stays put,
        // and during a focus session it keeps quietly still or dozes.
        // Late at night: sleepier and less keen to wander.
        let night = if is_night() { 1.0 } else { 0.0 };
        let yawn = 14.0 * (1.0 - energy) + 8.0 * night;
        let mut weights = if self.expanded || self.bar {
            [(Anim::Idle, 60.0), (Anim::Sit, 40.0), (Anim::Walk, 0.0), (Anim::Sleep, 0.0), (Anim::Yawn, yawn / 2.0), (Anim::LookAround, 0.0)]
        } else if self.calm {
            [(Anim::Idle, 40.0), (Anim::Sit, 35.0), (Anim::Walk, 0.0), (Anim::Sleep, 25.0), (Anim::Yawn, yawn / 2.0), (Anim::LookAround, 0.0)]
        } else {
            [
                (Anim::Idle, 30.0),
                (Anim::Sit, 20.0),
                (Anim::Walk, 25.0 * (0.3 + energy) * (1.0 - 0.6 * night)),
                (Anim::Sleep, 35.0 * (1.4 - energy) * (1.0 + night)),
                (Anim::Yawn, yawn),
                (Anim::LookAround, 10.0),
            ]
        };
        if previous == Anim::Sleep {
            weights[3].1 = 0.0; // stay awake for a bit after a nap
        }
        if matches!(previous, Anim::Yawn | Anim::LookAround) {
            weights[4].1 = 0.0; // don't repeat the little extras back to back
            weights[5].1 = 0.0;
        }
        let total: f64 = weights.iter().map(|w| w.1).sum();
        let mut roll = rng.random_range(0.0..total);
        let mut anim = Anim::Idle;
        for (a, w) in weights {
            if roll < w {
                anim = a;
                break;
            }
            roll -= w;
        }
        let secs = match anim {
            Anim::Walk => rng.random_range(2.0..6.0),
            Anim::Sit => rng.random_range(5.0..12.0),
            Anim::Sleep => rng.random_range(40.0..120.0),
            Anim::Yawn => 2.4,
            Anim::LookAround => 3.2,
            _ => rng.random_range(3.0..7.0),
        };
        if anim == Anim::Walk && rng.random_bool(0.5) {
            self.facing = -self.facing;
        }
        Mode::Grounded { anim, until: Instant::now() + Duration::from_secs_f64(secs) }
    }

    fn happy(&self) -> Mode {
        Mode::Grounded { anim: Anim::Happy, until: Instant::now() + Duration::from_millis(1000) }
    }

    /// Lets clicks pass through the window except over the pet itself, and
    /// tells the webview when the cursor rests on the pet (for the hover bar).
    /// The webview can't tell this itself: a click-through window gets no
    /// mouse-leave when the cursor slips off it.
    fn update_click_through(&mut self, cursor: Option<(f64, f64)>) {
        let hovering = cursor.is_some_and(|(cx, cy)| {
            let lx = (cx - self.x) / self.scale;
            let ly = (cy - self.y) / self.scale;
            self.regions
                .lock()
                .map(|r| r.iter().any(|r| lx >= r.x && lx <= r.x + r.w && ly >= r.y && ly <= r.y + r.h))
                .unwrap_or(false)
        });
        self.watch_petting(hovering, cursor);
        if self.hovering != Some(hovering) && self.app.emit("pet-hover", hovering).is_ok() {
            self.hovering = Some(hovering);
        }
        let ignore = !(hovering || matches!(self.mode, Mode::Dragging(_)));
        if self.ignoring != Some(ignore) && self.win.set_ignore_cursor_events(ignore).is_ok() {
            self.ignoring = Some(ignore);
        }
    }

    /// Rubbing the cursor back and forth over Mochi pets it.
    fn watch_petting(&mut self, hovering: bool, cursor: Option<(f64, f64)>) {
        let Mode::Grounded { anim, .. } = self.mode else {
            self.petting.reset();
            return;
        };
        let Some((cx, _)) = cursor.filter(|_| hovering && !self.expanded) else {
            self.petting.reset();
            return;
        };
        if self.petting.feed(cx / self.scale, Instant::now()) {
            if let Ok(mut mood) = self.mood.lock() {
                mood.cheer(if anim == Anim::Loved { 2.0 } else { 5.0 });
            }
            self.lonely_nap = false;
            self.mode = Mode::Grounded { anim: Anim::Loved, until: Instant::now() + Duration::from_millis(2500) };
        }
    }

    fn apply_position(&mut self) {
        let pos = (self.x.round() as i32, self.y.round() as i32);
        if self.last_pos != Some(pos) && self.win.set_position(PhysicalPosition::new(pos.0, pos.1)).is_ok() {
            self.last_pos = Some(pos);
        }
    }

    fn emit_state(&mut self) {
        let anim = match &self.mode {
            Mode::Grounded { anim, .. } => *anim,
            Mode::Airborne => Anim::Fall,
            Mode::Dragging(_) => Anim::Drag,
        };
        let (feel, tired) = self
            .mood
            .lock()
            .map(|m| {
                let feel = match m.happiness {
                    h if h >= 70.0 => Feel::Happy,
                    h if h < 30.0 => Feel::Lonely,
                    _ => Feel::Content,
                };
                (feel, m.energy < 25.0)
            })
            .unwrap_or((Feel::Content, false));
        let state = PetState { anim, facing: self.facing, feel, tired };
        if self.last_sent.map(|s| s.anim) != Some(anim) {
            #[cfg(debug_assertions)]
            eprintln!("[pet] {anim:?} at ({:.0}, {:.0}) area {:?}", self.x, self.y, (self.area.left, self.area.top, self.area.right, self.area.bottom));
        }
        if self.last_sent != Some(state) && self.app.emit("pet-state", state).is_ok() {
            self.last_sent = Some(state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rub(p: &mut Petting, xs: &[f64], start: Instant) -> bool {
        xs.iter().enumerate().any(|(i, &x)| p.feed(x, start + Duration::from_millis(i as u64 * 40)))
    }

    #[test]
    fn rubbing_back_and_forth_is_petting() {
        let mut p = Petting::default();
        let mut xs = Vec::new();
        for i in 0..6 {
            let (a, b) = if i % 2 == 0 { (0.0, 30.0) } else { (30.0, 0.0) };
            for k in 0..=3 {
                xs.push(a + (b - a) * k as f64 / 3.0);
            }
        }
        assert!(rub(&mut p, &xs, Instant::now()));
    }

    #[test]
    fn passing_over_or_jitter_is_not_petting() {
        let mut p = Petting::default();
        let across: Vec<f64> = (0..40).map(|i| i as f64 * 3.0).collect();
        assert!(!rub(&mut p, &across, Instant::now()));
        let mut p = Petting::default();
        let jitter: Vec<f64> = (0..40).map(|i| if i % 2 == 0 { 50.0 } else { 52.0 }).collect();
        assert!(!rub(&mut p, &jitter, Instant::now()));
    }

    #[test]
    fn slow_strokes_spread_out_dont_count() {
        let mut p = Petting::default();
        let start = Instant::now();
        let mut fed = false;
        for i in 0..8 {
            let x = if i % 2 == 0 { 0.0 } else { 30.0 };
            fed |= p.feed(x, start + Duration::from_millis(i * 900));
        }
        assert!(!fed);
    }
}
