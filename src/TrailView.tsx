import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { lowFpsAnimations } from "./lowFps";
import { useZoomedPage } from "./petSize";
import { SpriteArt, hillPath, hillY, peaksPath, snowCaps, type Sprite } from "./Scenery";
import { useToday, type Holiday, type Season } from "./season";
import "./Trail.css";
import { CritterArt } from "./Critters";

type TripCritter = { id: string; name: string; icon: string; companion: boolean };
type Trip = { kind: "focus" | "explore"; started_at: number; ends_at: number; place: string; critter: TripCritter | null };
type View = { trip: Trip | null; minutes_per_find: number; max_finds: number };
/** From the pet loop: whether Mochi is walking, and where its feet are in this strip. */
type TrailState = { walking: boolean; mochi_x: number };

/** A sprite, optionally in its own colour. */
type Prop = Sprite | [Sprite, string];
/** Little things floating about. */
type Fx = "none" | "leaves" | "fireflies" | "sparkles" | "bubbles" | "seeds" | "petals" | "snow";

type Theme = {
  /** Sky, top to bottom (the top fades into the desktop). */
  sky: [string, string];
  /** Far hills, near hills, the ground and the path on it. */
  far: string;
  mid: string;
  ground: string;
  path: string;
  /** Small things on the near hills. */
  back: Prop[];
  /** Things along the path. */
  props: Prop[];
  fx: Fx;
  /** Underground: a rocky ceiling, no sun or clouds. */
  cave?: boolean;
  /** Snowy mountains in the distance. */
  peaks?: boolean;
  /** Always night here. */
  night?: boolean;
  /** What Mochi says on the way. */
  lines: string[];
};

