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
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::input;
use crate::mood::SharedMood;
use crate::platforms::{self, Platform};
use crate::db::Db;
use crate::garden::{self, Garden, Kind, PlantView};
use crate::toy::{self, Bounds, Toy, ToyKind};
use crate::notice::Notice;
use crate::weather::Outfit;
use crate::words::WordCard;

const TICK: Duration = Duration::from_millis(16);
/// While Mochi sits still and the cursor is far away, the loop only needs to
/// notice when to start something new, so it wakes far less often.
const CALM_TICK: Duration = Duration::from_millis(100);
/// While stepped aside for a fullscreen app: just commands, and a check now and then.
const ASIDE_TICK: Duration = Duration::from_millis(250);
/// How often to look for a fullscreen app.
const FULLSCREEN_CHECK: Duration = Duration::from_millis(1500);
const GRAVITY: f64 = 2600.0; // logical px/s²
const WALK_SPEED: f64 = 32.0; // logical px/s: a slow, heavy waddle
const MAX_THROW: f64 = 3500.0; // logical px/s
const BOUNCE_MIN: f64 = 900.0; // landing speed above which the pet bounces
const DRAG_THRESHOLD: f64 = 5.0; // logical px of movement before a press counts as a drag
/// Picking a word off the screen: held within PICK_STILL logical px for
/// PICK_AFTER_MS reads the word under the feet; moving PICK_DROP px from
/// there drops the card.
const PICK_STILL: f64 = 4.0;
const PICK_AFTER_MS: u64 = 500;
const PICK_DROP: f64 = 16.0;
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
/// Mochi's body (the hit box) is this wide, centred in its window (logical px).
const BODY_W: f64 = 120.0;
/// Tucked into a screen edge: how far past its middle Mochi shows (logical
/// px), and how much further it leans out when you hover over it.
const TUCK_SHOW: f64 = 10.0;
const TUCK_HOVER: f64 = 16.0;
/// Where a tuck is kept between runs: "side y", y as a fraction of the height.
pub(crate) const TUCK_KEY: &str = "tucked";
/// Window tops narrower than this aren't worth standing on (logical px).
const MIN_PLATFORM: f64 = 90.0;
/// How high Mochi can jump onto a window, and how far sideways (logical px).
const JUMP_UP: (f64, f64) = (40.0, 230.0);
const JUMP_REACH: f64 = 260.0;
/// Climbing speed up a screen edge (logical px/s).
const CLIMB_SPEED: f64 = 45.0;
/// Chasing a toy (logical px/s).
const RUN_SPEED: f64 = 110.0;
/// The garden strip along the bottom of the screen (logical px).
pub const GARDEN_HEIGHT: f64 = 60.0;
/// Mochi's cottage sits at the garden's left end; plants keep right of this,
/// and Mochi naps by its door with its feet here (logical px from the left).
const COTTAGE_CLEAR: f64 = 100.0;
const NAP_BY_COTTAGE: f64 = 118.0;
/// The scenery strip around Mochi on a trip in adventure mode, logical px.
pub const TRAIL_SIZE: (f64, f64) = (640.0, 170.0);
/// Energy from eating a strawberry.
const STRAWBERRY_ENERGY: f64 = 12.0;
const BLUEBERRY_HAPPINESS: f64 = 12.0;
/// Window sizes (logical px): the pet (with room above it for the hover bar,
/// so showing the bar never resizes the window, which flickers), or the pet
/// with a chat/notice panel above it. Wide enough for the fullest hover bar
/// (with the "Hi Mochi" button, about 228 px).
const PET_SIZE: (f64, f64) = (240.0, 190.0);
const CHAT_SIZE: (f64, f64) = (300.0, 400.0);
/// How much of those heights is Mochi itself (logical px).
const BODY_H: f64 = 100.0;

/// The window (logical px) for Mochi at `size` times normal. Only Mochi's own
/// part changes size: the hover bar and the panel keep the room they need.
/// A bigger Mochi also gets more room around it, for hats and waving arms.
fn window_size(size: f64, expanded: bool, tucked: bool) -> (f64, f64) {
    let grow = size.max(1.0);
    let pet_w = PET_SIZE.0 * grow;
    if !expanded {
        return (pet_w, (PET_SIZE.1 - BODY_H) * grow + BODY_H * size);
    }
    let w = CHAT_SIZE.0.max(pet_w);
    // Tucked, half the window is past the edge: twice as wide, so the half
    // on screen still has room for the bubble.
    (if tucked { w * 2.0 } else { w }, CHAT_SIZE.1 - BODY_H + BODY_H * size)
}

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
    /// The weather changed (None: weather is off or unremarkable).
    Weather(Option<Outfit>),
    /// Do one of the current weather's little moments now (a preview).
    WeatherMoment,
    /// Music started or stopped playing.
    Music(bool),
    /// Bring out this toy, or put it away if it's already out.
    Toy(ToyKind),
    /// Put the toy away.
    ToyAway,
    ToyPointerDown,
    /// You pulled up a plant (from the journal).
    PullUp(i64),
    /// You chose which seed Mochi plants next.
    PlantNext(Kind),
    /// Off on an adventure (true), or home again (false).
    Explore(bool),
    /// Wild strawberries brought home from an adventure.
    Berries(u32),
    /// Seeds brought home from an adventure, for the garden.
    Seeds(Vec<Kind>),
    /// Shelby or a critter friend is (or isn't) visiting the garden today.
    Visitor(bool),
    /// These plants (sunflowers that cheered on a trip) wither away.
    Wither(Vec<i64>),
    /// Stir a pot: something's cooking.
    Cook,
    /// Adventure mode on or off: trips are walked on the taskbar, or away.
    AdventureMode(bool),
    /// The garden shown on the desktop, Mochi's cottage in it, and whether
    /// everything steps aside for a fullscreen game or video.
    Desktop { garden: bool, cottage: bool, hide_fullscreen: bool },
    /// How big Mochi is: times the normal size.
    Size(f64),
    /// The word read under Mochi's feet during drag `seq` (None: no word there).
    WordPicked { seq: u64, card: Option<WordCard> },
}

/// What the scenery strip needs to know, sent when it changes.
#[derive(Clone, Copy, PartialEq, Serialize)]
struct TrailState {
    /// Mochi is walking, so the scenery moves past.
    walking: bool,
    /// Mochi's feet, in logical px from the strip's left.
    mochi_x: f64,
}

/// Something Mochi is on its way to do in the garden.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Task {
    /// Carrying a strawberry or seed to plant at this x (logical px from the
    /// screen's left), pulling up the plant `replace` there first.
    Plant { x: f64, kind: Kind, replace: Option<i64> },
    /// Going to pick a strawberry from this plant.
    Harvest { id: i64 },
    /// Off to nap by the cottage door.
    Nap,
}

/// Where the pet, bar and panel are drawn, as the webview last reported.
/// Managed before any window loads, because the page reports as soon as it
/// starts, and an installed build's page can start before the pet loop does.
#[derive(Clone, Default)]
pub struct HitRegions(pub Arc<Mutex<Vec<Rect>>>);

/// Managed Tauri state: how commands talk to the pet loop.
pub struct PetHandle {
    pub tx: mpsc::Sender<Cmd>,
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
    /// Climbing up a screen edge.
    Climb,
    /// Hanging on a screen edge.
    Hang,
    /// Jumping up onto a window.
    Jump,
    // Weather moments.
    /// Rain: jumps in a puddle.
    Splash,
    /// Rain: shakes the water off.
    Shake,
    /// Snow: catches snowflakes on its tongue.
    CatchSnow,
    /// Snow: builds a tiny snowman.
    Snowman,
    /// Cold: shivers, hugging itself.
    Shiver,
    /// Hot: fans itself.
    Fan,
    /// Hot: melts into a puddle.
    Melt,
    /// Sunny: a butterfly lands on its sprout.
    Butterfly,
    /// Music is playing.
    Dance,
    /// Running after a toy.
    Chase,
    /// Kicking a toy.
    Kick,
    /// Walking to a ripe plant.
    Fetch,
    /// Carrying a strawberry to plant.
    Carry,
    /// Eating a strawberry.
    Eat,
    /// Digging a strawberry into the ground.
    Dig,
    /// Setting off on an adventure.
    Depart,
    /// Out exploring: a signpost stands where Mochi was.
    Away,
    /// Home from an adventure, showing off.
    Return,
    /// Tucking something from the garden into the backpack for the next trip.
    Stash,
    /// Stirring a little pot.
    Cook,
    /// On a trip in adventure mode: walking on the spot while the place goes by.
    Trek,
    /// Held still over a word while being dragged: looking down to read it.
    Peek,
    /// Tucked into a screen edge, napping; everything else is put away.
    Tucked,
    /// Tucked, and peeking out because the cursor is near.
    TuckPeek,
    /// Hugging a word card picked off the screen.
    HoldWord,
    /// Tucking that word card away: it's saved.
    TuckWord,
    /// Sitting with a little book, turning a page.
    Read,
    /// A ladybug crawls up; Mochi watches, pokes it, and it flies off.
    Bug,
    /// Playing with the equipped weapon (each has its own moment, see Pet.tsx).
    GearPlay,
    /// Playing with the equipped hat (each has its own moment, see Pet.tsx).
    HatPlay,
    /// Playing with the equipped charm (each has its own moment, see Moments.tsx).
    CharmPlay,
}

impl Anim {
    /// The little things Mochi does in this weather, and how long each lasts.
    fn weather_moments(outfit: Outfit) -> &'static [(Anim, u64)] {
        match outfit {
            Outfit::Rain => &[(Anim::Splash, 2400), (Anim::Shake, 1800)],
            Outfit::Snow => &[(Anim::CatchSnow, 3200), (Anim::Snowman, 6000)],
            Outfit::Cold => &[(Anim::Shiver, 2600)],
            Outfit::Hot => &[(Anim::Fan, 3200), (Anim::Melt, 3600)],
            Outfit::Sunny => &[(Anim::Butterfly, 5200)],
        }
    }
}

