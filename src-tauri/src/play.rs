//! "Catch me!" play mode: Mochi leaps in big buoyant arcs across the entire
//! screen, occasionally latching onto the left/right walls or ceiling to
//! scamper sideways or upside-down before kicking off again. Click Mochi once
//! to score +1; hold to squish it like a plump mochi and release to launch it
//! back out. Click and miss once, and Mochi plops straight down to end.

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
/// Elastic stretch duration right after Mochi springs out of a squish or wall-kick.
pub const LAUNCH_ANIM_SECS: f64 = 0.26;
/// Initial grace window right after entering Play Mode so the menu click
/// never triggers an accidental miss.
pub const START_GRACE_SECS: f64 = 0.28;
/// Catches within this window build a streak.
pub const COMBO_WINDOW: f64 = 3.2;
/// Buoyant gravity so big full-screen arcs feel lively and readable.
pub const GRAVITY: f64 = 1650.0;
/// Probability of latching onto a side wall to waddle along it on impact.
pub const WALL_RUN_CHANCE: f64 = 0.30;
/// Probability of flipping upside-down to waddle across the top edge on impact.
pub const CEILING_RUN_CHANCE: f64 = 0.48;
/// Minimum pause between wall/ceiling walks so they stay a fun surprise.
pub const WALL_RUN_COOLDOWN: f64 = 1.6;
/// Duration of the cushioned squash-and-rebound landing on a wall/ceiling before walking.
pub const WALL_LAND_SECS: f64 = 0.26;
/// Size of the floating score HUD pill (logical px).
pub const HUD_SIZE: (f64, f64) = (252.0, 56.0);
/// Clearance below the top edge for landing on window tops (logical px).
const HUD_CLEARANCE: f64 = 72.0;
/// Distance from Mochi's hitbox center `(60, 50)` to its feet `(60, 97)` (logical px).
const FEET_OFFSET: f64 = 47.0;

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
    /// (`-1` = up/left, `+1` = down/right) after applying the wall's SVG rotation.
    pub fn facing_for(self, dir: i8) -> i8 {
        match self {
            PlayWall::Floor => dir,
            // Left (+90°): +x maps to +y (down), -x maps to -y (up).
            PlayWall::Left => dir,
            // Right (-90°): +x maps to -y (up), -x maps to +y (down).
            PlayWall::Right => -dir,
            // Top (180°): +x maps to -x (left), -x maps to +x (right).
            PlayWall::Top => -dir,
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
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Airborne and bouncing in big arcs off walls, ceiling, windows and floor.
    /// `launch_until` drives the brief elastic rebound stretch right after a squish or wall-kick.
    Hop { launch_until: Option<Instant> },
    /// Briefly squashed on a surface, charging the next big leap.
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
    /// the ceiling, before kicking back into the open desktop!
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
            wall_cooldown_until: now + Duration::from_millis(450),
            score: 0,
            best_before,
            combo: 0,
            max_combo: 0,
            air_catches: 0,
            last_catch: None,
            phase: Phase::Rest {
                until: now + Duration::from_millis(200),
                next_dir: if rand::rng().random_bool(0.5) { 1 } else { -1 },
            },
            button_down,
            last_hud: None,
            seq: 0,
        }
    }

    pub fn is_squishing(&self) -> bool {
        matches!(self.phase, Phase::Squish { .. })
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
        let by = y + h - body_h * 0.5 * scale;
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
        let mid_air = matches!(self.phase, Phase::Hop { .. });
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
        let ceiling = ctx.area.top + ctx.body_h * ctx.scale - ctx.h;
        let ground = (ctx.area.bottom - ctx.h).max(ceiling);

        match self.phase {
            Phase::Squish { started, wall, launch_dir, anchor, .. } => {
                *vx = 0.0;
                *vy = 0.0;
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
                    let boost = 1.0 + 0.42 * ((charge - 0.18) / 0.82).clamp(0.0, 1.0);
                    if wall != PlayWall::Floor {
                        self.wall_cooldown_until = ctx.now + Duration::from_secs_f64(WALL_RUN_COOLDOWN);
                        self.kick_off_wall(ctx, wall, boost, x, y, vx, vy, facing);
                    } else {
                        self.launch_from_squish(ctx, *x + ctx.w / 2.0, launch_dir, pull, boost, vx, vy, facing);
                    }
                    self.phase = Phase::Hop {
                        launch_until: Some(ctx.now + Duration::from_secs_f64(LAUNCH_ANIM_SECS)),
                    };
                } else {
                    self.phase = Phase::Squish { started, wall, launch_dir, anchor, charge };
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
                let step = dir as f64 * (slide * ease + 85.0 * ctx.scale * (1.0 - ease)) * ctx.dt;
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
                    self.kick_off_wall(ctx, wall, 1.0, x, y, vx, vy, facing);
                    self.phase = Phase::Hop {
                        launch_until: Some(ctx.now + Duration::from_secs_f64(LAUNCH_ANIM_SECS)),
                    };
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
                    let dir = if self.stage() >= 2 && rng.random_bool(0.28) {
                        -next_dir
                    } else {
                        next_dir
                    };
                    self.launch(ctx, *x + ctx.w / 2.0, Some(dir), 1.0, vx, vy, facing);
                    self.phase = Phase::Hop { launch_until: None };
                }
                return;
            }
            Phase::Hop { launch_until } => {
                if launch_until.is_some_and(|t| ctx.now >= t) {
                    self.phase = Phase::Hop { launch_until: None };
                }
            }
        }

        let stage = self.stage();
        let prev_feet = *y + ctx.h;
        *vy += GRAVITY * ctx.scale * ctx.dt;
        *x += *vx * ctx.dt;
        *y += *vy * ctx.dt;

        if vx.abs() > 25.0 * ctx.scale {
            *facing = vx.signum() as i8;
        }

        // Walls: probabilistically latch on and scamper sideways, or rebound big!
        let area_w = (ctx.area.right - ctx.area.left).max(400.0 * ctx.scale);
        let wall_bounce = match stage {
            1 => 0.90,
            2 => 0.95,
            _ => 0.98,
        };
        let min_vx = area_w
            * match stage {
                1 => 0.34,
                2 => 0.46,
                _ => 0.58,
            };

        if *x < min_x {
            if self.maybe_start_wall_run(PlayWall::Left, ctx, x, y, vx, vy, facing) {
                return;
            }
            *x = min_x;
            *vx = (vx.abs() * wall_bounce).max(min_vx);
            *facing = 1;
            if *vy > -420.0 * ctx.scale {
                *vy -= rand::rng().random_range(320.0..560.0) * ctx.scale;
            }
        } else if *x > max_x {
            if self.maybe_start_wall_run(PlayWall::Right, ctx, x, y, vx, vy, facing) {
                return;
            }
            *x = max_x;
            *vx = -(vx.abs() * wall_bounce).max(min_vx);
            *facing = -1;
            if *vy > -420.0 * ctx.scale {
                *vy -= rand::rng().random_range(320.0..560.0) * ctx.scale;
            }
        }

        // Ceiling: probabilistically flip upside-down and run across the top, or ricochet down!
        if *y < ceiling {
            if self.maybe_start_wall_run(PlayWall::Top, ctx, x, y, vx, vy, facing) {
                return;
            }
            *y = ceiling;
            if *vy < 0.0 {
                *vy = (-*vy * 0.82).max(260.0 * ctx.scale);
            }
        }

        // Landing on visible window tops (clear of the top HUD) or the floor.
        let feet = *y + ctx.h;
        let fx = *x + ctx.w / 2.0;
        let min_plat_y = ctx.area.top + (ctx.body_h + HUD_CLEARANCE) * ctx.scale;
        let on_window = if *vy > 0.0 {
            ctx.platforms
                .iter()
                .filter(|p| p.y >= min_plat_y && p.y >= prev_feet - 1.0 && p.y <= feet && fx >= p.left && fx <= p.right)
                .min_by(|a, b| a.y.total_cmp(&b.y))
                .copied()
        } else {
            None
        };

        let (landed_y, hit_window) = match on_window {
            Some(p) => (p.y - ctx.h, true),
            None if *y >= ground => (ground, false),
            None => return,
        };
        *y = landed_y;

        let mut rng = rand::rng();
        let instant_chance = match (stage, hit_window) {
            (1, false) => 0.30,
            (1, true) => 0.55,
            (2, false) => 0.60,
            (2, true) => 0.80,
            (_, false) => 0.78,
            (_, true) => 0.90,
        };

        if rng.random_bool(instant_chance) {
            self.launch(ctx, fx, None, 1.0, vx, vy, facing);
            self.phase = Phase::Hop { launch_until: None };
        } else {
            let pause = match stage {
                1 => rng.random_range(0.16..0.26),
                2 => rng.random_range(0.09..0.16),
                _ => rng.random_range(0.05..0.10),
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

    /// With a wall-dependent probability (once off cooldown), plants Mochi's
    /// feet on `wall` so it walks sideways or upside-down before leaping off.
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
        if ctx.now < self.wall_cooldown_until || !rand::rng().random_bool(chance) {
            return false;
        }
        self.enter_wall_run(wall, ctx, x, y, vx, vy, facing);
        true
    }

    /// Enters `Phase::WallBounce` on `wall` so Mochi gives a cute little rebound
    /// while rotating feet-first, then settles gently into `Phase::WallRun`.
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
        let mut rng = rand::rng();
        let min_x = ctx.area.left - ctx.side_margin;
        let max_x = (ctx.area.right + ctx.side_margin - ctx.w).max(min_x);
        let ground = (ctx.area.bottom - ctx.h).max(ctx.area.top + ctx.body_h * ctx.scale - ctx.h);

        let dir = match wall {
            PlayWall::Left | PlayWall::Right => {
                *x = wall_x(wall, ctx);
                let top_y = (ctx.area.top + 102.0 * ctx.scale - ctx.h).min(ground);
                let bot_y = (ground - 4.0 * ctx.scale).max(top_y);
                *y = y.clamp(top_y, bot_y);
                let mid = (top_y + bot_y) / 2.0;
                if *y < mid - 80.0 * ctx.scale {
                    1
                } else if *y > mid + 80.0 * ctx.scale {
                    -1
                } else if rng.random_bool(0.5) {
                    1
                } else {
                    -1
                }
            }
            PlayWall::Top => {
                *y = top_wall_y(ctx);
                *x = x.clamp(min_x, max_x);
                let mid = (min_x + max_x) / 2.0;
                if *x < min_x + (max_x - min_x) * 0.25 {
                    1
                } else if *x > min_x + (max_x - min_x) * 0.75 {
                    -1
                } else if vx.abs() > 40.0 * ctx.scale {
                    vx.signum() as i8
                } else if *x < mid {
                    1
                } else {
                    -1
                }
            }
            PlayWall::Floor => 1,
        };

        let slide = match wall {
            PlayWall::Left | PlayWall::Right => vy.abs().clamp(90.0 * ctx.scale, 240.0 * ctx.scale),
            PlayWall::Top => vx.abs().clamp(90.0 * ctx.scale, 260.0 * ctx.scale),
            PlayWall::Floor => 0.0,
        };
        *vx = 0.0;
        *vy = 0.0;
        *facing = wall.facing_for(dir);
        self.phase = Phase::WallLand { wall, dir, slide, started: ctx.now };
    }

    /// Settles Mochi onto `wall` after its mini-bounce and starts its cute waddle.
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
            1 => rng.random_range(75.0..100.0),
            2 => rng.random_range(95.0..125.0),
            _ => rng.random_range(115.0..150.0),
        };
        let duration = rng.random_range(1.0..1.7);
        *facing = wall.facing_for(dir);
        self.phase = Phase::WallRun {
            wall,
            dir,
            speed: base_speed * ctx.scale,
            until: ctx.now + Duration::from_secs_f64(duration),
        };
    }

    /// Kicks off a side wall or ceiling back into a big full-screen arc.
    fn kick_off_wall(
        &self,
        ctx: &StepCtx<'_>,
        wall: PlayWall,
        boost: f64,
        x: &mut f64,
        y: &mut f64,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let min_x = ctx.area.left - ctx.side_margin;
        let max_x = (ctx.area.right + ctx.side_margin - ctx.w).max(min_x);
        let ceiling = ctx.area.top + ctx.body_h * ctx.scale - ctx.h;
        *x = x.clamp(min_x, max_x);
        *y = (*y).max(ceiling);

        let mut rng = rand::rng();
        let area_w = (ctx.area.right - ctx.area.left).max(400.0 * ctx.scale);
        let area_h = (ctx.area.bottom - ctx.area.top - ctx.body_h * ctx.scale).max(260.0 * ctx.scale);

        match wall {
            PlayWall::Left | PlayWall::Right => {
                let inward = if wall == PlayWall::Left { 1 } else { -1 };
                self.launch(ctx, *x + ctx.w / 2.0, Some(inward), boost, vx, vy, facing);
                // Keep strong upward loft so wall kicks often arc right up to the ceiling.
                let room_above = (*y - ceiling).max(0.0);
                if room_above < area_h * 0.18 {
                    *vy *= rng.random_range(0.78..0.95);
                }
            }
            PlayWall::Top => {
                // Dive diagonally down off the ceiling across the desktop!
                let dir = pick_dir(*x + ctx.w / 2.0, ctx.area, &mut rng);
                let speed_x = (area_w * rng.random_range(0.45..0.82) * boost).clamp(420.0 * ctx.scale, 1900.0 * ctx.scale);
                let down = rng.random_range(340.0..660.0) * ctx.scale * boost;
                *vx = dir as f64 * speed_x;
                *vy = down;
                *facing = dir;
            }
            PlayWall::Floor => {
                self.launch(ctx, *x + ctx.w / 2.0, None, boost, vx, vy, facing);
            }
        }
    }

    /// Launches Mochi out of a gummy squish: deeper compression = bigger boing!
    /// If the player pulled the mouse slightly while holding, biases the shot
    /// opposite the pull like a soft slingshot.
    fn launch_from_squish(
        &self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        fallback_dir: i8,
        pull: Option<(f64, f64)>,
        boost: f64,
        vx: &mut f64,
        vy: &mut f64,
        facing: &mut i8,
    ) {
        let aimed_dir = pull.and_then(|(px, py)| {
            (px.hypot(py) >= 28.0 * ctx.scale && px.abs() >= 14.0 * ctx.scale).then_some(if px > 0.0 { -1 } else { 1 })
        });
        self.launch(ctx, feet_x, Some(aimed_dir.unwrap_or(fallback_dir)), boost, vx, vy, facing);
        if let Some((_, py)) = pull {
            if py > 40.0 * ctx.scale {
                *vy *= 1.12;
            }
        }
    }

    /// Gives Mochi a big, sweeping full-screen arc scaled to monitor dimensions
    /// and the current energy stage.
    fn launch(
        &self,
        ctx: &StepCtx<'_>,
        feet_x: f64,
        forced_dir: Option<i8>,
        boost: f64,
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
            1 => (0.78, 1.18),
            2 => (0.90, 1.32),
            _ => (1.02, 1.45),
        };
        let jump_h = (area_h * rng.random_range(h_min..h_max) * boost).clamp(area_h * 0.72, area_h * 1.55);
        let up = (2.0 * GRAVITY * ctx.scale * jump_h).sqrt();

        let (wx_min, wx_max) = match stage {
            1 => (0.38, 0.62),
            2 => (0.52, 0.82),
            _ => (0.68, 1.02),
        };
        let speed_x = (area_w * rng.random_range(wx_min..wx_max) * boost).clamp(380.0 * ctx.scale, 2100.0 * ctx.scale);

        *vx = dir as f64 * speed_x;
        *vy = -up;
        *facing = dir;
    }
}

