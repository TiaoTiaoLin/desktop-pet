import { Gloss, Shade } from "./Shading";
import Strawberry from "./Strawberry";
import "./HeldItem.css";

/** A kind of plant in Mochi's garden (matches garden::Kind in Rust). */
export type Kind = "strawberry" | "blueberry" | "mint" | "sunflower" | "moonflower" | "pumpkin" | "tulip" | "watermelon" | "grapes" | "fir";

/** Seed colours, for seeds Mochi carries to plant. */
const SEED_FILL: Record<Kind, string> = {
  strawberry: "#f4d35e",
  blueberry: "#5a4636",
  mint: "#6b8f4e",
  sunflower: "#4a4a4a",
  moonflower: "#f3effa",
  pumpkin: "#f1e3c2",
  tulip: "#c98a5a",
  watermelon: "#2f2a2a",
  grapes: "#8a6a4a",
  fir: "#7a5a3a",
};

/**
 * Something from the garden in Mochi's hands, centred on (x, y): a fruit to
 * eat, a sprig or petal to pack, or a seed to plant.
 */
export default function HeldItem({ kind, seed = false, x = 0, y = 0, scale = 1 }: { kind: Kind; seed?: boolean; x?: number; y?: number; scale?: number }) {
  if (kind === "strawberry" && !seed) return <Strawberry x={x} y={y} scale={scale} />;
  return (
    <g className="held-item" transform={`translate(${x} ${y}) scale(${scale})`}>
      {seed ? <Seed kind={kind} /> : <Produce kind={kind} />}
    </g>
  );
}

function Seed({ kind }: { kind: Kind }) {
  return (
    <g>
      <path className="gi-seed" fill={SEED_FILL[kind]} d="M0 -7 C 6 -3, 6 5, 0 7 C -6 5, -6 -3, 0 -7 Z" />
      {kind === "sunflower" && <path className="gi-stripe" d="M0 -5 L 0 5 M -2.5 -3 L -2.5 4 M 2.5 -3 L 2.5 4" />}
      {kind === "moonflower" && <circle className="gi-glint" cx="-1.5" cy="-2" r="1.3" />}
    </g>
  );
}

