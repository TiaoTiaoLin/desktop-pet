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
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::desktop;
use crate::input;
use crate::mood::SharedMood;
use crate::platforms::{self, Platform};
use crate::screens::{self, Area, Screen, Way};
use crate::db::Db;
use crate::garden::{self, Garden, Kind, PlantView};
use crate::play::{self, EndReason, Phase as PlayPhase, Play, PlayWall, RoundSummary, StepCtx};
use crate::toy::{self, Bounds, Toy, ToyKind};
use crate::notice::Notice;
use crate::settings::{GardenSide, Playful};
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
/// How fast it comes down under a leaf.
const FLOAT_SPEED: f64 = 190.0;
/// A floor on the next screen this much higher or lower is just a step.
const STEP: f64 = 26.0;
/// The cursor on another screen this long: that's where you are, so Mochi
/// may come over. And how long it stays on a visit of its own.
const FOLLOW_AFTER: Duration = Duration::from_secs(90);
const VISIT: Duration = Duration::from_secs(4 * 60);
/// Remembers which screen Mochi lives on.
const SCREEN_KEY: &str = "pet_screen";
/// Climbing speed up a screen edge (logical px/s).
const CLIMB_SPEED: f64 = 45.0;
/// Chasing a toy (logical px/s).
const RUN_SPEED: f64 = 110.0;
/// Tearing about, and rolling (logical px/s).
const ZOOM_SPEED: f64 = 330.0;
const ROLL_SPEED: f64 = 75.0;
/// The garden strip along the bottom of the screen (logical px).
pub const GARDEN_HEIGHT: f64 = 60.0;
/// Mochi's cottage sits at the garden's corner; plants keep clear of this,
/// and Mochi naps by its door with its feet here (logical px from that edge).
const COTTAGE_CLEAR: f64 = 120.0;
const NAP_BY_COTTAGE: f64 = 118.0;
/// The scenery strip around Mochi on a trip in adventure mode, logical px.
pub const TRAIL_SIZE: (f64, f64) = (640.0, 170.0);
/// Energy from eating a strawberry.
const STRAWBERRY_ENERGY: f64 = 12.0;
const BLUEBERRY_HAPPINESS: f64 = 12.0;
/// Window sizes (logical px): the pet (with room above it for the hover bar,
/// so showing the bar never resizes the window, which flickers), or the pet
/// with a chat/notice panel above it. Wide enough for the 5-button hover bar.
const PET_SIZE: (f64, f64) = (280.0, 190.0);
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

/// Room kept above Mochi's head when its window hangs below it (logical px):
/// for its leaf, its ears, a hop. The window grows by a little more, so the
/// tray has as much room under its feet as it had over its head.
const BELOW_PAD: f64 = 24.0;
const BELOW_GROW: f64 = 34.0;

/// Clicks go straight through this window. On Linux it's been so since it was
/// made (see desktop::overlay), and Tauri crashes there on a hidden window.
fn pass_clicks(win: &WebviewWindow) {
    if !cfg!(target_os = "linux") {
        let _ = win.set_ignore_cursor_events(true);
    }
}

/// Whether the tray, the menu and the bubbles go under Mochi's feet: with its
/// feet here there isn't `above` over them, and there's more room below.
fn opens_below(feet: f64, above: f64, area: Area) -> bool {
    feet - above < area.top - 1.0 && feet < (area.top + area.bottom) / 2.0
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
    /// Start a round of "Catch me!" play mode.
    PlayStart,
    /// End an active "Catch me!" round early.
    PlayStop,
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
    /// The garden shown on the desktop, its corner and compact mode, Mochi's
    /// cottage in it, and whether everything steps aside for a fullscreen game or video.
    Desktop {
        garden: bool,
        cottage: bool,
        garden_side: GardenSide,
        garden_compact: bool,
        hide_fullscreen: bool,
        roam: bool,
    },
    /// How big Mochi is: times the normal size.
    Size(f64),
    /// How often Mochi shows off.
    Playful(Playful),
    /// Share a slice of cake, if there's one baked.
    Slice,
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
    /// Blowing a bubble until it pops.
    Bubblegum,
    /// Juggling three strawberries.
    Juggle,
    /// Spinning a hula hoop.
    Hula,
    /// A quiet cup of tea.
    Tea,
    /// Throwing a paper plane that comes back.
    Plane,
    Headstand,
    /// Dropping in on another screen, under a leaf.
    Float,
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
    // Showing off (how often is the "playful" setting).
    /// A long stretch, often after a nap.
    Stretch,
    /// A twirl on the spot.
    Spin,
    /// Rolling along like a mochi ball.
    Roll,
    /// Ah… choo!
    Sneeze,
    /// Tearing back and forth across the floor.
    Zoomies,
    /// Paws over its eyes, then ta-da.
    Peekaboo,
    /// Peeking in from behind the screen's edge until you find it.
    Hide,
    /// Eating a slice of cake you baked with the focus timer.
    Cake,
    // "Catch me!" play mode.
    /// Bouncing around the desktop in play mode.
    PlayBounce,
    /// Brief elastic stretch right after springing out of a gummy squish, roll-pop, or mid-air boing.
    PlayLaunch,
    /// Squashed on a surface for a beat before leaping again.
    PlayCharge,
    /// Drifting gently downward under a leaf parachute during play mode.
    PlayFloat,
    /// Rolling across the floor or a window top like a plump mochi ball before popping up.
    PlayRoll,
    /// Ignored too long in Boing mode: berserk pinball frenzy!
    PlayFrenzy,
    /// Brief dramatic slow-motion tease during frenzy mode.
    PlayFrenzySlow,
    /// Grounded pout/huff after landing from a frenzy round.
    Pout,
    /// Cushioned squash-and-rebound touchdown on a screen edge before walking.
    PlayWallLand,
    /// Scampering sideways along a wall or upside-down along the ceiling.
    PlayWallRun,
    /// Caught & progressively compressed like a gummy candy while held.
    PlaySquish,
}