/// Mochi's own little moments, now and then: what it might do at this hour,
/// with how keen it is on each and how long it lasts (ms). Reading is likelier
/// in the evening (and so is the paper lantern), bugs are out by day on the
/// ground, and gear needs wearing.
fn life_moments(hour: u32, on_floor: bool, weapon: bool, charm: Option<&str>, hat: bool) -> Vec<(Anim, f64, u64)> {
    let evening = (18..23).contains(&hour);
    let day = (7..18).contains(&hour);
    let mut out = vec![(Anim::Read, if evening { 3.0 } else { 1.0 }, 9000)];
    if day && on_floor {
        out.push((Anim::Bug, 1.5, 7000));
    }
    if weapon {
        out.push((Anim::GearPlay, 1.2, 5000));
    }
    if hat {
        out.push((Anim::HatPlay, 1.0, 5000));
    }
    if let Some(charm) = charm {
        let lantern_night = charm == "paper_lantern" && (evening || !(7..18).contains(&hour));
        out.push((Anim::CharmPlay, if lantern_night { 2.5 } else { 1.0 }, 5000));
    }
    out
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
    /// What's in Mochi's hands while carrying, eating, stashing or digging.
    held: Option<Kind>,
    /// The weapon, charm or hat Mochi plays with in a gear moment.
    item: Option<&'static str>,
    /// Being dragged past this outer screen edge (-1 left, 1 right): let go
    /// to tuck in. 0 otherwise.
    edge: i8,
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
    /// Since when, and where, the cursor has been resting.
    still: (Instant, f64, f64),
    /// The word under Mochi's feet was already read at this resting spot.
    read_here: bool,
    pick: Pick,
    /// Picked up from a tuck: a click brings everything back.
    from_tuck: bool,
}

/// Picking a word off the screen while being dragged.
enum Pick {
    None,
    /// Reading the word under the feet (the read with this number).
    Reading(u64),
    /// Hugging the card for the word read at this cursor spot.
    Holding(WordCard, (f64, f64)),
}

enum Mode {
    Grounded { anim: Anim, until: Instant },
    Airborne,
    Dragging(Drag),
    /// Climbing a screen edge (`side` -1 left, 1 right) up to `target` (window
    /// y), then hanging there until `hang_until`.
    Climbing { side: i8, target: f64, hang_until: Option<Instant> },
    /// Tucked into a screen edge (see `Pet::tuck`).
    Tucked,
}

/// Tucked into the left (-1) or right (1) screen edge, with its feet at
/// this y (the window's height changes when a bubble opens; its feet don't).
#[derive(Clone, Copy)]
struct Tuck {
    side: i8,
    feet: f64,
}

/// What Mochi stands on.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Surface {
    /// The bottom of the work area (the taskbar's top).
    Floor,
    /// A window's top edge; `left`/`top` are where that window was last seen,
    /// so Mochi can ride along when it moves.
    Window { hwnd: isize, left: f64, top: f64 },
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
    /// Physical px per logical px: the monitor's scale factor.
    dpi: f64,
    /// How big you like Mochi: times the normal size.
    size: f64,
    /// Physical px per unit of Mochi's world (`dpi * size`): its body, steps,
    /// jumps, toys, garden art and trips all grow and shrink together.
    scale: f64,
    area: Area,
    mode: Mode,
    ticks: u64,
    ignoring: Option<bool>,
    hovering: Option<bool>,
    last_pos: Option<(i32, i32)>,
    /// When the window last moved, and whether the cursor is near enough
    /// for Mochi to watch it: either keeps the loop at full speed.
    moved_at: Instant,
    cursor_near: bool,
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
    surface: Surface,
    /// Window tops in view, refreshed a few times a second.
    platforms: Vec<Platform>,
    /// In the air on purpose (a jump), not falling.
    jumping: bool,
    weather: Option<Outfit>,
    music: bool,
    toy: Option<Toy>,
    toy_win: Option<WebviewWindow>,
    toy_ignoring: Option<bool>,
    toy_last_pos: Option<(i32, i32)>,
    toy_sent: Option<(ToyKind, i32)>,
    /// Playtime with the toy ends at this time; then Mochi rests until `bored_until`.
    play_until: Option<Instant>,
    bored_until: Option<Instant>,
    /// The toy window's real size (Windows won't make it as narrow as asked).
    toy_size: (f64, f64),
    garden: Garden,
    garden_win: Option<WebviewWindow>,
    garden_sent: Option<Vec<PlantView>>,
    garden_geometry: Option<(i32, i32, u32, u32)>,
    garden_shown: Option<bool>,
    /// Shelby is visiting, so the garden shows even with nothing planted.
    visitor: bool,
    /// Mochi's cottage is out, so the garden always shows (only with the garden on).
    cottage: bool,
    /// The garden is on the desktop. Off: hidden, and Mochi leaves it be.
    garden_on: bool,
    /// Step aside while a fullscreen game, video or presentation is up.
    hide_fullscreen: bool,
    /// Stepped aside for one right now: every window hidden, and the loop resting.
    stepped_aside: bool,
    /// When fullscreen was last checked.
    fullscreen_checked: Instant,
    /// Dragged into a screen edge: Mochi peeks out from it, and the garden,
    /// its visitors and trips are put away until it's dragged back out.
    tuck: Option<Tuck>,
    /// Whether the work area's left and right edges are the desktop's outer
    /// edges (no other monitor beyond): only those take a tuck.
    outer: (bool, bool),
    /// Being dragged past an outer edge (see PetState::edge).
    edge: i8,
    /// The gear picked for the current gear moment (see life_moment).
    moment_item: Option<&'static str>,
    task: Option<Task>,
    /// Out on an adventure.
    exploring: bool,
    /// Wild strawberries from an adventure, still to eat or plant.
    berries: u32,
    /// What Mochi is holding (see PetState::held).
    held: Option<Kind>,
    /// Adventure mode: trips happen right here, with scenery going by.
    live: bool,
    trail_win: Option<WebviewWindow>,
    trail_geometry: Option<(i32, i32, u32, u32)>,
    trail_shown: Option<bool>,
    trail_sent: Option<TrailState>,
    /// Numbers each word read, so a late answer for an old drag is ignored.
    pick_seq: u64,
    /// The word card Mochi is falling with after you let go, and whether it
    /// was new to your words; then the card being tucked away on landing.
    carrying: Option<(WordCard, bool)>,
    tucking: Option<WordCard>,
    card_sent: Option<Option<WordCard>>,
}

pub fn spawn(app: &AppHandle, mood: SharedMood, regions: HitRegions) -> tauri::Result<PetHandle> {
    let win = app
        .get_webview_window("main")
        .expect("the main window is declared in tauri.conf.json");
    let (tx, rx) = mpsc::channel();
    let regions = regions.0;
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
        dpi: 1.0,
        size: app.state::<crate::settings::SettingsStore>().get().pet_size.factor(),
        scale: 1.0,
        area: Area { left: 0.0, top: 0.0, right: 1920.0, bottom: 1080.0 },
        mode: Mode::Airborne,
        ticks: 0,
        ignoring: None,
        hovering: None,
        last_pos: None,
        moved_at: Instant::now(),
        cursor_near: true,
        last_sent: None,
        thrown: false,
        hard_landing: false,
        away: false,
        lonely_nap: false,
        petting: Petting::default(),
        last_gaze: None,
        surface: Surface::Floor,
        platforms: Vec::new(),
        jumping: false,
        weather: None,
        music: false,
        toy: None,
        toy_win: app.get_webview_window("toy"),
        toy_ignoring: None,
        toy_last_pos: None,
        toy_sent: None,
        play_until: None,
        bored_until: None,
        toy_size: (toy::TOY_WINDOW, toy::TOY_WINDOW),
        garden: Garden::load(&app.state::<Arc<Db>>()),
        garden_win: app.get_webview_window("garden"),
        garden_sent: None,
        garden_geometry: None,
        garden_shown: None,
        visitor: false,
        cottage: {
            let s = app.state::<crate::settings::SettingsStore>().get();
            s.cottage && s.garden
        },
        garden_on: app.state::<crate::settings::SettingsStore>().get().garden,
        hide_fullscreen: app.state::<crate::settings::SettingsStore>().get().hide_fullscreen,
        stepped_aside: false,
        tuck: None,
        outer: (true, true),
        edge: 0,
        fullscreen_checked: Instant::now(),
        moment_item: None,
        task: None,
        exploring: false,
        berries: 0,
        held: None,
        live: app.state::<crate::settings::SettingsStore>().get().adventure_mode,
        trail_win: app.get_webview_window("trail"),
        trail_geometry: None,
        trail_shown: None,
        trail_sent: None,
        pick_seq: 0,
        carrying: None,
        tucking: None,
        card_sent: None,
    };
    // Front to back: Mochi, the trail scenery, the garden. Each owns the one
    // in front of it, so Windows keeps that order without help.
    if let (Some(trail), Some(garden)) = (&pet.trail_win, &pet.garden_win) {
        set_owner(&pet.win, trail);
        set_owner(trail, garden);
    }
    // The size Mochi expects, whatever the window was created at.
    let (w, h) = window_size(pet.size, false, false);
    let _ = pet.win.set_size(LogicalSize::new(w, h));
    pet.size_toy_window();
    pet.keep_cottage_clear();
    pet.refresh_metrics();
    pet.place_at_start();
    pet.restore_tuck();
    pet.apply_position();
    pet.win.show()?;

    thread::Builder::new().name("pet-loop".into()).spawn(move || {
        let mut last = Instant::now();
        loop {
            let frame_start = Instant::now();
            let elapsed = frame_start.duration_since(last);
            let dt = elapsed.as_secs_f64().min(0.05);
            // How many 16 ms frames that was, for the things done every so many frames.
            let frames = (elapsed.as_secs_f64() / TICK.as_secs_f64()).round().max(1.0) as u64;
            last = frame_start;

            let mut busy = false;
            while let Ok(cmd) = rx.try_recv() {
                pet.handle(cmd);
                busy = true;
            }
            // A fullscreen game or video: everything hidden, and Mochi rests
            // until it's over (its mood and the garden wait too).
            if pet.step_aside() {
                thread::sleep(ASIDE_TICK);
                last = Instant::now();
                continue;
            }
            pet.tick(dt, elapsed.as_secs_f64().min(1.0), frames);

            let frame = if pet.calm() && !busy { CALM_TICK } else { TICK };
            if let Some(rest) = frame.checked_sub(frame_start.elapsed()) {
                thread::sleep(rest);
            }
        }
    })?;

    Ok(PetHandle { tx, own_hwnd })
}