const THEMES: Record<string, Theme> = {
  "the mossy woods": {
    sky: ["#b9dccb", "#e6f3e2"],
    far: "#9cc3a6",
    mid: "#6f9e7a",
    ground: "#7aa86a",
    path: "#b08d63",
    back: ["pine", "pine", "oak", "pine"],
    props: ["pine", "mushroom", "tuft", "oak", "bush", ["mushroom", "#e8a04f"], "pine", "rock", "tuft"],
    fx: "leaves",
    lines: ["So much moss… it's like walking on pillows.", "I heard an owl! Or a very sleepy squirrel.", "Tree, tree, tree… oh! Another tree."],
  },
  "a puddle as big as a lake": {
    sky: ["#a9cdee", "#e3f0fb"],
    far: "#a9c6dd",
    mid: "#8fb6d6",
    ground: "#9dc3a0",
    path: "#7fb2d6",
    back: ["reed", "bush", "reed"],
    props: ["reed", "lily", "rock", "reed", ["lily", "#fff1a8"], "tuft", "reed", "lily"],
    fx: "bubbles",
    lines: ["Splish! Splash! I'm a sailor now.", "A duck waved at me. I waved back.", "I can see myself in the water. Hello, me!"],
  },
  "the windowsill jungle": {
    sky: ["#f6e3b4", "#fdf6e3"],
    far: "#e8d2a6",
    mid: "#a7c48a",
    ground: "#d9b88f",
    path: "#c9a27a",
    back: ["pot", "bush", "pot"],
    props: ["pot", ["pot", "#9fc6d8"], "tuft", ["pot", "#e8c26a"], "rock", "pot", "flower"],
    fx: "none",
    lines: ["The cactus says hi. Carefully.", "This plant is a whole forest when you're small.", "Sunbeam! Stopping for one tiny second…"],
  },
  "a sleepy meadow": {
    sky: ["#bfe0f5", "#f2f9e8"],
    far: "#bfdcae",
    mid: "#9cc98a",
    ground: "#a6d28c",
    path: "#c9b07e",
    back: ["bush", "oak", "bush"],
    props: ["flower", "tuft", ["flower", "#f6d65b"], "bush", "flower", ["flower", "#b9a7f0"], "tuft", "oak"],
    fx: "petals",
    lines: ["Yaaawn… this meadow is very good at being sleepy.", "A butterfly! Come back, butterfly!", "The grass is tickly."],
  },
  "the far end of the garden": {
    sky: ["#bde3f2", "#eef8ef"],
    far: "#b3d3a6",
    mid: "#86b37a",
    ground: "#9b7b5b",
    path: "#b8946a",
    back: ["fence", "bush", "fence"],
    props: ["sunflower", "fence", "tuft", "rock", "flower", "bush", "fence", ["flower", "#f2a65a"]],
    fx: "leaves",
    lines: ["A snail race! I'm winning. Barely.", "The garden goes on forever from down here.", "I'll bring something nice back, promise."],
  },
  "a hill shaped like a cloud": {
    sky: ["#a8d4f0", "#e8f4fc"],
    far: "#d6ead0",
    mid: "#bcd9b0",
    ground: "#b4d69e",
    path: "#d8c79c",
    back: ["bush", "cloud", "bush"],
    props: ["tuft", "rock", "flower", "bush", "tuft", "puff", "rock"],
    fx: "seeds",
    lines: ["Up, up, up the fluffy hill!", "From here I can see… more hill.", "It's soft like a real cloud. Almost."],
  },
  "the old teapot cave": {
    sky: ["#6f5d4e", "#b59f86"],
    far: "#8a7461",
    mid: "#9c8670",
    ground: "#8f7a64",
    path: "#a89077",
    back: ["rock", "boulder", "rock"],
    props: ["teapot", "rock", ["teapot", "#f2b8c6"], "boulder", "rock", ["teapot", "#c7e3a6"]],
    fx: "none",
    cave: true,
    lines: ["It still smells a little like tea in here.", "Echo! …echo… …echo…", "Tiptoe, tiptoe. Teapots might be sleeping."],
  },
  "the dandelion fields": {
    sky: ["#c4e4f7", "#fbf7e2"],
    far: "#cfe3a8",
    mid: "#b9d68e",
    ground: "#c2dc8f",
    path: "#d8c48e",
    back: ["puff", "bush", "puff"],
    props: ["puff", ["flower", "#f6d65b"], "puff", "tuft", "puff", ["flower", "#f6d65b"], "tuft"],
    fx: "seeds",
    lines: ["Fwoo! Wishes everywhere!", "I made a wish. It's a secret.", "The fluff is in my nose… achoo!"],
  },
  "a mushroom village": {
    sky: ["#dccaea", "#f6eef9"],
    far: "#c5b3d6",
    mid: "#a78fbd",
    ground: "#9fb07a",
    path: "#c4ab86",
    back: ["mushroom", ["mushroom", "#e8a04f"], "mushroom"],
    props: ["house", "mushroom", "tuft", ["house", "#e8a04f"], ["mushroom", "#b9a7f0"], "flower", "house"],
    fx: "fireflies",
    lines: ["The mushroom houses are just my size!", "A ladybug gave me directions. I think.", "Knock knock! Nobody home. Just mushrooms."],
  },
  "the creek of lost socks": {
    sky: ["#a9d1e6", "#e8f4f6"],
    far: "#a6c9bd",
    mid: "#86b0a2",
    ground: "#9cbf94",
    path: "#8ab8c8",
    back: ["reed", "bush", "reed"],
    props: ["sock", "rock", "reed", ["sock", "#9fc6d8"], "tuft", ["sock", "#e26d6d"], "rock"],
    fx: "bubbles",
    lines: ["A striped sock! And another one, not matching.", "So this is where they all go.", "A fish swam by. It had a sock too."],
  },
  "the crystal caves": {
    sky: ["#3f3763", "#7d6fae"],
    far: "#5a4f86",
    mid: "#6c5f95",
    ground: "#6b5d94",
    path: "#8a7cb8",
    back: ["crystal", "rock", ["crystal", "#8fd3e8"]],
    props: ["crystal", "rock", ["crystal", "#8fd3e8"], "boulder", ["crystal", "#f4b6cf"], "rock", "crystal"],
    fx: "sparkles",
    cave: true,
    lines: ["Everything sparkles in here!", "My reflection is in every crystal. So many Mochis.", "Shh… the crystals are humming."],
  },
  "the golden forest": {
    sky: ["#f3cf8a", "#fbedcb"],
    far: "#e6b56a",
    mid: "#d39c4a",
    ground: "#c99a52",
    path: "#e0bf86",
    back: [["oak", "#e8a04f"], ["oak", "#f2c45a"], ["oak", "#e8a04f"]],
    props: [["oak", "#f2c45a"], "sunflower", ["bush", "#e8a04f"], ["oak", "#e07a4f"], "tuft", "sunflower", ["bush", "#f2c45a"]],
    fx: "leaves",
    lines: ["Crunchy leaves! Crunch, crunch, crunch.", "Everything is golden, even me a bit.", "Sunflowers waved at me!"],
  },
  "the moonlit pond": {
    sky: ["#1f2a52", "#4f5f99"],
    far: "#34416f",
    mid: "#3e4c7c",
    ground: "#4a6680",
    path: "#5e7fa3",
    back: ["reed", "bush", "reed"],
    props: ["lily", "reed", ["lily", "#fff1a8"], "rock", "reed", "lily", "tuft"],
    fx: "fireflies",
    night: true,
    lines: ["The moon is in the pond. I'll leave it there.", "A frog said ribbit. I said ribbit back.", "Moonflowers glow when nobody's looking."],
  },
  "the locked garden gate": {
    sky: ["#bcd6c4", "#eef5ea"],
    far: "#a6c0a8",
    mid: "#7d9f86",
    ground: "#8c9a7a",
    path: "#b5a487",
    back: ["rose", "fence", "rose"],
    props: ["rose", "fence", ["rose", "#f4b6cf"], "tuft", "rose", "fence", "flower"],
    fx: "petals",
    lines: ["The tiny key fits! Creeeak…", "Nobody's been in here for ages.", "Secret roses! Shh."],
  },
  "the mountain top": {
    sky: ["#8fc0ec", "#e6f1fb"],
    far: "#9aa7bb",
    mid: "#8d9db3",
    ground: "#a7a9ad",
    path: "#c3c0b8",
    back: ["pine", "rock", "pine"],
    props: ["boulder", "pine", "rock", "tuft", "boulder", ["pine", "#4f8a63"], "rock"],
    fx: "none",
    peaks: true,
    lines: ["So high up! Everything below looks tiny.", "The wind is strong, but so am I.", "I can see all the way home from here!"],
  },
  "the cloud island": {
    sky: ["#f5c6dd", "#e8f0fd"],
    far: "#f3eefc",
    mid: "#ffffff",
    ground: "#f3f1fb",
    path: "#e3dcf5",
    back: ["cloud", ["cloud", "#fde9f3"], "cloud"],
    props: ["cloud", ["crystal", "#f4b6cf"], ["cloud", "#fde9f3"], "flower", "cloud", ["crystal", "#b9e0f7"]],
    fx: "sparkles",
    lines: ["I'm walking on a cloud! A real one!", "A rainbow! Right there!", "Everything is soft and floaty up here."],
  },
};
const FALLBACK = THEMES["a sleepy meadow"];

