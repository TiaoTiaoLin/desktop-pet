import { Gloss, Shade } from "./Shading";
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useZoomedPage } from "./petSize";
import Strawberry from "./Strawberry";
import type { Kind } from "./HeldItem";
import { lowFpsAnimations } from "./lowFps";
import { useToday, type Holiday, type Season } from "./season";
import { Cottage, isNight, type HomeLook } from "./Home";
import "./Garden.css";
import { CritterArt, DRAWN } from "./Critters";

type Stage = "seed" | "sprout" | "bush" | "flower" | "fruit";
type Plant = { id: number; x: number; kind: Kind; stage: Stage; fruits: number; open: boolean; dormant: boolean };
type GardenSide = "left" | "right";
type GardenSettings = { cottage: boolean; garden_side: GardenSide; garden_compact: boolean };

const COMPACT_MAX_PLANTS = 3;

/** Where fruit hangs on a bush. */
const FRUIT_SPOTS = [
  [-10, -14],
  [10, -17],
  [0, -27],
];

/** Mochi's garden: a click-through strip along the bottom of the screen. */
export default function GardenView() {
  const [planted, setPlants] = useState<Plant[]>([]);
  const size = useZoomedPage();
  // Plants keep their place on the screen at every size, so in this zoomed
  // page their x is divided back.
  const plants = planted.map((p) => ({ ...p, x: p.x / size }));
  const today = useToday();
  const [width, setWidth] = useState(0);
  const [cottage, setCottage] = useState(false);
  const [side, setSide] = useState<GardenSide>("left");
  const [compact, setCompact] = useState(false);
  const [home, setHome] = useState<HomeLook | null>(null);
  const [night, setNight] = useState(isNight);
  const svg = useRef<SVGSVGElement>(null);
  useEffect(() => {
    const el = svg.current;
    if (!el) return;
    const watch = new ResizeObserver(() => setWidth(el.clientWidth));
    watch.observe(el);
    return () => watch.disconnect();
  }, []);

  // Slow, gentle swaying: a few frames a second is plenty, and this window
  // spans the whole screen.
  useEffect(() => lowFpsAnimations(6), []);
  // Garden layout settings (cottage, corner side, compact mode), room look, and dusk.
  useEffect(() => {
    const apply = (s: GardenSettings) => {
      setCottage(s.cottage);
      setSide(s.garden_side ?? "left");
      setCompact(!!s.garden_compact);
    };
    invoke<GardenSettings>("settings_get").then(apply);
    invoke<HomeLook>("home_look").then(setHome);
    const offs = [
      listen<GardenSettings>("settings-changed", (e) => apply(e.payload)),
      listen<HomeLook>("home", (e) => setHome(e.payload)),
    ];
    const clock = setInterval(() => setNight(isNight()), 60_000);
    return () => {
      offs.forEach((off) => off.then((f) => f()));
      clearInterval(clock);
    };
  }, []);
  useEffect(() => {
    const off = listen<Plant[]>("garden", (e) => setPlants(e.payload));
    off.then(() => invoke("pet_ready"));
    return () => {
      off.then((f) => f());
    };
  }, []);

  const season = today?.season;
  const holiday = today?.holiday ?? null;
  const showCottage = cottage && !compact && (side === "left" || width > 0);
  const visiblePlants = compact ? plants.slice(0, COMPACT_MAX_PLANTS) : plants;
  const xs = visiblePlants.map((p) => p.x).sort((a, b) => a - b);
  return (
    <svg ref={svg} className={`garden${season ? ` season-${season}` : ""}${compact ? " compact" : ""}`} aria-hidden>
      {showCottage && (
        <Cottage
          look={home}
          season={season ?? null}
          holiday={holiday}
          night={night}
          x={side === "right" ? width - 40 : 40}
          flip={side === "right"}
        />
      )}
      {!compact && holiday === "christmas" && <Lights xs={xs} />}
      {visiblePlants.map((p, i) => (
        <g key={p.id} transform={compact ? `translate(${p.x} 60) scale(0.85)` : `translate(${p.x} 60)`}>
          <PlantArt plant={p} />
          {!compact && season && <SeasonTouch season={season} i={i} />}
          {!compact && holiday && <HolidayTouch holiday={holiday} i={i} />}
        </g>
      ))}
      {!compact && season && <Falling season={season} xs={xs} />}
      {!compact && today?.snail && width > 0 && <Shelby x={shelbySpot(xs, width, side)} />}
      {!compact && today?.visitor && width > 0 && (
        <FriendVisit id={today.visitor.id} icon={today.visitor.icon} x={friendSpot(xs, width, showCottage, side)} />
      )}
    </svg>
  );
}