impl Anim {
    fn is_trick(self) -> bool {
        use Anim::*;
        matches!(self, Stretch | Spin | Roll | Sneeze | Zoomies | Peekaboo | Hide | Cake | Bubblegum | Juggle | Hula | Tea | Plane | Headstand)
    }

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

/// The showing off Mochi might do now, with how keen it is on each and how
/// long it lasts (ms). Running about takes energy, and room on the floor.
fn tricks(energy: f64, happiness: f64, on_floor: bool, outer: bool) -> Vec<(Anim, f64, u64)> {
    let mut out = vec![(Anim::Stretch, 1.0, 2800), (Anim::Sneeze, 0.7, 2200), (Anim::Bubblegum, 0.9, 4200), (Anim::Tea, 0.9, 5500), (Anim::Plane, 0.9, 4600)];
    if happiness > 55.0 {
        out.push((Anim::Spin, 1.2, 1800));
        out.push((Anim::Peekaboo, 1.0, 3000));
        out.push((Anim::Juggle, 1.0, 4800));
    }
    if on_floor && energy > 0.35 {
        out.push((Anim::Roll, 1.2, 2200));
        out.push((Anim::Hula, 1.0, 4900));
        out.push((Anim::Headstand, 0.9, 4000));
    }
    if on_floor && energy > 0.6 {
        out.push((Anim::Zoomies, 1.5, 4500));
    }
    if on_floor && outer && energy > 0.3 && happiness > 45.0 {
        out.push((Anim::Hide, 1.0, 30_000));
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
    /// The tray and bubbles go under its feet (see Pet::below).
    below: bool,
    /// Gummy squish compression (0..=100) while held in Catch me!.
    squish: u8,
    /// Which screen edge Mochi's feet are planted on during wall/ceiling runs.
    wall: PlayWall,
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
    /// "Catch me!" play mode: bouncing around the active screen to be clicked.
    Play(Play),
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
    playful: Playful,
    /// Where the cursor was when Mochi last went over to see it.
    looked_at: Option<(f64, f64)>,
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
    /// Coming down slowly under a leaf.
    floating: bool,
    /// Too near the top of the screen for anything over its head: the window
    /// hangs from Mochi's head down instead of standing on its feet.
    below: bool,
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
    /// Mochi's cottage is out, so the garden always shows (only with the garden on and not compact).
    cottage: bool,
    /// The garden is on the desktop. Off: hidden, and Mochi leaves it be.
    garden_on: bool,
    /// Which bottom corner the garden and cottage sit on.
    garden_side: GardenSide,
    /// Compact garden mode: up to 3 plants, hides desktop cottage, visitors and clutter.
    garden_compact: bool,
    /// Step aside while a fullscreen game, video or presentation is up.
    hide_fullscreen: bool,
    /// Stepped aside for one right now: every window hidden, and the loop resting.
    stepped_aside: bool,
    /// When fullscreen was last checked.
    fullscreen_checked: Instant,
    /// Dragged into a screen edge: Mochi peeks out from it, and the garden,
    /// its visitors and trips are put away until it's dragged back out.
    tuck: Option<Tuck>,
    /// Every screen, the one Mochi is on (`area` is its floor space), and the
    /// one it lives on: where you put it, with its garden.
    screens: Vec<Screen>,
    screen: usize,
    home: usize,
    /// Mochi may walk to other screens by itself.
    roam: bool,
    /// Screens with a game or video filling them (only while Mochi hides from those).
    filled: Vec<bool>,
    /// On its way over an edge to the next screen, that way, until then.
    crossing: Option<(i8, Instant)>,
    /// The screen it's walking to.
    heading: Option<usize>,
    /// The screen the cursor is on, and since when; when Mochi last left home.
    cursor_screen: Option<(usize, Instant)>,
    left_home: Instant,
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
    /// Floating HUD pill window while "Catch me!" play mode is active.
    play_win: Option<WebviewWindow>,
    play_geometry: Option<(i32, i32, u32, u32)>,
    /// Dropping straight to the ground after a miss/stop in Catch me!.
    play_drop: bool,
    /// Pouting angrily on landing after a frenzy round ends.
    play_pout: bool,
    /// Summary notice queued to show the moment Mochi touches down.
    pending_play_notice: Option<Notice>,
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
        size: app.state::<crate::settings::SettingsStore>().get().size,
        playful: app.state::<crate::settings::SettingsStore>().get().playful,
        looked_at: None,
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
        floating: false,
        below: false,
        weather: None,
        music: false,
        toy: None,
        toy_win: None,
        toy_ignoring: None,
        toy_last_pos: None,
        toy_sent: None,
        play_until: None,
        bored_until: None,
        toy_size: (toy::TOY_WINDOW, toy::TOY_WINDOW),
        garden: Garden::load(&app.state::<Arc<Db>>()),
        garden_win: None,
        garden_sent: None,
        garden_geometry: None,
        garden_shown: None,
        visitor: false,
        cottage: {
            let s = app.state::<crate::settings::SettingsStore>().get();
            s.cottage && s.garden && !s.garden_compact
        },
        garden_on: app.state::<crate::settings::SettingsStore>().get().garden,
        garden_side: app.state::<crate::settings::SettingsStore>().get().garden_side,
        garden_compact: app.state::<crate::settings::SettingsStore>().get().garden_compact,
        hide_fullscreen: app.state::<crate::settings::SettingsStore>().get().hide_fullscreen,
        stepped_aside: false,
        tuck: None,
        screens: Vec::new(),
        screen: 0,
        home: 0,
        roam: app.state::<crate::settings::SettingsStore>().get().roam,
        filled: Vec::new(),
        crossing: None,
        heading: None,
        cursor_screen: None,
        left_home: Instant::now(),
        edge: 0,
        fullscreen_checked: Instant::now(),
        moment_item: None,
        task: None,
        exploring: false,
        berries: 0,
        held: None,
        live: app.state::<crate::settings::SettingsStore>().get().adventure_mode,
        trail_win: None,
        trail_geometry: None,
        trail_shown: None,
        trail_sent: None,
        pick_seq: 0,
        carrying: None,
        tucking: None,
        card_sent: None,
        play_win: None,
        play_geometry: None,
        play_drop: false,
        play_pout: false,
        pending_play_notice: None,
    };
    // The size Mochi expects, whatever the window was created at.
    let (w, h) = window_size(pet.size, false, false);
    pet.dpi = pet.win.scale_factor().unwrap_or(1.0);
    #[cfg(not(windows))]
    if let Ok(Some(m)) = pet.win.primary_monitor() {
        pet.dpi = m.scale_factor();
    }
    (pet.w, pet.h) = (w * pet.dpi, h * pet.dpi);
    pet.size_window(&pet.win, pet.w, pet.h);
    pet.screens = pet.read_screens();
    let saved = app.state::<Arc<Db>>().get_state(SCREEN_KEY);
    let primary = pet.win.primary_monitor().ok().flatten().and_then(|m| m.name().cloned()).unwrap_or_default();
    pet.screen = [saved.unwrap_or_default(), primary].iter().find_map(|n| pet.screens.iter().position(|s| s.name == *n && !n.is_empty())).unwrap_or(0);
    // For developers: PET_START="x,y" (logical px) starts Mochi on the monitor there.
    if let Some((x, y)) = std::env::var("PET_START").ok().and_then(|v| {
        let (x, y) = v.split_once(',')?;
        Some((x.trim().parse::<f64>().ok()?, y.trim().parse::<f64>().ok()?))
    }) {
        pet.screen = screens::at(&pet.screens, x * pet.dpi, y * pet.dpi, pet.screen);
    }
    pet.size_toy_window();
    pet.garden.side = pet.garden_side;
    pet.garden.compact = pet.garden_compact;
    pet.keep_cottage_clear();
    pet.home = pet.screen;
    pet.enter_screen(pet.screen);
    pet.refresh_metrics();
    pet.place_at_start();
    pet.restore_tuck();
    // For developers: PET_HANG=1 starts Mochi hanging at the very top of the
    // screen's edge, PET_HANG=tuck tucked in up there.
    match std::env::var("PET_HANG").as_deref() {
        Ok("tuck") => {
            pet.tuck = Some(Tuck { side: 1, feet: pet.area.top });
            pet.mode = Mode::Tucked;
        }
        Ok(_) => {
            pet.y = pet.ceiling();
            pet.mode = Mode::Climbing { side: 1, target: pet.y, hang_until: Some(Instant::now() + Duration::from_secs(20)) };
        }
        Err(_) => {}
    }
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
        self.filled = if self.hide_fullscreen { crate::fullscreen::screens(&self.screens) } else { Vec::new() };
        // Never while you're holding Mochi.
        let mut aside = self.is_filled(self.screen) && !matches!(self.mode, Mode::Dragging(_));
        // A fullscreen game/video came up during Catch me!: end cleanly.
        if aside && matches!(self.mode, Mode::Play(_)) {
            let Mode::Play(play) = std::mem::replace(&mut self.mode, Mode::Airborne) else { unreachable!() };
            self.mode = self.finish_play(play, EndReason::Stopped);
        }
        // With another screen free, it goes there instead of hiding.
        if aside && self.roam && self.tuck.is_none() && !self.exploring {
            if let Some(free) = (0..self.screens.len()).find(|&i| !self.is_filled(i)) {
                self.put_toy_away();
                self.drop_in(free);
                aside = false;
            }
        }
        if self.garden_shown == Some(self.is_filled(self.home)) {
            self.place_garden();
        }
        if aside != self.stepped_aside {
            self.stepped_aside = aside;
            show_quietly(&self.win, !aside);
            for win in [&self.trail_win, &self.toy_win].into_iter().flatten() {
                let _ = win.hide();
            }
            self.trail_shown = Some(false);
            self.tell_trail(false);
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

    /// Sizes one of Mochi's floating windows (physical px).
    fn size_window(&self, win: &WebviewWindow, w: f64, h: f64) {
        // Tauri's own way leaves a window at least 200 px high on Linux.
        #[cfg(target_os = "linux")]
        desktop::linux::resize(win, w / self.dpi, h / self.dpi);
        #[cfg(target_os = "macos")]
        let _ = win.set_size(tauri::LogicalSize::new((w / self.dpi).round(), (h / self.dpi).round()));
        #[cfg(windows)]
        let _ = win.set_size(PhysicalSize::new(w.round() as u32, h.round() as u32));
    }

    /// Moves one of Mochi's floating windows, `h` high, on screen `on` (physical px).
    fn move_window(&self, win: &WebviewWindow, x: f64, y: f64, h: f64, on: usize) -> bool {
        #[cfg(target_os = "linux")]
        if desktop::linux::kind() == desktop::linux::Kind::Layer {
            let floor = self.screens.get(on).map_or((self.area.left, self.area.bottom), |s| (s.work.left, s.work.bottom));
            desktop::linux::place(win, (x, y), h, on, floor, self.dpi);
            return true;
        }
        let _ = (h, on);
        // Off Windows, windows are placed in logical px whatever screen they're on.
        #[cfg(not(windows))]
        return win.set_position(tauri::LogicalPosition::new(x / self.dpi, y / self.dpi)).is_ok();
        #[cfg(windows)]
        win.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32)).is_ok()
    }

    fn cursor(&self) -> Option<(f64, f64)> {
        input::cursor_position()
    }

    /// The y at which Mochi's head is at the very top of the screen. (Its `y`
    /// is that of a window standing on its feet, with empty room over it.)
    fn ceiling(&self) -> f64 {
        self.area.top + self.body_h() - self.h
    }

    /// The top of Mochi's real window.
    fn window_top(&self) -> f64 {
        if self.below { self.y + self.h - self.body_h() - BELOW_PAD * self.dpi } else { self.y }
    }