/** Places above the weather: caves and the cloud island look the same all year. */
const SEASONLESS = new Set(["the cloud island"]);

const SEASON_LINES: Record<Season, string> = {
  spring: "Blossoms everywhere! Spring smells so nice.",
  summer: "It's warm out… I'll find some shade soon.",
  autumn: "Crunchy leaves, all the way down the path!",
  winter: "Brr! My paws leave little prints in the snow.",
};

const HOLIDAY_LINES: Record<Holiday, string> = {
  new_year: "Happy New Year, trail! Happy New Year, rocks!",
  spring_festival: "I'm bringing luck home for the Spring Festival!",
  halloween: "Was that a ghost? …No, just a very pale mushroom.",
  christmas: "I wonder if there's a present at the end of this trail…",
};

/** Blends a #rrggbb colour toward another by t (0 to 1). */
function mix(a: string, b: string, t: number) {
  const ch = (c: string, i: number) => parseInt(c.slice(1 + i * 2, 3 + i * 2), 16);
  const out = [0, 1, 2].map((i) => Math.round(ch(a, i) + (ch(b, i) - ch(a, i)) * t));
  return `#${out.map((n) => n.toString(16).padStart(2, "0")).join("")}`;
}

/** Recolours a place's own trees and bushes for the season (props given a colour keep it). */
function recolour(props: Prop[], colours: Partial<Record<Sprite, string[]>>): Prop[] {
  let n = 0;
  return props.map((p) => {
    if (typeof p !== "string") return p;
    const options = colours[p];
    return options ? [p, options[n++ % options.length]] : p;
  });
}