/** A little of the season on each mound. */
function SeasonTouch({ season, i }: { season: Season; i: number }) {
  switch (season) {
    case "winter":
      return <path className="snow-cap" d="M-14 -4 C -10 -9, 10 -9, 14 -4 C 8 -2, -8 -2, -14 -4 Z" />;
    case "autumn":
      return (
        <g transform={`translate(${i % 2 ? 16 : -17} -2) rotate(${i % 2 ? 25 : -30})`}>
          <path className="fallen-leaf" d="M0 -4 L 1.5 -1 L 4.5 -2 L 3 1 L 5 3 L 0 2.5 L -5 3 L -3 1 L -4.5 -2 L -1.5 -1 Z" />
        </g>
      );
    case "spring":
      return (
        <g transform={`translate(${i % 2 ? 15 : -15} -3)`}>
          {[0, 72, 144, 216, 288].map((a) => (
            <circle key={a} className="blossom" cx={2 * Math.cos((a * Math.PI) / 180)} cy={2 * Math.sin((a * Math.PI) / 180)} r="1.6" />
          ))}
          <circle className="flower-heart" r="0.9" />
        </g>
      );
    case "summer":
      return <path className="tuft" d={`M${i % 2 ? 14 : -16} -2 l 1 -6 M ${i % 2 ? 16 : -14} -2 l 2 -5 M ${i % 2 ? 12 : -18} -2 l -1 -4`} />;
  }
}

/** Holiday decorations by every other plant. */
function HolidayTouch({ holiday, i }: { holiday: Holiday; i: number }) {
  if (i % 2 === 1) return null;
  switch (holiday) {
    case "halloween":
      return (
        <g transform="translate(-24 -1)">
          <circle className="lantern-glow" cy="-6" r="10" />
          <ellipse className="pumpkin" cy="-6" rx="7" ry="5.5" />
          <path className="jack-face" d="M-4 -8 l 1.5 -2 l 1.5 2 Z M 1 -8 l 1.5 -2 l 1.5 2 Z M -3.5 -4.5 Q 0 -2 3.5 -4.5 Q 0 -3.5 -3.5 -4.5 Z" />
          <path className="stem" d="M0 -11 L 1 -13" />
        </g>
      );
    case "spring_festival":
      return (
        <g transform="translate(-24 0)">
          <path className="stem" d="M0 0 L 0 -30 L 6 -30" />
          <g transform="translate(6 -30)">
            <g className="hang">
              <path className="stem" d="M0 0 L 0 4" />
              <ellipse className="red-lantern" cy="8" rx="5.5" ry="4.5" />
              <path className="lantern-band" d="M-3 4 L 3 4 M -3 12 L 3 12" />
              <path className="tassel" d="M0 12.5 L 0 17" />
            </g>
          </g>
        </g>
      );
    case "new_year":
      return (
        <g transform={`translate(${i % 4 ? 22 : -22} -40)`}>
          <g className="burst" style={{ animationDelay: `${(i % 3) * 0.8}s` }}>
            {Array.from({ length: 8 }, (_, k) => k * 45).map((a) => (
              <line key={a} className="spark" x1="0" y1="0" x2={7 * Math.cos((a * Math.PI) / 180)} y2={7 * Math.sin((a * Math.PI) / 180)} />
            ))}
          </g>
        </g>
      );
    case "christmas":
      return null;
  }
}

