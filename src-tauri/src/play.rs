//! "Catch me!" (Boing) play mode: Mochi bounces playfully across the desktop
//! with varied, readable rhythms — relaxed arcs, lively "hop-hop-boing!" skip
//! chains, leafy parachute floats, cheeky mid-air double-boings, mochi ball
//! rolls, stepping-stone window hops, and occasional wall/ceiling waddles.
//! Click Mochi once to score +1; hold to squish it like a plump mochi and
//! release to launch it back out. Click and miss once, and Mochi plops straight
//! down to end.

use std::f64::consts::PI;
use std::time::{Duration, Instant};

use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::platforms::Platform;
use crate::screens::Area;

/// Minimum squish beat on a quick click so Mochi always visibly compresses.
pub const MIN_SQUISH_SECS: f64 = 0.12;
/// How long holding takes to reach 100% gummy compression.
pub const FULL_SQUISH_SECS: f64 = 0.55;
/// Maximum hold before Mochi is too springy and pops loose on its own.
pub const MAX_HOLD_SECS: f64 = 1.6;
/// Elastic stretch duration right after Mochi springs out of a squish,
/// wall-kick, roll-pop, or mid-air double-boing.
pub const LAUNCH_ANIM_SECS: f64 = 0.28;
/// Initial grace window right after entering Play Mode so the menu click
/// never triggers an accidental miss.
pub const START_GRACE_SECS: f64 = 0.28;
/// Catches within this window build a streak.
pub const COMBO_WINDOW: f64 = 3.8;
/// Floaty, plush gravity so arcs hang gracefully near the apex instead of
/// ricocheting like a pinball.
pub const GRAVITY: f64 = 1080.0;
/// Seconds of ignoring Mochi in Boing mode before it loses patience and goes berserk!
pub const FRENZY_AFTER_SECS: f64 = 15.0;
/// Turbo gravity during frenzy mode for frantic full-screen pinball ricochets.
pub const FRENZY_GRAVITY: f64 = 2450.0;
/// Number of missed clicks allowed during frenzy mode before Boing ends.
pub const FRENZY_MAX_MISSES: u8 = 3;
/// Dramatic slow-motion time scale during sudden frenzy tease beats.
pub const FRENZY_SLOW_SCALE: f64 = 0.24;
/// Probability of latching onto a side wall to waddle along it on impact.
pub const WALL_RUN_CHANCE: f64 = 0.34;
/// Probability of flipping upside-down to waddle across the top edge on impact.
pub const CEILING_RUN_CHANCE: f64 = 0.52;
/// Minimum pause between wall/ceiling walks so they stay a fun surprise.
pub const WALL_RUN_COOLDOWN: f64 = 2.2;
/// Duration of the cushioned squash-and-rebound landing on a wall/ceiling before walking.
pub const WALL_LAND_SECS: f64 = 0.26;
/// Maximum time Mochi drifts under its leaf parachute before folding it away.
pub const MAX_FLOAT_SECS: f64 = 2.6;
/// Size of the floating score HUD pill (logical px).
pub const HUD_SIZE: (f64, f64) = (252.0, 56.0);
/// Clearance below the top edge for landing on window tops (logical px).
const HUD_CLEARANCE: f64 = 72.0;
/// Visual center of Mochi's body inside its `120×100` SVG viewBox (matches `.pet-orient` pivot).
const PIVOT_Y: f64 = 57.0;
/// Distance from Mochi's body pivot `(60, 57)` to its feet `(60, 97)` (logical px).
const FEET_OFFSET: f64 = 40.0;
/// Empty margin above Mochi's head inside the `120×100` SVG (head top sits at `y = 18`).
const HEAD_CLEAR: f64 = 14.0;

const STATE_KEY: &str = "catch_game";

/// Which screen boundary Mochi's feet are currently planted on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayWall {
    /// Normal upright orientation (floor or mid-air).
    #[default]
    Floor,
    /// Standing on the left screen edge (feet left, head right; +90°).
    Left,
    /// Standing on the right screen edge (feet right, head left; -90°).
    Right,
    /// Standing upside-down on the top screen edge (feet up, head down; 180°).
    Top,
}

impl PlayWall {
    /// Facing value (`-1` or `1`) so Mochi looks in its movement direction `dir`
    /// (`-1` = up/left, `+1` = down/right) after applying the wall's SVG transform.
    pub fn facing_for(self, dir: i8) -> i8 {
        match self {
            PlayWall::Floor => dir,
            // Left (+90°): +x maps to +y (down), -x maps to -y (up).
            PlayWall::Left => dir,
            // Right (-90°): +x maps to -y (up), -x maps to +y (down).
            PlayWall::Right => -dir,
            // Top (vertical flip `scaleY(-1)`): horizontal direction stays identical,
            // so attaching to or leaving the ceiling never flashes a horizontal mirror!
            PlayWall::Top => dir,
        }
    }
}

/// Saved lifetime records for Catch me!.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayStats {
    pub best: u32,
    pub total: u32,
    pub games: u32,
}

pub fn load_stats(db: &Db) -> PlayStats {
    db.get_state(STATE_KEY)
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Records a finished round and returns the updated stats plus whether this
/// round set a new personal best.
pub fn save_round(db: &Db, score: u32) -> (PlayStats, bool) {
    let mut stats = load_stats(db);
    let new_best = score > 0 && score > stats.best;
    if new_best {
        stats.best = score;
    }
    stats.total = stats.total.saturating_add(score);
    stats.games = stats.games.saturating_add(1);
    if let Ok(json) = serde_json::to_string(&stats) {
        let _ = db.set_state(STATE_KEY, &json);
    }
    (stats, new_best)
}

/// Sent to the floating HUD window whenever any displayed value changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct HudState {
    pub score: u32,
    pub best: u32,
    pub new_best: bool,
    pub combo: u32,
    /// Current energy tier: 1 (warm-up), 2 (bouncy), 3 (hyper).
    pub stage: u8,
    /// True once Mochi has been ignored long enough to go into wild frenzy mode!
    pub frenzy: bool,
    /// Remaining miss chances before frenzy mode ends (`0` when not in frenzy; `1..=3` in frenzy).
    pub frenzy_left: u8,
}

/// Sent to the pet window on every catch to trigger the floating `+1` pop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CatchPop {
    pub seq: u32,
    pub score: u32,
    pub combo: u32,
    pub mid_air: bool,
    pub wall: PlayWall,
}

/// Why a round ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    /// The player clicked and missed Mochi.
    Missed,
    /// The player clicked Stop, pressed Esc, or right-clicked Mochi.
    Stopped,
}

/// Summary returned when a round ends.
#[derive(Clone, Copy, Debug)]
pub struct RoundSummary {
    pub score: u32,
    pub max_combo: u32,
    pub air_catches: u32,
    pub best: u32,
    pub new_best: bool,
    pub reason: EndReason,
    /// True if the round ended while Mochi was still in berserk frenzy mode.
    pub frenzy: bool,
}

/// Optional mid-air surprise armed for the current `Phase::Hop`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AirTrick {
    /// Plain parabolic arc.
    #[default]
    None,
    /// Pops a playful mid-air second bounce once descending past the apex.
    DoubleBoing,
    /// Blooms the leaf parachute past the apex and drifts down lazily.
    LeafFloat,
}

/// High-level movement pattern tracked so Mochi varies its moves naturally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BounceStyle {
    Arc,
    Skip,
    LoftFloat,
    DoubleBoing,
    WindowHop,
    Roll,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Airborne parabolic arc, optionally carrying a mid-air trick.
    /// `launch_until` drives the brief elastic rebound stretch right after a
    /// squish, wall-kick, roll-pop, or mid-air double-boing.
    Hop { launch_until: Option<Instant>, trick: AirTrick },
    /// Drifting gently downward under a big leaf parachute with a playful sway.
    Float {
        started: Instant,
        until: Instant,
        /// Steady base horizontal drift (physical px/s).
        drift_vx: f64,
        /// Sinusoidal sway amplitude (physical px/s).
        sway_amp: f64,
        /// Sway angular speed (rad/s).
        sway_omega: f64,
        /// Initial sway phase so horizontal motion continues smoothly.
        phase0: f64,
        /// Target downward float speed (physical px/s).
        fall_speed: f64,
    },
    /// Rolling across the floor or a wide window top like a plump mochi ball
    /// before popping straight up into a fresh hop.
    Roll {
        dir: i8,
        speed: f64,
        until: Instant,
        on_window: bool,
        min_x: f64,
        max_x: f64,
    },
    /// Briefly squashed on a surface, charging the next leap.
    Rest { until: Instant, next_dir: i8 },
    /// Cushioned squash-and-rebound touchdown flush on a wall/ceiling before walking.
    WallLand {
        wall: PlayWall,
        dir: i8,
        /// Tangential glide speed that smoothly eases down into walking speed.
        slide: f64,
        started: Instant,
    },
    /// Running sideways along the left/right screen edge or upside-down along
    /// the ceiling, before kicking or floating back into the open desktop!
    WallRun {
        wall: PlayWall,
        /// Movement direction along the wall: `-1` (up/left) or `+1` (down/right).
        dir: i8,
        speed: f64,
        until: Instant,
    },
    /// Caught & being compressed like a plump mochi while the mouse is held!
    Squish {
        started: Instant,
        wall: PlayWall,
        launch_dir: i8,
        /// Cursor position at grab time (physical px), for optional slingshot aim.
        anchor: Option<(f64, f64)>,
        /// Current compression amount, `0.0..=1.0`.
        charge: f64,
    },
}

/// Everything the pet loop needs for an active Catch me! round.
pub struct Play {
    pub grace_until: Instant,
    /// Earliest time another wall/ceiling run may trigger.
    pub wall_cooldown_until: Instant,
    pub score: u32,
    pub best_before: u32,
    pub combo: u32,
    pub max_combo: u32,
    pub air_catches: u32,
    pub last_catch: Option<Instant>,
    pub phase: Phase,
    /// Tracks mouse-button state so holding the button compresses Mochi rather
    /// than double-catching or firing a false miss.
    pub button_down: bool,
    pub last_hud: Option<HudState>,
    /// Catch counter used as a monotonic key for `+1` animations.
    pub seq: u32,
    /// Remaining short hops in a lively "hop-hop-boing!" skip chain.
    pub skip_left: u8,
    /// Most recent movement style, used to avoid repeating the same move back-to-back.
    pub last_style: Option<BounceStyle>,
    /// Last time the player interacted with Mochi (start or catch/release).
    pub idle_since: Instant,
    /// Berserk pinball mode triggered if left untouched for `FRENZY_AFTER_SECS`.
    pub frenzy: bool,
    /// Missed clicks accumulated while in frenzy mode (ends on the 3rd miss).
    pub frenzy_misses: u8,
    /// While `Some(t)` with `now < t`, frenzy drops into sudden slow-motion to tease the player!
    pub frenzy_slow_until: Option<Instant>,
    /// Earliest time the next sudden frenzy slow-motion beat may trigger.
    pub next_frenzy_slow: Option<Instant>,
}

/// Inputs describing Mochi's current body & screen geometry (all physical px).
pub struct StepCtx<'a> {
    pub dt: f64,
    pub now: Instant,
    pub scale: f64,
    pub area: Area,
    pub w: f64,
    pub h: f64,
    pub body_h: f64,
    pub side_margin: f64,
    pub platforms: &'a [Platform],
    pub cursor: Option<(f64, f64)>,
    pub left_down: bool,
}

