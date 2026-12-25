import type { CSSProperties } from "react";
import { Gloss, Shade } from "./Shading";
import Strawberry from "./Strawberry";

/** What Mochi shows off with, in its own coordinates (see App.css, "More tricks"). */
const INK = "#3b2f4a";
const ink = { stroke: INK, strokeWidth: 2, strokeLinejoin: "round" as const, strokeLinecap: "round" as const };

export function Bubblegum() {
  return (
    <g>
      <g className="gum">
        <circle cx="38" cy="58" r="17" fill="#ff9ec4" fillOpacity="0.92" {...ink} />
        <Shade d="M54.500 54 A 17 17 0 0 1 24 67.500 C 38 71, 51 66, 54.500 54 Z" o={0.13} />
        <Gloss d="M26 55 Q 27 48 33 45.500" w={2.6} />
        <circle cx="38" cy="44.500" r="1.200" fill="#fff" />
      </g>
      <g className="gum-splat">
        <path d="M44 56 C 40 50, 48 50, 50 53 C 54 48, 58 50, 58 54 C 65 53, 66 59, 61 61 C 64 67, 57 68, 55 64 C 52 70, 46 67, 48 62 C 42 64, 40 59, 44 56 Z" fill="#ff9ec4" {...ink} />
        <Gloss d="M49 56 q 1.500 -1.500 3 -1.200" />
      </g>
      <g className="gum-bits" stroke="#f06f9f" strokeWidth="2.600" strokeLinecap="round">
        {[[-15, -13], [-19, 1], [-14, 14], [3, -18], [4, 18], [14, -14]].map(([dx, dy]) => (
          <path key={`${dx},${dy}`} d={`M${38 + dx * 0.8} ${58 + dy * 0.8} l ${dx * 0.3} ${dy * 0.3}`} style={{ "--dx": `${dx * 0.7}px`, "--dy": `${dy * 0.7}px` } as CSSProperties} />
        ))}
      </g>
    </g>
  );
}

export function Juggling() {
  return (
    <g>
      {[0, 1, 2].map((i) => (
        <g key={i} className="juggled" style={{ animationDelay: `${-0.4 * i}s` }}>
          <Strawberry scale={0.95} />
        </g>
      ))}
    </g>
  );
}

/** The hoop's two halves: `back` goes behind Mochi. */
export function Hoop({ back = false }: { back?: boolean }) {
  const d = back ? "M2 76 A 58 13 0 0 1 118 76" : "M118 76 A 58 13 0 0 1 2 76";
  return (
    <g className="hoop">
      <path d={d} fill="none" stroke={INK} strokeWidth="7" strokeLinecap="round" />
      <path d={d} fill="none" stroke="#ffd35c" strokeWidth="3.600" strokeLinecap="round" />
      <path d={d} fill="none" stroke="#f0718a" strokeWidth="3.600" strokeDasharray="9 11" />
      {!back && <Gloss d="M30 86.500 Q 40 88.400 52 88.900" w={1.3} />}
    </g>
  );
}

/**
 * Sipping tea. Mochi's side arms hide (App.css), and these reach from its
 * shoulders to the paws on the cup instead, swinging and stretching in step
 * with the cup (tea-arm-l and tea-arm-r) so the paws never come loose.
 * An arm is drawn pointing straight down, 20 units from the shoulder to the
 * paw, and only transformed: no animated shapes, which WebKit can't do.
 */
function TeaArm({ side }: { side: "l" | "r" }) {
  const x = side === "l" ? 16 : 104;
  return (
    <g className={`tea-arm tea-arm-${side}`}>
      <ellipse className="skin" cx={x} cy="68" rx="6.500" ry="13" />
    </g>
  );
}

export function Teacup() {
  return (
    <>
    <TeaArm side="l" />
    <TeaArm side="r" />
    <g className="teacup">
      <g className="tea-steam">
        <path d="M44 58 q -4 -4 0 -8 q 4 -4 0 -8" />
        <path d="M56 58 q -4 -4 0 -8 q 4 -4 0 -8" />
      </g>
      <path d="M66 68 h 4 a 5 5 0 0 1 0 10 h -7" fill="none" {...ink} strokeWidth="2.400" />
      <path d="M33 64 H 67 V 71 C 67 80, 61 84, 55 84 H 45 C 39 84, 33 80, 33 71 Z" fill="#fff6e3" {...ink} />
      <path d="M33 64 H 67 V 67.500 H 33 Z" fill="#c98d5a" {...ink} strokeWidth="1.600" />
      <Shade d="M59 67.500 H 67 V 71 C 67 80, 61 84, 55 84 H 50 C 57 80, 59 75, 59 67.500 Z" />
      <path d="M50 79 S 44.500 76 44.500 72.800 A 2.900 2.900 0 0 1 50 71.500 A 2.900 2.900 0 0 1 55.500 72.800 C 55.500 76, 50 79, 50 79 Z" fill="#f0718a" />
      <Gloss d="M37 71 Q 37.500 76 40.500 79" />
      {/* The paws: one on the cup, one on its handle. */}
      {[[33, 78], [72, 74]].map(([x, y]) => (
        <ellipse key={x} className="skin" cx={x} cy={y} rx="6.500" ry="6" />
      ))}
    </g>
    </>
  );
}

export function PaperPlane() {
  return (
    <g className="loop-plane">
      <path d="M15 0 L -12 -9 L -6 0 Z" fill="#fff" {...ink} strokeWidth="1.700" />
      <path d="M15 0 L -6 0 L -9 8 Z" fill="#dbe7f5" {...ink} strokeWidth="1.700" />
      <path d="M15 0 L -6 0 L -12 4 Z" fill="#f3f8ff" {...ink} strokeWidth="1.700" />
      <path d="M-8.500 -6.500 L -3 -4.700" stroke="#f0718a" strokeWidth="1.500" strokeLinecap="round" />
    </g>
  );
}

/** A big leaf, held up by its stem: Mochi's parachute. */
export function Parachute() {
  return (
    <g>
      <path d="M8 50 Q 20 8 60 -22 M 112 50 Q 100 8 60 -22" fill="none" stroke={INK} strokeWidth="2" strokeLinecap="round" />
      <path d="M-4 -14 C 6 -56, 114 -56, 124 -14 C 108 -24, 96 -22, 84 -14 C 74 -24, 46 -24, 36 -14 C 24 -22, 12 -24, -4 -14 Z" fill="#8fd18a" {...ink} strokeWidth="2.600" />
      <Shade d="M84 -43 C 106 -40, 120 -30, 124 -14 C 108 -24, 96 -22, 84 -14 C 80 -18, 74 -20, 68 -21 C 82 -25, 88 -33, 84 -43 Z" />
      <path d="M60 -45 V -22 M 60 -40 Q 40 -36 36 -16 M 60 -40 Q 80 -36 84 -16 M 58 -43 Q 18 -40 6 -20 M 62 -43 Q 102 -40 114 -20" fill="none" stroke="#5f9c57" strokeWidth="1.600" strokeLinecap="round" />
      <Gloss d="M14 -30 Q 22 -39 36 -42" w={2.4} />
    </g>
  );
}