/** A string of little lights from plant to plant. */
function Lights({ xs }: { xs: number[] }) {
  if (xs.length < 2) return null;
  const y = 36;
  let d = `M${xs[0]} ${y}`;
  const bulbs: [number, number][] = [];
  for (let i = 1; i < xs.length; i++) {
    const [a, b] = [xs[i - 1], xs[i]];
    d += ` Q ${(a + b) / 2} ${y + 14} ${b} ${y}`;
    for (let t = 0.2; t < 1; t += 0.2) {
      // A point on the sagging curve.
      const x = (1 - t) * (1 - t) * a + 2 * (1 - t) * t * ((a + b) / 2) + t * t * b;
      bulbs.push([x, y + 2 * (1 - t) * t * 14]);
    }
  }
  const colours = ["#e26d6d", "#f6d65b", "#7fc8e8", "#8fd18a"];
  return (
    <g>
      <path className="light-wire" d={d} />
      {bulbs.map(([x, by], k) => (
        <circle key={k} className="bulb" cx={x} cy={by + 3} r="2.4" fill={colours[k % colours.length]} style={{ animationDelay: `${(k % 4) * 0.4}s` }} />
      ))}
    </g>
  );
}

/** Snow, leaves or petals drifting down around the plants. */
function Falling({ season, xs }: { season: Season; xs: number[] }) {
  if (season === "summer" || xs.length === 0) return null;
  return (
    <g className={`falling falling-${season}`}>
      {xs.flatMap((x, i) =>
        [0, 1].map((k) => (
          <g key={`${i}-${k}`} transform={`translate(${x - 24 + k * 22 + (i % 3) * 5} 0)`}>
            <g className="drift" style={{ animationDelay: `${-(i * 1.7 + k * 2.3) % 7}s`, animationDuration: `${6 + ((i + k) % 3)}s` }}>
              {season === "winter" ? (
                <circle className="flake" r="1.6" />
              ) : season === "autumn" ? (
                <path className="fallen-leaf" d="M0 -2.5 C 2.5 -2.5, 3 1, 0 2.5 C -3 1, -2.5 -2.5, 0 -2.5 Z" />
              ) : (
                <ellipse className="blossom" rx="1.8" ry="1.3" />
              )}
            </g>
          </g>
        )),
      )}
    </g>
  );
}

/** Where Shelby sets up: near the opposite edge from the garden corner, clear of the plants (its sign stands to its left). */
function shelbySpot(xs: number[], width: number, side: GardenSide) {
  const clear = (x: number) => xs.every((p) => p < x - 80 || p > x + 40);
  if (side === "right") {
    for (let x = 90; x < width - 60; x += 20) {
      if (clear(x)) return x;
    }
    return 90;
  }
  for (let x = width - 60; x > 90; x -= 20) {
    if (clear(x)) return x;
  }
  return width - 60;
}

/** Where a visiting friend sits: near the garden corner, between the plants. */
function friendSpot(xs: number[], width: number, cottage: boolean, side: GardenSide) {
  const clear = (x: number) => xs.every((p) => Math.abs(p - x) > 40);
  if (side === "right") {
    for (let x = width - (cottage ? 110 : 70); x > 160; x -= 10) {
      if (clear(x)) return x;
    }
    return width - 40;
  }
  for (let x = cottage ? 110 : 70; x < width - 160; x += 10) {
    if (clear(x)) return x;
  }
  return 40;
}