/// Window `x` that places Mochi's rotated feet flush on the left or right edge.
fn wall_x(wall: PlayWall, ctx: &StepCtx<'_>) -> f64 {
    match wall {
        PlayWall::Left => ctx.area.left - ctx.w / 2.0 + FEET_OFFSET * ctx.scale,
        PlayWall::Right => ctx.area.right - ctx.w / 2.0 - FEET_OFFSET * ctx.scale,
        _ => ctx.area.left,
    }
}

/// Window `y` that places Mochi's upside-down feet flush on the top edge.
fn top_wall_y(ctx: &StepCtx<'_>) -> f64 {
    ctx.area.top + (ctx.body_h * 0.5 + FEET_OFFSET) * ctx.scale - ctx.h
}

/// Picks a horizontal leap direction, strongly biasing away from the closer edge
/// so Mochi sweeps all the way across the desktop.
fn pick_dir(feet_x: f64, area: Area, rng: &mut impl Rng) -> i8 {
    let span = (area.right - area.left).max(1.0);
    let frac = ((feet_x - area.left) / span).clamp(0.0, 1.0);
    let right_prob = if frac < 0.28 {
        0.92
    } else if frac > 0.72 {
        0.08
    } else {
        0.5
    };
    if rng.random_bool(right_prob) { 1 } else { -1 }
}