impl Play {
    pub fn start(now: Instant, best_before: u32, button_down: bool) -> Self {
        Play {
            grace_until: now + Duration::from_secs_f64(START_GRACE_SECS),
            wall_cooldown_until: now + Duration::from_millis(700),
            score: 0,
            best_before,
            combo: 0,
            max_combo: 0,
            air_catches: 0,
            last_catch: None,
            phase: Phase::Rest {
                until: now + Duration::from_millis(240),
                next_dir: if rand::rng().random_bool(0.5) { 1 } else { -1 },
            },
            button_down,
            last_hud: None,
            seq: 0,
            skip_left: 0,
            last_style: None,
            idle_since: now,
            frenzy: false,
            frenzy_misses: 0,
            frenzy_slow_until: None,
            next_frenzy_slow: None,
        }
    }

    pub fn is_squishing(&self) -> bool {
        matches!(self.phase, Phase::Squish { .. })
    }

    /// True during the brief dramatic slow-motion tease inside frenzy mode.
    pub fn is_frenzy_slow(&self, now: Instant) -> bool {
        self.frenzy && self.frenzy_slow_until.is_some_and(|t| now < t)
    }

    /// Records a missed click outside Mochi's body.
    /// Returns `true` if the round should end, or `false` if frenzy mode absorbs the miss.
    pub fn register_miss(&mut self, now: Instant) -> bool {
        if !self.frenzy {
            return true;
        }
        self.frenzy_misses = self.frenzy_misses.saturating_add(1);
        if self.frenzy_misses >= FRENZY_MAX_MISSES {
            return true;
        }
        // Missed during slow-mo? Snap straight back to full manic speed!
        if self.frenzy_slow_until.take().is_some() {
            self.next_frenzy_slow = Some(now + Duration::from_secs_f64(1.8));
        }
        false
    }

    /// Which wall Mochi is currently oriented against (`Floor` when upright).
    pub fn wall(&self) -> PlayWall {
        match self.phase {
            Phase::WallLand { wall, .. } | Phase::WallRun { wall, .. } | Phase::Squish { wall, .. } => wall,
            _ => PlayWall::Floor,
        }
    }

    /// Compression percentage `0..=100` sent to the webview for gummy deformation.
    pub fn squish_pct(&self) -> u8 {
        match self.phase {
            Phase::Squish { charge, .. } => (charge.clamp(0.0, 1.0) * 100.0).round() as u8,
            _ => 0,
        }
    }

    /// Difficulty tier rises smoothly as you catch Mochi more times.
    pub fn stage(&self) -> u8 {
        match self.score {
            0..=4 => 1,
            5..=11 => 2,
            _ => 3,
        }
    }

    /// Gentle horizontal pace multiplier across stages — livelier, never manic.
    fn pace(&self) -> f64 {
        match self.stage() {
            1 => 1.0,
            2 => 1.12,
            _ => 1.24,
        }
    }

    /// Active streak (drops back to 0 once COMBO_WINDOW passes without a catch).
    pub fn active_combo(&self, now: Instant) -> u32 {
        match self.last_catch {
            Some(t) if now.duration_since(t).as_secs_f64() <= COMBO_WINDOW => self.combo,
            _ => 0,
        }
    }

    pub fn hud(&self, now: Instant) -> HudState {
        HudState {
            score: self.score,
            best: self.best_before.max(self.score),
            new_best: self.score > 0 && self.score > self.best_before,
            combo: self.active_combo(now),
            stage: self.stage(),
            frenzy: self.frenzy,
            frenzy_left: if self.frenzy { FRENZY_MAX_MISSES.saturating_sub(self.frenzy_misses) } else { 0 },
        }
    }

    /// Whether a cursor point hits Mochi's body with an expansion multiplier
    /// (`1.18` for generous catches, `1.35` to pre-enable click capture).
    /// Accounts for 90° rotation when standing on the left or right wall.
    pub fn hits_body(
        cx: f64,
        cy: f64,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        body_w: f64,
        body_h: f64,
        scale: f64,
        expand: f64,
        wall: PlayWall,
    ) -> bool {
        let bx = x + w / 2.0;
        let by = y + h - body_h * 0.43 * scale;
        let (eff_w, eff_h) = match wall {
            PlayWall::Left | PlayWall::Right => (body_h, body_w),
            PlayWall::Floor | PlayWall::Top => (body_w, body_h),
        };
        let rx = (eff_w * 0.5 * expand * scale).max(1.0);
        let ry = (eff_h * 0.5 * expand * scale).max(1.0);
        let dx = (cx - bx) / rx;
        let dy = (cy - by) / ry;
        dx * dx + dy * dy <= 1.0
    }

    /// Registers a single catch and starts compressing Mochi like a plump mochi.
    /// Preserves wall/ceiling orientation if caught mid-wall-run!
    pub fn catch(
        &mut self,
        now: Instant,
        feet_x: f64,
        area: Area,
        cursor: Option<(f64, f64)>,
        vx: &mut f64,
        vy: &mut f64,
    ) -> Option<CatchPop> {
        if self.is_squishing() {
            return None;
        }
        let wall = self.wall();
        let mid_air = matches!(self.phase, Phase::Hop { .. } | Phase::Float { .. });
        self.score += 1;
        self.seq += 1;
        if mid_air {
            self.air_catches += 1;
        }
        if self.last_catch.is_some_and(|t| now.duration_since(t).as_secs_f64() <= COMBO_WINDOW) {
            self.combo += 1;
        } else {
            self.combo = 1;
        }
        self.max_combo = self.max_combo.max(self.combo);
        self.last_catch = Some(now);
        self.button_down = true;
        self.skip_left = 0;
        self.idle_since = now;
        self.frenzy = false;
        self.frenzy_misses = 0;
        self.frenzy_slow_until = None;
        self.next_frenzy_slow = None;

        *vx = 0.0;
        *vy = 0.0;
        let launch_dir = match wall {
            PlayWall::Left => 1,
            PlayWall::Right => -1,
            PlayWall::Floor | PlayWall::Top => pick_dir(feet_x, area, &mut rand::rng()),
        };
        self.phase = Phase::Squish {
            started: now,
            wall,
            launch_dir,
            anchor: cursor,
            charge: 0.18,
        };
        Some(CatchPop {
            seq: self.seq,
            score: self.score,
            combo: self.combo,
            mid_air,
            wall,
        })
    }