/** A critter friend visiting for the day: it hops about a little, happy to be here. */
function FriendVisit({ id, icon, x }: { id: string; icon: string; x: number }) {
  return (
    <g transform={`translate(${x} 58)`} className="friend-visit">
      <ellipse className="friend-shadow" cx="0" cy="0" rx="9" ry="2" />
      <g className="friend-hop">
        {DRAWN.includes(id) ? (
          <g transform="translate(-14 -27)">
            <CritterArt id={id} size={28} className="in-garden" />
          </g>
        ) : (
          <text className="friend-icon" x="0" y="-2">
            {icon}
          </text>
        )}
      </g>
      <path className="friend-heart" d="M10 -26 C 8.5 -28.5, 5.5 -26, 10 -22.5 C 14.5 -26, 11.5 -28.5, 10 -26 Z" />
    </g>
  );
}

/** Shelby the traveling snail, visiting with its pack of wares. */
function Shelby({ x }: { x: number }) {
  return (
    <g transform={`translate(${x} 58)`} className="shelby">
      <g className="shelby-bob">
        {/* Body */}
        <path className="snail-body" d="M-20 0 C -22 -6, -10 -8, 6 -7 L 14 -14 C 16 -18, 22 -16, 20 -12 L 18 -2 C 18 0, 16 1, 12 1 L -18 1 Z" />
        <path className="stalk" d="M16 -14 L 15 -21 M 19 -13 L 21 -20" />
        <circle className="eye" cx="15" cy="-22" r="1.6" />
        <circle className="eye" cx="21" cy="-21" r="1.6" />
        <path className="smile" d="M16 -8 Q 18 -6 19.5 -8.5" />
        {/* Shell, with a little pack of wares on top */}
        <circle className="snail-shell" cx="-4" cy="-14" r="11" />
        <path className="spiral" d="M-4 -14 C -1 -14, -1 -18, -4 -18 C -9 -18, -9 -10, -4 -9.5 C 3 -9, 4 -20, -3 -21.5" />
        {/* Poking out of the pack: a packet of moonflower seeds and a rolled-up scarf. */}
        <g transform="rotate(-12 -9 -36)">
          <rect className="ware-packet" x="-12.5" y="-42" width="7" height="10" rx="1" />
          <path className="ware-fold" d="M-12.5 -40 L -5.5 -40" />
          <circle className="ware-flower" cx="-9" cy="-36.5" r="1.9" />
          <circle className="ware-heart" cx="-9" cy="-36.5" r="0.7" />
        </g>
        <g transform="rotate(16 -1 -35)">
          <rect className="ware-scarf" x="-3.5" y="-40" width="5" height="9" rx="2.5" />
          <path className="ware-stripe" d="M-2.6 -36.5 L 0.6 -36.5" />
        </g>
        <rect className="pack" x="-14" y="-33" width="16" height="10" rx="2.5" />
        <path className="pack-strap" d="M-14 -28 L 2 -28" />
      </g>
      <g transform="translate(-48 0)">
        <path className="stem" d="M0 0 L 0 -22" />
        <rect className="shop-sign" x="-18" y="-36" width="36" height="14" rx="3" />
        <text className="shop-text" x="0" y="-26">Shelby</text>
      </g>
    </g>
  );
}

function PlantArt({ plant }: { plant: Plant }) {
  const { kind, stage } = plant;
  return (
    <g className={`plant stage-${stage} kind-${kind}${plant.dormant ? " dormant" : ""}`}>
      {stage === "sprout" && (
        <g className="sway">
          <path className="stem" d="M0 -4 L 0 -14" />
          <path className="leaf" d="M0 -12 C -7 -16, -10 -10, -1 -10 Z" />
          <path className="leaf" d="M0 -14 C 7 -19, 10 -12, 1 -12 Z" />
        </g>
      )}
      {stage !== "seed" && stage !== "sprout" && (
        <g className="sway">
          <Grown plant={plant} />
        </g>
      )}
      <ellipse className="mound" cx="0" cy="-2" rx="15" ry="5" />
      <Shade d="M14.500 -1.500 C 13 2, 6 3, 0 3 C -6 3, -11 2, -13.500 0 C -4 1.500, 8 1, 14.500 -1.500 Z" o={0.250} />
      <path className="soil" d="M-8 -3.500 l 2.500 -0.600 M -1 -2 l 2 0.300 M 5 -4 l 2.500 0.500" />
      <path className="grass" d="M-15 1 l -2.500 -4.500 M -13.500 1.500 l 0 -5.500 M 14 1.500 l 0.500 -5 M 15.500 1 l 3 -4" />
    </g>
  );
}