/// Builds the cozy summary message shown once Mochi lands after a round ends.
pub fn summary_text(s: RoundSummary) -> (&'static str, String) {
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
    fn hold_squishes_mochi_deeper_and_release_launches_harder() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 3, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (840.0, 500.0, 400.0, -500.0, 1);
        play.phase = Phase::Hop { launch_until: None };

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
        assert!(matches!(play.phase, Phase::Hop { launch_until: Some(_) }));
        assert!(vy < -1200.0, "expected big upward boing, got {vy}");
        assert!(vx.abs() > 700.0, "expected wide horizontal boing, got {vx}");
    }

    #[test]
    fn quick_tap_still_squishes_briefly_then_springs_away() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 0, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (840.0, 500.0, 0.0, 0.0, 1);
        play.phase = Phase::Hop { launch_until: None };

        play.catch(t0, 960.0, AREA, None, &mut vx, &mut vy).unwrap();
        play.step(&ctx(t0 + Duration::from_millis(40), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!(play.is_squishing());

        play.step(&ctx(t0 + Duration::from_millis(140), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!(matches!(play.phase, Phase::Hop { launch_until: Some(_) }));
    }

    #[test]
    fn wall_and_ceiling_runs_face_direction_stay_flush_and_kick_inward() {
        let t0 = Instant::now();
        // Right wall (-90°): running up (-1) faces +1, running down (+1) faces -1.
        assert_eq!(PlayWall::Right.facing_for(-1), 1);
        assert_eq!(PlayWall::Right.facing_for(1), -1);
        // Left wall (+90°): running down (+1) faces +1, running up (-1) faces -1.
        assert_eq!(PlayWall::Left.facing_for(1), 1);
        assert_eq!(PlayWall::Left.facing_for(-1), -1);
        // Top ceiling (180°): running right (+1) faces -1, running left (-1) faces +1.
        assert_eq!(PlayWall::Top.facing_for(1), -1);
        assert_eq!(PlayWall::Top.facing_for(-1), 1);

        // Right wall: cushioned touchdown flush on right edge, then waddles, then kicks left.
        let mut play = Play::start(t0, 0, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (1740.0, 400.0, 600.0, -200.0, 1);
        play.enter_wall_run(PlayWall::Right, &ctx(t0, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert_eq!(play.wall(), PlayWall::Right);
        assert!(matches!(play.phase, Phase::WallLand { .. }));
        // Stays flush on right edge during the cushioned landing (no detached hop away).
        play.step(&ctx(t0 + Duration::from_millis(120), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!((x + 120.0 + FEET_OFFSET - AREA.right).abs() < 0.5, "feet stay flush on right edge during cushion");
        // End of cushion (~280ms): settles into WallRun!
        play.step(&ctx(t0 + Duration::from_millis(280), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!(matches!(play.phase, Phase::WallRun { .. }));
        let y_start = y;
        play.step(&ctx(t0 + Duration::from_millis(296), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert!((y - y_start).abs() > 0.8, "should waddle vertically along right wall");
        // Kick off after duration ends.
        play.step(&ctx(t0 + Duration::from_secs(3), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert_eq!(play.wall(), PlayWall::Floor);
        assert!(vx < -200.0, "should kick inward left from right wall, got {vx}");

        // Ceiling: cushioned touchdown flush on top edge, then waddles upside-down, then dives down.
        let mut play_top = Play::start(t0, 0, false);
        let (mut tx, mut ty, mut tvx, mut tvy, mut tfacing) = (800.0, -90.0, 500.0, -400.0, 1);
        play_top.enter_wall_run(PlayWall::Top, &ctx(t0, false, None, &[]), &mut tx, &mut ty, &mut tvx, &mut tvy, &mut tfacing);
        assert_eq!(play_top.wall(), PlayWall::Top);
        let flush_y = ty;
        play_top.step(&ctx(t0 + Duration::from_millis(120), false, None, &[]), &mut tx, &mut ty, &mut tvx, &mut tvy, &mut tfacing);
        assert!((ty - flush_y).abs() < 0.5, "feet stay flush on top edge during cushion");
        play_top.step(&ctx(t0 + Duration::from_millis(280), false, None, &[]), &mut tx, &mut ty, &mut tvx, &mut tvy, &mut tfacing);
        assert!(matches!(play_top.phase, Phase::WallRun { .. }));
        let x_start = tx;
        play_top.step(&ctx(t0 + Duration::from_millis(296), false, None, &[]), &mut tx, &mut ty, &mut tvx, &mut tvy, &mut tfacing);
        assert!((tx - x_start).abs() > 0.8, "should waddle horizontally along ceiling");
        play_top.step(&ctx(t0 + Duration::from_secs(3), false, None, &[]), &mut tx, &mut ty, &mut tvx, &mut tvy, &mut tfacing);
        assert_eq!(play_top.wall(), PlayWall::Floor);
        assert!(tvy > 200.0, "should dive downward off ceiling, got {tvy}");
    }

    #[test]
    fn squishing_on_a_wall_keeps_orientation_and_launches_inward() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 0, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (0.0, 400.0, -500.0, -100.0, -1);
        play.enter_wall_run(PlayWall::Left, &ctx(t0, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);

        let pop = play.catch(t0 + Duration::from_millis(50), x + 120.0, AREA, None, &mut vx, &mut vy).expect("catch on wall");
        assert_eq!(pop.wall, PlayWall::Left);
        assert_eq!(play.wall(), PlayWall::Left);

        play.step(&ctx(t0 + Duration::from_millis(250), false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
        assert_eq!(play.wall(), PlayWall::Floor);
        assert!(vx > 200.0, "should launch right off left wall, got {vx}");
    }

    #[test]
    fn bounces_sweep_widely_across_the_screen_and_stay_in_bounds() {
        let t0 = Instant::now();
        let mut play = Play::start(t0, 0, false);
        let (mut x, mut y, mut vx, mut vy, mut facing) = (840.0, 850.0, 0.0, 0.0, 1);

        let mut now = t0;
        let (mut min_seen_x, mut max_seen_x, mut min_seen_y) = (x, x, y);
        for _ in 0..400 {
            now += Duration::from_millis(16);
            play.step(&ctx(now, false, None, &[]), &mut x, &mut y, &mut vx, &mut vy, &mut facing);
            assert!(x >= -80.0 && x <= 1920.0 + 80.0 - 240.0, "x out of bounds: {x}");
            assert!(y >= 90.0 - 190.0 - 0.5 && y <= 1040.0 - 190.0 + 0.5, "y out of bounds: {y}");
            min_seen_x = min_seen_x.min(x);
            max_seen_x = max_seen_x.max(x);
            min_seen_y = min_seen_y.min(y);
        }
        assert!(max_seen_x - min_seen_x > 900.0, "horizontal range too small: {}", max_seen_x - min_seen_x);
        assert!(min_seen_y < 400.0, "vertical reach too small: min_y={min_seen_y}");
    }

    #[test]
    fn generous_hitbox_catches_body_and_ignores_far_clicks() {
        assert!(Play::hits_body(620.0, 540.0, 500.0, 400.0, 240.0, 190.0, 120.0, 100.0, 1.0, 1.18, PlayWall::Floor));
        assert!(Play::hits_body(685.0, 540.0, 500.0, 400.0, 240.0, 190.0, 120.0, 100.0, 1.0, 1.18, PlayWall::Floor));
        assert!(!Play::hits_body(750.0, 540.0, 500.0, 400.0, 240.0, 190.0, 120.0, 100.0, 1.0, 1.18, PlayWall::Floor));
    }
}