    /// Advances one physics frame, mutating Mochi's position, velocity and facing.
    pub fn step(
        &mut self,
        ctx: &StepCtx<'_>,
        x: &mut f64,
        y: &mut f64,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let min_x = ctx.area.left - ctx.side_margin;
        let max_x = (ctx.area.right + ctx.side_margin - ctx.w).max(min_x);
        let ceiling = play_ceiling(ctx);
        let ground = (ctx.area.bottom - ctx.h).max(ceiling);
        let area_w = (ctx.area.right - ctx.area.left).max(400.0 * ctx.scale);
        let area_h = (ctx.area.bottom - ctx.area.top - ctx.body_h * ctx.scale).max(260.0 * ctx.scale);

        // Ignored too long? Snap straight into wild frenzy pinball mode!
        if !self.frenzy && !self.is_squishing() && ctx.now.duration_since(self.idle_since).as_secs_f64() >= FRENZY_AFTER_SECS {
            self.frenzy = true;
            self.frenzy_misses = 0;
            self.frenzy_slow_until = None;
            let delay = rand::rng().random_range(1.6..2.6);
            self.next_frenzy_slow = Some(ctx.now + Duration::from_secs_f64(delay));
            self.skip_left = 0;
            *x = x.clamp(min_x, max_x);
            *y = y.clamp(ceiling, ground);
            self.launch_frenzy(ctx, *x + ctx.w / 2.0, vx, vy, facing);
            return;
        }

        match self.phase {
            Phase::Squish { started, wall, launch_dir, anchor, .. } => {
                *vx = 0.0;
                *vy = 0.0;
                self.idle_since = ctx.now;
                let elapsed = ctx.now.duration_since(started).as_secs_f64();
                let t = (elapsed / FULL_SQUISH_SECS).clamp(0.0, 1.0);
                let charge = 0.18 + 0.82 * (1.0 - (1.0 - t) * (1.0 - t));

                let pull = anchor.zip(ctx.cursor).map(|((ax, ay), (cx, cy))| (cx - ax, cy - ay));
                if wall == PlayWall::Floor {
                    if let Some((px, _)) = pull {
                        if px.abs() > 24.0 * ctx.scale {
                            *facing = if px > 0.0 { -1 } else { 1 };
                        }
                    }
                }

                let released = !ctx.left_down && elapsed >= MIN_SQUISH_SECS;
                let popped = elapsed >= MAX_HOLD_SECS;
                if released || popped {
                    let norm_charge = ((charge - 0.18) / 0.82).clamp(0.0, 1.0);
                    let boost = 1.0 + 0.32 * norm_charge;
                    let trick = if wall != PlayWall::Floor {
                        self.wall_cooldown_until = ctx.now + Duration::from_secs_f64(WALL_RUN_COOLDOWN);
                        self.kick_off_wall(ctx, wall, None, boost, x, y, vx, vy, facing)
                    } else {
                        self.launch_from_squish(ctx, *x + ctx.w / 2.0, launch_dir, pull, norm_charge, boost, vx, vy, facing)
                    };
                    self.phase = Phase::Hop {
                        launch_until: Some(ctx.now + Duration::from_secs_f64(LAUNCH_ANIM_SECS)),
                        trick,
                    };
                } else {
                    self.phase = Phase::Squish { started, wall, launch_dir, anchor, charge };
                }
                return;
            }
            Phase::Float { started, until, mut drift_vx, sway_amp, sway_omega, phase0, fall_speed } => {
                let prev_feet = *y + ctx.h;
                let elapsed = ctx.now.duration_since(started).as_secs_f64();
                let k_y = (ctx.dt * 7.0).min(1.0);
                *vy += (fall_speed - *vy) * k_y;
                let target_vx = drift_vx + sway_amp * (sway_omega * elapsed + phase0).cos();
                let k_x = (ctx.dt * 8.0).min(1.0);
                *vx += (target_vx - *vx) * k_x;

                *x += *vx * ctx.dt;
                *y += *vy * ctx.dt;

                if *x < min_x {
                    *x = min_x;
                    drift_vx = drift_vx.abs();
                    *vx = vx.abs();
                } else if *x > max_x {
                    *x = max_x;
                    drift_vx = -drift_vx.abs();
                    *vx = -vx.abs();
                }
                if *y < ceiling {
                    *y = ceiling;
                }
                if vx.abs() > 28.0 * ctx.scale {
                    *facing = vx.signum() as i8;
                }

                if let Some((landed_y, window)) = detect_landing(ctx, prev_feet, *x, *y, *vy, ground) {
                    self.on_land(ctx, landed_y, window, x, y, vx, vy, facing);
                    return;
                }

                if ctx.now >= until {
                    self.phase = Phase::Hop { launch_until: None, trick: AirTrick::None };
                } else {
                    self.phase = Phase::Float { started, until, drift_vx, sway_amp, sway_omega, phase0, fall_speed };
                }
                return;
            }
            Phase::Roll { mut dir, speed, until, on_window, min_x: r_min, max_x: r_max } => {
                let fx = *x + ctx.w / 2.0;
                if on_window {
                    let feet = *y + ctx.h;
                    let supported = ctx.platforms.iter().any(|p| {
                        (p.y - feet).abs() <= 8.0 * ctx.scale
                            && fx >= p.left - 8.0 * ctx.scale
                            && fx <= p.right + 8.0 * ctx.scale
                    });
                    if !supported {
                        self.launch_from_roll(ctx, fx, dir, vx, vy, facing);
                        return;
                    }
                }

                *vx = dir as f64 * speed;
                *vy = 0.0;
                *x += *vx * ctx.dt;
                *facing = dir;

                let hit_edge = if *x <= r_min {
                    *x = r_min;
                    Some(1i8)
                } else if *x >= r_max {
                    *x = r_max;
                    Some(-1i8)
                } else {
                    None
                };

                if let Some(inward) = hit_edge {
                    let remaining = until.saturating_duration_since(ctx.now).as_secs_f64();
                    if !on_window && remaining > 0.35 {
                        dir = inward;
                        *facing = dir;
                    } else {
                        self.launch_from_roll(ctx, *x + ctx.w / 2.0, if on_window { dir } else { inward }, vx, vy, facing);
                        return;
                    }
                }

                if ctx.now >= until {
                    self.launch_from_roll(ctx, *x + ctx.w / 2.0, dir, vx, vy, facing);
                } else {
                    self.phase = Phase::Roll { dir, speed, until, on_window, min_x: r_min, max_x: r_max };
                }
                return;
            }
            Phase::WallLand { wall, dir, slide, started } => {
                *vx = 0.0;
                *vy = 0.0;
                let elapsed = ctx.now.duration_since(started).as_secs_f64();
                let t = (elapsed / WALL_LAND_SECS).clamp(0.0, 1.0);
                // Feet stay planted flush on the edge while tangential momentum gently cushions down.
                let ease = (1.0 - t) * (1.0 - t);
                let step = dir as f64 * (slide * ease + 80.0 * ctx.scale * (1.0 - ease)) * ctx.dt;
                match wall {
                    PlayWall::Left | PlayWall::Right => {
                        *x = wall_x(wall, ctx);
                        let top_y = (ctx.area.top + 102.0 * ctx.scale - ctx.h).min(ground);
                        let bot_y = (ground - 4.0 * ctx.scale).max(top_y);
                        *y = (*y + step).clamp(top_y, bot_y);
                    }
                    PlayWall::Top => {
                        *y = top_wall_y(ctx);
                        *x = (*x + step).clamp(min_x, max_x);
                    }
                    PlayWall::Floor => {}
                }
                *facing = wall.facing_for(dir);
                if t >= 1.0 {
                    self.start_wall_walk(wall, dir, ctx, x, y, facing);
                }
                return;
            }
            Phase::WallRun { wall, mut dir, speed, until } => {
                *vx = 0.0;
                *vy = 0.0;
                match wall {
                    PlayWall::Left | PlayWall::Right => {
                        *x = wall_x(wall, ctx);
                        let top_y = (ctx.area.top + 102.0 * ctx.scale - ctx.h).min(ground);
                        let bot_y = (ground - 4.0 * ctx.scale).max(top_y);
                        *y += dir as f64 * speed * ctx.dt;
                        if *y <= top_y {
                            *y = top_y;
                            dir = 1;
                        } else if *y >= bot_y {
                            *y = bot_y;
                            dir = -1;
                        }
                    }
                    PlayWall::Top => {
                        *y = top_wall_y(ctx);
                        *x += dir as f64 * speed * ctx.dt;
                        if *x <= min_x {
                            *x = min_x;
                            dir = 1;
                        } else if *x >= max_x {
                            *x = max_x;
                            dir = -1;
                        }
                    }
                    PlayWall::Floor => {}
                }
                *facing = wall.facing_for(dir);
                if ctx.now >= until {
                    self.wall_cooldown_until = ctx.now + Duration::from_secs_f64(WALL_RUN_COOLDOWN);
                    if wall == PlayWall::Top && rand::rng().random_bool(0.45) {
                        self.start_float_from_ceiling(ctx, dir, x, y, vx, vy, facing);
                    } else {
                        let trick = self.kick_off_wall(ctx, wall, Some(dir), 1.0, x, y, vx, vy, facing);
                        self.phase = Phase::Hop {
                            launch_until: Some(ctx.now + Duration::from_secs_f64(LAUNCH_ANIM_SECS)),
                            trick,
                        };
                    }
                } else {
                    self.phase = Phase::WallRun { wall, dir, speed, until };
                }
                return;
            }
            Phase::Rest { until, next_dir } => {
                *vx = 0.0;
                *vy = 0.0;
                *facing = next_dir;
                *x = x.clamp(min_x, max_x);
                *y = y.clamp(ceiling, ground);
                if ctx.now >= until {
                    let mut rng = rand::rng();
                    let fx = *x + ctx.w / 2.0;
                    if self.skip_left > 0 {
                        self.launch_skip_step(ctx, fx, Some(next_dir), vx, vy, facing);
                    } else {
                        let dir = if self.stage() >= 2 && rng.random_bool(0.24) {
                            -next_dir
                        } else {
                            next_dir
                        };
                        self.launch_varied(ctx, fx, *y + ctx.h, Some(dir), vx, vy, facing);
                    }
                }
                return;
            }
            Phase::Hop { launch_until, trick } => {
                let next_launch = launch_until.filter(|&t| ctx.now < t);
                if next_launch != launch_until {
                    self.phase = Phase::Hop { launch_until: next_launch, trick };
                }
            }
        }

        // Airborne parabolic integration (`Phase::Hop`).
        let (launch_until, trick) = match self.phase {
            Phase::Hop { launch_until, trick } => (launch_until, trick),
            _ => return,
        };

        let stage = self.stage();
        let prev_feet = *y + ctx.h;
        let gravity = if self.frenzy { FRENZY_GRAVITY } else { GRAVITY };

        // Sudden dramatic slow-motion tease beats during frenzy mode!
        let mut slowed = false;
        if self.frenzy {
            if let Some(until) = self.frenzy_slow_until {
                if ctx.now < until {
                    slowed = true;
                } else {
                    self.frenzy_slow_until = None;
                    let cooldown = rand::rng().random_range(2.2..3.6);
                    self.next_frenzy_slow = Some(ctx.now + Duration::from_secs_f64(cooldown));
                }
            } else if self.next_frenzy_slow.is_some_and(|t| ctx.now >= t)
                && *x > min_x + 40.0 * ctx.scale
                && *x < max_x - 40.0 * ctx.scale
                && *y > ceiling + 30.0 * ctx.scale
                && *y < ground - 50.0 * ctx.scale
            {
                let dur = rand::rng().random_range(0.65..1.05);
                self.frenzy_slow_until = Some(ctx.now + Duration::from_secs_f64(dur));
                self.next_frenzy_slow = None;
                slowed = true;
            }
        }

        let eff_dt = if slowed { ctx.dt * FRENZY_SLOW_SCALE } else { ctx.dt };
        *vy += gravity * ctx.scale * eff_dt;
        *x += *vx * eff_dt;
        *y += *vy * eff_dt;

        if vx.abs() > 25.0 * ctx.scale {
            *facing = vx.signum() as i8;
        }

        // Mid-air tricks activate gracefully once Mochi crests the apex and starts descending.
        match trick {
            AirTrick::LeafFloat
                if !self.frenzy
                    && *vy >= 25.0 * ctx.scale
                    && (ground - *y) >= area_h * 0.30
                    && *x > min_x + 24.0 * ctx.scale
                    && *x < max_x - 24.0 * ctx.scale =>
            {
                self.enter_float(ctx, vx, vy, facing);
                return;
            }
            AirTrick::DoubleBoing
                if self.frenzy
                    && !slowed
                    && *vy >= 60.0 * ctx.scale
                    && *y >= ceiling + area_h * 0.12
                    && *y <= ground - area_h * 0.16 =>
            {
                self.trigger_frenzy_juke(ctx, *x + ctx.w / 2.0, area_w, area_h, vx, vy, facing);
                return;
            }
            AirTrick::DoubleBoing
                if !self.frenzy
                    && *vy >= 120.0 * ctx.scale
                    && *y >= ceiling + area_h * 0.16
                    && *y <= ground - area_h * 0.24 =>
            {
                self.trigger_double_boing(ctx, *x + ctx.w / 2.0, area_w, area_h, vx, vy, facing);
                return;
            }
            _ => {}
        }

        // Side walls: frantic pinball ricochets in frenzy, or gentle rebound / wall-run normally.
        if self.frenzy {
            let max_vx = 2250.0 * ctx.scale;
            let min_vx = (area_w * 0.65).clamp(840.0 * ctx.scale, 1800.0 * ctx.scale);
            if *x < min_x {
                *x = min_x;
                *vx = (vx.abs() * 1.03).clamp(min_vx, max_vx);
                *facing = 1;
                if *vy > -520.0 * ctx.scale {
                    *vy -= rand::rng().random_range(420.0..780.0) * ctx.scale;
                }
                self.phase = Phase::Hop { launch_until, trick };
            } else if *x > max_x {
                *x = max_x;
                *vx = -(vx.abs() * 1.03).clamp(min_vx, max_vx);
                *facing = -1;
                if *vy > -520.0 * ctx.scale {
                    *vy -= rand::rng().random_range(420.0..780.0) * ctx.scale;
                }
                self.phase = Phase::Hop { launch_until, trick };
            }

            if *y < ceiling {
                *y = ceiling;
                if *vy < 0.0 {
                    *vy = (-*vy * 0.92).max(520.0 * ctx.scale);
                }
                let jitter = rand::rng().random_range(0.92..1.12);
                let sign = if *vx >= 0.0 { 1.0 } else { -1.0 };
                *vx = sign * (vx.abs() * jitter).clamp(min_vx, max_vx);
            }
        } else {
            let wall_bounce = match stage {
                1 => 0.78,
                2 => 0.82,
                _ => 0.86,
            };
            let min_vx = (area_w
                * match stage {
                    1 => 0.19,
                    2 => 0.23,
                    _ => 0.27,
                })
                .clamp(240.0 * ctx.scale, 540.0 * ctx.scale);

            if *x < min_x {
                if self.maybe_start_wall_run(PlayWall::Left, ctx, x, y, vx, vy, facing) {
                    return;
                }
                *x = min_x;
                *vx = (vx.abs() * wall_bounce).max(min_vx);
                *facing = 1;
                if *vy > -220.0 * ctx.scale {
                    *vy -= rand::rng().random_range(180.0..320.0) * ctx.scale;
                }
                self.phase = Phase::Hop { launch_until, trick };
            } else if *x > max_x {
                if self.maybe_start_wall_run(PlayWall::Right, ctx, x, y, vx, vy, facing) {
                    return;
                }
                *x = max_x;
                *vx = -(vx.abs() * wall_bounce).max(min_vx);
                *facing = -1;
                if *vy > -220.0 * ctx.scale {
                    *vy -= rand::rng().random_range(180.0..320.0) * ctx.scale;
                }
                self.phase = Phase::Hop { launch_until, trick };
            }

            // Ceiling: probabilistically flip upside-down and run across the top, or ricochet softly.
            if *y < ceiling {
                if self.maybe_start_wall_run(PlayWall::Top, ctx, x, y, vx, vy, facing) {
                    return;
                }
                *y = ceiling;
                if *vy < 0.0 {
                    *vy = (-*vy * 0.62).max(160.0 * ctx.scale);
                }
            }
        }

        // Landing on visible window tops (clear of the top HUD) or the floor.
        if let Some((landed_y, window)) = detect_landing(ctx, prev_feet, *x, *y, *vy, ground) {
            self.on_land(ctx, landed_y, window, x, y, vx, vy, facing);
        }
    }