/** A plant past the sprout stage, drawn by kind. */
function Grown({ plant }: { plant: Plant }) {
  const { kind, stage, fruits, open } = plant;
  const flowering = stage === "flower" || (stage === "fruit" && fruits === 0);
  switch (kind) {
    case "tulip":
    case "watermelon":
    case "grapes":
    case "fir":
      return <SeasonPlant plant={plant} />;
    case "strawberry":
    case "blueberry":
      return (
        <>
          <Bush />
          {flowering && (
            <>
              <Flower x={-11} y={-20} />
              <Flower x={10} y={-26} />
            </>
          )}
          {stage === "fruit" &&
            FRUIT_SPOTS.slice(0, fruits).map(([x, y]) =>
              kind === "strawberry" ? (
                <Strawberry key={`${x},${y}`} x={x} y={y} scale={0.75} />
              ) : (
                <Blueberries key={`${x},${y}`} x={x} y={y} />
              ),
            )}
        </>
      );
    case "mint":
      return (
        <>
          {[-9, 0, 9].map((x, i) => (
            <g key={x} transform={`translate(${x} ${-4 - (i === 1 ? 6 : 0)})`}>
              <path className="mint-leaf" d="M0 0 C -8 -2, -8 -12, 0 -14 C 8 -12, 8 -2, 0 0 Z" />
              <path className="vein" d="M0 -1 L 0 -12" />
            </g>
          ))}
          {flowering && <circle className="mint-flower" cx="0" cy="-24" r="2.4" />}
          {stage === "fruit" &&
            [-8, 8].slice(0, fruits).map((x) => (
              <g key={x} transform={`translate(${x} -22)`}>
                <path className="mint-leaf fresh" d="M0 0 C -5 -1, -5 -8, 0 -9 C 5 -8, 5 -1, 0 0 Z" />
              </g>
            ))}
        </>
      );
    case "sunflower": {
      const height = stage === "bush" ? 24 : 40;
      return (
        <>
          <path className="stem thick" d={`M0 -4 L 0 ${-height}`} />
          <path className="leaf" d="M0 -14 C -12 -12, -14 -22, -2 -20 Z" />
          <path className="leaf" d="M0 -22 C 12 -20, 14 -30, 2 -28 Z" />
          {stage === "flower" && <circle className="bud" cx="0" cy={-height} r="4.5" />}
          {stage === "fruit" && (
            <g transform={`translate(0 ${-height - 2})`} className="sunflower-head">
              {Array.from({ length: 12 }, (_, i) => i * 30).map((a) => (
                <ellipse key={a} className="sun-petal" cx="0" cy="-8.5" rx="2.8" ry="5" transform={`rotate(${a})`} />
              ))}
              <circle className="sun-heart" r="5.5" />
            </g>
          )}
        </>
      );
    }
    case "moonflower":
      return (
        <>
          <path className="vine" d="M0 -4 C -8 -12, 8 -18, 0 -28" />
          <path className="leaf dark" d="M-2 -10 C -12 -8, -14 -18, -3 -16 Z" />
          <path className="leaf dark" d="M2 -18 C 12 -16, 14 -26, 3 -24 Z" />
          {(stage === "flower" || (stage === "fruit" && !open)) && <path className="moon-bud" d="M0 -27 C 4 -31, 2 -37, 0 -40 C -2 -37, -4 -31, 0 -27 Z" />}
          {stage === "fruit" && open && (
            <g transform="translate(0 -33)">
              <circle className="moon-glow" r="13" />
              {[0, 72, 144, 216, 288].map((a) => (
                <ellipse key={a} className="moon-petal" cx="0" cy="-5" rx="4" ry="5.5" transform={`rotate(${a})`} />
              ))}
              <circle className="moon-heart" r="2" />
            </g>
          )}
        </>
      );
    case "pumpkin":
      return (
        <>
          <path className="vine" d="M-14 -4 C -8 -10, 6 -10, 14 -4" />
          <path className="leaf" d="M-10 -6 C -20 -10, -18 -22, -6 -14 Z" />
          <path className="leaf" d="M8 -6 C 18 -12, 20 -22, 6 -14 Z" />
          <path className="tendril" d="M14 -4 c 3 -2, 5 -6, 2 -8 c -2 -1, -3 2, -1 2" />
          {stage === "flower" && <path className="pumpkin-flower" d="M0 -10 L -4 -20 L 0 -17 L 4 -20 Z" />}
          {stage === "fruit" && (
            <g transform="translate(0 -11)">
              <ellipse className="pumpkin" rx="13" ry="10" />
              <Shade d="M12.300 -3.500 C 14 5, 6 10, 0 10 C -4.500 10, -8.500 8.500, -11 5.500 C -1 8, 9.500 5, 12.300 -3.500 Z" />
              <Gloss d="M-9.500 -1 Q -9 -4.500 -6.500 -6" />
              <path className="ridge" d="M-5 -9 Q -9 0 -5 9 M 5 -9 Q 9 0 5 9 M 0 -10 L 0 10" />
              <path className="stem" d="M0 -10 Q 1 -14 4 -15" />
            </g>
          )}
        </>
      );
  }
}