/** A place as it looks this time of year. */
function seasonal(theme: Theme, place: string, season: Season | undefined): Theme {
  if (!season || theme.cave || SEASONLESS.has(place)) return theme;
  switch (season) {
    case "spring":
      return {
        ...theme,
        back: recolour(theme.back, { oak: ["#f4b6cf", "#7fb069"] }),
        props: recolour(theme.props, { oak: ["#f4b6cf"], bush: ["#a6d98f", "#f7c9dc"] }),
        fx: theme.fx === "none" || theme.fx === "leaves" ? "petals" : theme.fx,
      };
    case "summer":
      return { ...theme, ground: mix(theme.ground, "#7fbf5f", 0.15) };
    case "autumn":
      return {
        ...theme,
        mid: mix(theme.mid, "#d39c4a", 0.3),
        back: recolour(theme.back, { oak: ["#e8a04f", "#e07a4f"], bush: ["#d9a05b"] }),
        props: recolour(theme.props, { oak: ["#f2c45a", "#e07a4f"], bush: ["#d9a05b", "#e8a04f"] }),
        fx: theme.fx === "bubbles" || theme.fx === "fireflies" || theme.fx === "sparkles" ? theme.fx : "leaves",
      };
    case "winter":
      return {
        ...theme,
        far: mix(theme.far, "#ffffff", 0.45),
        mid: mix(theme.mid, "#f4f8fb", 0.55),
        ground: "#eef3f8",
        path: "#c9d6e2",
        back: recolour(theme.back, { oak: ["#dfe8ef"], bush: ["#e6eef4"], pine: ["#6f9a8a"] }),
        props: recolour(theme.props, { oak: ["#e3ecf2"], bush: ["#e6eef4"], pine: ["#6f9a8a"], flower: ["#ffffff"] }),
        fx: theme.fx === "fireflies" || theme.fx === "sparkles" ? theme.fx : "snow",
      };
  }
}

/** The strip's size (pet::TRAIL_SIZE); one tile of scenery is this wide. */
const TRAIL_W = 640;
const TRAIL_H = 170;
/** Where the ground starts; Mochi stands near the bottom. */
const GROUND_Y = 150;

function isNight() {
  const h = new Date().getHours();
  return h >= 19 || h < 6;
}