    /// Handles touching down on either a window top or the screen floor:
    /// continues a skip chain, starts a playful mochi roll, immediately bounces,
    /// or squashes briefly into `Phase::Rest` to telegraph the next leap.
    fn on_land(
        &mut self,
        ctx: &StepCtx<'_>,
        landed_y: f64,
        window: Option<Platform>,
        x: &mut f64,
        y: &mut f64,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        *y = landed_y;
        let fx = *x + ctx.w / 2.0;

        // Frenzy mode: zero chill — instant explosive rebound on every single touchdown!
        if self.frenzy {
            self.launch_frenzy(ctx, fx, vx, vy, facing);
            return;
        }

        let min_x = ctx.area.left - ctx.side_margin;
        let max_x = (ctx.area.right + ctx.side_margin - ctx.w).max(min_x);
        let mut rng = rand::rng();

        // Mid-skip chain ("hop-hop-boing!"): quick, bouncy rhythmic hops!
        if self.skip_left > 0 {
            let keep_dir = continue_skip_dir(fx, ctx.area, *facing);
            if rng.random_bool(0.65) {
                self.launch_skip_step(ctx, fx, Some(keep_dir), vx, vy, facing);
            } else {
                let beat = rng.random_range(0.08..0.14);
                *vx = 0.0;
                *vy = 0.0;
                *facing = keep_dir;
                self.phase = Phase::Rest {
                    until: ctx.now + Duration::from_secs_f64(beat),
                    next_dir: keep_dir,
                };
            }
            return;
        }

        // Occasionally tuck into a plump rolling mochi ball across the floor or a wide window!
        if self.last_style != Some(BounceStyle::Roll) {
            let (runway, roll_chance) = match window {
                Some(p) if p.right - p.left >= 260.0 * ctx.scale => {
                    let lo = (p.left - ctx.w * 0.5 + 36.0 * ctx.scale).max(min_x);
                    let hi = (p.right - ctx.w * 0.5 - 36.0 * ctx.scale).min(max_x);
                    (Some((lo, hi)), 0.16)
                }
                Some(_) => (None, 0.0),
                None => (Some((min_x, max_x)), 0.22),
            };
            if let Some((r_min, r_max)) = runway.filter(|(lo, hi)| hi - lo >= 160.0 * ctx.scale) {
                if rng.random_bool(roll_chance) {
                    let pref = if vx.abs() > 30.0 * ctx.scale { vx.signum() as i8 } else { *facing };
                    let room_right = r_max - *x;
                    let room_left = *x - r_min;
                    let dir = if pref > 0 && room_right >= 120.0 * ctx.scale {
                        1
                    } else if pref < 0 && room_left >= 120.0 * ctx.scale {
                        -1
                    } else if room_right >= room_left {
                        1
                    } else {
                        -1
                    };
                    let speed = rng.random_range(210.0..300.0) * ctx.scale * self.pace();
                    let duration = rng.random_range(0.68..1.15);
                    *vx = dir as f64 * speed;
                    *vy = 0.0;
                    *facing = dir;
                    self.last_style = Some(BounceStyle::Roll);
                    self.phase = Phase::Roll {
                        dir,
                        speed,
                        until: ctx.now + Duration::from_secs_f64(duration),
                        on_window: window.is_some(),
                        min_x: r_min,
                        max_x: r_max,
                    };
                    return;
                }
            }
        }

        let stage = self.stage();
        let hit_window = window.is_some();
        let instant_chance = match (stage, hit_window) {
            (1, false) => 0.18,
            (1, true) => 0.42,
            (2, false) => 0.30,
            (2, true) => 0.55,
            (_, false) => 0.42,
            (_, true) => 0.65,
        };

        if rng.random_bool(instant_chance) {
            self.launch_varied(ctx, fx, *y + ctx.h, None, vx, vy, facing);
        } else {
            let pause = match stage {
                1 => rng.random_range(0.24..0.38),
                2 => rng.random_range(0.17..0.29),
                _ => rng.random_range(0.12..0.22),
            };
            let next_dir = pick_dir(fx, ctx.area, &mut rng);
            *vx = 0.0;
            *vy = 0.0;
            *facing = next_dir;
            self.phase = Phase::Rest {
                until: ctx.now + Duration::from_secs_f64(pause),
                next_dir,
            };
        }
    }

    /// Picks a fresh bounce style from the move pool so consecutive arcs vary
    /// in height, tempo, and mid-air flair.
    fn launch_varied(
        &mut self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        feet_y: f64,
        preferred_dir: Option<i8>,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let mut rng = rand::rng();
        let area_h = (ctx.area.bottom - ctx.area.top - ctx.body_h * ctx.scale).max(260.0 * ctx.scale);

        // Very first jump of a round: welcoming graceful arc or cute skip chain!
        if self.last_style.is_none() {
            if rng.random_bool(0.35) {
                self.start_skip_chain(ctx, feet_x, preferred_dir, vx, vy, facing);
            } else {
                self.launch_arc(ctx, feet_x, preferred_dir, 1.0, AirTrick::None, vx, vy, facing);
                self.last_style = Some(BounceStyle::Arc);
                self.phase = Phase::Hop { launch_until: None, trick: AirTrick::None };
            }
            return;
        }

        let last = self.last_style;
        let can_float = (ctx.area.bottom - feet_y) <= area_h * 0.42;
        let window_target = if last != Some(BounceStyle::WindowHop) {
            self.pick_window_target(ctx, feet_x, feet_y, &mut rng)
        } else {
            None
        };

        let w_arc: u32 = if last == Some(BounceStyle::Arc) { 12 } else { 26 };
        let w_skip: u32 = if last == Some(BounceStyle::Skip) { 0 } else { 24 };
        let w_float: u32 = if !can_float || last == Some(BounceStyle::LoftFloat) { 0 } else { 22 };
        let w_double: u32 = if last == Some(BounceStyle::DoubleBoing) {
            0
        } else {
            match self.stage() {
                1 => 16,
                2 => 24,
                _ => 28,
            }
        };
        let w_window: u32 = if window_target.is_some() { 26 } else { 0 };

        let total = w_arc + w_skip + w_float + w_double + w_window;
        let mut roll = rng.random_range(0..total);

        if roll < w_window {
            if let Some((tx, ty)) = window_target {
                if self.launch_to_window(ctx, feet_x, feet_y, tx, ty, vx, vy, facing) {
                    self.last_style = Some(BounceStyle::WindowHop);
                    self.phase = Phase::Hop { launch_until: None, trick: AirTrick::None };
                    return;
                }
            }
        } else {
            roll -= w_window;
        }

        if roll < w_skip {
            self.start_skip_chain(ctx, feet_x, preferred_dir, vx, vy, facing);
            return;
        }
        roll -= w_skip;

        if roll < w_float {
            self.launch_loft_float(ctx, feet_x, preferred_dir, vx, vy, facing);
            return;
        }
        roll -= w_float;

        if roll < w_double {
            self.launch_double_boing_arc(ctx, feet_x, preferred_dir, vx, vy, facing);
            return;
        }

        self.launch_arc(ctx, feet_x, preferred_dir, 1.0, AirTrick::None, vx, vy, facing);
        self.last_style = Some(BounceStyle::Arc);
        self.phase = Phase::Hop { launch_until: None, trick: AirTrick::None };
    }

    /// Starts a lively 2-or-3-hop "hop-hop-boing!" skip sequence.
    fn start_skip_chain(
        &mut self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        preferred_dir: Option<i8>,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let mut rng = rand::rng();
        // 2 or 3 total hops (1 or 2 short hops + 1 joyful medium finale hop).
        self.skip_left = rng.random_range(2..=3);
        self.last_style = Some(BounceStyle::Skip);
        self.launch_skip_step(ctx, feet_x, preferred_dir, vx, vy, facing);
    }

    /// Executes the next hop in an active skip sequence.
    fn launch_skip_step(
        &mut self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        preferred_dir: Option<i8>,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let mut rng = rand::rng();
        self.skip_left = self.skip_left.saturating_sub(1);
        let dir = preferred_dir
            .map(|d| continue_skip_dir(feet_x, ctx.area, d))
            .unwrap_or_else(|| pick_dir(feet_x, ctx.area, &mut rng));
        let area_w = (ctx.area.right - ctx.area.left).max(400.0 * ctx.scale);
        let area_h = (ctx.area.bottom - ctx.area.top - ctx.body_h * ctx.scale).max(260.0 * ctx.scale);
        let pace = self.pace();

        if self.skip_left == 0 {
            // Finale hop: noticeably taller & airier than the little skips before it!
            let jump_h = (area_h * rng.random_range(0.46..0.68)).clamp(260.0 * ctx.scale, area_h * 0.78);
            let up = (2.0 * GRAVITY * ctx.scale * jump_h).sqrt();
            let speed_x = (area_w * rng.random_range(0.20..0.32) * pace).clamp(280.0 * ctx.scale, 640.0 * ctx.scale);
            let trick = if self.stage() >= 2 && rng.random_bool(0.25) {
                AirTrick::DoubleBoing
            } else if rng.random_bool(0.20) {
                AirTrick::LeafFloat
            } else {
                AirTrick::None
            };
            *vx = dir as f64 * speed_x;
            *vy = -up;
            *facing = dir;
            self.phase = Phase::Hop {
                launch_until: Some(ctx.now + Duration::from_secs_f64(LAUNCH_ANIM_SECS)),
                trick,
            };
        } else {
            // Crisp little 1-to-2 body-height mini-hop.
            let jump_h = (area_h * rng.random_range(0.12..0.22)).clamp(105.0 * ctx.scale, 225.0 * ctx.scale);
            let up = (2.0 * GRAVITY * ctx.scale * jump_h).sqrt();
            let speed_x = (area_w * rng.random_range(0.14..0.23) * pace).clamp(210.0 * ctx.scale, 440.0 * ctx.scale);
            *vx = dir as f64 * speed_x;
            *vy = -up;
            *facing = dir;
            self.phase = Phase::Hop { launch_until: None, trick: AirTrick::None };
        }
    }

    /// Launches a tall, relaxed rainbow arc armed to open the leaf parachute past the apex.
    fn launch_loft_float(
        &mut self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        preferred_dir: Option<i8>,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let mut rng = rand::rng();
        let dir = preferred_dir.unwrap_or_else(|| pick_dir(feet_x, ctx.area, &mut rng));
        let area_w = (ctx.area.right - ctx.area.left).max(400.0 * ctx.scale);
        let area_h = (ctx.area.bottom - ctx.area.top - ctx.body_h * ctx.scale).max(260.0 * ctx.scale);
        let jump_h = (area_h * rng.random_range(0.66..0.88)).clamp(area_h * 0.60, area_h * 0.94);
        let up = (2.0 * GRAVITY * ctx.scale * jump_h).sqrt();
        let speed_x = (area_w * rng.random_range(0.15..0.26) * self.pace()).clamp(220.0 * ctx.scale, 480.0 * ctx.scale);
        *vx = dir as f64 * speed_x;
        *vy = -up;
        *facing = dir;
        self.last_style = Some(BounceStyle::LoftFloat);
        self.phase = Phase::Hop { launch_until: None, trick: AirTrick::LeafFloat };
    }

    /// Launches a medium arc armed to pop a cheeky mid-air second boing on the way down.
    fn launch_double_boing_arc(
        &mut self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        preferred_dir: Option<i8>,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let mut rng = rand::rng();
        let dir = preferred_dir.unwrap_or_else(|| pick_dir(feet_x, ctx.area, &mut rng));
        let area_w = (ctx.area.right - ctx.area.left).max(400.0 * ctx.scale);
        let area_h = (ctx.area.bottom - ctx.area.top - ctx.body_h * ctx.scale).max(260.0 * ctx.scale);
        let jump_h = (area_h * rng.random_range(0.50..0.78)).clamp(area_h * 0.45, area_h * 0.85);
        let up = (2.0 * GRAVITY * ctx.scale * jump_h).sqrt();
        let speed_x = (area_w * rng.random_range(0.20..0.32) * self.pace()).clamp(280.0 * ctx.scale, 580.0 * ctx.scale);
        *vx = dir as f64 * speed_x;
        *vy = -up;
        *facing = dir;
        self.last_style = Some(BounceStyle::DoubleBoing);
        self.phase = Phase::Hop { launch_until: None, trick: AirTrick::DoubleBoing };
    }