/** The season-only plants (the season's look is on the plant group). */
function SeasonPlant({ plant: { kind, stage, fruits, dormant } }: { plant: Plant }) {
  const ripe = stage === "fruit" && !dormant;
  switch (kind) {
    case "tulip":
      return (
        <>
          <path className="leaf" d="M-1 -4 C -12 -10, -10 -22, -2 -14 Z" />
          <path className="leaf" d="M1 -4 C 12 -12, 10 -24, 2 -16 Z" />
          {[-6, 6].slice(0, stage === "bush" ? 0 : 2).map((x, i) => {
            const h = i ? 30 : 26;
            const open = ripe && i < fruits;
            return (
              <g key={x}>
                <path className="stem" d={`M0 -4 Q ${x / 2} ${-h / 2} ${x} ${-h}`} />
                <g transform={`translate(${x} ${-h})`}>
                  {open ? (
                    <path className="tulip" d="M-5 0 C -6 -8, -4 -11, -2.5 -9 L 0 -12 L 2.5 -9 C 4 -11, 6 -8, 5 0 C 3 3, -3 3, -5 0 Z" />
                  ) : (
                    <path className="tulip-bud" d="M-3 0 C -3 -6, 3 -6, 3 0 C 2 2, -2 2, -3 0 Z" />
                  )}
                </g>
              </g>
            );
          })}
        </>
      );
    case "watermelon":
      return (
        <>
          <path className="vine" d="M-16 -4 C -8 -9, 8 -9, 16 -4" />
          <path className="leaf" d="M-12 -6 C -22 -10, -20 -20, -8 -13 Z" />
          <path className="leaf" d="M10 -6 C 20 -11, 22 -20, 8 -13 Z" />
          {stage === "flower" && <circle className="melon-flower" cx="0" cy="-12" r="3" />}
          {stage === "fruit" && (
            <g transform="translate(0 -14)">
              <ellipse className="watermelon" rx="14" ry="9.5" />
              <Shade d="M13.300 -3 C 15 5, 6 9.500, 0 9.500 C -5 9.500, -9.500 8, -12 5 C -1 7.500, 10 5, 13.300 -3 Z" />
              <path className="melon-stripes" d="M-9 -6 Q -11 0 -9 6 M -3 -9 Q -5 0 -3 9 M 3 -9 Q 5 0 3 9 M 9 -6 Q 11 0 9 6" />
            </g>
          )}
        </>
      );
    case "grapes":
      return (
        <>
          <path className="stem thick vine-wood" d="M-6 -4 L -6 -30 L 10 -30" />
          <path className="leaf" d="M-6 -30 C -16 -36, -14 -46, -4 -38 Z" />
          <path className="leaf" d="M4 -30 C 8 -40, 18 -38, 10 -30 Z" />
          {stage === "flower" && <circle className="mint-flower" cx="6" cy="-25" r="2.2" />}
          {ripe &&
            [-2, 12].slice(0, fruits).map((x) => (
              <g key={x} transform={`translate(${x} -24)`}>
                {[
                  [-2.5, 0],
                  [2.5, 0],
                  [0, 4],
                  [-2.5, 7.5],
                  [2.5, 7.5],
                  [0, 11],
                ]
                  .slice(0, 6)
                  .map(([cx, cy]) => (
                    <circle key={`${cx},${cy}`} className="grape" cx={cx} cy={cy} r="2.4" />
                  ))}
                <Gloss d="M-3.500 -0.500 l 0.600 -0.700 M 1.500 -0.500 l 0.600 -0.700 M -1 3.500 l 0.600 -0.700 M -3.500 7 l 0.600 -0.700 M 1.500 7 l 0.600 -0.700" w={1} />
              </g>
            ))}
        </>
      );
    case "fir": {
      const tall = stage === "bush" ? 0.7 : 1;
      return (
        <g transform={`scale(${tall})`}>
          <rect className="trunk" x="-2.5" y="-9" width="5" height="6" />
          <path className="fir" d="M0 -46 L 10 -30 L 5 -30 L 14 -18 L 8 -18 L 16 -8 L -16 -8 L -8 -18 L -14 -18 L -5 -30 L -10 -30 Z" />
          <Shade d="M0 -46 L 10 -30 L 5 -30 L 14 -18 L 8 -18 L 16 -8 L 3 -8 Z" />
          {ripe && fruits > 0 && (
            <g transform="translate(16 -11) rotate(20)">
              <ellipse className="cone" rx="3" ry="4.2" />
            </g>
          )}
          {stage === "flower" && <circle className="fir-star" cx="0" cy="-47" r="2" />}
        </g>
      );
    }
    default:
      return null;
  }
}