function Produce({ kind }: { kind: Kind }) {
  switch (kind) {
    case "blueberry":
      return (
        <g>
          {[
            [-4, 2],
            [4, 2],
            [0, -4],
          ].map(([cx, cy]) => (
            <g key={`${cx},${cy}`}>
              <circle className="gi-blueberry" cx={cx} cy={cy} r="4.4" />
              <Shade d={`M${cx + 3.900} ${cy - 1} A 4 4 0 0 1 ${cx - 2.800} ${cy + 2.800} Q ${cx + 2.500} ${cy + 2.800} ${cx + 3.900} ${cy - 1} Z`} o={0.250} />
              <Gloss d={`M${cx - 2.600} ${cy + 0.200} q 0 -1.200 0.700 -1.900`} w={1.100} />
              <path className="gi-crown" d={`M${cx - 1.2} ${cy - 2.6} L ${cx} ${cy - 1.6} L ${cx + 1.2} ${cy - 2.6}`} />
            </g>
          ))}
        </g>
      );
    case "mint":
      return (
        <g>
          <path className="gi-stem" d="M0 8 L 0 -6" />
          <path className="gi-mint" d="M0 -2 C -9 -4, -9 -12, 0 -10 Z" />
          <path className="gi-mint" d="M0 2 C 9 0, 9 -8, 0 -6 Z" />
          <path className="gi-mint" d="M0 -8 C -4 -15, 4 -15, 0 -8 Z" />
          <path d="M-1.500 -5 L -5.500 -8 M 1.500 -1 L 5.500 -4 M 0 -9.500 L 0 -12" stroke="#5f9c57" strokeWidth="1" strokeLinecap="round" fill="none" />
        </g>
      );
    case "moonflower":
      return (
        <g>
          <circle className="gi-glow" r="9" />
          <path className="gi-petal" d="M0 -8 C 7 -6, 7 6, 0 8 C -7 6, -7 -6, 0 -8 Z" />
          <Shade d="M2.500 -6.500 C 7 -2, 6 5, 0 8 C 3 3.500, 4 -1.500, 2.500 -6.500 Z" o={0.100} />
          <path d="M0 5.500 Q -1 0 0 -4.500" stroke="#c9bfe0" strokeWidth="1" strokeLinecap="round" fill="none" />
        </g>
      );
    case "pumpkin":
      return (
        <g>
          <ellipse className="gi-pumpkin" cx="0" cy="1" rx="10" ry="8" />
          <Shade d="M9.300 -2 C 11 5, 5 9, 0 9 C -3.500 9, -6.500 8, -8.200 6 C -1 7.500, 7 5, 9.300 -2 Z" />
          <Gloss d="M-7 0 Q -6.800 -2.800 -5 -4" />
          <path className="gi-ridge" d="M-4 -6 Q -7 1 -4 8 M 4 -6 Q 7 1 4 8 M 0 -7 L 0 9" />
          <path className="gi-stem" d="M0 -7 Q 1 -11 3 -12" />
        </g>
      );
    case "tulip":
      return (
        <g>
          <path className="gi-stem" d="M0 9 L 0 0" />
          <path className="gi-tulip" d="M-5 -1 C -6 -8, -4 -11, -2.5 -9 L 0 -12 L 2.5 -9 C 4 -11, 6 -8, 5 -1 C 3 2, -3 2, -5 -1 Z" />
          <Shade d="M2.500 -9 C 4 -11, 6 -8, 5 -1 C 4 1, 1.500 1.300, 0 1.200 C 2.500 -1.500, 3 -5, 2.500 -9 Z" />
          <path d="M0 -11 Q -2.500 -5 0 1" stroke="#c9587c" strokeWidth="1" fill="none" />
          <path className="gi-mint" d="M0 8 C -7 7, -8 2, -6 0 C -3 1, -0.500 4, 0 8 Z" />
        </g>
      );
    case "watermelon":
      return (
        <g>
          <path className="gi-melon-rind" d="M-10 -2 A 10 10 0 0 0 10 -2 Z" />
          <path className="gi-melon" d="M-8 -2 A 8 8 0 0 0 8 -2 Z" />
          <path d="M-8.800 -2 A 8.800 8.800 0 0 0 8.800 -2" stroke="#e9f5cf" strokeWidth="1.300" fill="none" />
          <Shade d="M6 -2 L 10 -2 A 10 10 0 0 1 -3 7.500 C 3 6.500, 6 3, 6 -2 Z" />
          {[-4, 0, 4].map((x) => (
            <ellipse key={x} className="gi-pip" cx={x} cy={x === 0 ? 2.5 : 1} rx="0.8" ry="1.2" />
          ))}
        </g>
      );
    case "grapes":
      return (
        <g>
          <path className="gi-stem" d="M0 -9 L 0 -6" />
          {[
            [-4, -4],
            [0, -4],
            [4, -4],
            [-2, 0],
            [2, 0],
            [0, 4],
          ].map(([cx, cy]) => (
            <g key={`${cx},${cy}`}>
              <circle className="gi-grape" cx={cx} cy={cy} r="2.8" />
              <circle cx={cx - 0.900} cy={cy - 0.900} r="0.800" fill="#fff" opacity="0.750" />
            </g>
          ))}
        </g>
      );
    case "fir":
      // A pinecone from under the fir.
      return (
        <g>
          <path d="M0 -7 Q 0 -10 2 -11.5" stroke="#3b2f4a" strokeWidth="1.8" strokeLinecap="round" fill="none" />
          {[[8, 2.6], [4.2, 5], [0, 5.8], [-4, 4.4]].map(([y, w], row) => (
            <g key={y}>
              {(row % 2 ? [-1, 1] : [-1.1, 0, 1.1]).map((k) => (
                <path key={k} className="gi-cone" style={{ strokeWidth: 0.9 }} d={`M${k * w * 0.62 - 2.7} ${y - 4} Q ${k * w * 0.62 - 2.9} ${y} ${k * w * 0.62} ${y + 0.8} Q ${k * w * 0.62 + 2.9} ${y} ${k * w * 0.62 + 2.7} ${y - 4} Z`} />
              ))}
            </g>
          ))}
          <path className="gi-cone" d="M-3.6 -4.500 Q -3 -8.500 0 -8.500 Q 3 -8.500 3.600 -4.500 Q 0 -3 -3.600 -4.500 Z" />
        </g>
      );
    default:
      return <Seed kind={kind} />;
  }
}