    /// Launches Mochi into wild, frantic full-screen pinball hops during frenzy mode!
    fn launch_frenzy(
        &mut self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let mut rng = rand::rng();
        let area_w = (ctx.area.right - ctx.area.left).max(400.0 * ctx.scale);
        let area_h = (ctx.area.bottom - ctx.area.top - ctx.body_h * ctx.scale).max(260.0 * ctx.scale);
        let dir = if rng.random_bool(0.25) {
            if rng.random_bool(0.5) { 1 } else { -1 }
        } else {
            pick_dir(feet_x, ctx.area, &mut rng)
        };
        let jump_h = (area_h * rng.random_range(0.75..1.45)).clamp(area_h * 0.70, area_h * 1.50);
        let up = (2.0 * FRENZY_GRAVITY * ctx.scale * jump_h).sqrt();
        let speed_x = (area_w * rng.random_range(0.68..1.18)).clamp(860.0 * ctx.scale, 2250.0 * ctx.scale);
        let trick = if rng.random_bool(0.42) { AirTrick::DoubleBoing } else { AirTrick::None };

        *vx = dir as f64 * speed_x;
        *vy = -up;
        *facing = dir;
        self.phase = Phase::Hop { launch_until: None, trick };
    }

    /// Wild mid-air zig-zag boing during frenzy mode!
    fn trigger_frenzy_juke(
        &mut self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        area_w: f64,
        area_h: f64,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let mut rng = rand::rng();
        let cur_dir = if vx.abs() > 15.0 * ctx.scale { vx.signum() as i8 } else { *facing };
        let span = (ctx.area.right - ctx.area.left).max(1.0);
        let frac = ((feet_x - ctx.area.left) / span).clamp(0.0, 1.0);
        let new_dir = if frac < 0.16 {
            1
        } else if frac > 0.84 {
            -1
        } else if rng.random_bool(0.70) {
            -cur_dir
        } else {
            cur_dir
        };
        let jump_h = (area_h * rng.random_range(0.45..0.85)).clamp(320.0 * ctx.scale, area_h * 0.92);
        let up = (2.0 * FRENZY_GRAVITY * ctx.scale * jump_h).sqrt();
        let speed_x = (area_w * rng.random_range(0.70..1.15)).clamp(900.0 * ctx.scale, 2200.0 * ctx.scale);
        *vx = new_dir as f64 * speed_x;
        *vy = -up;
        *facing = new_dir;
        self.phase = Phase::Hop { launch_until: None, trick: AirTrick::None };
    }

    /// Fires the playful mid-air second bounce with elastic stretch & boing lines!
    fn trigger_double_boing(
        &mut self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        area_w: f64,
        area_h: f64,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let mut rng = rand::rng();
        let cur_dir = if vx.abs() > 15.0 * ctx.scale { vx.signum() as i8 } else { *facing };
        let span = (ctx.area.right - ctx.area.left).max(1.0);
        let frac = ((feet_x - ctx.area.left) / span).clamp(0.0, 1.0);
        let new_dir = if frac < 0.20 {
            1
        } else if frac > 0.80 {
            -1
        } else if rng.random_bool(0.55) {
            -cur_dir
        } else {
            cur_dir
        };

        let jump_h = (area_h * rng.random_range(0.24..0.40)).clamp(170.0 * ctx.scale, 380.0 * ctx.scale);
        let up = (2.0 * GRAVITY * ctx.scale * jump_h).sqrt();
        let speed_x = (area_w * rng.random_range(0.18..0.30) * self.pace()).clamp(240.0 * ctx.scale, 560.0 * ctx.scale);
        *vx = new_dir as f64 * speed_x;
        *vy = -up;
        *facing = new_dir;
        self.phase = Phase::Hop {
            launch_until: Some(ctx.now + Duration::from_secs_f64(LAUNCH_ANIM_SECS)),
            trick: AirTrick::None,
        };
    }

    /// Opens the leaf parachute mid-air, easing gently into a swaying drift.
    fn enter_float(&mut self, ctx: &StepCtx<'_>, vx: &mut f64, vy: &mut f64, facing: &mut i8) {
        let mut rng = rand::rng();
        let drift_vx = (*vx * 0.42).clamp(-180.0 * ctx.scale, 180.0 * ctx.scale);
        let sway_amp = rng.random_range(95.0..150.0) * ctx.scale;
        let sway_omega = rng.random_range(3.0..4.1);
        let phase0 = if *vx >= 0.0 { 0.0 } else { PI };
        let fall_speed = rng.random_range(125.0..165.0) * ctx.scale;
        *vy = (*vy).min(fall_speed);
        if drift_vx.abs() > 15.0 * ctx.scale {
            *facing = drift_vx.signum() as i8;
        }
        self.phase = Phase::Float {
            started: ctx.now,
            until: ctx.now + Duration::from_secs_f64(MAX_FLOAT_SECS),
            drift_vx,
            sway_amp,
            sway_omega,
            phase0,
            fall_speed,
        };
    }

    /// Lets go of the ceiling after an upside-down walk and parachutes gently down.
    fn start_float_from_ceiling(
        &mut self,
        ctx: &StepCtx<'_>,
        walk_dir: i8,
        x: &mut f64,
        y: &mut f64,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let mut rng = rand::rng();
        let min_x = ctx.area.left - ctx.side_margin;
        let max_x = (ctx.area.right + ctx.side_margin - ctx.w).max(min_x);
        let ceiling = play_ceiling(ctx);
        *x = x.clamp(min_x, max_x);
        *y = ceiling + 2.0 * ctx.scale;

        let drift_vx = walk_dir as f64 * rng.random_range(75.0..145.0) * ctx.scale;
        let sway_amp = rng.random_range(100.0..155.0) * ctx.scale;
        let sway_omega = rng.random_range(3.0..4.0);
        let phase0 = if walk_dir >= 0 { 0.0 } else { PI };
        let fall_speed = rng.random_range(135.0..175.0) * ctx.scale;
        *vx = drift_vx;
        *vy = 70.0 * ctx.scale;
        *facing = walk_dir;
        self.last_style = Some(BounceStyle::LoftFloat);
        self.phase = Phase::Float {
            started: ctx.now,
            until: ctx.now + Duration::from_secs_f64(MAX_FLOAT_SECS),
            drift_vx,
            sway_amp,
            sway_omega,
            phase0,
            fall_speed,
        };
    }

    /// Springs cleanly upward out of a `Phase::Roll`!
    fn launch_from_roll(
        &mut self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        roll_dir: i8,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let dir = continue_skip_dir(feet_x, ctx.area, roll_dir);
        let trick = if rand::rng().random_bool(0.28) { AirTrick::LeafFloat } else { AirTrick::None };
        self.launch_arc(ctx, feet_x, Some(dir), 0.92, trick, vx, vy, facing);
        self.phase = Phase::Hop {
            launch_until: Some(ctx.now + Duration::from_secs_f64(LAUNCH_ANIM_SECS)),
            trick,
        };
    }

    /// Finds a reachable visible desktop window top to hop onto like a stepping stone.
    fn pick_window_target(
        &self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        feet_y: f64,
        rng: &mut impl Rng,
    ) -> Option<(f64, f64)> {
        let area_w = (ctx.area.right - ctx.area.left).max(400.0 * ctx.scale);
        let min_plat_y = ctx.area.top + (ctx.body_h + HUD_CLEARANCE) * ctx.scale;
        let min_dx = 130.0 * ctx.scale;
        let max_dx = (area_w * 0.60).max(360.0 * ctx.scale);

        let mut candidates = Vec::new();
        for p in ctx.platforms {
            if p.y < min_plat_y || p.right - p.left < 115.0 * ctx.scale {
                continue;
            }
            // Skip the platform Mochi is already standing on.
            if (p.y - feet_y).abs() < 8.0 * ctx.scale && feet_x >= p.left && feet_x <= p.right {
                continue;
            }
            let inset = (42.0 * ctx.scale).min((p.right - p.left) * 0.30);
            let lo = p.left + inset;
            let hi = p.right - inset;
            if hi <= lo {
                continue;
            }
            let tx = rng.random_range(lo..=hi);
            let dx = (tx - feet_x).abs();
            if dx >= min_dx && dx <= max_dx {
                candidates.push((tx, p.y));
            }
        }
        if candidates.is_empty() {
            None
        } else {
            Some(candidates[rng.random_range(0..candidates.len())])
        }
    }

    /// Solves an exact, relaxed ballistic arc from `(feet_x, feet_y)` onto `(tx, ty)`.
    fn launch_to_window(
        &self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        feet_y: f64,
        tx: f64,
        ty: f64,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) -> bool {
        let mut rng = rand::rng();
        let g = GRAVITY * ctx.scale;
        let area_h = (ctx.area.bottom - ctx.area.top - ctx.body_h * ctx.scale).max(260.0 * ctx.scale);
        let min_apex_y = ctx.area.top + ctx.body_h * ctx.scale + 24.0 * ctx.scale;
        let high_y = feet_y.min(ty);
        let extra = (area_h * rng.random_range(0.14..0.28)).clamp(90.0 * ctx.scale, 280.0 * ctx.scale);
        let apex_y = (high_y - extra).max(min_apex_y);
        if apex_y >= high_y - 30.0 * ctx.scale {
            return false;
        }

        let dy_up = (feet_y - apex_y).max(40.0 * ctx.scale);
        let up = (2.0 * g * dy_up).sqrt();
        let t_up = up / g;
        let dy_down = (ty - apex_y).max(20.0 * ctx.scale);
        let t_down = (2.0 * dy_down / g).sqrt();
        let total_t = (t_up + t_down).max(0.45);
        let raw_vx = (tx - feet_x) / total_t;
        let max_vx = 720.0 * ctx.scale * self.pace();
        if raw_vx.abs() > max_vx {
            return false;
        }

        *vx = raw_vx;
        *vy = -up;
        *facing = if raw_vx >= 0.0 { 1 } else { -1 };
        true
    }

    /// With a wall-dependent probability (once off cooldown), plants Mochi's
    /// feet on `wall` so it walks sideways or upside-down before leaping off.
    /// Skips latching when hitting right at a corner with no runway left in the
    /// incoming direction, so Mochi never snaps backwards on impact.
    fn maybe_start_wall_run(
        &mut self,
        wall: PlayWall,
        ctx: &StepCtx<'_>,
        x: &mut f64,
        y: &mut f64,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) -> bool {
        let chance = if wall == PlayWall::Top { CEILING_RUN_CHANCE } else { WALL_RUN_CHANCE };
        if ctx.now < self.wall_cooldown_until {
            return false;
        }
        let min_x = ctx.area.left - ctx.side_margin;
        let max_x = (ctx.area.right + ctx.side_margin - ctx.w).max(min_x);
        let ground = (ctx.area.bottom - ctx.h).max(play_ceiling(ctx));
        let top_y = (ctx.area.top + 102.0 * ctx.scale - ctx.h).min(ground);
        let bot_y = (ground - 4.0 * ctx.scale).max(top_y);
        match wall {
            PlayWall::Top if vx.abs() > 25.0 * ctx.scale => {
                let ahead = if *vx > 0.0 { max_x - *x } else { *x - min_x };
                if ahead < 140.0 * ctx.scale {
                    return false;
                }
            }
            PlayWall::Left | PlayWall::Right if vy.abs() > 35.0 * ctx.scale => {
                let ahead = if *vy > 0.0 { bot_y - *y } else { *y - top_y };
                if ahead < 110.0 * ctx.scale {
                    return false;
                }
            }
            _ => {}
        }
        if !rand::rng().random_bool(chance) {
            return false;
        }
        self.enter_wall_run(wall, ctx, x, y, vx, vy, facing);
        true
    }