impl Pet {
    /// Hides every window while a fullscreen game, video or presentation is
    /// up, and brings them back after. True while stepped aside.
    fn step_aside(&mut self) -> bool {
        if self.fullscreen_checked.elapsed() < FULLSCREEN_CHECK {
            return self.stepped_aside;
        }
        self.fullscreen_checked = Instant::now();
        // Never while you're holding Mochi.
        let aside = self.hide_fullscreen && !matches!(self.mode, Mode::Dragging(_)) && crate::fullscreen::active();
        if aside != self.stepped_aside {
            self.stepped_aside = aside;
            show_quietly(&self.win, !aside);
            for win in [&self.trail_win, &self.toy_win].into_iter().flatten() {
                let _ = win.hide();
            }
            self.trail_shown = Some(false);
            if !aside && self.toy.is_some() {
                if let Some(w) = &self.toy_win {
                    let _ = w.show();
                }
            }
            // The garden follows stepped_aside.
            self.garden_shown = None;
            self.place_garden();
        }
        self.stepped_aside
    }

    fn cursor(&self) -> Option<(f64, f64)> {
        input::cursor_position()
    }

    /// The window y at which Mochi stands on the floor.
    fn ground(&self) -> f64 {
        self.area.bottom - self.h
    }

    /// Transparent space each side of Mochi's body inside its window.
    fn side_margin(&self) -> f64 {
        ((self.w - BODY_W * self.scale) / 2.0).max(0.0)
    }

    /// Mochi's horizontal centre, where its feet are.
    fn feet_x(&self) -> f64 {
        self.x + self.w / 2.0
    }

    /// Re-reads which window tops are visible, and drops Mochi if the one it
    /// stands on is gone or now covered.
    fn refresh_platforms(&mut self) {
        let min = MIN_PLATFORM * self.scale;
        // Tops too close to the screen's top would push Mochi off screen.
        let lowest = self.area.top + self.h;
        self.platforms = platforms::visible_tops(&platforms::scan(), min)
            .into_iter()
            .filter(|p| p.y >= lowest && p.y < self.area.bottom - 20.0 * self.scale)
            .collect();
        if let (Surface::Window { hwnd, .. }, Mode::Grounded { .. }) = (self.surface, &self.mode) {
            if self.platform_under(hwnd).is_none() {
                self.fall();
            }
        }
    }

    /// The visible part of this window's top under Mochi's feet.
    fn platform_under(&self, hwnd: isize) -> Option<Platform> {
        let fx = self.feet_x();
        let feet = self.y + self.h;
        self.platforms
            .iter()
            .find(|p| p.hwnd == hwnd && fx >= p.left && fx <= p.right && (p.y - feet).abs() < 4.0)
            .copied()
    }

    /// Steps off whatever Mochi stands on.
    fn fall(&mut self) {
        self.surface = Surface::Floor;
        self.mode = Mode::Airborne;
    }

    /// Re-reads scale factor, window size and the work area (screen minus taskbar).
    fn refresh_metrics(&mut self) {
        if let Ok(s) = self.win.scale_factor() {
            self.dpi = s;
            self.scale = s * self.size;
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
            // An edge with another monitor right beyond it isn't an outer
            // edge: dragging across it goes to that monitor, not into a tuck.
            let bounds = |m: &tauri::Monitor| {
                let (p, s) = (m.position(), m.size());
                (p.x as f64, p.y as f64, p.x as f64 + s.width as f64, p.y as f64 + s.height as f64)
            };
            let (left, top, right, bottom) = bounds(&m);
            let others: Vec<_> = self.win.available_monitors().unwrap_or_default().iter().map(bounds).collect();
            let beyond = |edge: f64, on_left: bool| {
                others.iter().any(|&(l, t, r, b)| {
                    let touches = if on_left { (r - edge).abs() < 2.0 } else { (l - edge).abs() < 2.0 };
                    touches && t < bottom && b > top
                })
            };
            self.outer = (!beyond(left, true), !beyond(right, false));
        }
        if let Some(size) = self.toy_win.as_ref().and_then(|w| w.outer_size().ok()) {
            self.toy_size = (size.width as f64, size.height as f64);
        }
        self.place_garden();
    }

    /// Stretches the garden window along the bottom of the work area, shown
    /// only while there's something planted.
    fn place_garden(&mut self) {
        let Some(win) = &self.garden_win else { return };
        let h = (GARDEN_HEIGHT * self.scale).round() as u32;
        let geo = (self.area.left as i32, (self.area.bottom - h as f64) as i32, (self.area.right - self.area.left) as u32, h);
        if self.garden_geometry != Some(geo) {
            let _ = win.set_size(PhysicalSize::new(geo.2, geo.3));
            let _ = win.set_position(PhysicalPosition::new(geo.0, geo.1));
            let _ = win.set_ignore_cursor_events(true);
            self.garden_geometry = Some(geo);
        }
        let show = self.garden_on
            && !self.stepped_aside
            && self.tuck.is_none()
            && (!self.garden.plants.is_empty() || self.visitor || self.cottage);
        if self.garden_shown != Some(show) {
            let _ = if show { win.show() } else { win.hide() };
            self.garden_shown = Some(show);
            // Mochi stays in front of the plants by ownership (see spawn); the
            // toy isn't owned, so bring it forward.
            if show {
                if let Some(t) = self.toy.as_ref().and(self.toy_win.as_ref()) {
                    let _ = t.set_always_on_top(true);
                }
            }
        }
    }

    /// Sends the garden to its window when something changed (growth is
    /// checked every few seconds).
    fn update_garden(&mut self, force: bool) {
        if force {
            self.garden.save(&self.app.state::<Arc<Db>>());
            self.place_garden();
        }
        let view = self.garden.view(garden::now(), garden::is_night(), crate::season::current(&self.app));
        self.app.state::<crate::adventure::Adventure>().garden_report(&self.app, view.clone(), self.garden.pouch.clone());
        if self.garden_sent.as_ref() != Some(&view) && self.app.emit_to("garden", "garden", &view).is_ok() {
            self.garden_sent = Some(view);
        }
    }

    /// Mochi's feet in garden coordinates (logical px from the screen's left).
    /// Plants keep their place on the screen whatever Mochi's size is.
    fn garden_x(&self) -> f64 {
        (self.feet_x() - self.area.left) / self.dpi
    }

    /// The garden's length, in the same coordinates.
    fn garden_width(&self) -> f64 {
        (self.area.right - self.area.left) / self.dpi
    }

    /// New plants stay clear of the cottage, which grows with Mochi.
    fn keep_cottage_clear(&mut self) {
        self.garden.keep_clear = if self.cottage { COTTAGE_CLEAR * self.size } else { 0.0 };
    }

    fn size_toy_window(&self) {
        if let Some(w) = &self.toy_win {
            let side = toy::TOY_WINDOW * self.size;
            let _ = w.set_size(LogicalSize::new(side, side));
        }
    }

    /// You chose another size: everything in Mochi's world follows, with its
    /// feet staying where they are.
    fn set_pet_size(&mut self, size: f64) {
        if self.size == size {
            return;
        }
        self.size = size;
        self.scale = self.dpi * size;
        self.resize();
        self.size_toy_window();
        self.keep_cottage_clear();
        self.place_garden();
    }

    /// Drops the pet in from near the top right of the screen.
    /// Brings back a tuck from the last run.
    fn restore_tuck(&mut self) {
        let saved = self.app.state::<Arc<Db>>().get_state(TUCK_KEY);
        let Some((side, frac)) = saved.as_deref().and_then(|s| s.split_once(' ')) else { return };
        let (Ok(side), Ok(frac)) = (side.parse::<i8>(), frac.parse::<f64>()) else { return };
        if side == -1 || side == 1 {
            let y = self.area.top + frac.clamp(0.0, 1.0) * (self.ground() - self.area.top);
            self.tuck = Some(Tuck { side, feet: y + self.h });
            self.mode = Mode::Tucked;
            self.step_tucked(1.0);
        }
    }

    /// Whether Mochi, held, is more than half past an outer screen edge.
    fn past_edge(&self) -> Option<i8> {
        let fx = self.feet_x();
        if self.outer.0 && fx < self.area.left {
            Some(-1)
        } else if self.outer.1 && fx > self.area.right {
            Some(1)
        } else {
            None
        }
    }

    /// Tucks Mochi into an edge and puts everything else away.
    fn tuck_in(&mut self, side: i8) -> Mode {
        let y = self.y.clamp(self.area.top, self.ground().max(self.area.top));
        self.tuck = Some(Tuck { side, feet: y + self.h });
        let frac = if self.ground() > self.area.top { (y - self.area.top) / (self.ground() - self.area.top) } else { 1.0 };
        let _ = self.app.state::<Arc<Db>>().set_state(TUCK_KEY, &format!("{side} {frac:.3}"));
        self.put_toy_away();
        self.task = None;
        self.vx = 0.0;
        self.vy = 0.0;
        self.garden_shown = None;
        self.place_garden();
        if self.expanded {
            self.resize();
        }
        Mode::Tucked
    }

    /// Out of the edge again: everything comes back.
    fn untuck(&mut self) {
        if self.tuck.take().is_some() {
            let _ = self.app.state::<Arc<Db>>().set_state(TUCK_KEY, "");
            self.garden_shown = None;
            self.place_garden();
            if self.expanded {
                self.resize();
            }
        }
    }

    /// Holds Mochi in its edge: half out, a little more when you hover, and
    /// all the way out while a notice or the chat is open above it.
    fn step_tucked(&mut self, dt: f64) -> Mode {
        let Some(t) = self.tuck else { return Mode::Airborne };
        // Hovered, or telling you something: it peeks out a little further.
        // A bubble opens beside it, in the half of the window on screen.
        let further = self.hovering == Some(true) || self.expanded;
        let peek = (TUCK_SHOW + if further { TUCK_HOVER } else { 0.0 }) * self.scale;
        let target = if t.side < 0 { self.area.left - self.w / 2.0 + peek } else { self.area.right - self.w / 2.0 - peek };
        // Glide there rather than jump.
        let k = (dt * 12.0).min(1.0);
        self.x += (target - self.x) * k;
        if (target - self.x).abs() < 0.5 {
            self.x = target;
        }
        self.y = (t.feet - self.h).clamp(self.area.top, self.ground().max(self.area.top));
        self.facing = -t.side;
        Mode::Tucked
    }

    fn place_at_start(&mut self) {
        self.x = self.area.right - self.w - 120.0 * self.scale;
        self.y = self.area.top + 40.0 * self.scale;
        self.vx = 0.0;
        self.vy = 0.0;
        self.thrown = false;
        self.hard_landing = false;
        self.jumping = false;
        self.surface = Surface::Floor;
        self.mode = Mode::Airborne;
    }