function capitalize(text: string) {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

function seedOf(text: string) {
  return [...text].reduce((n, c) => (n * 31 + c.charCodeAt(0)) % 997, 7);
}

/**
 * The place going by while Mochi walks a trip on the taskbar (adventure
 * mode): a click-through strip behind Mochi, faded into the desktop.
 */
export default function TrailView() {
  useZoomedPage();
  const [view, setView] = useState<View | null>(null);
  const today = useToday();
  const [state, setState] = useState<TrailState>({ walking: true, mochi_x: 320 });
  const [now, setNow] = useState(() => Date.now() / 1000);
  // The strip is only hidden when Mochi steps off the trail or Show trips is
  // turned off, and the page can't tell: the pet loop says so.
  const [shown, setShown] = useState(true);

  // The scenery ambles by, so it doesn't need the screen's full frame rate.
  useEffect(() => (shown ? lowFpsAnimations(15, { hold: ".paused" }) : undefined), [shown]);

  useEffect(() => {
    invoke<View>("adventure_view").then(setView);
    const offs = [
      listen<View>("adventure-changed", (e) => setView(e.payload)),
      listen<TrailState>("trail", (e) => setState(e.payload)),
      listen<boolean>("trail-shown", (e) => setShown(e.payload)),
    ];
    offs[1].then(() => invoke("pet_ready"));
    const id = setInterval(() => setNow(Date.now() / 1000), 1000);
    return () => {
      clearInterval(id);
      offs.forEach((off) => off.then((f) => f()));
    };
  }, []);

  const trip = view?.trip;
  if (!view || !trip) return <main className="trail" />;
  return <Scene view={view} trip={trip} state={state} shown={shown} now={now} season={today?.season} holiday={today?.holiday ?? null} />;
}

function Scene({
  view,
  trip,
  state,
  shown,
  now,
  season,
  holiday,
}: {
  view: View;
  trip: Trip;
  state: TrailState;
  shown: boolean;
  now: number;
  season?: Season;
  holiday: Holiday | null;
}) {
  const theme = useMemo(() => {
    const base = seasonal(THEMES[trip.place] ?? FALLBACK, trip.place, season);
    const extra = [season && !base.cave && !SEASONLESS.has(trip.place) ? SEASON_LINES[season] : null, holiday ? HOLIDAY_LINES[holiday] : null];
    return { ...base, lines: [...base.lines, ...extra.filter((l): l is string => !!l)] };
  }, [trip.place, season, holiday]);
  const night = theme.night || isNight();
  const away = Math.max(0, Math.min(now, trip.ends_at) - trip.started_at);
  // One find every few minutes; what it is stays a surprise until Mochi is home.
  const finds = Math.min(view.max_finds, Math.floor(away / 60 / view.minutes_per_find));
  const { line, gift, say } = useChatter(theme, finds);
  // A critter Mochi hasn't befriended turns up a while into the trip; a
  // friend along for the walk is there from the start.
  const critter = trip.critter;
  const met = !!critter && (critter.companion || away >= (trip.ends_at - trip.started_at) * 0.35);
  const greeting = met && critter && !critter.companion ? `Oh! A ${critter.name.toLowerCase()}! Hello there~` : null;
  useEffect(() => {
    if (greeting) say(greeting);
  }, [greeting, say]);
  const [sign, setSign] = useState(true);
  useEffect(() => {
    setSign(true);
    const id = setTimeout(() => setSign(false), 8000);
    return () => clearTimeout(id);
  }, [trip.place, trip.started_at]);

  const paused = state.walking ? "" : " paused";
  // Near the screen's right edge, the bubble goes on Mochi's other side.
  const sayLeft = state.mochi_x > TRAIL_W - 300;
  // Not drawn at all while hidden, which also stops its animations.
  const style = { "--sky-top": theme.sky[0], "--sky-bottom": theme.sky[1], display: shown ? undefined : "none" } as CSSProperties;

  return (
    <main className={night ? "trail night" : "trail"} style={style}>
      <div className="scene">
        <Sky theme={theme} night={night} paused={paused} />
        <Layers theme={theme} seed={seedOf(trip.place)} paused={paused} />
        <Particles fx={night && theme.fx === "none" && !theme.cave ? "fireflies" : theme.fx} paused={paused} />
      </div>

      {sign && (
        <div className="sign" style={state.mochi_x > 230 ? { right: TRAIL_W - state.mochi_x + 58 } : { left: state.mochi_x + 58 }}>
          {capitalize(trip.place)}
        </div>
      )}
      {line && (
        <div
          className={sayLeft ? "say left" : "say"}
          key={line}
          style={sayLeft ? { right: TRAIL_W - state.mochi_x + 34 } : { left: state.mochi_x + 34 }}
        >
          {line}
        </div>
      )}
      {met && critter && (
        <div
          className={critter.companion ? "critter along" : "critter"}
          key={critter.id}
          style={{ left: state.mochi_x + (critter.companion ? -78 : 40) }}
          title={critter.name}
        >
          <CritterArt id={critter.id} emoji={critter.icon} size={34} />
        </div>
      )}
      {gift > 0 && (
        <div className="gift" key={gift} style={{ left: state.mochi_x - 14 }}>
          🎁 ×{gift}
        </div>
      )}
    </main>
  );
}

function Sky({ theme, night, paused }: { theme: Theme; night: boolean; paused: string }) {
  if (theme.cave) {
    // A rocky ceiling with hanging stalactites instead of the sky.
    let d = `M0 0 L ${TRAIL_W * 3} 0 L ${TRAIL_W * 3} 18`;
    for (let x = TRAIL_W * 3; x > 0; x -= 32) {
      const depth = 16 + ((x * 7) % 23);
      d += ` L ${x - 10} 20 L ${x - 16} ${20 + depth} L ${x - 22} 20`;
    }
    d += " L 0 18 Z";
    return (
      <>
        <div className="sky" />
        <div className={`layer${paused}`} style={{ animationDuration: "60s" }}>
          <svg width={TRAIL_W * 3} height={TRAIL_H} viewBox={`0 0 ${TRAIL_W * 3} ${TRAIL_H}`}>
            <path d={d} fill={theme.far} stroke="#3b2f4a" strokeWidth={1.8} strokeLinejoin="round" opacity={0.9} />
          </svg>
        </div>
      </>
    );
  }
  return (
    <>
      <div className="sky" />
      {night && (
        <svg className="stars" width={TRAIL_W} height={90}>
          {Array.from({ length: 18 }, (_, i) => (
            <circle key={i} cx={(i * 137) % TRAIL_W} cy={14 + ((i * 53) % 60)} r={i % 3 === 0 ? 1.4 : 0.9} style={{ animationDelay: `${(i * 0.7) % 3}s` }} />
          ))}
        </svg>
      )}
      <svg className="light" width={60} height={60} viewBox="-30 -30 60 60">
        {night ? (
          <>
            <circle r={18} fill="#fff8d6" opacity={0.25} />
            <path d="M6 -12 A 13 13 0 1 0 6 12 A 10 10 0 1 1 6 -12 Z" fill="#fff4c2" stroke="#3b2f4a" strokeWidth={1.6} />
          </>
        ) : (
          <>
            <circle r={20} fill="#ffe9a3" opacity={0.35} />
            <circle r={12} fill="#ffd25a" stroke="#3b2f4a" strokeWidth={1.6} />
          </>
        )}
      </svg>
      <div className={`cloud-drift${paused}`}>
        <svg width={70} height={30} viewBox="-30 -24 60 26">
          <SpriteArt kind="cloud" />
        </svg>
      </div>
      <div className={`cloud-drift slow${paused}`}>
        <svg width={50} height={22} viewBox="-30 -24 60 26">
          <SpriteArt kind="cloud" />
        </svg>
      </div>
    </>
  );
}

/** Spreads a row of props across one tile, a little unevenly. */
function spread(props: Prop[], seed: number) {
  const step = TRAIL_W / props.length;
  return props.map((p, i) => {
    const [kind, color] = typeof p === "string" ? [p, undefined] : p;
    return { kind, color, x: step * (i + 0.5) + (((seed + i * 41) % 21) - 10) };
  });
}

/** The far hills, near hills, and the ground, each repeating every tile and sliding at its own speed. */
function Layers({ theme, seed, paused }: { theme: Theme; seed: number; paused: string }) {
  const width = TRAIL_W * 3;
  const tiles = [0, TRAIL_W, TRAIL_W * 2];
  const back = useMemo(() => spread(theme.back, seed), [theme, seed]);
  const props = useMemo(() => spread(theme.props, seed + 3), [theme, seed]);
  const ink = { stroke: "#3b2f4a", strokeWidth: 1.8, strokeLinejoin: "round" as const };
  const midY = (x: number) => hillY(seed + 1, 128, 9, TRAIL_W, x);

  return (
    <>
      <div className={`layer far${paused}`}>
        <svg width={width} height={TRAIL_H} viewBox={`0 0 ${width} ${TRAIL_H}`}>
          {theme.peaks ? (
            <>
              <path d={peaksPath(122, TRAIL_W, width, TRAIL_H)} fill={theme.far} {...ink} opacity={0.85} />
              <path d={snowCaps(122, TRAIL_W, width)} fill="#ffffff" stroke="#3b2f4a" strokeWidth={1.2} strokeLinejoin="round" />
            </>
          ) : (
            <path d={hillPath(seed, 112, 14, TRAIL_W, width, TRAIL_H)} fill={theme.far} {...ink} opacity={0.75} />
          )}
        </svg>
      </div>
      <div className={`layer mid${paused}`}>
        <svg width={width} height={TRAIL_H} viewBox={`0 0 ${width} ${TRAIL_H}`}>
          {tiles.map((off) =>
            back.map((p, i) => (
              <g key={`${off}-${i}`} transform={`translate(${off + p.x} ${midY(p.x) + 3}) scale(0.62)`} opacity={0.9}>
                <SpriteArt kind={p.kind} color={p.color} />
              </g>
            )),
          )}
          <path d={hillPath(seed + 1, 128, 9, TRAIL_W, width, TRAIL_H)} fill={theme.mid} {...ink} />
        </svg>
      </div>
      <div className={`layer near${paused}`}>
        <svg width={width} height={TRAIL_H} viewBox={`0 0 ${width} ${TRAIL_H}`}>
          <rect x={-2} y={GROUND_Y} width={width + 4} height={TRAIL_H - GROUND_Y + 2} fill={theme.ground} {...ink} />
          <rect x={-2} y={GROUND_Y + 7} width={width + 4} height={9} rx={4} fill={theme.path} opacity={0.85} />
          {tiles.map((off) =>
            Array.from({ length: 10 }, (_, i) => (
              <ellipse
                key={`${off}-s${i}`}
                cx={off + i * 64 + ((seed * (i + 3)) % 40)}
                cy={GROUND_Y + 11 + (i % 3)}
                rx={2.4}
                ry={1.4}
                fill="#3b2f4a"
                opacity={0.25}
              />
            )),
          )}
          {tiles.map((off) =>
            props.map((p, i) => (
              <g key={`${off}-${i}`} transform={`translate(${off + p.x} ${GROUND_Y + 2}) scale(1.25)`}>
                <SpriteArt kind={p.kind} color={p.color} />
              </g>
            )),
          )}
        </svg>
      </div>
    </>
  );
}

function Particles({ fx, paused }: { fx: Fx; paused: string }) {
  if (fx === "none") return null;
  return (
    <div className={`fx fx-${fx}${paused}`}>
      {Array.from({ length: 12 }, (_, i) => (
        <span
          key={i}
          style={
            {
              "--x": `${(i * 37 + 11) % 100}%`,
              "--y": `${20 + ((i * 23) % 60)}%`,
              animationDelay: `${-(i * 1.3) % 9}s`,
              animationDuration: `${7 + (i % 4) * 1.5}s`,
            } as CSSProperties
          }
        />
      ))}
    </div>
  );
}

/** A line now and then, and a little cheer each time Mochi finds something. */
function useChatter(theme: Theme, finds: number) {
  const [line, setLine] = useState<string | null>(null);
  const [gift, setGift] = useState(0);
  const seen = useRef(finds);
  const next = useRef(0);

  useEffect(() => {
    if (finds > seen.current) {
      setGift(finds);
      setLine("Ooh, I found something! I'll show you when I'm home.");
    }
    seen.current = finds;
  }, [finds]);

  useEffect(() => {
    const say = () => {
      setLine(theme.lines[next.current % theme.lines.length]);
      next.current += 1;
    };
    const first = setTimeout(say, 4000);
    const id = setInterval(say, 30000);
    return () => {
      clearTimeout(first);
      clearInterval(id);
    };
  }, [theme]);

  // Each line and gift shows for a while, then goes away.
  useEffect(() => {
    if (!line) return;
    const id = setTimeout(() => setLine(null), 7000);
    return () => clearTimeout(id);
  }, [line]);
  useEffect(() => {
    if (!gift) return;
    const id = setTimeout(() => setGift(0), 3000);
    return () => clearTimeout(id);
  }, [gift]);

  const say = useCallback((text: string) => setLine(text), []);
  return { line, gift, say };
}