    /// Enters `Phase::WallLand` on `wall` so Mochi gives a soft cushioned touchdown
    /// while preserving its incoming travel direction, then settles into `Phase::WallRun`.
    fn enter_wall_run(
        &mut self,
        wall: PlayWall,
        ctx: &StepCtx<'_>,
        x: &mut f64,
        y: &mut f64,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let min_x = ctx.area.left - ctx.side_margin;
        let max_x = (ctx.area.right + ctx.side_margin - ctx.w).max(min_x);
        let ground = (ctx.area.bottom - ctx.h).max(play_ceiling(ctx));

        let dir = match wall {
            PlayWall::Left | PlayWall::Right => {
                *x = wall_x(wall, ctx);
                let top_y = (ctx.area.top + 102.0 * ctx.scale - ctx.h).min(ground);
                let bot_y = (ground - 4.0 * ctx.scale).max(top_y);
                *y = y.clamp(top_y, bot_y);
                let mid = (top_y + bot_y) / 2.0;
                if vy.abs() > 35.0 * ctx.scale {
                    let incoming = vy.signum() as i8;
                    let ahead = if incoming > 0 { bot_y - *y } else { *y - top_y };
                    if ahead >= 60.0 * ctx.scale { incoming } else { -incoming }
                } else if *y < mid {
                    1
                } else {
                    -1
                }
            }
            PlayWall::Top => {
                *y = top_wall_y(ctx);
                *x = x.clamp(min_x, max_x);
                let mid = (min_x + max_x) / 2.0;
                if vx.abs() > 25.0 * ctx.scale {
                    let incoming = vx.signum() as i8;
                    let ahead = if incoming > 0 { max_x - *x } else { *x - min_x };
                    if ahead >= 60.0 * ctx.scale { incoming } else { -incoming }
                } else if *x < mid {
                    1
                } else {
                    -1
                }
            }
            PlayWall::Floor => 1,
        };

        let slide = match wall {
            PlayWall::Left | PlayWall::Right => (vy.abs() * 0.55).clamp(75.0 * ctx.scale, 195.0 * ctx.scale),
            PlayWall::Top => (vx.abs() * 0.55).clamp(75.0 * ctx.scale, 210.0 * ctx.scale),
            PlayWall::Floor => 0.0,
        };
        *vx = 0.0;
        *vy = 0.0;
        *facing = wall.facing_for(dir);
        self.skip_left = 0;
        self.phase = Phase::WallLand { wall, dir, slide, started: ctx.now };
    }

    /// Settles Mochi onto `wall` after its cushioned landing and starts its cute waddle.
    fn start_wall_walk(
        &mut self,
        wall: PlayWall,
        dir: i8,
        ctx: &StepCtx<'_>,
        x: &mut f64,
        y: &mut f64,
        facing: &mut i8,
    ) {
        let mut rng = rand::rng();
        match wall {
            PlayWall::Left | PlayWall::Right => *x = wall_x(wall, ctx),
            PlayWall::Top => *y = top_wall_y(ctx),
            PlayWall::Floor => {}
        }
        let base_speed = match self.stage() {
            1 => rng.random_range(72.0..95.0),
            2 => rng.random_range(88.0..112.0),
            _ => rng.random_range(102.0..130.0),
        };
        let duration = rng.random_range(1.1..1.8);
        *facing = wall.facing_for(dir);
        self.phase = Phase::WallRun {
            wall,
            dir,
            speed: base_speed * ctx.scale,
            until: ctx.now + Duration::from_secs_f64(duration),
        };
    }

    /// Kicks off a side wall or ceiling back into a graceful arc, returning an optional mid-air trick.
    fn kick_off_wall(
        &self,
        ctx: &StepCtx<'_>,
        wall: PlayWall,
        walk_dir: Option<i8>,
        boost: f64,
        x: &mut f64,
        y: &mut f64,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) -> AirTrick {
        let min_x = ctx.area.left - ctx.side_margin;
        let max_x = (ctx.area.right + ctx.side_margin - ctx.w).max(min_x);
        let ceiling = play_ceiling(ctx);
        *x = x.clamp(min_x, max_x);
        *y = (*y).max(ceiling);

        let mut rng = rand::rng();
        let area_w = (ctx.area.right - ctx.area.left).max(400.0 * ctx.scale);
        let area_h = (ctx.area.bottom - ctx.area.top - ctx.body_h * ctx.scale).max(260.0 * ctx.scale);

        match wall {
            PlayWall::Left | PlayWall::Right => {
                let inward = if wall == PlayWall::Left { 1 } else { -1 };
                let trick = if rng.random_bool(0.30) { AirTrick::LeafFloat } else { AirTrick::None };
                self.launch_arc(ctx, *x + ctx.w / 2.0, Some(inward), boost * 0.94, trick, vx, vy, facing);
                let room_above = (*y - ceiling).max(0.0);
                if room_above < area_h * 0.25 {
                    *vy *= rng.random_range(0.68..0.85);
                }
                trick
            }
            PlayWall::Top => {
                // Playful gentle diagonal drop off the ceiling, continuing in our walk direction when open.
                let fx = *x + ctx.w / 2.0;
                let dir = walk_dir
                    .map(|d| continue_skip_dir(fx, ctx.area, d))
                    .unwrap_or_else(|| pick_dir(fx, ctx.area, &mut rng));
                let speed_x = (area_w * rng.random_range(0.22..0.38) * self.pace() * boost)
                    .clamp(260.0 * ctx.scale, 820.0 * ctx.scale);
                let down = rng.random_range(170.0..320.0) * ctx.scale * boost;
                *vx = dir as f64 * speed_x;
                *vy = down;
                *facing = dir;
                AirTrick::None
            }
            PlayWall::Floor => {
                self.launch_arc(ctx, *x + ctx.w / 2.0, None, boost, AirTrick::None, vx, vy, facing);
                AirTrick::None
            }
        }
    }

    /// Launches Mochi out of a gummy squish: deeper compression = juicier boing!
    /// If the player pulled the mouse slightly while holding, biases the shot
    /// opposite the pull like a soft slingshot.
    fn launch_from_squish(
        &mut self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        fallback_dir: i8,
        pull: Option<(f64, f64)>,
        norm_charge: f64,
        boost: f64,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) -> AirTrick {
        let aimed_dir = pull.and_then(|(px, py)| {
            (px.hypot(py) >= 28.0 * ctx.scale && px.abs() >= 14.0 * ctx.scale).then_some(if px > 0.0 { -1 } else { 1 })
        });
        let trick = if norm_charge >= 0.70 && rand::rng().random_bool(0.32) {
            AirTrick::LeafFloat
        } else if norm_charge < 0.30 && rand::rng().random_bool(0.22) {
            AirTrick::DoubleBoing
        } else {
            AirTrick::None
        };
        self.launch_arc(ctx, feet_x, Some(aimed_dir.unwrap_or(fallback_dir)), boost, trick, vx, vy, facing);
        if let Some((_, py)) = pull {
            if py > 40.0 * ctx.scale {
                *vy *= 1.10;
            }
        }
        self.last_style = Some(match trick {
            AirTrick::LeafFloat => BounceStyle::LoftFloat,
            AirTrick::DoubleBoing => BounceStyle::DoubleBoing,
            AirTrick::None => BounceStyle::Arc,
        });
        trick
    }

    /// Gives Mochi a relaxed, sweeping parabolic arc scaled to monitor dimensions
    /// while staying readable and plush instead of supersonic.
    fn launch_arc(
        &self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        forced_dir: Option<i8>,
        boost: f64,
        trick: AirTrick,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let mut rng = rand::rng();
        let dir = forced_dir.unwrap_or_else(|| pick_dir(feet_x, ctx.area, &mut rng));
        let stage = self.stage();
        let area_w = (ctx.area.right - ctx.area.left).max(400.0 * ctx.scale);
        let area_h = (ctx.area.bottom - ctx.area.top - ctx.body_h * ctx.scale).max(260.0 * ctx.scale);

        let (h_min, h_max) = match stage {
            1 => (0.50, 0.96),
            2 => (0.56, 1.04),
            _ => (0.62, 1.10),
        };
        let mut jump_h = (area_h * rng.random_range(h_min..h_max) * boost).clamp(area_h * 0.44, area_h * 1.18);
        if trick == AirTrick::LeafFloat {
            jump_h = jump_h.clamp(area_h * 0.62, area_h * 0.95);
        }
        let up = (2.0 * GRAVITY * ctx.scale * jump_h).sqrt();

        let (wx_min, wx_max) = match stage {
            1 => (0.21, 0.35),
            2 => (0.25, 0.40),
            _ => (0.28, 0.45),
        };
        let speed_x = (area_w * rng.random_range(wx_min..wx_max) * boost).clamp(300.0 * ctx.scale, 980.0 * ctx.scale);

        *vx = dir as f64 * speed_x;
        *vy = -up;
        *facing = dir;
    }
}

/// Checks whether a descending Mochi touched down on a visible window top or the floor.
fn detect_landing(
    ctx: &StepCtx<'_>,
    prev_feet: f64,
    x: f64,
    y: f64,
    vy: f64,
    ground: f64,
) -> Option<(f64, Option<Platform>)> {
    let feet = y + ctx.h;
    let fx = x + ctx.w / 2.0;
    let min_plat_y = ctx.area.top + (ctx.body_h + HUD_CLEARANCE) * ctx.scale;
    let on_window = if vy > 0.0 {
        ctx.platforms
            .iter()
            .filter(|p| p.y >= min_plat_y && p.y >= prev_feet - 1.0 && p.y <= feet && fx >= p.left && fx <= p.right)
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .copied()
    } else {
        None
    };

    match on_window {
        Some(p) => Some((p.y - ctx.h, Some(p))),
        None if y >= ground => Some((ground, None)),
        None => None,
    }
}

/// Keeps a skip/roll direction flowing forward unless Mochi is close to that screen edge.
fn continue_skip_dir(feet_x: f64, area: Area, current_dir: i8) -> i8 {
    let span = (area.right - area.left).max(1.0);
    let frac = ((feet_x - area.left) / span).clamp(0.0, 1.0);
    if frac < 0.18 {
        1
    } else if frac > 0.82 {
        -1
    } else if current_dir == 0 {
        1
    } else {
        current_dir
    }
}

/// Window `y` at which Mochi's head kisses the top edge while airborne.
fn play_ceiling(ctx: &StepCtx<'_>) -> f64 {
    ctx.area.top + (ctx.body_h - HEAD_CLEAR) * ctx.scale - ctx.h
}

/// Window `x` that places Mochi's rotated feet flush on the left or right edge.
fn wall_x(wall: PlayWall, ctx: &StepCtx<'_>) -> f64 {
    match wall {
        PlayWall::Left => ctx.area.left - ctx.w / 2.0 + FEET_OFFSET * ctx.scale,
        PlayWall::Right => ctx.area.right - ctx.w / 2.0 - FEET_OFFSET * ctx.scale,
        _ => ctx.area.left,
    }
}