    fn handle(&mut self, cmd: Cmd) {
        // Tucked away, Mochi stays put whatever else happens (a hop from the
        // chat, a trip starting, a toy): only you can bring it out.
        let tucked = matches!(self.mode, Mode::Tucked) && !matches!(cmd, Cmd::PointerDown | Cmd::PointerUp | Cmd::Reset);
        if tucked && matches!(cmd, Cmd::Toy(_)) {
            return;
        }
        self.handle_cmd(cmd);
        if tucked && self.tuck.is_some() && !matches!(self.mode, Mode::Tucked) {
            self.mode = Mode::Tucked;
        }
    }

    fn handle_cmd(&mut self, cmd: Cmd) {
        match cmd {
            // Nothing to act out while away exploring.
            Cmd::Act(_) | Cmd::WeatherMoment if self.exploring => {}
            Cmd::PointerDown => {
                if let Some((cx, cy)) = self.cursor() {
                    let was_grounded = matches!(self.mode, Mode::Grounded { .. });
                    let from_tuck = matches!(self.mode, Mode::Tucked);
                    self.hard_landing = false;
                    self.jumping = false;
                    self.surface = Surface::Floor;
                    // Caught mid-fall with a card: it's saved all the same.
                    if let Some((card, added)) = self.carrying.take() {
                        self.saved_notice(&card, added);
                    }
                    self.tucking = None;
                    self.mode = Mode::Dragging(Drag {
                        offset: (cx - self.x, cy - self.y),
                        start: (cx, cy),
                        moved: false,
                        was_grounded,
                        trail: VecDeque::new(),
                        still: (Instant::now(), cx, cy),
                        read_here: false,
                        pick: Pick::None,
                        from_tuck,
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
            Cmd::WordPicked { seq, card } => {
                if let Mode::Dragging(d) = &mut self.mode {
                    if matches!(d.pick, Pick::Reading(s) if s == seq) {
                        d.pick = match card {
                            Some(card) => Pick::Holding(card, (d.still.1, d.still.2)),
                            None => Pick::None,
                        };
                    }
                }
            }
            Cmd::Reset => {
                self.untuck();
                self.place_at_start();
            }
            Cmd::Resync => {
                self.garden_sent = None;
                self.last_sent = None;
                self.card_sent = None;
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
            Cmd::Weather(w) => self.weather = w,
            Cmd::Music(playing) => {
                self.music = playing;
                match self.mode {
                    Mode::Grounded { anim: Anim::Idle | Anim::Sit | Anim::Walk | Anim::LookAround, .. } if playing && !self.calm => {
                        self.mode = self.dance();
                    }
                    Mode::Grounded { anim: Anim::Dance, .. } if !playing => {
                        self.mode = Mode::Grounded { anim: Anim::Idle, until: Instant::now() + Duration::from_secs(3) };
                    }
                    _ => {}
                }
            }
            Cmd::Toy(kind) => {
                let same = self.toy.as_ref().is_some_and(|t| t.kind == kind);
                if same {
                    self.put_toy_away();
                } else {
                    self.bring_toy(kind);
                }
            }
            Cmd::ToyAway => self.put_toy_away(),
            Cmd::PullUp(id) => {
                self.garden.remove(&[id]);
                self.update_garden(true);
            }
            Cmd::PlantNext(kind) => {
                if self.garden.plant_next(kind) {
                    self.update_garden(true);
                }
            }
            Cmd::ToyPointerDown => {
                if let (Some(toy), Some(c)) = (self.toy.as_mut(), input::cursor_position()) {
                    toy.grab(c);
                }
            }
            Cmd::WeatherMoment => {
                if let Mode::Grounded { .. } = self.mode {
                    if let Some(m) = self.weather_moment() {
                        self.mode = m;
                    }
                }
            }
            Cmd::Explore(true) => {
                self.exploring = true;
                self.put_toy_away();
                self.task = None;
                match self.mode {
                    Mode::Climbing { side, .. } => self.mode = self.let_go(side),
                    Mode::Grounded { .. } if self.live => self.mode = self.trek(),
                    Mode::Grounded { .. } => {
                        self.mode = Mode::Grounded { anim: Anim::Depart, until: Instant::now() + Duration::from_millis(1800) };
                    }
                    _ => {}
                }
            }
            Cmd::Explore(false) => {
                self.exploring = false;
                if let Mode::Grounded { .. } = self.mode {
                    // Walked home on the taskbar: just happy. From away: back into view.
                    self.mode = if self.live {
                        Mode::Grounded { anim: Anim::Happy, until: Instant::now() + Duration::from_millis(2000) }
                    } else {
                        Mode::Grounded { anim: Anim::Return, until: Instant::now() + Duration::from_millis(2800) }
                    };
                }
            }
            Cmd::AdventureMode(on) => {
                self.live = on;
                if let (true, Mode::Grounded { .. }) = (self.exploring, &self.mode) {
                    self.mode = if on { self.trek() } else { Mode::Grounded { anim: Anim::Away, until: Instant::now() + Duration::from_secs(3600) } };
                }
            }
            Cmd::Berries(n) => self.berries = (self.berries + n).min(garden::MAX_PLANTS as u32),
            Cmd::Seeds(seeds) => {
                self.garden.pouch.extend(seeds);
                self.update_garden(true);
            }
            Cmd::Visitor(here) => {
                self.visitor = here;
                self.place_garden();
            }
            Cmd::Desktop { garden, cottage, hide_fullscreen } => {
                self.hide_fullscreen = hide_fullscreen;
                self.garden_on = garden;
                self.cottage = cottage && garden;
                self.keep_cottage_clear();
                self.place_garden();
            }
            Cmd::Size(size) => self.set_pet_size(size),
            Cmd::Cook => {
                if let (false, Mode::Grounded { .. }) = (self.exploring, &self.mode) {
                    self.task = None;
                    self.mode = Mode::Grounded { anim: Anim::Cook, until: Instant::now() + Duration::from_millis(3600) };
                }
            }
            Cmd::Wither(ids) => {
                self.garden.remove(&ids);
                self.update_garden(true);
            }
            Cmd::Act(anim) => {
                if let Mode::Grounded { .. } = self.mode {
                    self.mode = match anim {
                        Anim::Happy => self.happy(),
                        Anim::Wave => Mode::Grounded { anim, until: Instant::now() + Duration::from_millis(2400) },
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
            if let Mode::Climbing { side, .. } = self.mode {
                self.mode = self.let_go(side);
            }
            if let Mode::Grounded { anim: Anim::Walk | Anim::Sleep, .. } = self.mode {
                self.mode = Mode::Grounded { anim: Anim::Idle, until: Instant::now() + Duration::from_secs(4) };
            }
        }
    }

    /// Sizes the window for what is showing, keeping the pet's feet in place.
    fn resize(&mut self) {
        let (lw, lh) = window_size(self.size, self.expanded, self.tuck.is_some());
        let (nw, nh) = (lw * self.dpi, lh * self.dpi);
        self.x += (self.w - nw) / 2.0;
        self.y += self.h - nh;
        self.w = nw;
        self.h = nh;
        if self.tuck.is_none() {
            self.x = self.x.clamp(self.area.left, (self.area.right - nw).max(self.area.left));
        }
        self.y = self.y.max(self.area.top);
        let _ = self.win.set_size(LogicalSize::new(lw, lh));
        self.apply_position();
    }

    /// Sitting still on the ground, nothing to chase, and the cursor far
    /// away: the loop can take it easy.
    fn calm(&self) -> bool {
        matches!(self.mode, Mode::Grounded { .. } | Mode::Tucked)
            && self.toy.is_none()
            && !self.cursor_near
            && self.moved_at.elapsed() > Duration::from_millis(500)
    }

    /// `dt` drives movement (capped, so a stall never teleports Mochi);
    /// `real_dt` is the time that actually passed, for the mood.
    fn tick(&mut self, dt: f64, real_dt: f64, frames: u64) {
        // Things done every n frames happen when the count passes a multiple
        // of n, so a slower loop still does them on time.
        let prev = self.ticks;
        self.ticks += frames;
        let now = self.ticks;
        let every = move |n: u64| prev / n != now / n;
        if every(30) {
            self.refresh_metrics();
        }
        let cursor = self.cursor();
        self.cursor_near = cursor.is_some_and(|(cx, cy)| {
            let (mx, my) = (self.x + self.w / 2.0, self.y + self.h / 2.0);
            ((cx - mx) / self.scale).hypot((cy - my) / self.scale) < GAZE_RANGE * 3.0
        });
        crate::screen::note_foreground(self.own_hwnd);
        if every(30) {
            self.watch_presence();
        }
        if every(15) {
            self.refresh_platforms();
        }
        if every(300) {
            self.update_garden(false);
        }
        let asleep = matches!(self.mode, Mode::Grounded { anim: Anim::Sleep, .. } | Mode::Tucked);
        if let Ok(mut mood) = self.mood.lock() {
            mood.tick(real_dt, asleep);
        }

        let mode = std::mem::replace(&mut self.mode, Mode::Airborne);
        self.mode = match mode {
            Mode::Dragging(d) => self.step_drag(d, cursor),
            Mode::Airborne => self.step_air(dt),
            Mode::Grounded { anim, until } => self.step_ground(anim, until, dt),
            Mode::Climbing { side, target, hang_until } => self.step_climb(side, target, hang_until, dt),
            Mode::Tucked => self.step_tucked(dt),
        };

        self.step_toy(dt, cursor);
        self.update_click_through(cursor);
        self.apply_position();
        self.emit_state();
        if every(3) {
            self.emit_gaze(cursor);
        }
    }

    /// Notices you leaving and coming back. Called twice a second.
    fn watch_presence(&mut self) {
        let idle = input::idle_seconds();
        let Mode::Grounded { anim, .. } = self.mode else {
            return;
        };
        if self.exploring {
            return;
        }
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
            self.step_pick(&mut d, cx, cy, now);
        }
        self.edge = if d.moved { self.past_edge().unwrap_or(0) } else { 0 };
        // The webview can miss the mouse-up when the cursor outruns the window,
        // so the real button state decides when the drag ends.
        if !input::left_button_down() {
            return self.release(d);
        }
        Mode::Dragging(d)
    }

    /// Hold Mochi still over a word for half a second and it reads the word
    /// under its feet (once per resting spot, off the pet thread); move away
    /// and it drops the card again.
    fn step_pick(&mut self, d: &mut Drag, cx: f64, cy: f64, now: Instant) {
        let from_rest = (cx - d.still.1).hypot(cy - d.still.2);
        if from_rest > PICK_STILL * self.scale {
            d.still = (now, cx, cy);
            d.read_here = false;
            if matches!(d.pick, Pick::Reading(_)) {
                d.pick = Pick::None;
            }
        }
        if let Pick::Holding(_, (sx, sy)) = d.pick {
            if (cx - sx).hypot(cy - sy) > PICK_DROP * self.scale {
                d.pick = Pick::None;
            }
        }
        if d.moved
            && !d.read_here
            && matches!(d.pick, Pick::None)
            && now.duration_since(d.still.0) >= Duration::from_millis(PICK_AFTER_MS)
            && crate::words::dict_ready(&self.app)
        {
            d.read_here = true;
            self.pick_seq += 1;
            d.pick = Pick::Reading(self.pick_seq);
            let (seq, app, own, scale) = (self.pick_seq, self.app.clone(), self.own_hwnd, self.dpi);
            let (fx, fy) = (self.feet_x(), self.y + self.h);
            thread::spawn(move || {
                let card = crate::screen::word_at(own, fx, fy, scale)
                    .and_then(|token| app.state::<crate::words::Words>().card(&app, &token));
                let _ = app.state::<PetHandle>().tx.send(Cmd::WordPicked { seq, card });
            });
        }
    }

    /// Tells you the word is in your words now, with Undo if it's new.
    fn saved_notice(&self, card: &WordCard, added: bool) {
        let n = if added {
            Notice::new("word-pick", "🔖", format!("Saved “{}” to your words! {}", card.text, card.zh))
                .button("dismiss", "Yay!")
                .button(format!("pick-undo:{}", card.text), "Undo")
        } else {
            Notice::new("word-pick", "🔖", format!("“{}” is already in your words. {}", card.text, card.zh)).button("dismiss", "OK")
        };
        // Not notice::show: that would make Mochi hop over its tuck.
        let _ = self.app.emit("notice", n);
    }

    fn release(&mut self, mut d: Drag) -> Mode {
        // Let go while hugging a word: it's saved, and tucked away on landing.
        if let Pick::Holding(card, _) = std::mem::replace(&mut d.pick, Pick::None) {
            let db = self.app.state::<Arc<Db>>();
            match db.word_save(&card.text, "screen") {
                Ok(added) => {
                    let _ = self.app.emit("words-changed", ());
                    self.carrying = Some((card, added));
                }
                Err(e) => eprintln!("[pet] saving a picked word failed: {e}"),
            }
        }
        self.edge = 0;
        if d.moved {
            // Let go past an outer edge: tuck in there. Anywhere else, out of a tuck.
            if let Some(side) = self.past_edge() {
                return self.tuck_in(side);
            }
            self.untuck();
        } else if d.from_tuck {
            // A click on the tucked Mochi: it hops back out, and everything returns.
            let Some(t) = self.tuck else { return Mode::Airborne };
            self.untuck();
            self.x = if t.side < 0 { self.area.left - self.side_margin() } else { self.area.right + self.side_margin() - self.w };
            self.vx = -(t.side as f64) * 260.0 * self.scale;
            self.vy = -420.0 * self.scale;
            self.jumping = true;
            return Mode::Airborne;
        }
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
        let prev_feet = self.y + self.h;
        self.vy += GRAVITY * self.scale * dt;
        self.vx *= (1.0 - 0.3 * dt).max(0.0);
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        if self.vx.abs() > 30.0 * self.scale {
            self.facing = self.vx.signum() as i8;
        }

        // Walls: Mochi's body, not its wider window, touches the screen edge.
        let m = self.side_margin();
        if self.x < self.area.left - m {
            self.x = self.area.left - m;
            self.vx = -self.vx * 0.5;
        }
        if self.x + self.w > self.area.right + m {
            self.x = self.area.right + m - self.w;
            self.vx = -self.vx * 0.5;
        }
        if self.y < self.area.top {
            self.y = self.area.top;
            if self.vy < 0.0 {
                self.vy = -self.vy * 0.4;
            }
        }

        // Land on the first window top crossed on the way down, else the floor.
        let feet = self.y + self.h;
        let fx = self.feet_x();
        let on_window = if self.vy > 0.0 {
            self.platforms
                .iter()
                .filter(|p| p.y >= prev_feet - 1.0 && p.y <= feet && fx >= p.left && fx <= p.right)
                .min_by(|a, b| a.y.total_cmp(&b.y))
                .copied()
        } else {
            None
        };
        let (ground, surface) = match on_window {
            Some(p) => {
                let left = platforms::rect(p.hwnd).map_or(p.left, |r| r.left);
                (p.y - self.h, Surface::Window { hwnd: p.hwnd, left, top: p.y })
            }
            None if self.y >= self.ground() => (self.ground(), Surface::Floor),
            None => return Mode::Airborne,
        };
        self.y = ground;
        self.surface = surface;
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
        if let Some((card, added)) = self.carrying.take() {
            self.jumping = false;
            self.hard_landing = false;
            self.saved_notice(&card, added);
            self.tucking = Some(card);
            return Mode::Grounded { anim: Anim::TuckWord, until: Instant::now() + Duration::from_millis(1600) };
        }
        if std::mem::take(&mut self.jumping) {
            return Mode::Grounded { anim: Anim::Happy, until: Instant::now() + Duration::from_millis(900) };
        }
        if std::mem::take(&mut self.hard_landing) {
            return Mode::Grounded { anim: Anim::Dizzy, until: Instant::now() + Duration::from_millis(2600) };
        }
        // Sit for a moment after landing.
        Mode::Grounded { anim: Anim::Sit, until: Instant::now() + Duration::from_millis(1500) }
    }

    fn step_ground(&mut self, anim: Anim, until: Instant, dt: f64) -> Mode {
        // Where Mochi may walk: the floor's width, or the window top's.
        let m = self.side_margin();
        let (min_x, max_x) = match self.surface {
            Surface::Floor => {
                let ground = self.ground();
                if self.y < ground - 2.0 {
                    // The floor moved away (taskbar hidden, monitor changed): fall.
                    return Mode::Airborne;
                }
                self.y = ground;
                (self.area.left - m, self.area.right + m - self.w)
            }
            Surface::Window { hwnd, left, top } => {
                // Ride along when the window moves; fall when it's gone.
                match platforms::rect(hwnd) {
                    Some(r) if r.top - self.h >= self.area.top => {
                        self.x += r.left - left;
                        self.y += r.top - top;
                        self.surface = Surface::Window { hwnd, left: r.left, top: r.top };
                        // Keep the feet within the part of the top Mochi was on.
                        match self.platform_under(hwnd).or_else(|| self.platforms.iter().find(|p| p.hwnd == hwnd).copied()) {
                            Some(p) => (p.left - self.w / 2.0, p.right - self.w / 2.0),
                            None => (r.left - self.w / 2.0, r.right - self.w / 2.0),
                        }
                    }
                    _ => {
                        self.surface = Surface::Floor;
                        return Mode::Airborne;
                    }
                }
            }
        };

        if self.exploring && !self.live && !matches!(anim, Anim::Depart | Anim::Away) {
            return Mode::Grounded { anim: Anim::Away, until: Instant::now() + Duration::from_secs(3600) };
        }
        if self.exploring && self.live && !matches!(anim, Anim::Trek | Anim::LookAround | Anim::Happy) {
            return self.trek();
        }
        if matches!(anim, Anim::Walk | Anim::Chase | Anim::Fetch | Anim::Carry) && (self.expanded || self.bar || self.calm) {
            // Interrupted while carrying something to plant.
            return self.drop_task().unwrap_or(Mode::Grounded { anim: Anim::Idle, until });
        }
        if anim == Anim::Chase {
            return self.step_chase(until, min_x, max_x, dt);
        }
        if matches!(anim, Anim::Fetch | Anim::Carry) {
            return self.step_task(anim, until, min_x, max_x, dt);
        }
        if anim == Anim::Walk {
            let energy = self.mood.lock().map(|m| m.energy).unwrap_or(70.0) / 100.0;
            let speed = WALK_SPEED * (0.7 + 0.5 * energy);
            self.x += self.facing as f64 * speed * self.scale * dt;
            if self.x <= min_x || self.x >= max_x {
                let side: i8 = if self.x <= min_x { -1 } else { 1 };
                self.x = self.x.clamp(min_x, max_x);
                let mut rng = rand::rng();
                match self.surface {
                    // At a window's edge: sometimes hop off, else turn back.
                    Surface::Window { .. } if rng.random_bool(0.35) => {
                        self.vx = side as f64 * WALK_SPEED * 2.0 * self.scale;
                        self.vy = -250.0 * self.scale;
                        self.jumping = true;
                        self.surface = Surface::Floor;
                        return Mode::Airborne;
                    }
                    // At the screen's edge: sometimes climb it.
                    Surface::Floor if energy > 0.3 && rng.random_bool(0.3) => {
                        let height = self.area.bottom - self.area.top - self.h;
                        let target = self.ground() - height * rng.random_range(0.25..0.6);
                        return Mode::Climbing { side, target, hang_until: None };
                    }
                    _ => self.facing = -side,
                }
            }
        }

        if Instant::now() >= until {
            return self.next_action(anim);
        }
        Mode::Grounded { anim, until }
    }

    /// Walking on a trip in adventure mode, for a while.
    fn trek(&mut self) -> Mode {
        self.facing = 1;
        let secs = rand::rng().random_range(20.0..40.0);
        Mode::Grounded { anim: Anim::Trek, until: Instant::now() + Duration::from_secs_f64(secs) }
    }

    fn next_action(&mut self, previous: Anim) -> Mode {
        if self.exploring && self.live {
            // Walk on, with a little pause now and then to look around.
            return if previous == Anim::Trek {
                Mode::Grounded { anim: Anim::LookAround, until: Instant::now() + Duration::from_millis(3000) }
            } else {
                self.trek()
            };
        }
        if self.exploring {
            return Mode::Grounded { anim: Anim::Away, until: Instant::now() + Duration::from_secs(3600) };
        }
        if let Some(play) = self.play_with_toy() {
            return play;
        }
        let free = !(self.expanded || self.bar || self.calm) && self.surface == Surface::Floor;
        // Seeds from an adventure: plant them, one at a time.
        if free && self.garden_on && !self.garden.pouch.is_empty() && rand::rng().random_bool(0.6) {
            if let Some(plant) = self.plant_seed() {
                return plant;
            }
        }
        // Strawberries from an adventure: eat or plant them, one at a time.
        if free && self.berries > 0 {
            self.berries -= 1;
            return self.eat_or_plant();
        }
        let mut rng = rand::rng();
        if let Some(harvest) = self.go_harvest() {
            return harvest;
        }
        if self.music && !self.calm && rng.random_bool(0.75) {
            return self.dance();
        }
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
        // The weather's little moments, now and then (not back to back).
        let had_moment = self.weather.is_some_and(|w| Anim::weather_moments(w).iter().any(|(a, _)| *a == previous));
        if !(self.expanded || self.bar || self.calm) && !had_moment && rng.random_bool(0.2) {
            if let Some(m) = self.weather_moment() {
                return m;
            }
        }
        // Mochi's own little moments: a book, a bug, its gear (not back to back).
        let had_life = matches!(previous, Anim::Read | Anim::Bug | Anim::GearPlay | Anim::HatPlay | Anim::CharmPlay);
        if !(self.expanded || self.bar || self.calm) && !had_life && rng.random_bool(0.08) {
            if let Some(m) = self.life_moment() {
                return m;
            }
        }
        // Now and then, hop up onto a window within reach.
        if !(self.expanded || self.bar || self.calm) && rng.random_bool((0.12 * energy).clamp(0.0, 1.0)) {
            if let Some(jump) = self.jump_up() {
                return jump;
            }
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
        // Sometimes it naps by its cottage instead of right here.
        if anim == Anim::Sleep && free && self.cottage && rng.random_bool(0.5) {
            self.task = Some(Task::Nap);
            return Mode::Grounded { anim: Anim::Fetch, until: Instant::now() + Duration::from_secs(60) };
        }
        Mode::Grounded { anim, until: Instant::now() + Duration::from_secs_f64(secs) }
    }

    fn dance(&self) -> Mode {
        let secs = rand::rng().random_range(6.0..12.0);
        Mode::Grounded { anim: Anim::Dance, until: Instant::now() + Duration::from_secs_f64(secs) }
    }

    fn toy_bounds(&self) -> Bounds {
        Bounds { left: self.area.left, top: self.area.top, right: self.area.right, bottom: self.area.bottom }
    }

    /// Tosses the toy out from just above Mochi's head.
    fn bring_toy(&mut self, kind: ToyKind) {
        let s = self.scale;
        let x = (self.feet_x() + self.facing as f64 * 60.0 * s).clamp(self.area.left + 30.0 * s, self.area.right - 30.0 * s);
        let y = (self.y + self.h - 130.0 * s).max(self.area.top + 30.0 * s);
        self.toy = Some(Toy::new(kind, x, y, self.facing as f64 * 220.0 * s, -350.0 * s));
        self.toy_sent = None;
        self.toy_last_pos = None;
        self.play_until = None;
        self.bored_until = None;
        if let Some(w) = self.toy_win.as_ref().filter(|_| !self.stepped_aside) {
            let _ = w.show();
        }
    }

    fn put_toy_away(&mut self) {
        self.toy = None;
        if let Some(w) = &self.toy_win {
            let _ = w.hide();
        }
        if let Mode::Grounded { anim: Anim::Chase | Anim::Kick, .. } = self.mode {
            self.mode = Mode::Grounded { anim: Anim::Idle, until: Instant::now() + Duration::from_secs(2) };
        }
    }

    /// Runs the toy's physics and keeps its window in step.
    fn step_toy(&mut self, dt: f64, cursor: Option<(f64, f64)>) {
        let (scale, area) = (self.scale, self.toy_bounds());
        let held = input::left_button_down();
        let Some(toy) = self.toy.as_mut() else { return };
        toy.step(dt, scale, area, &self.platforms, cursor, held);
        let Some(win) = &self.toy_win else { return };
        let pos = ((toy.x - self.toy_size.0 / 2.0).round() as i32, (toy.y - self.toy_size.1 / 2.0).round() as i32);
        if self.toy_last_pos != Some(pos) && win.set_position(PhysicalPosition::new(pos.0, pos.1)).is_ok() {
            self.toy_last_pos = Some(pos);
        }
        let over = cursor.is_some_and(|(cx, cy)| toy.contains(cx, cy, scale)) || toy.dragging();
        if self.toy_ignoring != Some(!over) && win.set_ignore_cursor_events(!over).is_ok() {
            self.toy_ignoring = Some(!over);
        }
        // The spin, a few times a second, is all the toy window needs to draw.
        let sent = (toy.kind, (toy.angle / 10.0).round() as i32);
        if self.ticks % 4 == 0 && self.toy_sent != Some(sent) && self.app.emit_to("toy", "toy-state", (toy.kind, toy.angle)).is_ok() {
            self.toy_sent = Some(sent);
        }
    }

    /// While there's a toy out and Mochi is in the mood: chase it, or hop up
    /// to where it landed. After a minute or so Mochi needs a rest.
    fn play_with_toy(&mut self) -> Option<Mode> {
        let toy = self.toy.as_ref()?;
        let energy = self.mood.lock().map(|m| m.energy).unwrap_or(70.0) / 100.0;
        let now = Instant::now();
        let food = toy.kind == ToyKind::Strawberry;
        if self.expanded || self.bar || self.calm {
            return None;
        }
        if !food && (energy < 0.15 || self.bored_until.is_some_and(|t| now < t)) {
            return None;
        }
        match self.play_until {
            _ if food => {}
            None => self.play_until = Some(now + Duration::from_secs_f64(rand::rng().random_range(45.0..90.0))),
            Some(t) if now >= t => {
                self.play_until = None;
                self.bored_until = Some(now + Duration::from_secs(120));
                return Some(Mode::Grounded { anim: Anim::Sit, until: now + Duration::from_secs(8) });
            }
            _ => {}
        }
        let s = self.scale;
        let watch = Mode::Grounded { anim: Anim::Idle, until: now + Duration::from_millis(700) };
        if toy.dragging() || !toy.grounded {
            return Some(watch);
        }
        let rise = self.y + self.h - toy.bottom(s);
        let (tx, toy_bottom) = (toy.x, toy.bottom(s));
        if rise.abs() < 12.0 * s {
            return Some(Mode::Grounded { anim: Anim::Chase, until: now + Duration::from_secs(6) });
        }
        if rise > 0.0 {
            // Up on a window: jump there if it's in reach.
            let target = self.platforms.iter().find(|p| (p.y - toy_bottom).abs() < 3.0 && tx >= p.left && tx <= p.right);
            if let Some(hwnd) = target.map(|p| p.hwnd) {
                if let Some(jump) = self.jump_up_to(Some(hwnd)) {
                    return Some(jump);
                }
            }
            return Some(Mode::Grounded { anim: Anim::Sit, until: now + Duration::from_secs(3) });
        }
        // Down below: run to the edge and hop off (step_chase does the hop).
        Some(Mode::Grounded { anim: Anim::Chase, until: now + Duration::from_secs(6) })
    }

    fn eat(&mut self) -> Mode {
        self.eat_kind(Kind::Strawberry)
    }

    /// Eats something from the garden: strawberries give energy, blueberries
    /// happiness, and a pumpkin is a feast.
    fn eat_kind(&mut self, kind: Kind) -> Mode {
        if let Ok(mut mood) = self.mood.lock() {
            match kind {
                Kind::Blueberry => mood.cheer(BLUEBERRY_HAPPINESS),
                Kind::Pumpkin => {
                    mood.feed(100.0);
                    mood.cheer(100.0);
                }
                // A summer picnic.
                Kind::Watermelon => {
                    mood.feed(100.0);
                    mood.cheer(30.0);
                }
                _ => mood.feed(STRAWBERRY_ENERGY),
            }
        }
        self.held = Some(kind);
        let ms = if matches!(kind, Kind::Pumpkin | Kind::Watermelon) { 3200 } else { 2200 };
        Mode::Grounded { anim: Anim::Eat, until: Instant::now() + Duration::from_millis(ms) }
    }

    /// What to do with something just picked.
    fn use_harvest(&mut self, kind: Kind) -> Mode {
        let adventure = self.app.state::<crate::adventure::Adventure>();
        match kind {
            Kind::Strawberry => self.eat_or_plant(),
            Kind::Mint | Kind::Moonflower | Kind::Tulip | Kind::Grapes => {
                adventure.pack(&self.app, kind);
                self.stash_anim(kind)
            }
            Kind::Watermelon => self.eat_kind(kind),
            // Something left under the little fir.
            Kind::Fir => {
                adventure.under_the_fir(&self.app);
                self.stash_anim(kind)
            }
            // A pumpkin is kept for cooking if there's room, else it's a feast.
            Kind::Pumpkin if adventure.stash(&self.app, kind) => self.stash_anim(kind),
            Kind::Pumpkin => {
                adventure.pack(&self.app, kind);
                self.eat_kind(kind)
            }
            _ => self.keep_or_eat(kind),
        }
    }

    fn stash_anim(&mut self, kind: Kind) -> Mode {
        self.held = Some(kind);
        Mode::Grounded { anim: Anim::Stash, until: Instant::now() + Duration::from_millis(1600) }
    }

    /// Keeps a strawberry or blueberry in the pantry for cooking, unless Mochi
    /// needs it now (tired for strawberries, glum for blueberries) or the
    /// pantry is full; then eats it.
    fn keep_or_eat(&mut self, kind: Kind) -> Mode {
        let (energy, happiness) = self.mood.lock().map(|m| (m.energy, m.happiness)).unwrap_or((50.0, 50.0));
        let spare = match kind {
            Kind::Strawberry => energy >= 40.0,
            Kind::Blueberry => happiness >= 50.0,
            _ => false,
        };
        if spare && self.app.state::<crate::adventure::Adventure>().stash(&self.app, kind) {
            return self.stash_anim(kind);
        }
        self.eat_kind(kind)
    }

    /// Takes the next seed from the pouch to plant, pulling up the oldest
    /// strawberry plant if the garden is full.
    fn plant_seed(&mut self) -> Option<Mode> {
        let kind = *self.garden.pouch.first()?;
        let (x, replace) = self.garden.room_for_seed(self.garden_x(), self.garden_width(), kind, crate::season::current(&self.app))?;
        self.garden.pouch.remove(0);
        self.task = Some(Task::Plant { x, kind, replace });
        self.held = Some(kind);
        Some(Mode::Grounded { anim: Anim::Carry, until: Instant::now() + Duration::from_secs(40) })
    }

    /// Gives up on the current task: a carried strawberry gets eaten, a seed
    /// goes back in the pouch.
    fn drop_task(&mut self) -> Option<Mode> {
        match self.task.take()? {
            Task::Plant { kind: Kind::Strawberry, .. } => Some(self.eat()),
            Task::Plant { kind, .. } => {
                self.garden.pouch.insert(0, kind);
                None
            }
            Task::Harvest { .. } | Task::Nap => None,
        }
    }

    /// With a strawberry in hand: plant it (always the first one, then about
    /// 40% of the time) if there's room on the ground, else keep it for
    /// cooking or eat it.
    fn eat_or_plant(&mut self) -> Mode {
        let on_floor = self.surface == Surface::Floor;
        let spot = self.garden.free_spot(self.garden_x(), self.garden_width());
        let plant = self.garden_on && (self.garden.plants.is_empty() || rand::rng().random_bool(0.4));
        match spot {
            Some(x) if on_floor && plant => {
                self.task = Some(Task::Plant { x, kind: Kind::Strawberry, replace: None });
                self.held = Some(Kind::Strawberry);
                Mode::Grounded { anim: Anim::Carry, until: Instant::now() + Duration::from_secs(40) }
            }
            _ => self.keep_or_eat(Kind::Strawberry),
        }
    }

    /// Now and then, wander over to a plant with a ripe strawberry.
    fn go_harvest(&mut self) -> Option<Mode> {
        if !self.garden_on || self.expanded || self.bar || self.calm || self.surface != Surface::Floor || !rand::rng().random_bool(0.35) {
            return None;
        }
        // Mint and moonflower petals go in the backpack, so only while there's room.
        let room = self.app.state::<crate::adventure::Adventure>().pack_room();
        let wanted = |k: Kind| match k {
            Kind::Sunflower => false,
            Kind::Mint | Kind::Moonflower | Kind::Tulip | Kind::Grapes => room,
            _ => true,
        };
        let id = self.garden.nearest_ripe(self.garden_x(), garden::now(), garden::is_night(), crate::season::current(&self.app), wanted)?.id;
        self.task = Some(Task::Harvest { id });
        Some(Mode::Grounded { anim: Anim::Fetch, until: Instant::now() + Duration::from_secs(40) })
    }

    /// Walks to the task's spot, then picks or plants.
    fn step_task(&mut self, anim: Anim, until: Instant, min_x: f64, max_x: f64, dt: f64) -> Mode {
        let target = match self.task {
            // Garden hidden on the way: give up (a strawberry gets eaten, a seed goes back).
            Some(Task::Plant { x, .. }) => self.garden_on.then_some(x),
            Some(Task::Harvest { id }) => self.garden.plants.iter().find(|p| p.id == id).map(|p| p.x).filter(|_| self.garden_on),
            Some(Task::Nap) => self.cottage.then_some(NAP_BY_COTTAGE * self.size),
            None => None,
        };
        let Some(target) = target.filter(|_| Instant::now() < until && self.surface == Surface::Floor) else {
            return match self.drop_task() {
                Some(mode) => mode,
                None => self.next_action(anim),
            };
        };
        let dx = (target - self.garden_x()) * self.dpi;
        if dx.abs() < 4.0 * self.scale {
            return match self.task.take() {
                Some(Task::Plant { x, kind, replace }) => {
                    if let Some(old) = replace {
                        self.garden.remove(&[old]);
                    }
                    // The spot may have been taken meanwhile (a seed planted near it).
                    let taken = self.garden.plants.iter().any(|p| (p.x - x).abs() < garden::SPACING) || self.garden.full();
                    if taken {
                        return match kind {
                            Kind::Strawberry => self.eat(),
                            _ => {
                                self.garden.pouch.insert(0, kind);
                                self.next_action(anim)
                            }
                        };
                    }
                    self.garden.plant(x, kind, garden::now());
                    self.update_garden(true);
                    self.held = Some(kind);
                    Mode::Grounded { anim: Anim::Dig, until: Instant::now() + Duration::from_millis(1800) }
                }
                Some(Task::Harvest { id }) => match self.garden.pick(id, garden::now(), garden::is_night(), crate::season::current(&self.app)) {
                    Some(kind) => {
                        self.update_garden(true);
                        self.use_harvest(kind)
                    }
                    None => self.next_action(anim),
                },
                Some(Task::Nap) => {
                    // Curls up facing out, its back to the cottage.
                    self.facing = 1;
                    let secs = rand::rng().random_range(40.0..120.0);
                    Mode::Grounded { anim: Anim::Sleep, until: Instant::now() + Duration::from_secs_f64(secs) }
                }
                None => self.next_action(anim),
            };
        }
        self.facing = if dx > 0.0 { 1 } else { -1 };
        let step = WALK_SPEED * 1.6 * self.scale * dt;
        self.x += self.facing as f64 * step.min(dx.abs());
        if self.x < min_x || self.x > max_x {
            self.x = self.x.clamp(min_x, max_x);
        }
        Mode::Grounded { anim, until }
    }

    /// Runs toward the toy and kicks it when close.
    fn step_chase(&mut self, until: Instant, min_x: f64, max_x: f64, dt: f64) -> Mode {
        let s = self.scale;
        let feet = self.y + self.h;
        let fx = self.feet_x();
        let Some(toy) = self.toy.as_mut() else { return self.next_action(Anim::Chase) };
        if toy.dragging() || !toy.grounded && toy.vy.abs() > 50.0 * s || Instant::now() >= until {
            return self.next_action(Anim::Chase);
        }
        let dx = toy.x - fx;
        let level = (toy.bottom(s) - feet).abs() < 30.0 * s;
        let reach = (BODY_W / 2.0 + toy::TOY_R) * s * 0.85;
        if level && dx.abs() < reach && toy.kind == ToyKind::Strawberry {
            // Food isn't kicked: pick it up, then eat it or plant it.
            self.put_toy_away();
            return self.eat_or_plant();
        }
        if level && dx.abs() < reach {
            let mut rng = rand::rng();
            let dir = if dx.abs() < 2.0 { self.facing as f64 } else { dx.signum() };
            toy.kick(dir * rng.random_range(450.0..950.0) * s, -rng.random_range(250.0..700.0) * s);
            self.facing = dir as i8;
            if let Ok(mut mood) = self.mood.lock() {
                mood.cheer(1.0);
            }
            return Mode::Grounded { anim: Anim::Kick, until: Instant::now() + Duration::from_millis(550) };
        }
        self.facing = if dx >= 0.0 { 1 } else { -1 };
        self.x += self.facing as f64 * RUN_SPEED * s * dt;
        if self.x <= min_x || self.x >= max_x {
            self.x = self.x.clamp(min_x, max_x);
            // At a window's edge with the toy below: hop down after it.
            if let Surface::Window { .. } = self.surface {
                if toy.bottom(s) > feet + 20.0 * s {
                    self.vx = self.facing as f64 * RUN_SPEED * 1.5 * s;
                    self.vy = -300.0 * s;
                    self.jumping = true;
                    self.surface = Surface::Floor;
                    return Mode::Airborne;
                }
            }
            return Mode::Grounded { anim: Anim::Idle, until: Instant::now() + Duration::from_millis(800) };
        }
        Mode::Grounded { anim: Anim::Chase, until }
    }

    /// One of the current weather's moments, if there's weather to react to.
    fn life_moment(&mut self) -> Option<Mode> {
        use crate::adventure::Slot;
        use chrono::Timelike;
        let adventure = self.app.state::<crate::adventure::Adventure>();
        let (weapon, charm, hat) = (adventure.moment_gear(Slot::Weapon), adventure.moment_gear(Slot::Charm), adventure.moment_gear(Slot::Hat));
        let moments = life_moments(chrono::Local::now().hour(), self.surface == Surface::Floor, weapon.is_some(), charm, hat.is_some());
        let total: f64 = moments.iter().map(|m| m.1).sum();
        let mut roll = rand::rng().random_range(0.0..total);
        for (anim, keen, ms) in moments {
            if roll < keen {
                self.moment_item = match anim {
                    Anim::GearPlay => weapon,
                    Anim::CharmPlay => charm,
                    Anim::HatPlay => hat,
                    _ => None,
                };
                return Some(Mode::Grounded { anim, until: Instant::now() + Duration::from_millis(ms) });
            }
            roll -= keen;
        }
        None
    }

    fn weather_moment(&self) -> Option<Mode> {
        let moments = Anim::weather_moments(self.weather?);
        let (anim, ms) = moments[rand::rng().random_range(0..moments.len())];
        Some(Mode::Grounded { anim, until: Instant::now() + Duration::from_millis(ms) })
    }

    /// Picks a window top a little above Mochi and leaps onto it.
    fn jump_up(&mut self) -> Option<Mode> {
        self.jump_up_to(None)
    }

    /// Like jump_up, but only onto window `only` if given.
    fn jump_up_to(&mut self, only: Option<isize>) -> Option<Mode> {
        let s = self.scale;
        let feet = self.y + self.h;
        let fx = self.feet_x();
        let current = match self.surface {
            Surface::Window { hwnd, .. } => Some(hwnd),
            Surface::Floor => None,
        };
        let edge = 30.0 * s;
        let options: Vec<(f64, f64)> = self
            .platforms
            .iter()
            .filter(|p| Some(p.hwnd) != current && p.right - p.left > 2.0 * edge)
            .filter(|p| only.is_none_or(|h| h == p.hwnd))
            .filter_map(|p| {
                let rise = feet - p.y;
                let land_x = fx.clamp(p.left + edge, p.right - edge);
                let reachable = rise >= JUMP_UP.0 * s && rise <= JUMP_UP.1 * s && (land_x - fx).abs() <= JUMP_REACH * s;
                reachable.then_some((rise, land_x))
            })
            .collect();
        if options.is_empty() {
            return None;
        }
        let (rise, land_x) = options[rand::rng().random_range(0..options.len())];
        // A ballistic arc that peaks `clear` above the target, landing on the way down.
        let g = GRAVITY * s;
        let clear = 30.0 * s;
        let up = (2.0 * g * (rise + clear)).sqrt();
        let t = (up + (2.0 * g * clear).sqrt()) / g;
        self.vx = (land_x - fx) / t;
        self.vy = -up;
        if self.vx.abs() > 1.0 {
            self.facing = self.vx.signum() as i8;
        }
        self.jumping = true;
        self.surface = Surface::Floor;
        Some(Mode::Airborne)
    }

    /// Climbs a screen edge, hangs there a while, then lets go. A window top
    /// touching that edge on the way up is a ledge to step onto.
    fn step_climb(&mut self, side: i8, target: f64, hang_until: Option<Instant>, dt: f64) -> Mode {
        let m = self.side_margin();
        self.x = if side < 0 { self.area.left - m } else { self.area.right + m - self.w };
        self.facing = side;
        if let Some(t) = hang_until {
            return if Instant::now() >= t { self.let_go(side) } else { Mode::Climbing { side, target, hang_until } };
        }
        if self.bar {
            return Mode::Climbing { side, target, hang_until };
        }
        let prev_feet = self.y + self.h;
        self.y -= CLIMB_SPEED * self.scale * dt;
        let feet = self.y + self.h;
        let fx = self.feet_x();
        let ledge = self.platforms.iter().find(|p| p.y <= prev_feet && p.y >= feet && fx >= p.left && fx <= p.right).copied();
        if let Some(p) = ledge {
            self.y = p.y - self.h;
            let left = platforms::rect(p.hwnd).map_or(p.left, |r| r.left);
            self.surface = Surface::Window { hwnd: p.hwnd, left, top: p.y };
            self.facing = -side;
            return Mode::Grounded { anim: Anim::Happy, until: Instant::now() + Duration::from_millis(900) };
        }
        if self.y <= target || self.y <= self.area.top {
            let hang = Duration::from_secs_f64(rand::rng().random_range(3.0..7.0));
            return Mode::Climbing { side, target, hang_until: Some(Instant::now() + hang) };
        }
        Mode::Climbing { side, target, hang_until }
    }

    /// Lets go of the wall and drops, maybe onto a window below.
    fn let_go(&mut self, side: i8) -> Mode {
        self.vx = -(side as f64) * 90.0 * self.scale;
        self.vy = 0.0;
        self.facing = -side;
        self.surface = Surface::Floor;
        Mode::Airborne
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
            let lx = (cx - self.x) / self.dpi;
            let ly = (cy - self.y) / self.dpi;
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
        let Some((cx, _)) = cursor.filter(|_| hovering && !self.expanded && !self.exploring) else {
            self.petting.reset();
            return;
        };
        if self.petting.feed(cx / self.scale, Instant::now()) {
            if let Ok(mut mood) = self.mood.lock() {
                mood.cheer(if anim == Anim::Loved { 2.0 } else { 5.0 });
            }
            self.lonely_nap = false;
            crate::tips::used(&self.app, "pet");
            self.mode = Mode::Grounded { anim: Anim::Loved, until: Instant::now() + Duration::from_millis(2500) };
        }
    }

    fn apply_position(&mut self) {
        let pos = (self.x.round() as i32, self.y.round() as i32);
        if self.last_pos != Some(pos) && self.win.set_position(PhysicalPosition::new(pos.0, pos.1)).is_ok() {
            self.last_pos = Some(pos);
            self.moved_at = Instant::now();
        }
    }

    fn emit_state(&mut self) {
        let anim = match &self.mode {
            Mode::Tucked if self.hovering == Some(true) || self.expanded => Anim::TuckPeek,
            Mode::Tucked => Anim::Tucked,
            // While away, whatever happens to the signpost, it's still a signpost.
            Mode::Grounded { anim: Anim::Depart, .. } => Anim::Depart,
            _ if self.exploring && !self.live => Anim::Away,
            Mode::Grounded { anim, .. } => *anim,
            Mode::Airborne if self.carrying.is_some() => Anim::HoldWord,
            Mode::Airborne if self.jumping => Anim::Jump,
            Mode::Airborne => Anim::Fall,
            Mode::Dragging(Drag { pick: Pick::Reading(_), .. }) => Anim::Peek,
            Mode::Dragging(Drag { pick: Pick::Holding(..), .. }) => Anim::HoldWord,
            Mode::Dragging(_) => Anim::Drag,
            Mode::Climbing { hang_until: None, .. } => Anim::Climb,
            Mode::Climbing { .. } => Anim::Hang,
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
        let held = self.held.filter(|_| matches!(anim, Anim::Carry | Anim::Eat | Anim::Stash | Anim::Dig));
        let item = self.moment_item.filter(|_| matches!(anim, Anim::GearPlay | Anim::CharmPlay | Anim::HatPlay));
        let state = PetState { anim, facing: self.facing, feel, tired, held, item, edge: self.edge };
        if self.last_sent.map(|s| s.anim) != Some(anim) {
            #[cfg(debug_assertions)]
            eprintln!("[pet] {anim:?} at ({:.0}, {:.0}) area {:?}", self.x, self.y, (self.area.left, self.area.top, self.area.right, self.area.bottom));
        }
        if self.last_sent != Some(state) && self.app.emit("pet-state", state).is_ok() {
            self.last_sent = Some(state);
        }
        // The word card in Mochi's paws (sent apart, as PetState is Copy).
        if anim != Anim::TuckWord {
            self.tucking = None;
        }
        let card = match (&self.mode, anim) {
            (Mode::Dragging(Drag { pick: Pick::Holding(card, _), .. }), _) => Some(card.clone()),
            (_, Anim::HoldWord) => self.carrying.as_ref().map(|(c, _)| c.clone()),
            (_, Anim::TuckWord) => self.tucking.clone(),
            _ => None,
        };
        if self.card_sent.as_ref() != Some(&card) && self.app.emit("pet-word", &card).is_ok() {
            self.card_sent = Some(card);
        }
        self.place_trail(anim);
    }

    /// The place's scenery around Mochi while it walks a trip on the
    /// taskbar: a click-through strip behind it, along the bottom.
    fn place_trail(&mut self, anim: Anim) {
        let Some(win) = &self.trail_win else { return };
        let show = self.exploring
            && self.live
            && self.surface == Surface::Floor
            && matches!(self.mode, Mode::Grounded { .. })
            && matches!(anim, Anim::Trek | Anim::LookAround | Anim::Happy);
        if show {
            let (w, h) = ((TRAIL_SIZE.0 * self.scale).round(), (TRAIL_SIZE.1 * self.scale).round());
            let max_left = (self.area.right - w).max(self.area.left);
            let left = (self.feet_x() - w / 2.0).clamp(self.area.left, max_left);
            let geo = (left as i32, (self.area.bottom - h) as i32, w as u32, h as u32);
            if self.trail_geometry != Some(geo) {
                let _ = win.set_size(PhysicalSize::new(geo.2, geo.3));
                let _ = win.set_position(PhysicalPosition::new(geo.0, geo.1));
                let _ = win.set_ignore_cursor_events(true);
                self.trail_geometry = Some(geo);
            }
            let state = TrailState { walking: anim == Anim::Trek, mochi_x: ((self.feet_x() - left) / self.scale).round() };
            if self.trail_sent != Some(state) && self.app.emit_to("trail", "trail", state).is_ok() {
                self.trail_sent = Some(state);
            }
        }
        if self.trail_shown != Some(show) {
            let _ = if show { win.show() } else { win.hide() };
            self.trail_shown = Some(show);
        }
    }
}

/// Shows or hides Mochi's window without taking focus from what you're doing.
fn show_quietly(win: &WebviewWindow, show: bool) {
    #[cfg(windows)]
    if let Ok(w) = win.hwnd() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE};
        // SAFETY: shows or hides our own window.
        unsafe {
            ShowWindow(w.0 as _, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
        return;
    }
    let _ = if show { win.show() } else { win.hide() };
}

/// Makes `owner` own `win`. Windows always keeps an owned window in front of
/// its owner, and hiding the owner leaves it showing.
fn set_owner(win: &WebviewWindow, owner: &WebviewWindow) {
    #[cfg(windows)]
    if let (Ok(w), Ok(o)) = (win.hwnd(), owner.hwnd()) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GWLP_HWNDPARENT, SetWindowLongPtrW};
        // SAFETY: both are live top-level windows of this app. For a top-level
        // window, GWLP_HWNDPARENT sets the owner (not a parent).
        unsafe {
            SetWindowLongPtrW(w.0 as _, GWLP_HWNDPARENT, o.0 as isize);
        }
    }
    #[cfg(not(windows))]
    let _ = (win, owner);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_fits_mochi_at_every_size() {
        use crate::settings::PetSize;
        assert_eq!(window_size(1.0, false, false), PET_SIZE);
        assert_eq!(window_size(1.0, true, false), CHAT_SIZE);
        for size in [PetSize::Small, PetSize::Normal, PetSize::Large].map(PetSize::factor) {
            let (w, h) = window_size(size, false, false);
            // Room for the hover bar, for Mochi, and for a hat above it.
            assert!(w >= PET_SIZE.0 && w >= PET_SIZE.0 * size);
            assert!(h - BODY_H * size >= PET_SIZE.1 - BODY_H);
            // The panel above Mochi is as tall as ever, and a tucked one as wide.
            let (cw, ch) = window_size(size, true, false);
            assert!(cw >= CHAT_SIZE.0 && (ch - BODY_H * size - 300.0).abs() < 1e-9);
            assert_eq!(window_size(size, true, true), (cw * 2.0, ch));
        }
    }

    fn rub(p: &mut Petting, xs: &[f64], start: Instant) -> bool {
        xs.iter().enumerate().any(|(i, &x)| p.feed(x, start + Duration::from_millis(i as u64 * 40)))
    }

    #[test]
    fn life_moments_suit_the_hour_and_the_gear() {
        let has = |m: &[(Anim, f64, u64)], a: Anim| m.iter().any(|x| x.0 == a);
        let noon = life_moments(12, true, true, Some("compass"), true);
        assert!(has(&noon, Anim::Bug) && has(&noon, Anim::GearPlay) && has(&noon, Anim::HatPlay) && has(&noon, Anim::CharmPlay));
        // No bugs at night or up on a window; no gear moments without gear.
        let night = life_moments(21, true, false, None, false);
        assert!(!has(&night, Anim::Bug) && !has(&night, Anim::GearPlay) && !has(&night, Anim::HatPlay) && !has(&night, Anim::CharmPlay));
        assert!(!has(&life_moments(12, false, false, None, false), Anim::Bug));
        // The paper lantern comes out more after dark.
        let lantern = |h| life_moments(h, true, false, Some("paper_lantern"), false).iter().find(|x| x.0 == Anim::CharmPlay).unwrap().1;
        assert!(lantern(21) > lantern(12));
        // Reading is likelier in the evening.
        let read = |m: &[(Anim, f64, u64)]| m.iter().find(|x| x.0 == Anim::Read).unwrap().1;
        assert!(read(&night) > read(&noon));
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
