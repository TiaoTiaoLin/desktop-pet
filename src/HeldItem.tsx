import Strawberry from "./Strawberry";
import "./HeldItem.css";

/** A kind of plant in Mochi's garden (matches garden::Kind in Rust). */
export type Kind = "strawberry" | "blueberry" | "mint" | "sunflower" | "moonflower" | "pumpkin";

/** Seed colours, for seeds Mochi carries to plant. */
const SEED_FILL: Record<Kind, string> = {
  strawberry: "#f4d35e",
  blueberry: "#5a4636",
  mint: "#6b8f4e",
  sunflower: "#4a4a4a",
  moonflower: "#f3effa",
  pumpkin: "#f1e3c2",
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
        </g>
      );
    case "moonflower":
      return (
        <g>
          <circle className="gi-glow" r="9" />
          <path className="gi-petal" d="M0 -8 C 7 -6, 7 6, 0 8 C -7 6, -7 -6, 0 -8 Z" />
        </g>
      );
    case "pumpkin":
      return (
        <g>
          <ellipse className="gi-pumpkin" cx="0" cy="1" rx="10" ry="8" />
          <path className="gi-ridge" d="M-4 -6 Q -7 1 -4 8 M 4 -6 Q 7 1 4 8 M 0 -7 L 0 9" />
          <path className="gi-stem" d="M0 -7 Q 1 -11 3 -12" />
        </g>
      );
    default:
      return <Seed kind={kind} />;
  }
}