/// Window `y` that places Mochi's upside-down feet flush on the top edge
/// after flipping vertically around `PIVOT_Y`.
fn top_wall_y(ctx: &StepCtx<'_>) -> f64 {
    ctx.area.top + (ctx.body_h - (PIVOT_Y - FEET_OFFSET)) * ctx.scale - ctx.h
}

/// Picks a horizontal leap direction, gently biasing away from the closer edge
/// so Mochi stays playful across the whole desktop.
fn pick_dir(feet_x: f64, area: Area, rng: &mut impl Rng) -> i8 {
    let span = (area.right - area.left).max(1.0);
    let frac = ((feet_x - area.left) / span).clamp(0.0, 1.0);
    let right_prob = if frac < 0.28 {
        0.90
    } else if frac > 0.72 {
        0.10
    } else {
        0.5
    };
    if rng.random_bool(right_prob) { 1 } else { -1 }
}

/// Builds the cozy (or hilariously grumpy, after a frenzy!) summary message
/// shown once Mochi lands after a round ends.
pub fn summary_text(s: RoundSummary, chinese: bool) -> (&'static str, String) {
    if s.frenzy {
        return frenzy_summary_text(s, chinese);
    }

    let icon = if s.new_best {
        "🎉"
    } else if s.score >= 10 {
        "✨"
    } else {
        "🐾"
    };

    if s.score == 0 {
        let msg = if s.reason == EndReason::Missed {
            "Missed! Mochi plopped right down. (0 catches)\nWant another go?"
        } else {
            "Mochi bounced right past you! (0 catches)\nWant another go?"
        };
        return (icon, msg.into());
    }

    let prefix = if s.reason == EndReason::Missed { "Missed! " } else { "" };
    let times = if s.score == 1 { "time" } else { "times" };
    let head = if s.new_best {
        format!("{prefix}Caught Mochi {} {times}! New best!", s.score)
    } else if s.best > 0 {
        format!("{prefix}Caught Mochi {} {times}! (Best: {})", s.score, s.best)
    } else {
        format!("{prefix}Caught Mochi {} {times}!", s.score)
    };

    let quip = if s.reason == EndReason::Stopped {
        "Nice warm-up!"
    } else {
        match s.score {
            1..=5 => "Slippery little mochi!",
            6..=12 => "Quick hands! Mochi is dizzy and happy.",
            _ => "Super reflexes! Mochi is all bounced out.",
        }
    };

    let mut details = Vec::new();
    if s.max_combo >= 2 {
        details.push(format!("Best streak ×{}", s.max_combo));
    }
    if s.air_catches > 0 {
        details.push(format!("{} mid-air", s.air_catches));
    }

    let body = if details.is_empty() {
        quip.to_string()
    } else {
        format!("{} · {quip}", details.join(" · "))
    };
    (icon, format!("{head}\n{body}"))
}