    /// Turns the window over when Mochi settles near the top of the screen, and
    /// back once there's room again. Not in the air or your hand, where nothing
    /// is open and it would only flicker.
    fn turn_window(&mut self) {
        let (_, h) = window_size(self.size, self.expanded, self.tuck.is_some());
        let below = opens_below(self.y + self.h, h * self.dpi, self.area);
        if below != self.below && (!below || matches!(self.mode, Mode::Grounded { .. } | Mode::Tucked)) {
            self.resize();
        }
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
        // Tops too close to the screen's top would push Mochi's head off screen.
        let lowest = self.area.top + self.body_h();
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

    /// The screens as they are now, in the loop's pixels (see screens.rs).
    fn read_screens(&self) -> Vec<Screen> {
        let list = self.win.available_monitors().unwrap_or_default();
        list.iter()
            .map(|m| {
                let own = m.scale_factor();
                let k = if cfg!(windows) { 1.0 } else { self.dpi / own };
                let area = |p: &PhysicalPosition<i32>, s: &PhysicalSize<u32>| {
                    let (left, top) = (p.x as f64 * k, p.y as f64 * k);
                    Area { left, top, right: left + s.width as f64 * k, bottom: top + s.height as f64 * k }
                };
                let wa = m.work_area();
                Screen {
                    name: m.name().cloned().unwrap_or_default(),
                    full: area(m.position(), m.size()),
                    work: area(&wa.position, &wa.size),
                    scale: if cfg!(windows) { own } else { self.dpi },
                }
            })
            .collect()
    }

    /// Re-reads the screens and window sizes. Screens come and go: Mochi and
    /// its home keep the one they were on, or go to what's left.
    fn refresh_metrics(&mut self) {
        let now = self.read_screens();
        if !now.is_empty() && now != self.screens {
            let find = |i: usize| self.screens.get(i).map_or(0, |s| screens::same(s, &now));
            let (screen, home) = (find(self.screen), find(self.home));
            self.screens = now;
            self.home = home;
            self.filled.clear();
            self.crossing = None;
            self.heading = None;
            self.cursor_screen = None;
            self.enter_screen(screen);
            // The edge it's tucked in may have a neighbour now, or be gone.
            if let Some(t) = self.tuck {
                let y = t.feet - self.body_h() / 2.0;
                if screens::beside(&self.screens, self.screen, t.side, y).is_some() {
                    if screens::beside(&self.screens, self.screen, -t.side, y).is_none() {
                        self.tuck = Some(Tuck { side: -t.side, ..t });
                    } else {
                        self.untuck();
                        self.mode = Mode::Airborne;
                    }
                }
            }
        }
        #[cfg(windows)]
        {
            if let Ok(size) = self.win.outer_size() {
                self.w = size.width as f64;
                self.h = size.height as f64;
            }
            if let Some(size) = self.toy_win.as_ref().and_then(|w| w.outer_size().ok()) {
                self.toy_size = (size.width as f64, size.height as f64);
            }
        }
        self.place_garden();
    }

    /// Mochi is on this screen now: its floor, its walls and, on Windows, its
    /// scale, with everything Mochi is in the middle of kept in proportion.
    fn enter_screen(&mut self, i: usize) {
        let Some(s) = self.screens.get(i) else { return };
        let (work, dpi) = (s.work, s.scale);
        self.screen = i;
        self.area = work;
        let k = dpi / self.dpi;
        self.dpi = dpi;
        self.scale = dpi * self.size;
        input::set_scale(dpi);
        if k != 1.0 {
            let (fx, feet) = (self.feet_x(), self.y + self.h);
            self.w *= k;
            self.h *= k;
            (self.x, self.y) = (fx - self.w / 2.0, feet - self.h);
            self.vx *= k;
            self.vy *= k;
            if let Mode::Dragging(d) = &mut self.mode {
                d.offset = (d.offset.0 * k, d.offset.1 * k);
            }
            self.size_window(&self.win, self.w, self.h);
            self.size_toy_window();
            self.last_pos = None;
        }
        if !cfg!(windows) {
            let side = toy::TOY_WINDOW * self.scale;
            self.toy_size = (side, side);
        }
    }

    /// Notices Mochi has come onto another screen: its feet decide. Tucked,
    /// it's half off the desktop, so it stays where it is.
    fn settle_screen(&mut self) {
        if self.tuck.is_some() || matches!(self.mode, Mode::Play(_)) {
            return;
        }
        // A Wayland surface that changed screens under the pointer would lose
        // hold of it, so there Mochi changes screens when you let go.
        #[cfg(target_os = "linux")]
        if desktop::linux::kind() == desktop::linux::Kind::Layer && matches!(self.mode, Mode::Dragging(_)) {
            return;
        }
        let i = screens::at(&self.screens, self.feet_x(), self.middle_y(), self.screen);
        if i != self.screen {
            if self.screen == self.home {
                self.left_home = Instant::now();
            }
            if self.heading == Some(i) {
                self.heading = None;
                // Here: a few steps in from the edge will do.
                if let Mode::Grounded { anim: Anim::Walk, until } = &mut self.mode {
                    *until = Instant::now() + Duration::from_secs(5);
                }
            }
            self.enter_screen(i);
            self.refresh_platforms();
        }
        // All the way over: the edges are walls again.
        let clear = (self.feet_x() - self.area.left).min(self.area.right - self.feet_x()) > BODY_W / 2.0 * self.scale;
        if self.crossing.is_some_and(|(_, until)| Instant::now() >= until) || (clear && i == self.screen && self.crossed()) {
            self.crossing = None;
        }
    }

    /// Whether the edge it set out over is behind it.
    fn crossed(&self) -> bool {
        // Going right, it's past the edge once it's in the left half of a screen.
        self.crossing.is_some_and(|(side, _)| (self.feet_x() < self.area.middle()) == (side > 0))
    }

    fn body_h(&self) -> f64 {
        BODY_H * self.scale
    }

    /// Mochi's middle, a little above its feet.
    fn middle_y(&self) -> f64 {
        self.y + self.h - self.body_h() / 2.0
    }

    fn is_filled(&self, i: usize) -> bool {
        self.filled.get(i).copied().unwrap_or(false)
    }

    fn at_home(&self) -> bool {
        self.screen == self.home
    }

    /// Whether this edge is the desktop's own at Mochi's height, with no
    /// other screen beyond: only there it can tuck in or hide.
    fn outer(&self, side: i8) -> bool {
        screens::beside(&self.screens, self.screen, side, self.middle_y()).is_none()
    }

    /// Whether a flying Mochi goes through this edge onto the next screen:
    /// it's there at this height, and its floor isn't above Mochi's feet.
    fn open(&self, side: i8) -> bool {
        let Some(i) = screens::beside(&self.screens, self.screen, side, self.middle_y()) else { return false };
        (self.roam || self.thrown) && !self.is_filled(i) && self.y + self.h <= self.screens[i].work.bottom + STEP * self.scale
    }

    /// At a screen's edge on the floor: sets off onto the next screen, if
    /// there's a way. `Some(mode)` is a leap, `None` within it means walk on.
    fn cross(&mut self, side: i8) -> Option<Option<Mode>> {
        if !self.roam || self.surface != Surface::Floor {
            return None;
        }
        let s = self.scale;
        let (to, way) = screens::way(&self.screens, self.screen, side, self.body_h(), STEP * s, JUMP_UP.1 * s)?;
        if self.is_filled(to) {
            return None;
        }
        self.crossing = Some((side, Instant::now() + Duration::from_secs(12)));
        self.facing = side;
        let rise = match way {
            Way::Step => return Some(None),
            Way::Hop(rise) => rise,
            Way::Drop => 0.0,
        };
        // Up over the edge and well clear of it, landing on the way down.
        let (g, clear) = (GRAVITY * s, 40.0 * s);
        self.vy = -(2.0 * g * (rise + clear)).sqrt();
        self.vx = side as f64 * 330.0 * s;
        self.jumping = true;
        Some(Some(Mode::Airborne))
    }

    /// Drops in from the top of another screen, where walking doesn't lead.
    fn drop_in(&mut self, i: usize) {
        self.drop_task();
        self.crossing = None;
        self.heading = None;
        if self.at_home() {
            self.left_home = Instant::now();
        }
        self.enter_screen(i);
        self.platforms.clear();
        self.place_at_start();
        self.floating = true;
        self.jumping = true;
        self.last_pos = None;
    }

    /// You put Mochi here: it lives here now, garden and all.
    fn settle_home(&mut self) {
        if self.home != self.screen {
            self.home = self.screen;
            self.garden_shown = None;
            self.place_garden();
        }
        if let Some(s) = self.screens.get(self.home) {
            let _ = self.app.state::<Arc<Db>>().set_state(SCREEN_KEY, &s.name);
        }
    }

    /// Notes which screen you're on, by the cursor.
    fn watch_cursor_screen(&mut self, cursor: Option<(f64, f64)>) {
        let Some((x, y)) = cursor else { return };
        let was = self.cursor_screen.map_or(self.screen, |c| c.0);
        let i = screens::at(&self.screens, x, y, was);
        if self.cursor_screen.map(|c| c.0) != Some(i) {
            self.cursor_screen = Some((i, Instant::now()));
        }
    }

    /// A reason to be on another screen: you've been there a while, or a
    /// visit has lasted long enough and home (with its garden) is calling.
    fn wants_screen(&self) -> Option<usize> {
        if !self.roam || self.screens.len() < 2 || self.toy.is_some() {
            return None;
        }
        // For developers: PET_TOUR=1 keeps Mochi going from screen to screen.
        if std::env::var_os("PET_TOUR").is_some() {
            return Some((self.screen + 1) % self.screens.len());
        }
        let you = self.cursor_screen.filter(|(_, since)| since.elapsed() > FOLLOW_AFTER).map(|c| c.0);
        let to = match you {
            Some(i) if i != self.screen => i,
            Some(_) => return None,
            None if !self.at_home() && self.left_home.elapsed() > VISIT => self.home,
            None => return None,
        };
        (!self.is_filled(to)).then_some(to)
    }

    /// Sets off for another screen: on foot when it's to one side, else it
    /// drops in from the top.
    fn go_to_screen(&mut self, to: usize) -> Mode {
        let (here, there) = (self.screens[self.screen].full, self.screens[to].full);
        let side = if there.middle() > here.middle() { 1 } else { -1 };
        let level = there.left >= here.right - 4.0 || there.right <= here.left + 4.0;
        let s = self.scale;
        if !level || screens::way(&self.screens, self.screen, side, self.body_h(), STEP * s, JUMP_UP.1 * s).is_none() {
            self.drop_in(to);
            return Mode::Airborne;
        }
        self.heading = Some(to);
        self.facing = side;
        Mode::Grounded { anim: Anim::Walk, until: Instant::now() + Duration::from_secs(120) }
    }

    /// Keeps Mochi between two x's. True when it's at either. Pushed in from
    /// far outside, it glides rather than jumps.
    fn fence(&mut self, min_x: f64, max_x: f64, dt: f64) -> bool {
        let to = self.x.clamp(min_x, max_x.max(min_x));
        let (gap, step) = (to - self.x, 420.0 * self.scale * dt);
        self.x += if gap.abs() < 8.0 * self.scale { gap } else { gap.clamp(-step, step) };
        self.x <= min_x || self.x >= max_x
    }

    /// Front to back: Mochi, the trail scenery, the garden. Each owns the one
    /// in front of it, so Windows keeps that order without help.
    fn stack_windows(&self) {
        let behind = [Some(&self.win), self.trail_win.as_ref(), self.garden_win.as_ref()];
        let shown: Vec<_> = behind.into_iter().flatten().collect();
        for pair in shown.windows(2) {
            set_owner(pair[0], pair[1]);
        }
    }

    /// Lets go of the garden's or the trail's window, and its memory. Not on
    /// Windows, where closing a window takes the ones it owns (Mochi) with it.
    fn close_scenery(win: &mut Option<WebviewWindow>) {
        if cfg!(windows) {
            if let Some(w) = win {
                let _ = w.hide();
            }
        } else if let Some(w) = win.take() {
            let _ = w.destroy();
        }
    }

    /// Stretches the garden window along the bottom of the work area, shown
    /// only while there's something planted.
    fn place_garden(&mut self) {
        let show = self.garden_on
            && !self.stepped_aside
            && !self.is_filled(self.home)
            && self.tuck.is_none()
            && (!self.garden.plants.is_empty() || (!self.garden_compact && self.visitor) || self.cottage);
        // Just stepped aside: only hidden, so it's back in a moment.
        if !show && !self.stepped_aside && !self.is_filled(self.home) && self.garden_win.is_some() {
            Self::close_scenery(&mut self.garden_win);
            self.garden_shown = None;
            self.garden_geometry = None;
            return;
        }
        if show && self.garden_win.is_none() {
            self.garden_win = desktop::overlay(&self.app, "garden", "Mochi's garden", (400.0, GARDEN_HEIGHT), desktop::Layer::Scenery);
            self.garden_shown = None;
            self.garden_geometry = None;
            self.garden_sent = None;
            self.stack_windows();
        }
        let Some(win) = &self.garden_win else { return };
        let (area, dpi) = self.screens.get(self.home).map_or((self.area, self.dpi), |s| (s.work, s.scale));
        let h = (GARDEN_HEIGHT * dpi * self.size).round() as u32;
        let geo = (area.left as i32, (area.bottom - h as f64) as i32, (area.right - area.left) as u32, h);
        if self.garden_geometry != Some(geo) {
            self.size_window(win, geo.2 as f64, geo.3 as f64);
            self.move_window(win, geo.0 as f64, geo.1 as f64, geo.3 as f64, self.home);
            pass_clicks(win);
            self.garden_geometry = Some(geo);
        }
        if self.garden_shown != Some(show) {
            let _ = if show { win.show() } else { win.hide() };
            self.garden_shown = Some(show);
            // Mochi stays in front of the plants by ownership (see spawn); the
            // toy isn't owned, so bring it forward.
            if show && !cfg!(target_os = "macos") {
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

    /// Mochi's feet in garden coordinates (logical px from the left of the
    /// screen it's on, so only meaningful at home).
    /// Plants keep their place on the screen whatever Mochi's size is.
    fn garden_x(&self) -> f64 {
        (self.feet_x() - self.area.left) / self.dpi
    }

    /// The garden's length, in the same coordinates.
    fn garden_width(&self) -> f64 {
        (self.area.right - self.area.left) / self.dpi
    }

    /// The garden's length on its home screen (logical px).
    fn home_garden_width(&self) -> f64 {
        self.screens.get(self.home).map_or(self.garden_width(), |s| (s.work.right - s.work.left) / s.scale)
    }

    /// Where Mochi naps next to its cottage (logical px from the screen's left).
    fn nap_by_cottage_x(&self) -> f64 {
        match self.garden_side {
            GardenSide::Left => NAP_BY_COTTAGE * self.size,
            GardenSide::Right => (self.garden_width() - NAP_BY_COTTAGE * self.size).max(0.0),
        }
    }

    /// New plants stay clear of the cottage, which grows with Mochi.
    fn keep_cottage_clear(&mut self) {
        self.garden.keep_clear = if self.cottage { COTTAGE_CLEAR * self.size } else { 0.0 };
    }

    fn size_toy_window(&self) {
        if let Some(w) = &self.toy_win {
            let side = toy::TOY_WINDOW * self.size;
            self.size_window(w, side * self.dpi, side * self.dpi);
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
            let y = self.ceiling() + frac.clamp(0.0, 1.0) * (self.ground() - self.ceiling());
            self.tuck = Some(Tuck { side, feet: y + self.h });
            self.mode = Mode::Tucked;
            self.step_tucked(1.0);
        }
    }

    /// Whether Mochi, held, is more than half past an outer screen edge.
    fn past_edge(&self) -> Option<i8> {
        let fx = self.feet_x();
        if fx < self.area.left && self.outer(-1) {
            Some(-1)
        } else if fx > self.area.right && self.outer(1) {
            Some(1)
        } else {
            None
        }
    }

    /// Tucks Mochi into an edge and puts everything else away.
    fn tuck_in(&mut self, side: i8) -> Mode {
        let top = self.ceiling();
        let y = self.y.clamp(top, self.ground().max(top));
        self.tuck = Some(Tuck { side, feet: y + self.h });
        let frac = if self.ground() > top { (y - top) / (self.ground() - top) } else { 1.0 };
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
        let top = self.ceiling();
        self.y = (t.feet - self.h).clamp(top, self.ground().max(top));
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
                let feet_x = self.feet_x();
                let cursor = self.cursor();
                if let Mode::Play(play) = &mut self.mode {
                    let now = Instant::now();
                    if let Some(pop) = play.catch(now, feet_x, self.area, cursor, &mut self.vx, &mut self.vy) {
                        let _ = self.app.emit_to("main", "play-catch", pop);
                        let hud = play.hud(now);
                        if play.last_hud != Some(hud) && self.app.emit_to("play_hud", "play-hud", hud).is_ok() {
                            play.last_hud = Some(hud);
                        }
                    }
                    return;
                }
                self.play_drop = false;
                self.play_pout = false;
                if let Some(notice) = self.pending_play_notice.take() {
                    let _ = self.app.emit("notice", notice);
                }
                if let Some((cx, cy)) = cursor {
                    let was_grounded = matches!(self.mode, Mode::Grounded { .. });
                    let from_tuck = matches!(self.mode, Mode::Tucked);
                    self.hard_landing = false;
                    self.jumping = false;
                    self.floating = false;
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
                if let Mode::Play(play) = &mut self.mode {
                    play.button_down = false;
                    return;
                }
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
                if matches!(self.mode, Mode::Play(_)) {
                    self.cancel_play();
                }
                self.untuck();
                self.place_at_start();
            }
            Cmd::Resync => {
                self.garden_sent = None;
                self.toy_sent = None;
                self.trail_sent = None;
                if let Mode::Play(play) = &mut self.mode {
                    play.last_hud = None;
                }
                if let Some(shown) = self.trail_shown {
                    self.tell_trail(shown);
                }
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
            Cmd::PlayStart => self.start_play(),
            Cmd::PlayStop => {
                if matches!(self.mode, Mode::Play(_)) {
                    let Mode::Play(play) = std::mem::replace(&mut self.mode, Mode::Airborne) else { unreachable!() };
                    self.mode = self.finish_play(play, EndReason::Stopped);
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
                if matches!(self.mode, Mode::Play(_)) {
                    self.cancel_play();
                }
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
            Cmd::Desktop { garden, cottage, garden_side, garden_compact, hide_fullscreen, roam } => {
                let next_cottage = cottage && garden && !garden_compact;
                let layout_changed = self.garden_side != garden_side || self.garden_compact != garden_compact || self.cottage != next_cottage;
                self.roam = roam;
                self.hide_fullscreen = hide_fullscreen;
                self.garden_on = garden;
                self.garden_side = garden_side;
                self.garden_compact = garden_compact;
                self.cottage = next_cottage;
                self.garden.side = garden_side;
                self.garden.compact = garden_compact;
                self.keep_cottage_clear();
                if layout_changed {
                    let width = self.home_garden_width();
                    if self.garden.realign_to_side(width) {
                        if matches!(self.task, Some(Task::Plant { .. })) {
                            let _ = self.drop_task();
                        }
                        self.update_garden(true);
                    }
                }
                self.place_garden();
            }
            Cmd::Size(size) => self.set_pet_size(size),
            Cmd::Playful(p) => self.playful = p,
            Cmd::Slice => {
                if let (false, Mode::Grounded { .. }) = (self.exploring, &self.mode) {
                    if crate::focus::add_slices(&self.app.state::<Arc<Db>>(), -1) {
                        if let Ok(mut mood) = self.mood.lock() {
                            mood.cake();
                        }
                        self.task = None;
                        self.mode = Mode::Grounded { anim: Anim::Cake, until: Instant::now() + Duration::from_millis(3400) };
                    }
                }
            }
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
                        Anim::Spin => Mode::Grounded { anim, until: Instant::now() + Duration::from_millis(1800) },
                        _ => return,
                    };
                }
            }
        }
    }

    /// Grows the window to make room for the panel, keeping the pet's feet
    /// where they are, and holds the pet still while it is open.
    fn set_expanded(&mut self, open: bool, focus: bool) {
        if open && focus && matches!(self.mode, Mode::Play(_)) {
            let Mode::Play(play) = std::mem::replace(&mut self.mode, Mode::Airborne) else { unreachable!() };
            self.mode = self.finish_play(play, EndReason::Stopped);
        }
        #[cfg(target_os = "linux")]
        desktop::linux::take_keyboard(&self.win, open && focus);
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
        let (lw, mut lh) = window_size(self.size, self.expanded, self.tuck.is_some());
        self.below = !matches!(self.mode, Mode::Play(_)) && opens_below(self.y + self.h, lh * self.dpi, self.area);
        if self.below {
            lh += BELOW_GROW;
        }
        let (nw, nh) = (lw * self.dpi, lh * self.dpi);
        self.x += (self.w - nw) / 2.0;
        self.y += self.h - nh;
        self.w = nw;
        self.h = nh;
        if self.tuck.is_none() {
            self.x = self.x.clamp(self.area.left, (self.area.right - nw).max(self.area.left));
        }
        self.y = self.y.max(self.ceiling());
        self.size_window(&self.win, nw, nh);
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
            self.watch_cursor_screen(cursor);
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
            Mode::Play(play) => self.step_play(play, dt, cursor),
        };

        self.settle_screen();
        self.turn_window();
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
        let Some(idle) = input::idle_seconds() else { return };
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
            && cfg!(windows)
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
                self.settle_home();
                return self.tuck_in(side);
            }
            self.untuck();
            self.heading = None;
            self.crossing = None;
            // Where you let go is where it lives (on Wayland it changes screens now).
            let i = screens::at(&self.screens, self.feet_x(), self.middle_y(), self.screen);
            if i != self.screen {
                self.enter_screen(i);
            }
            self.settle_home();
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
        if self.floating {
            self.vy = self.vy.min(FLOAT_SPEED * self.scale);
        }
        self.vx *= (1.0 - 0.3 * dt).max(0.0);
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        if self.vx.abs() > 30.0 * self.scale {
            self.facing = self.vx.signum() as i8;
        }

        // Walls: Mochi's body, not its wider window, touches the screen edge.
        // Where another screen is right there, it flies on to it.
        let m = self.side_margin();
        let min_x = if self.open(-1) { f64::MIN } else { self.area.left - m };
        let max_x = if self.open(1) { f64::MAX } else { self.area.right + m - self.w };
        if self.x < min_x || self.x > max_x {
            let out = if self.x < min_x { -1.0 } else { 1.0 };
            self.fence(min_x, max_x, dt);
            // Leaping up to the next screen it keeps pushing till it's over the edge.
            if self.vx * out > 0.0 && self.crossing.is_none() {
                self.vx = -self.vx * 0.5;
            }
        }
        // Its head stops at the top of the screen, not the empty room over it.
        if self.y < self.ceiling() {
            self.y = self.ceiling();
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
        if !self.play_drop && self.vy > BOUNCE_MIN * self.scale {
            self.vy = -self.vy * 0.25;
            self.vx *= 0.5;
            return Mode::Airborne;
        }
        self.vx = 0.0;
        self.vy = 0.0;
        self.thrown = false;
        self.floating = false;
        self.play_drop = false;
        if let Some(notice) = self.pending_play_notice.take() {
            let _ = self.app.emit("notice", notice);
        }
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
        if std::mem::take(&mut self.play_pout) {
            return Mode::Grounded { anim: Anim::Pout, until: Instant::now() + Duration::from_millis(3400) };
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
                if self.crossing.is_some() { (f64::MIN, f64::MAX) } else { (self.area.left - m, self.area.right + m - self.w) }
            }
            Surface::Window { hwnd, left, top } => {
                // Ride along when the window moves; fall when it's gone.
                match platforms::rect(hwnd) {
                    Some(r) if r.top - self.body_h() >= self.area.top => {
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
        if anim == Anim::Hide {
            return self.step_hide(until, dt);
        }
        if matches!(anim, Anim::Zoomies | Anim::Roll) {
            if self.expanded || self.bar || self.calm {
                return Mode::Grounded { anim: Anim::Idle, until: Instant::now() + Duration::from_secs(3) };
            }
            let speed = if anim == Anim::Roll { ROLL_SPEED } else { ZOOM_SPEED };
            self.x += self.facing as f64 * speed * self.scale * dt;
            if self.fence(min_x, max_x, dt) {
                let side = if self.x <= min_x { -1 } else { 1 };
                match (self.facing == side).then(|| self.cross(side)).flatten() {
                    Some(Some(leap)) => return leap,
                    Some(None) => {}
                    None => self.facing = -side,
                }
            } else if anim == Anim::Zoomies && rand::rng().random_bool((dt * 0.5).clamp(0.0, 1.0)) {
                self.facing = -self.facing;
            }
        }
        if anim == Anim::Walk {
            let energy = self.mood.lock().map(|m| m.energy).unwrap_or(70.0) / 100.0;
            let speed = WALK_SPEED * (0.7 + 0.5 * energy);
            self.x += self.facing as f64 * speed * self.scale * dt;
            if self.fence(min_x, max_x, dt) {
                let side: i8 = if self.x <= min_x { -1 } else { 1 };
                let mut rng = rand::rng();
                // Another screen next door: over it goes, or it turns back.
                if self.facing == side && (self.heading.is_some() || rng.random_bool(0.5)) {
                    match self.cross(side) {
                        Some(Some(leap)) => return leap,
                        Some(None) => return Mode::Grounded { anim, until: until.max(Instant::now() + Duration::from_secs(5)) },
                        None => self.heading = None,
                    }
                }
                let wall = self.outer(side);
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
                    Surface::Floor if wall && energy > 0.3 && rng.random_bool(0.3) => {
                        let height = self.area.bottom - self.area.top - self.body_h();
                        let target = self.ground() - height * rng.random_range(0.25..0.95);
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
        let free = !(self.expanded || self.bar || self.calm) && self.surface == Surface::Floor && self.at_home();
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
        // Puffed out after the zoomies; a good stretch after a nap.
        if previous == Anim::Zoomies {
            return Mode::Grounded { anim: Anim::Sit, until: Instant::now() + Duration::from_secs(5) };
        }
        let mut rng = rand::rng();
        let busy = self.expanded || self.bar || self.calm;
        if previous == Anim::Sleep && !busy && rng.random_bool(0.6) {
            return Mode::Grounded { anim: Anim::Stretch, until: Instant::now() + Duration::from_millis(2800) };
        }
        if !busy && !is_night() && !Anim::is_trick(previous) && rng.random_bool(self.playful.chance()) {
            return self.show_off();
        }
        if !busy && previous != Anim::Walk && rng.random_bool(self.playful.chance() * 1.5) {
            if let Some(walk) = self.go_see_cursor() {
                return walk;
            }
        }
        // Still on the edge between two screens: all the way over first.
        if self.crossing.is_some() && !busy && self.surface == Surface::Floor {
            return Mode::Grounded { anim: Anim::Walk, until: Instant::now() + Duration::from_secs(2) };
        }
        if !busy && self.surface == Surface::Floor && previous != Anim::Sleep && rng.random_bool(0.3) {
            if let Some(to) = self.wants_screen() {
                return self.go_to_screen(to);
            }
        }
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

    /// Does one of its tricks.
    fn show_off(&mut self) -> Mode {
        let (energy, happiness) = self.mood.lock().map(|m| (m.energy / 100.0, m.happiness)).unwrap_or((0.7, 65.0));
        let nearest = if self.feet_x() < (self.area.left + self.area.right) / 2.0 { -1 } else { 1 };
        let outer = self.outer(nearest);
        let all = tricks(energy, happiness, self.surface == Surface::Floor, outer);
        let mut roll = rand::rng().random_range(0.0..all.iter().map(|t| t.1).sum());
        for (anim, keen, ms) in all {
            if roll < keen {
                if anim == Anim::Hide {
                    self.facing = nearest;
                }
                return Mode::Grounded { anim, until: Instant::now() + Duration::from_millis(ms) };
            }
            roll -= keen;
        }
        Mode::Grounded { anim: Anim::Stretch, until: Instant::now() + Duration::from_millis(2800) }
    }

    /// Hide and seek: scurries to the screen's edge and peeks in from behind
    /// it. Point at it and you've found it; else it gives up after a while.
    fn step_hide(&mut self, until: Instant, dt: f64) -> Mode {
        let s = self.scale;
        // `facing` is the way it runs, then flips to look back at you.
        let left = self.feet_x() < (self.area.left + self.area.right) / 2.0;
        let side = if left { -1.0 } else { 1.0 };
        let (edge, show) = (if left { self.area.left } else { self.area.right }, 18.0 * s);
        let target = edge - side * show - self.w / 2.0;
        let gap = target - self.x;
        let there = gap.abs() < 2.0 * s;
        let step = RUN_SPEED * s * dt;
        self.x += gap.clamp(-step, step);
        self.facing = if there { -side as i8 } else { side as i8 };
        let found = there && self.hovering == Some(true);
        if !(found || self.expanded || self.calm || Instant::now() >= until) {
            return Mode::Grounded { anim: Anim::Hide, until };
        }
        if found {
            if let Ok(mut mood) = self.mood.lock() {
                mood.cheer(8.0);
            }
        }
        // Hops back in.
        self.vx = -side * 260.0 * s;
        self.vy = -420.0 * s;
        self.jumping = true;
        Mode::Airborne
    }

    /// Curious: the cursor is resting low down not far off, so it waddles over.
    fn go_see_cursor(&mut self) -> Option<Mode> {
        let (cx, cy) = self.cursor()?;
        let s = self.scale;
        let (dx, dy) = (cx - self.feet_x(), (self.y + self.h) - cy);
        let news = self.looked_at.is_none_or(|(x, y)| (cx - x).hypot(cy - y) > 80.0 * s);
        if !news || !(110.0 * s..700.0 * s).contains(&dx.abs()) || !(-20.0 * s..220.0 * s).contains(&dy) {
            return None;
        }
        self.looked_at = Some((cx, cy));
        self.facing = dx.signum() as i8;
        let secs = ((dx.abs() / s - 80.0) / WALK_SPEED).clamp(1.0, 8.0);
        Some(Mode::Grounded { anim: Anim::Walk, until: Instant::now() + Duration::from_secs_f64(secs) })
    }

    fn dance(&self) -> Mode {
        let secs = rand::rng().random_range(6.0..12.0);
        Mode::Grounded { anim: Anim::Dance, until: Instant::now() + Duration::from_secs_f64(secs) }
    }

    /// The room the toy has: the screen it's on, without a wall where it can
    /// roll on to the next one.
    fn toy_bounds(&self, toy: &Toy) -> Bounds {
        let on = screens::at(&self.screens, toy.x, toy.y, self.screen);
        let Some(a) = self.screens.get(on).map(|s| s.work) else {
            return Bounds { left: self.area.left, top: self.area.top, right: self.area.right, bottom: self.area.bottom };
        };
        let open = |side: i8| {
            screens::beside(&self.screens, on, side, toy.y)
                .is_some_and(|i| !self.is_filled(i) && toy.bottom(self.scale) <= self.screens[i].work.bottom + STEP * self.scale)
        };
        Bounds {
            left: if open(-1) { f64::MIN } else { a.left },
            top: a.top,
            right: if open(1) { f64::MAX } else { a.right },
            bottom: a.bottom,
        }
    }

    /// Tosses the toy out from just above Mochi's head.
    fn bring_toy(&mut self, kind: ToyKind) {
        let s = self.scale;
        let x = (self.feet_x() + self.facing as f64 * 60.0 * s).clamp(self.area.left + 30.0 * s, self.area.right - 30.0 * s);
        let y = (self.y + self.h - 130.0 * s).max(self.area.top + 30.0 * s);
        self.toy = Some(Toy::new(kind, x, y, self.facing as f64 * 220.0 * s, -350.0 * s));
        if self.toy_win.is_none() {
            self.toy_win = desktop::overlay(&self.app, "toy", "Mochi's toy", (toy::TOY_WINDOW, toy::TOY_WINDOW), desktop::Layer::Toy);
            self.toy_ignoring = None;
            self.size_toy_window();
        }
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
        if let Some(w) = self.toy_win.take() {
            let _ = w.destroy();
        }
        if let Mode::Grounded { anim: Anim::Chase | Anim::Kick, .. } = self.mode {
            self.mode = Mode::Grounded { anim: Anim::Idle, until: Instant::now() + Duration::from_secs(2) };
        }
    }

    /// Runs the toy's physics and keeps its window in step.
    fn step_toy(&mut self, dt: f64, cursor: Option<(f64, f64)>) {
        let Some(mut toy) = self.toy.take() else { return };
        let (scale, area) = (self.scale, self.toy_bounds(&toy));
        let held = input::left_button_down();
        toy.step(dt, scale, area, &self.platforms, cursor, held);
        self.show_toy(&toy, scale, cursor);
        self.toy = Some(toy);
    }

    /// Puts the toy's window where the toy is.
    fn show_toy(&mut self, toy: &Toy, scale: f64, cursor: Option<(f64, f64)>) {
        let Some(win) = self.toy_win.clone() else { return };
        let pos = ((toy.x - self.toy_size.0 / 2.0).round() as i32, (toy.y - self.toy_size.1 / 2.0).round() as i32);
        if self.toy_last_pos != Some(pos) && self.move_window(&win, pos.0 as f64, pos.1 as f64, self.toy_size.1, screens::at(&self.screens, toy.x, toy.y, self.screen)) {
            self.toy_last_pos = Some(pos);
        }
        let over = cursor.is_some_and(|(cx, cy)| toy.contains(cx, cy, scale)) || toy.dragging();
        // On Linux the toy always takes the pointer: nothing says when it's near.
        if !cfg!(target_os = "linux") && self.toy_ignoring != Some(!over) && win.set_ignore_cursor_events(!over).is_ok() {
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
        // On the next screen: after it, over the edge.
        if screens::at(&self.screens, toy.x, toy.y, self.screen) != self.screen {
            return Some(Mode::Grounded { anim: Anim::Chase, until: now + Duration::from_secs(12) });
        }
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
        let on_floor = self.surface == Surface::Floor && self.at_home();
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
        if !self.garden_on || !self.at_home() || self.expanded || self.bar || self.calm || self.surface != Surface::Floor || !rand::rng().random_bool(0.35) {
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
            Some(Task::Nap) => self.cottage.then(|| self.nap_by_cottage_x()),
            None => None,
        };
        let Some(target) = target.filter(|_| Instant::now() < until && self.surface == Surface::Floor && self.at_home()) else {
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
                    self.facing = match self.garden_side {
                        GardenSide::Left => 1,
                        GardenSide::Right => -1,
                    };
                    let secs = rand::rng().random_range(40.0..120.0);
                    Mode::Grounded { anim: Anim::Sleep, until: Instant::now() + Duration::from_secs_f64(secs) }
                }
                None => self.next_action(anim),
            };
        }
        self.facing = if dx > 0.0 { 1 } else { -1 };
        let step = WALK_SPEED * 1.6 * self.scale * dt;
        self.x += self.facing as f64 * step.min(dx.abs());
        self.fence(min_x, max_x, dt);
        Mode::Grounded { anim, until }
    }

    /// Runs toward the toy and kicks it when close.
    fn step_chase(&mut self, until: Instant, min_x: f64, max_x: f64, dt: f64) -> Mode {
        let Some(mut toy) = self.toy.take() else { return self.next_action(Anim::Chase) };
        let mode = self.chase(&mut toy, until, min_x, max_x, dt);
        if mode.is_none() && toy.kind == ToyKind::Strawberry && self.caught(&toy) {
            // Food isn't kicked: pick it up, then eat it or plant it.
            self.put_toy_away();
            return self.eat_or_plant();
        }
        self.toy = Some(toy);
        mode.unwrap_or_else(|| self.next_action(Anim::Chase))
    }

    /// Close enough to the toy to kick it.
    fn caught(&self, toy: &Toy) -> bool {
        let s = self.scale;
        let level = (toy.bottom(s) - (self.y + self.h)).abs() < 30.0 * s;
        level && (toy.x - self.feet_x()).abs() < (BODY_W / 2.0 + toy::TOY_R) * s * 0.85
    }

    /// One step of the chase; None when it's over.
    fn chase(&mut self, toy: &mut Toy, until: Instant, min_x: f64, max_x: f64, dt: f64) -> Option<Mode> {
        let s = self.scale;
        let feet = self.y + self.h;
        let fx = self.feet_x();
        if toy.dragging() || !toy.grounded && toy.vy.abs() > 50.0 * s || Instant::now() >= until {
            return None;
        }
        let dx = toy.x - fx;
        if self.caught(toy) {
            if toy.kind == ToyKind::Strawberry {
                return None;
            }
            let mut rng = rand::rng();
            let dir = if dx.abs() < 2.0 { self.facing as f64 } else { dx.signum() };
            toy.kick(dir * rng.random_range(450.0..950.0) * s, -rng.random_range(250.0..700.0) * s);
            self.facing = dir as i8;
            if let Ok(mut mood) = self.mood.lock() {
                mood.cheer(1.0);
            }
            return Some(Mode::Grounded { anim: Anim::Kick, until: Instant::now() + Duration::from_millis(550) });
        }
        self.facing = if dx >= 0.0 { 1 } else { -1 };
        self.x += self.facing as f64 * RUN_SPEED * s * dt;
        if self.fence(min_x, max_x, dt) {
            // At a window's edge with the toy below: hop down after it.
            if let Surface::Window { .. } = self.surface {
                if toy.bottom(s) > feet + 20.0 * s {
                    self.vx = self.facing as f64 * RUN_SPEED * 1.5 * s;
                    self.vy = -300.0 * s;
                    self.jumping = true;
                    self.surface = Surface::Floor;
                    return Some(Mode::Airborne);
                }
            }
            // It rolled onto the next screen.
            if screens::at(&self.screens, toy.x, toy.y, self.screen) != self.screen {
                match self.cross(self.facing) {
                    Some(Some(leap)) => return Some(leap),
                    Some(None) => return Some(Mode::Grounded { anim: Anim::Chase, until }),
                    None => {}
                }
            }
            return Some(Mode::Grounded { anim: Anim::Idle, until: Instant::now() + Duration::from_millis(800) });
        }
        Some(Mode::Grounded { anim: Anim::Chase, until })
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
        if self.y <= target || self.y <= self.ceiling() {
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
        let play_hover = match &self.mode {
            Mode::Play(p) => Some((p.wall(), p.frenzy)),
            _ => None,
        };
        let in_play = play_hover.is_some();
        let hovering = cursor.is_some_and(|(cx, cy)| {
            if let Some((wall, frenzy)) = play_hover {
                let expand = if frenzy { 1.45 } else { 1.35 };
                return Play::hits_body(cx, cy, self.x, self.y, self.w, self.h, BODY_W, BODY_H, self.scale, expand, wall);
            }
            let lx = (cx - self.x) / self.dpi;
            let ly = (cy - self.window_top()) / self.dpi;
            self.regions
                .lock()
                .map(|r| r.iter().any(|r| lx >= r.x && lx <= r.x + r.w && ly >= r.y && ly <= r.y + r.h))
                .unwrap_or(false)
        });
        self.watch_petting(hovering, cursor);
        // Never show the hover bar while playing Catch me!.
        let report_hover = hovering && !in_play;
        if self.hovering != Some(report_hover) && self.app.emit("pet-hover", report_hover).is_ok() {
            self.hovering = Some(report_hover);
        }
        let squishing = matches!(self.mode, Mode::Play(ref p) if p.is_squishing());
        let ignore = !(hovering || squishing || matches!(self.mode, Mode::Dragging(_)));
        // On Linux the window's input region does this (see desktop.rs).
        if !cfg!(target_os = "linux") && self.ignoring != Some(ignore) && self.win.set_ignore_cursor_events(ignore).is_ok() {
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
        let pos = (self.x.round() as i32, self.window_top().round() as i32);
        if self.last_pos != Some(pos) && self.move_window(&self.win, pos.0 as f64, pos.1 as f64, self.h, self.screen) {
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
            Mode::Airborne if self.floating => Anim::Float,
            Mode::Airborne if self.jumping => Anim::Jump,
            Mode::Airborne => Anim::Fall,
            Mode::Dragging(Drag { pick: Pick::Reading(_), .. }) => Anim::Peek,
            Mode::Dragging(Drag { pick: Pick::Holding(..), .. }) => Anim::HoldWord,
            Mode::Dragging(_) => Anim::Drag,
            Mode::Climbing { hang_until: None, .. } => Anim::Climb,
            Mode::Climbing { .. } => Anim::Hang,
            Mode::Play(p) => match p.phase {
                PlayPhase::Squish { .. } => Anim::PlaySquish,
                _ if p.is_frenzy_slow(Instant::now()) => Anim::PlayFrenzySlow,
                _ if p.frenzy => Anim::PlayFrenzy,
                PlayPhase::Hop { launch_until: Some(_), .. } => Anim::PlayLaunch,
                PlayPhase::Hop { launch_until: None, .. } => Anim::PlayBounce,
                PlayPhase::Float { .. } => Anim::PlayFloat,
                PlayPhase::Roll { .. } => Anim::PlayRoll,
                PlayPhase::Rest { .. } => Anim::PlayCharge,
                PlayPhase::WallLand { .. } => Anim::PlayWallLand,
                PlayPhase::WallRun { .. } => Anim::PlayWallRun,
            },
        };
        let (squish, wall) = match &self.mode {
            Mode::Play(p) => (p.squish_pct(), p.wall()),
            _ => (0, PlayWall::Floor),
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
        let state = PetState { anim, facing: self.facing, feel, tired, held, item, edge: self.edge, below: self.below, squish, wall };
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
        // On Windows it's only hidden, so once is enough.
        if !self.exploring && self.trail_win.is_some() && (!cfg!(windows) || self.trail_shown != Some(false)) {
            Self::close_scenery(&mut self.trail_win);
            self.trail_shown = None;
            self.trail_geometry = None;
            self.trail_sent = None;
        }
        let show = self.exploring
            && self.live
            && self.surface == Surface::Floor
            && matches!(self.mode, Mode::Grounded { .. })
            && matches!(anim, Anim::Trek | Anim::LookAround | Anim::Happy);
        if show && self.trail_win.is_none() {
            self.trail_win = desktop::overlay(&self.app, "trail", "Mochi's trail", TRAIL_SIZE, desktop::Layer::Scenery);
            self.stack_windows();
        }
        let Some(win) = &self.trail_win else { return };
        if show {
            let (w, h) = ((TRAIL_SIZE.0 * self.scale).round(), (TRAIL_SIZE.1 * self.scale).round());
            let max_left = (self.area.right - w).max(self.area.left);
            let left = (self.feet_x() - w / 2.0).clamp(self.area.left, max_left);
            let geo = (left as i32, (self.area.bottom - h) as i32, w as u32, h as u32);
            if self.trail_geometry != Some(geo) {
                self.size_window(win, geo.2 as f64, geo.3 as f64);
                self.move_window(win, geo.0 as f64, geo.1 as f64, geo.3 as f64, self.screen);
                pass_clicks(win);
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
            self.tell_trail(show);
        }
    }

    /// Tells the scenery whether it's on screen: a hidden webview isn't told
    /// by the system, and would keep animating.
    fn tell_trail(&self, shown: bool) {
        let _ = self.app.emit_to("trail", "trail-shown", shown);
    }

    // ---- "Catch me!" play mode ----

    /// Starts (or restarts) an endless Catch me! round on the current screen.
    fn start_play(&mut self) {
        if self.exploring || self.tuck.is_some() || self.stepped_aside {
            return;
        }
        self.put_toy_away();
        let _ = self.drop_task();
        self.crossing = None;
        self.heading = None;
        self.hard_landing = false;
        self.thrown = false;
        self.jumping = false;
        self.floating = false;
        self.play_drop = false;
        self.play_pout = false;
        self.pending_play_notice = None;
        self.surface = Surface::Floor;
        let best = play::load_stats(&self.app.state::<Arc<Db>>()).best;
        let now = Instant::now();
        let mut play = Play::start(now, best, input::left_button_down());
        let needs_resize = self.expanded || self.below;
        self.expanded = false;
        self.bar = false;
        self.place_play_hud();
        self.emit_play_hud(&mut play, now);
        self.mode = Mode::Play(play);
        if needs_resize {
            self.resize();
        }
        let m = self.side_margin();
        let min_x = self.area.left - m;
        let max_x = (self.area.right + m - self.w).max(min_x);
        self.x = self.x.clamp(min_x, max_x);
        self.y = self.y.clamp(self.ceiling(), self.ground().max(self.ceiling()));
        self.vx = 0.0;
        self.vy = 0.0;
    }

    fn close_play_hud(&mut self) {
        if let Some(w) = self.play_win.take() {
            #[cfg(target_os = "linux")]
            desktop::linux::close(w);
            #[cfg(not(target_os = "linux"))]
            let _ = w.destroy();
        }
        self.play_geometry = None;
    }

    /// Cancels an active play round without showing a summary notice.
    fn cancel_play(&mut self) {
        self.close_play_hud();
        self.play_drop = false;
        self.play_pout = false;
        self.pending_play_notice = None;
        self.vx = 0.0;
        self.vy = 0.0;
        self.mode = Mode::Airborne;
    }

    /// Whether `cursor` lies over the floating top HUD pill (so clicking its
    /// Stop button never counts as a miss).
    fn over_play_hud(&self, cursor: Option<(f64, f64)>) -> bool {
        let (Some((cx, cy)), Some((x, y, w, h))) = (cursor, self.play_geometry) else {
            return false;
        };
        let (x, y, w, h) = (x as f64, y as f64, w as f64, h as f64);
        cx >= x - 6.0 && cx <= x + w + 6.0 && cy >= y - 6.0 && cy <= y + h + 6.0
    }

    /// Runs one tick of Catch me!: hit/miss detection, hold-to-squish, big arcs, and HUD sync.
    fn step_play(&mut self, mut play: Play, dt: f64, cursor: Option<(f64, f64)>) -> Mode {
        let now = Instant::now();
        let down = input::left_button_down();
        // On Wayland a press brings its place with it, newer than `cursor`.
        let cursor = if cfg!(target_os = "linux") { self.cursor() } else { cursor };
        if down && !play.button_down && !play.is_squishing() {
            let hit = cursor.is_some_and(|(cx, cy)| {
                let expand = if play.frenzy { 1.28 } else { 1.18 };
                Play::hits_body(cx, cy, self.x, self.y, self.w, self.h, BODY_W, BODY_H, self.scale, expand, play.wall())
            });
            if hit {
                if let Some(pop) = play.catch(now, self.feet_x(), self.area, cursor, &mut self.vx, &mut self.vy) {
                    let _ = self.app.emit_to("main", "play-catch", pop);
                }
            } else if !self.over_play_hud(cursor) && now >= play.grace_until {
                if play.register_miss(now) {
                    return self.finish_play(play, EndReason::Missed);
                }
            }
        }
        play.button_down = down;

        let ctx = StepCtx {
            dt,
            now,
            scale: self.scale,
            area: self.area,
            w: self.w,
            h: self.h,
            body_h: BODY_H,
            side_margin: self.side_margin(),
            platforms: &self.platforms,
            cursor,
            left_down: down,
        };
        play.step(&ctx, &mut self.x, &mut self.y, &mut self.vx, &mut self.vy, &mut self.facing);
        self.place_play_hud();
        self.emit_play_hud(&mut play, now);
        Mode::Play(play)
    }

    /// Closes the HUD, records stats & mood, drops Mochi straight to the ground,
    /// and shows the summary card once it lands.
    fn finish_play(&mut self, play: Play, reason: EndReason) -> Mode {
        self.close_play_hud();

        let show_summary = reason == EndReason::Missed || play.score > 0 || play.frenzy;
        let notice = if show_summary {
            let (stats, new_best) = play::save_round(&self.app.state::<Arc<Db>>(), play.score);
            if let Ok(mut mood) = self.mood.lock() {
                mood.played(play.score);
            }
            let chinese = self.app.state::<crate::settings::SettingsStore>().get().language == crate::settings::Language::Zh;
            let summary = RoundSummary {
                score: play.score,
                max_combo: play.max_combo,
                air_catches: play.air_catches,
                best: stats.best,
                new_best,
                reason,
                frenzy: play.frenzy,
            };
            let (icon, text) = play::summary_text(summary, chinese);
            let (again_label, rest_label) = if play.frenzy {
                if chinese { ("再陪它玩", "哄哄它") } else { ("Play again", "Sorry, Mochi!") }
            } else {
                ("Play again", "Let it rest")
            };
            Some(
                Notice::new("play-result", icon, text)
                    .button("play:start", again_label)
                    .button("dismiss", rest_label),
            )
        } else {
            None
        };

        self.vx *= 0.15;
        self.vy = self.vy.max(220.0 * self.scale);
        let pout = play.frenzy;
        let dizzy = !pout && play.score >= 5;
        if self.y < self.ground() - 4.0 {
            self.thrown = false;
            self.hard_landing = dizzy;
            self.play_pout = pout;
            self.play_drop = true;
            self.pending_play_notice = notice;
            Mode::Airborne
        } else {
            self.vx = 0.0;
            self.vy = 0.0;
            self.play_drop = false;
            self.play_pout = false;
            self.pending_play_notice = None;
            if let Some(n) = notice {
                let _ = self.app.emit("notice", n);
            }
            Mode::Grounded {
                anim: if pout { Anim::Pout } else if dizzy { Anim::Dizzy } else { Anim::Sit },
                until: Instant::now() + Duration::from_millis(if pout { 3400 } else if dizzy { 2200 } else { 1400 }),
            }
        }
    }

    /// Creates and positions the floating score/timer HUD at the top-centre of
    /// the screen Mochi is bouncing on. Wayland doesn't say when you click
    /// another app's window, so there the HUD's window covers the screen, clear
    /// but for the pill, and the misses land on it (see PlayHud.css).
    fn place_play_hud(&mut self) {
        if self.play_win.is_none() {
            self.play_win = desktop::overlay(&self.app, "play_hud", "Boing!", play::HUD_SIZE, desktop::Layer::Toy);
            self.play_geometry = None;
        }
        let Some(win) = &self.play_win else { return };
        let w = (play::HUD_SIZE.0 * self.dpi).round();
        let h = (play::HUD_SIZE.1 * self.dpi).round();
        let left = (self.area.left + (self.area.right - self.area.left - w) / 2.0).round();
        let top = (self.area.top + 12.0 * self.dpi).round();
        let geo = (left as i32, top as i32, w as u32, h as u32);
        if self.play_geometry != Some(geo) {
            #[cfg(target_os = "linux")]
            let covers = desktop::linux::kind() != desktop::linux::Kind::X11;
            #[cfg(not(target_os = "linux"))]
            let covers = false;
            if covers {
                let a = self.area;
                self.size_window(win, a.right - a.left, a.bottom - a.top);
                self.move_window(win, a.left, a.top, a.bottom - a.top, self.screen);
            } else {
                self.size_window(win, w, h);
                self.move_window(win, left, top, h, self.screen);
            }
            let _ = win.show();
            self.play_geometry = Some(geo);
        }
    }

    /// Sends the score/timer/streak to the floating HUD when anything changes.
    fn emit_play_hud(&self, play: &mut Play, now: Instant) {
        let hud = play.hud(now);
        if play.last_hud != Some(hud) && self.app.emit_to("play_hud", "play-hud", hud).is_ok() {
            play.last_hud = Some(hud);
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
    fn near_the_top_things_open_below_mochi() {
        let screen = Area { left: 0.0, top: 38.0, right: 1512.0, bottom: 900.0 };
        // Head at the menu bar: no room for the tray above.
        assert!(opens_below(38.0 + BODY_H, PET_SIZE.1, screen));
        // Room for the tray, but not for the chat.
        assert!(!opens_below(300.0, PET_SIZE.1, screen));
        assert!(opens_below(300.0, CHAT_SIZE.1, screen));
        // On the floor, always above, even on a screen too short for the chat.
        assert!(!opens_below(900.0, CHAT_SIZE.1, screen));
        assert!(!opens_below(360.0, CHAT_SIZE.1, Area { bottom: 360.0, ..screen }));
    }

    #[test]
    fn the_window_fits_mochi_at_every_size() {
        assert_eq!(window_size(1.0, false, false), PET_SIZE);
        assert_eq!(window_size(1.0, true, false), CHAT_SIZE);
        for size in [0.7, 0.8, 1.0, 1.25, 1.5] {
            let (w, h) = window_size(size, false, false);
            // Room for the hover bar, for Mochi, and for a hat above it.
            assert!(w >= PET_SIZE.0 && w >= PET_SIZE.0 * size);
            assert!(h - BODY_H * size >= PET_SIZE.1 - BODY_H);
            // The panel above Mochi is as tall as ever, and a tucked one as wide.
            let (cw, ch) = window_size(size, true, false);
            assert!(cw >= CHAT_SIZE.0 && (ch - BODY_H * size - (CHAT_SIZE.1 - BODY_H)).abs() < 1e-9);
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
