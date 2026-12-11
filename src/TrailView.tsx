import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./Trail.css";

type Trip = { kind: "focus" | "explore"; started_at: number; ends_at: number; place: string };
type View = { trip: Trip | null; minutes_per_find: number; max_finds: number };
/** From the pet loop: whether Mochi is walking, and where its feet are in this strip. */
type TrailState = { walking: boolean; mochi_x: number };

type Theme = {
  /** Things passing by along the path. */
  props: string[];
  /** What Mochi says on the way. */
  lines: string[];
};

const THEMES: Record<string, Theme> = {
  "the mossy woods": {
    props: ["🌲", "🌳", "🍄", "🌲", "🌿", "🌳"],
    lines: ["So much moss… it's like walking on pillows.", "I heard an owl! Or a very sleepy squirrel.", "Tree, tree, tree… oh! Another tree."],
  },
  "a puddle as big as a lake": {
    props: ["💧", "🪷", "🦆", "💧", "🌾"],
    lines: ["Splish! Splash! I'm a sailor now.", "A duck waved at me. I waved back.", "I can see myself in the water. Hello, me!"],
  },
  "the windowsill jungle": {
    props: ["🪴", "🌵", "🪴", "🌱", "🪟"],
    lines: ["The cactus says hi. Carefully.", "This plant is a whole forest when you're small.", "Sunbeam! Stopping for one tiny second…"],
  },
  "a sleepy meadow": {
    props: ["🌼", "🌾", "🦋", "🌼", "🌷"],
    lines: ["Yaaawn… this meadow is very good at being sleepy.", "A butterfly! Come back, butterfly!", "The grass is tickly."],
  },
  "the far end of the garden": {
    props: ["🌻", "🥕", "🪨", "🌷", "🐌"],
    lines: ["A snail race! I'm winning. Barely.", "The garden goes on forever from down here.", "I'll bring something nice back, promise."],
  },
  "a hill shaped like a cloud": {
    props: ["☁️", "🌼", "🪨", "☁️", "🌱"],
    lines: ["Up, up, up the fluffy hill!", "From here I can see… more hill.", "It's soft like a real cloud. Almost."],
  },
  "the old teapot cave": {
    props: ["🫖", "🪨", "🍵", "🕯️", "🪨"],
    lines: ["It still smells a little like tea in here.", "Echo! …echo… …echo…", "Tiptoe, tiptoe. Teapots might be sleeping."],
  },
  "the dandelion fields": {
    props: ["🌼", "🌼", "🌾", "🌼", "🦋"],
    lines: ["Fwoo! Wishes everywhere!", "I made a wish. It's a secret.", "The fluff is in my nose… achoo!"],
  },
  "a mushroom village": {
    props: ["🍄", "🏠", "🍄", "🐞", "🍄"],
    lines: ["The mushroom houses are just my size!", "A ladybug gave me directions. I think.", "Knock knock! Nobody home. Just mushrooms."],
  },
  "the creek of lost socks": {
    props: ["🧦", "🪨", "🧦", "🐟", "🌾"],
    lines: ["A striped sock! And another one, not matching.", "So this is where they all go.", "A fish swam by. It had a sock too."],
  },
  "the crystal caves": {
    props: ["💎", "🪨", "✨", "💎", "🔮"],
    lines: ["Everything sparkles in here!", "My reflection is in every crystal. So many Mochis.", "Shh… the crystals are humming."],
  },
  "the golden forest": {
    props: ["🍂", "🌳", "🍁", "🍂", "🌻"],
    lines: ["Crunchy leaves! Crunch, crunch, crunch.", "Everything is golden, even me a bit.", "Sunflowers waved at me!"],
  },
  "the moonlit pond": {
    props: ["🪷", "🌙", "🐸", "✨", "🪷"],
    lines: ["The moon is in the pond. I'll leave it there.", "A frog said ribbit. I said ribbit back.", "Moonflowers glow when nobody's looking."],
  },
  "the locked garden gate": {
    props: ["🌹", "🗝️", "🌿", "🧱", "🌹"],
    lines: ["The tiny key fits! Creeeak…", "Nobody's been in here for ages.", "Secret roses! Shh."],
  },
  "the mountain top": {
    props: ["⛰️", "🪨", "🌲", "🦅", "🪨"],
    lines: ["So high up! Everything below looks tiny.", "The wind is strong, but so am I.", "I can see all the way home from here!"],
  },
  "the cloud island": {
    props: ["☁️", "🌈", "✨", "☁️", "🕊️"],
    lines: ["I'm walking on a cloud! A real one!", "A rainbow! Right there!", "Everything is soft and floaty up here."],
  },
};
/** The strip's width (pet::TRAIL_SIZE). */
const TRAIL_W = 640;

const FALLBACK = THEMES["a sleepy meadow"];

function capitalize(text: string) {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/**
 * The place going by while Mochi walks a trip on the taskbar (adventure
 * mode): a click-through strip behind Mochi, faded at both ends.
 */
export default function TrailView() {
  const [view, setView] = useState<View | null>(null);
  const [state, setState] = useState<TrailState>({ walking: true, mochi_x: 320 });
  const [now, setNow] = useState(() => Date.now() / 1000);

  useEffect(() => {
    invoke<View>("adventure_view").then(setView);
    const offs = [
      listen<View>("adventure-changed", (e) => setView(e.payload)),
      listen<TrailState>("trail", (e) => setState(e.payload)),
    ];
    const id = setInterval(() => setNow(Date.now() / 1000), 1000);
    return () => {
      clearInterval(id);
      offs.forEach((off) => off.then((f) => f()));
    };
  }, []);

  const trip = view?.trip;
  if (!view || !trip) return <main className="trail" />;
  return <Scene view={view} trip={trip} state={state} now={now} />;
}

function Scene({ view, trip, state, now }: { view: View; trip: Trip; state: TrailState; now: number }) {
  const theme = THEMES[trip.place] ?? FALLBACK;
  const away = Math.max(0, Math.min(now, trip.ends_at) - trip.started_at);
  // One find every few minutes; what it is stays a surprise until Mochi is home.
  const finds = Math.min(view.max_finds, Math.floor(away / 60 / view.minutes_per_find));
  const { line, gift } = useChatter(theme, finds);
  const [sign, setSign] = useState(true);
  useEffect(() => {
    setSign(true);
    const id = setTimeout(() => setSign(false), 8000);
    return () => clearTimeout(id);
  }, [trip.place, trip.started_at]);

  // The row three times over, in a strip twice as wide, so the loop is seamless.
  const row = [...theme.props, ...theme.props, ...theme.props];
  const paused = state.walking ? "" : " paused";
  // Near the screen's right edge, the bubble goes on Mochi's other side.
  const sayLeft = state.mochi_x > TRAIL_W - 300;
  return (
    <main className="trail">
      <div className={`layer far${paused}`}>
        {[...row, ...row].map((p, i) => (
          <span key={i}>{p}</span>
        ))}
      </div>
      <div className={`layer near${paused}`}>
        {[...row, ...row].map((p, i) => (
          <span key={i} style={{ marginBottom: `${(i * 5) % 9}px` }}>
            {p}
          </span>
        ))}
      </div>
      <div className={`path${paused}`} />

      {sign && (
        <div className="sign" style={{ left: Math.max(8, state.mochi_x - 160) }}>
          🥾 {capitalize(trip.place)}
        </div>
      )}
      {line && (
        <div className={sayLeft ? "say left" : "say"} key={line} style={sayLeft ? { right: TRAIL_W - state.mochi_x + 34 } : { left: state.mochi_x + 34 }}>
          {line}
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

  return { line, gift };
}