/// Cute, huffy "angry" lines Mochi mutters upon landing after going berserk!
fn frenzy_summary_text(s: RoundSummary, chinese: bool) -> (&'static str, String) {
    let lines: &[&str] = match (chinese, s.reason) {
        (true, EndReason::Missed) => &[
            "哼！三次都没抓到我！晾了我半天还不认真玩，气鼓鼓！",
            "呜哇——我都故意慢下来让你抓了，三次还全抓空！麻薯也是有脾气的！",
            "三次全空！哼，谁让你把我晾在一边自己跳到暴走的，腿都跳酸了啦！",
            "气鼓鼓！叫你一直不理我，现在抓不住了吧，罚你等会儿喂我草莓！",
            "哼哼！不陪你玩了……好吧，哄我一下我就考虑原谅你！",
        ],
        (true, EndReason::Stopped) => &[
            "哼！把我晾到暴走，刚跳上头你就叫停，太过分啦！",
            "气鼓鼓！自己跳了半天都没人理，现在还想偷偷按停止！",
            "呜……晾着我跳这么久才叫停，麻薯有点小委屈！",
        ],
        (false, EndReason::Missed) => &[
            "Hmph! Three misses in a row! You left me bouncing all by myself!",
            "Hey! I even slowed down for you and you STILL missed three times! Hmph!",
            "*huff* Ignored me till I went berserk, then whiffed all three tries! Mochi is officially grumpy.",
            "Three swings, three misses! My little feet are tired and I'm pouting now!",
            "Hmph! Don't just start Boing and leave me hanging! I demand a strawberry apology.",
        ],
        (false, EndReason::Stopped) => &[
            "Hmph! You ignored me until I went berserk, and THEN hit stop?!",
            "*pout* Left me bouncing all alone and now you're running away!",
            "Hey! Mochi worked up all that steam for nothing! Hmph!",
        ],
    };
    let line = lines[rand::rng().random_range(0..lines.len())];

    let footer = if s.score > 0 {
        if chinese {
            if s.new_best {
                format!("抓到 {} 次 · 新纪录！", s.score)
            } else if s.best > 0 {
                format!("抓到 {} 次（最高 {}）", s.score, s.best)
            } else {
                format!("抓到 {} 次", s.score)
            }
        } else {
            let times = if s.score == 1 { "time" } else { "times" };
            if s.new_best {
                format!("Caught {} {times} · New best!", s.score)
            } else if s.best > 0 {
                format!("Caught {} {times} (Best: {})", s.score, s.best)
            } else {
                format!("Caught {} {times}", s.score)
            }
        }
    } else if s.reason == EndReason::Missed {
        if chinese {
            "暴走中连空 3 次 · 0 次命中".to_string()
        } else {
            "3 misses in frenzy · 0 catches".to_string()
        }
    } else {
        String::new()
    };

    if footer.is_empty() {
        ("💢", line.to_string())
    } else {
        ("💢", format!("{line}\n{footer}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area { left: 0.0, top: 0.0, right: 1920.0, bottom: 1040.0 };

    fn ctx(now: Instant, left_down: bool, cursor: Option<(f64, f64)>, platforms: &[Platform]) -> StepCtx<'_> {
        StepCtx {
            dt: 1.0 / 60.0,
            now,
            scale: 1.0,
            area: AREA,
            w: 240.0,
            h: 190.0,
            body_h: 100.0,
            side_margin: 60.0,
            platforms,
            cursor,
            left_down,
        }
    }

    #[test]
    fn hold_squishes_mochi_deeper_and_release_launches_gracefully() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 3, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (840.0, 500.0, 320.0, -400.0, 1);
        play.phase = Phase::Hop { launch_until: None, trick: AirTrick::None };

        let first = play.catch(t0, 960.0, AREA, Some((960.0, 640.0)), &mut vx, &mut vy).expect("catch");
        assert_eq!(first.score, 1);
        assert!(first.mid_air);
        assert!(play.is_squishing());
        let initial_pct = play.squish_pct();

        let t_hold = t0 + Duration::from_millis(450);
        play.step(&ctx(t_hold, true, Some((960.0, 640.0)), &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!(play.is_squishing());
        assert_eq!((vx, vy), (0.0, 0.0));
        assert!(play.squish_pct() > initial_pct + 50, "got {}", play.squish_pct());

        assert!(play.catch(t_hold, 960.0, AREA, None, &mut vx, &mut vy).is_none());

        let t_rel = t0 + Duration::from_millis(480);
        play.step(&ctx(t_rel, false, Some((960.0, 640.0)), &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!(matches!(play.phase, Phase::Hop { launch_until: Some(_), .. }));
        assert!(vy < -950.0 && vy > -1650.0, "expected juicy yet readable upward boing, got {vy}");
        assert!(vx.abs() > 450.0 && vx.abs() <= 1020.0, "expected graceful horizontal boing, got {vx}");
    }

    #[test]
    fn quick_tap_still_squishes_briefly_then_springs_away() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 0, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (840.0, 500.0, 0.0, 0.0, 1);
        play.phase = Phase::Hop { launch_until: None, trick: AirTrick::None };

        play.catch(t0, 960.0, AREA, None, &mut vx, &mut vy).unwrap();
        play.step(&ctx(t0 + Duration::from_millis(40), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!(play.is_squishing());

        play.step(&ctx(t0 + Duration::from_millis(140), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!(matches!(play.phase, Phase::Hop { launch_until: Some(_), .. }));
    }

    #[test]
    fn leaf_float_opens_past_apex_and_counts_as_mid_air_catch() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 0, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (700.0, 220.0, 320.0, -60.0, 1);
        play.phase = Phase::Hop { launch_until: None, trick: AirTrick::LeafFloat };

        let mut now = t0;
        let mut entered_float = false;
        for _ in 0..30 {
            now += Duration::from_millis(16);
            play.step(&ctx(now, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
            if matches!(play.phase, Phase::Float { .. }) {
                entered_float = true;
                break;
            }
        }
        assert!(entered_float, "expected Mochi to bloom leaf parachute past apex");

        // Drift gently downward for a bit without accelerating like free-fall.
        for _ in 0..30 {
            now += Duration::from_millis(16);
            play.step(&ctx(now, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        }
        assert!(matches!(play.phase, Phase::Float { .. }));
        assert!(vy > 90.0 && vy < 210.0, "expected gentle leaf descent speed, got {vy}");

        let pop = play.catch(now, x + 120.0, AREA, None, &mut vx, &mut vy).expect("catch while floating");
        assert!(pop.mid_air, "catching during leaf float should count as mid-air");
    }

    #[test]
    fn double_boing_pops_once_in_mid_air_with_launch_stretch() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 0, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (760.0, 300.0, 340.0, 90.0, 1);
        play.phase = Phase::Hop { launch_until: None, trick: AirTrick::DoubleBoing };

        let mut now = t0;
        let mut popped = false;
        for _ in 0..20 {
            now += Duration::from_millis(16);
            play.step(&ctx(now, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
            if matches!(play.phase, Phase::Hop { launch_until: Some(_), trick: AirTrick::None }) {
                popped = true;
                break;
            }
        }
        assert!(popped, "expected mid-air double-boing to fire");
        assert!(vy < -500.0, "expected fresh upward impulse on double-boing, got {vy}");
    }

    #[test]
    fn skip_chain_starts_with_low_hops_then_bigger_finale() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 0, false);
        let (mut vx, mut vy, mut facing) = (0.0, 0.0, 1);
        play.start_skip_chain(&ctx(t0, false, None, &[]), 700.0, Some(1), &mut vx, &mut vy, &mut facing);
        assert!(play.skip_left >= 1);
        let first_vy = vy;
        assert!(first_vy > -760.0 && first_vy < -450.0, "expected crisp low skip hop, got {first_vy}");

        // Advance directly to finale hop.
        while play.skip_left > 0 {
            play.launch_skip_step(&ctx(t0, false, None, &[]), 900.0, Some(1), &mut vx, &mut vy, &mut facing);
        }
        assert!(vy < first_vy - 180.0, "expected finale hop ({vy}) to be taller than mini-skip ({first_vy})");
    }

    #[test]
    fn roll_phase_travels_along_floor_and_pops_up() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 0, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (600.0, 850.0, 260.0, 0.0, 1);
        play.phase = Phase::Roll {
            dir: 1,
            speed: 260.0,
            until: t0 + Duration::from_millis(500),
            on_window: false,
            min_x: -60.0,
            max_x: 1740.0,
        };

        let mut now = t0;
        for _ in 0..15 {
            now += Duration::from_millis(16);
            play.step(&ctx(now, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        }
        assert!(matches!(play.phase, Phase::Roll { .. }));
        assert!(x > 640.0, "expected Mochi to roll right, got x={x}");

        now = t0 + Duration::from_millis(520);
        play.step(&ctx(now, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!(matches!(play.phase, Phase::Hop { launch_until: Some(_), .. }));
        assert!(vy < -750.0, "expected energetic upward pop after rolling, got {vy}");
    }

    #[test]
    fn window_hop_lands_on_reachable_platform() {
        let t0 = Instant::now();
        let play = Play::start(t0, 0, false);
        let plat = Platform { hwnd: 1, y: 520.0, left: 1000.0, right: 1500.0 };
        let (mut x, mut y, mut vx, mut vy, mut facing) = (480.0, 850.0, 0.0, 0.0, 1);
        let ok = play.launch_to_window(
            &ctx(t0, false, None, &[plat]),
            x + 120.0,
            y + 190.0,
            1250.0,
            plat.y,
            &mut vx,
            &mut vy,
            &mut facing,
        );
        assert!(ok, "expected valid ballistic solution to window");
        assert!(vx > 0.0 && vy < 0.0);

        let mut sim = play;
        sim.phase = Phase::Hop { launch_until: None, trick: AirTrick::None };
        let mut now = t0;
        let mut landed_on_window = false;
        for _ in 0..180 {
            now += Duration::from_millis(16);
            sim.step(&ctx(now, false, None, &[plat]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
            if ((y + 190.0) - plat.y).abs() < 2.0 && (x + 120.0) >= plat.left && (x + 120.0) <= plat.right {
                landed_on_window = true;
                break;
            }
        }
        assert!(landed_on_window, "expected ballistic WindowHop to land on target platform");
    }

    #[test]
    fn wall_and_ceiling_runs_face_direction_stay_flush_and_exit_cleanly() {
        let t0 = Instant::now();
        assert_eq!(PlayWall::Right.facing_for(-1), 1);
        assert_eq!(PlayWall::Right.facing_for(1), -1);
        assert_eq!(PlayWall::Left.facing_for(1), 1);
        assert_eq!(PlayWall::Left.facing_for(-1), -1);
        assert_eq!(PlayWall::Top.facing_for(1), 1);
        assert_eq!(PlayWall::Top.facing_for(-1), -1);

        // Right wall: cushioned touchdown flush on right edge, then waddles, then kicks left.
        let mut play = Play::start(t0, 0, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (1740.0, 400.0, 420.0, -180.0, 1);
        play.enter_wall_run(PlayWall::Right, &ctx(t0, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert_eq!(play.wall(), PlayWall::Right);
        assert!(matches!(play.phase, Phase::WallLand { .. }));
        play.step(&ctx(t0 + Duration::from_millis(120), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!((x + 120.0 + FEET_OFFSET - AREA.right).abs() < 0.5, "feet stay flush on right edge during cushion");
        play.step(&ctx(t0 + Duration::from_millis(280), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!(matches!(play.phase, Phase::WallRun { .. }));
        let y_start = y;
        play.step(&ctx(t0 + Duration::from_millis(296), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!((y - y_start).abs() > 0.8, "should waddle vertically along right wall");
        play.step(&ctx(t0 + Duration::from_secs(3), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert_eq!(play.wall(), PlayWall::Floor);
        assert!(vx < -200.0, "should kick inward left from right wall, got {vx}");

        // Ceiling: cushioned touchdown flush on top edge, preserves rightward momentum & facing,
        // then waddles upside-down continuing right, then either floats or dives down.
        let mut play_top = Play::start(t0, 0, false);
        let (mut tx, mut ty, mut tvx, mut tvy, mut tfacing) = (1380.0, -104.0, 360.0, -320.0, 1);
        play_top.enter_wall_run(PlayWall::Top, &ctx(t0, false, None, &[]), &mut tx, &mut ty, &mut tvx, &mut tvy, &mut tfacing);
        assert_eq!(play_top.wall(), PlayWall::Top);
        assert_eq!(tfacing, 1, "rightward ceiling attach should keep facing right without flashing left");
        assert!((ty - (-107.0)).abs() < 0.5, "ceiling attach should be nearly seamless vertically, got {ty}");
        let flush_y = ty;
        let x_attach = tx;
        play_top.step(&ctx(t0 + Duration::from_millis(120), false, None, &[]), &mut tx, &mut ty, &mut tvx, &mut tvy, &mut tfacing);
        assert!((ty - flush_y).abs() < 0.5, "feet stay flush on top edge during cushion");
        assert!(tx > x_attach, "rightward momentum should glide right, not reverse left");
        play_top.step(&ctx(t0 + Duration::from_millis(280), false, None, &[]), &mut tx, &mut ty, &mut tvx, &mut tvy, &mut tfacing);
        assert!(matches!(play_top.phase, Phase::WallRun { dir: 1, .. }));
        let x_start = tx;
        play_top.step(&ctx(t0 + Duration::from_millis(296), false, None, &[]), &mut tx, &mut ty, &mut tvx, &mut tvy, &mut tfacing);
        assert!(tx > x_start + 0.8, "should keep waddling right along ceiling");
        play_top.step(&ctx(t0 + Duration::from_secs(3), false, None, &[]), &mut tx, &mut ty, &mut tvx, &mut tvy, &mut tfacing);
        assert_eq!(play_top.wall(), PlayWall::Floor);
        assert!(
            matches!(play_top.phase, Phase::Float { .. } | Phase::Hop { .. }) && tvy > 50.0,
            "should exit ceiling by floating or gently diving downward, got phase={:?}, vy={tvy}",
            play_top.phase
        );
    }

    #[test]
    fn squishing_on_a_wall_keeps_orientation_and_launches_inward() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 0, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (0.0, 400.0, -400.0, -100.0, -1);
        play.enter_wall_run(PlayWall::Left, &ctx(t0, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);

        let pop = play.catch(t0 + Duration::from_millis(50), x + 120.0, AREA, None, &mut vx, &mut vy).expect("catch on wall");
        assert_eq!(pop.wall, PlayWall::Left);
        assert_eq!(play.wall(), PlayWall::Left);

        play.step(&ctx(t0 + Duration::from_millis(250), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert_eq!(play.wall(), PlayWall::Floor);
        assert!(vx > 200.0, "should launch right off left wall, got {vx}");
    }

    #[test]
    fn bounces_stay_calm_varied_and_in_bounds() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 0, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (840.0, 850.0, 0.0, 0.0, 1);

        let mut now = t0;
        let (mut min_seen_x, mut max_seen_x, mut min_seen_y) = (x, x, y);
        let mut max_abs_vx = 0.0_f64;
        for _ in 0..900 {
            now += Duration::from_millis(16);
            play.step(&ctx(now, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
            assert!(x >= -80.0 && x <= 1920.0 + 80.0 - 240.0, "x out of bounds: {x}");
            assert!(y >= 80.0 - 190.0 - 0.5 && y <= 1040.0 - 190.0 + 0.5, "y out of bounds: {y}");
            min_seen_x = min_seen_x.min(x);
            max_seen_x = max_seen_x.max(x);
            min_seen_y = min_seen_y.min(y);
            max_abs_vx = max_abs_vx.max(vx.abs());
        }
        assert!(max_seen_x - min_seen_x > 650.0, "horizontal range too small: {}", max_seen_x - min_seen_x);
        assert!(min_seen_y < 520.0, "vertical reach too small: min_y={min_seen_y}");
        assert!(max_abs_vx <= 1050.0, "horizontal speed too manic: {max_abs_vx}");
    }

    #[test]
    fn ignored_mochi_enters_frenzy_and_catching_calms_it_down() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 0, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (840.0, 850.0, 0.0, 0.0, 1);

        // Still calm just before FRENZY_AFTER_SECS.
        let t_before = t0 + Duration::from_secs_f64(FRENZY_AFTER_SECS - 0.5);
        play.step(&ctx(t_before, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!(!play.frenzy);
        assert!(!play.hud(t_before).frenzy);

        // Once ignored for FRENZY_AFTER_SECS, snaps straight into wild frenzy bouncing!
        let t_frenzy = t0 + Duration::from_secs_f64(FRENZY_AFTER_SECS + 0.05);
        play.step(&ctx(t_frenzy, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!(play.frenzy, "expected frenzy mode after idle timeout");
        assert!(play.hud(t_frenzy).frenzy);
        assert_eq!(play.hud(t_frenzy).frenzy_left, FRENZY_MAX_MISSES);
        assert!(vx.abs() >= 840.0, "expected wild frenzy horizontal speed, got {vx}");
        assert!(vy < -1400.0, "expected explosive frenzy launch, got {vy}");

        // Stays in bounds, hits at least one dramatic slow-motion beat, and keeps pinballing.
        let mut now = t_frenzy;
        let mut saw_slow = false;
        for _ in 0..320 {
            now += Duration::from_millis(16);
            play.step(&ctx(now, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
            assert!(play.frenzy);
            if play.is_frenzy_slow(now) {
                saw_slow = true;
            }
            assert!(x >= -80.0 && x <= 1920.0 + 80.0 - 240.0, "frenzy x out of bounds: {x}");
            assert!(y >= 80.0 - 190.0 - 0.5 && y <= 1040.0 - 190.0 + 0.5, "frenzy y out of bounds: {y}");
        }
        assert!(saw_slow, "expected frenzy mode to trigger at least one sudden slow-motion beat");

        // Frenzy absorbs the first 2 misses and only ends on the 3rd miss!
        assert!(!play.register_miss(now), "1st miss in frenzy should not end Boing");
        assert_eq!(play.hud(now).frenzy_left, 2);
        assert!(!play.register_miss(now), "2nd miss in frenzy should not end Boing");
        assert_eq!(play.hud(now).frenzy_left, 1);

        // Catching Mochi immediately calms frenzy and resets misses!
        let pop = play.catch(now, x + 120.0, AREA, None, &mut vx, &mut vy).expect("catch frenzy mochi");
        assert_eq!(pop.score, 1);
        assert!(!play.frenzy, "catching Mochi should calm it down from frenzy");
        assert_eq!(play.frenzy_misses, 0);
        assert!(!play.hud(now).frenzy);
        assert_eq!(play.hud(now).frenzy_left, 0);

        // Back in calm mode, 1 miss ends Boing immediately.
        assert!(play.register_miss(now), "normal mode should end on 1st miss");
    }

    #[test]
    fn frenzy_third_miss_ends_round_and_produces_grumpy_summary() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 0, false);
        play.frenzy = true;
        assert!(!play.register_miss(t0));
        assert!(!play.register_miss(t0));
        assert!(play.register_miss(t0), "3rd miss in frenzy should end Boing");

        let s = RoundSummary {
            score: 0,
            max_combo: 0,
            air_catches: 0,
            best: 5,
            new_best: false,
            reason: EndReason::Missed,
            frenzy: true,
        };
        let (icon_zh, text_zh) = summary_text(s, true);
        assert_eq!(icon_zh, "💢");
        assert!(!text_zh.is_empty());
        let (icon_en, text_en) = summary_text(s, false);
        assert_eq!(icon_en, "💢");
        assert!(!text_en.is_empty());
    }

    #[test]
    fn generous_hitbox_catches_body_and_ignores_far_clicks() {
        assert!(Play::hits_body(620.0, 540.0, 500.0, 400.0, 240.0, 190.0, 120.0, 100.0, 1.0, 1.18, PlayWall::Floor));
        assert!(Play::hits_body(685.0, 540.0, 500.0, 400.0, 240.0, 190.0, 120.0, 100.0, 1.0, 1.18, PlayWall::Floor));
        assert!(!Play::hits_body(750.0, 540.0, 500.0, 400.0, 240.0, 190.0, 120.0, 100.0, 1.0, 1.18, PlayWall::Floor));
    }
}