function Bush() {
  return (
    <>
      <path className="leaf" d="M0 -4 C -20 -6, -20 -22, -4 -18 Z" />
      <path className="leaf" d="M0 -4 C 20 -6, 20 -24, 4 -19 Z" />
      <path className="leaf" d="M0 -6 C -10 -26, 10 -34, 2 -8 Z" />
      <path className="vein" d="M-2 -7 Q -8 -9 -11 -13 M 2 -7 Q 8 -9 11 -14 M 1 -9 Q 0 -17 1.500 -22" />
    </>
  );
}

function Blueberries({ x, y }: { x: number; y: number }) {
  return (
    <g transform={`translate(${x} ${y})`}>
      <circle className="blueberry" cx="-2.5" cy="1" r="3" />
      <circle className="blueberry" cx="2.5" cy="1" r="3" />
      <circle className="blueberry" cx="0" cy="-3" r="3" />
      <Gloss d="M-4.200 0.500 q 0.200 -0.900 0.900 -1.200 M 0.800 0.500 q 0.200 -0.900 0.900 -1.200 M -1.700 -3.500 q 0.200 -0.900 0.900 -1.200" w={0.900} />
    </g>
  );
}

function Flower({ x, y }: { x: number; y: number }) {
  return (
    <g transform={`translate(${x} ${y})`}>
      {[0, 72, 144, 216, 288].map((a) => (
        <circle key={a} className="petal" cx={3.2 * Math.cos((a * Math.PI) / 180)} cy={3.2 * Math.sin((a * Math.PI) / 180)} r="2.4" />
      ))}
      <circle className="flower-heart" r="1.8" />
    </g>
  );
}
