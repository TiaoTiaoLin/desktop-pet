/**
 * Drawn scenery for the adventure trail, in Mochi's own style: soft colours
 * with a dark outline. Each sprite stands on (0, 0) and grows upward.
 */

const INK = "#3b2f4a";
const line = { stroke: INK, strokeWidth: 1.8, strokeLinejoin: "round" as const, strokeLinecap: "round" as const };
const TRUNK = "#9a6a48";

export type Sprite =
  | "pine"
  | "oak"
  | "bush"
  | "mushroom"
  | "rock"
  | "flower"
  | "tuft"
  | "crystal"
  | "reed"
  | "lily"
  | "sock"
  | "teapot"
  | "puff"
  | "sunflower"
  | "house"
  | "rose"
  | "fence"
  | "cloud"
  | "boulder"
  | "pot";

/** Overlapping circles drawn as one soft shape: outlines first, then fills. */
function Blob({ circles, color }: { circles: [number, number, number][]; color: string }) {
  return (
    <>
      {circles.map(([x, y, r], i) => (
        <circle key={`o${i}`} cx={x} cy={y} r={r + 0.9} fill={INK} />
      ))}
      {circles.map(([x, y, r], i) => (
        <circle key={`f${i}`} cx={x} cy={y} r={r - 0.9} fill={color} />
      ))}
    </>
  );
}

export function SpriteArt({ kind, color }: { kind: Sprite; color?: string }) {
  switch (kind) {
    case "pine":
      return (
        <g>
          <rect x={-2.5} y={-8} width={5} height={8} fill={TRUNK} {...line} />
          <path d="M0 -50 L 15 -22 L -15 -22 Z" fill={color ?? "#5f9a6e"} {...line} />
          <path d="M0 -38 L 19 -7 L -19 -7 Z" fill={color ?? "#5f9a6e"} {...line} />
          <path d="M-6 -16 L -2 -20 M 5 -28 L 9 -31" stroke="#86c08f" strokeWidth={1.4} strokeLinecap="round" />
        </g>
      );
    case "oak":
      return (
        <g>
          <path d="M-4 0 L -2.5 -20 L 2.5 -20 L 4 0 Z" fill={TRUNK} {...line} />
          <Blob
            circles={[
              [-11, -26, 11],
              [11, -26, 11],
              [0, -38, 14],
              [0, -24, 11],
            ]}
            color={color ?? "#7fb069"}
          />
          <circle cx={-6} cy={-36} r={3} fill="#a6d28c" />
        </g>
      );
    case "bush":
      return (
        <Blob
          circles={[
            [-9, -8, 8],
            [9, -8, 8],
            [0, -13, 10],
          ]}
          color={color ?? "#8cc084"}
        />
      );
    case "mushroom":
      return (
        <g>
          <path d="M-4 0 L -3 -10 L 3 -10 L 4 0 Z" fill="#f6eedc" {...line} />
          <path d="M-13 -9 Q 0 -30 13 -9 Z" fill={color ?? "#e26d6d"} {...line} />
          <circle cx={-5} cy={-15} r={2} fill="#fff" />
          <circle cx={4} cy={-19} r={1.6} fill="#fff" />
          <circle cx={7} cy={-12} r={1.3} fill="#fff" />
        </g>
      );
    case "rock":
      return <path d="M-13 0 Q -14 -11 -3 -13 Q 11 -13 13 0 Z" fill={color ?? "#b5aebb"} {...line} />;
    case "boulder":
      return (
        <g>
          <path d="M-26 0 Q -28 -22 -8 -28 Q 16 -32 26 -10 Q 28 -3 26 0 Z" fill={color ?? "#a3a6ad"} {...line} />
          <path d="M-12 -20 Q -4 -24 4 -22" fill="none" stroke="#c9ccd2" strokeWidth={2} strokeLinecap="round" />
        </g>
      );
    case "flower":
      return (
        <g>
          <path d="M0 0 Q 1 -8 0 -15" fill="none" stroke="#5f9a6e" strokeWidth={2} />
          <path d="M0 -8 Q 5 -10 6 -6" fill="#8cc084" stroke="#5f9a6e" strokeWidth={1} />
          <Blob
            circles={[
              [-3.5, -16, 3],
              [3.5, -16, 3],
              [0, -19.5, 3],
              [0, -12.5, 3],
            ]}
            color={color ?? "#f4a7c0"}
          />
          <circle cx={0} cy={-16} r={2} fill="#f6d65b" />
        </g>
      );
    case "tuft":
      return (
        <path
          d="M-7 0 Q -6 -7 -9 -12 Q -3 -7 -2 0 M -2 0 Q 0 -10 1 -15 Q 3 -8 3 0 M 3 0 Q 6 -6 9 -10 Q 7 -4 7 0"
          fill={color ?? "#7fb069"}
          {...line}
          strokeWidth={1.4}
        />
      );
    case "crystal":
      return (
        <g>
          <path d="M-4 0 L -7 -16 L -1 -30 L 5 -16 L 3 0 Z" fill={color ?? "#b7a6f0"} {...line} />
          <path d="M3 0 L 6 -10 L 11 -15 L 12 -6 L 9 0 Z" fill={color ?? "#b7a6f0"} {...line} />
          <path d="M-1 -26 L -1 -6" stroke="#fff" strokeWidth={1.2} opacity={0.7} />
        </g>
      );
    case "reed":
      return (
        <g>
          <path d="M-3 0 Q -4 -16 -2 -28 M 3 0 Q 4 -12 7 -20" fill="none" stroke="#6b8f4e" strokeWidth={2} />
          <rect x={-4.5} y={-36} width={5} height={11} rx={2.5} fill="#8a5a3c" {...line} strokeWidth={1.4} />
        </g>
      );
    case "lily":
      return (
        <g>
          <ellipse cx={0} cy={-2} rx={13} ry={3.5} fill="#78b07a" {...line} />
          <path d="M-4 -4 L -2 -10 L 0 -5 L 2 -10 L 4 -4 Z" fill={color ?? "#f4b6cf"} {...line} strokeWidth={1.3} />
        </g>
      );
    case "sock":
      return (
        <g transform="rotate(-8)">
          <path d="M-8 -18 L 0 -18 L 0 -7 L 9 -7 Q 14 -3 9 0 L -8 0 Z" fill={color ?? "#f2a65a"} {...line} />
          <path d="M-8 -14 L 0 -14 M -8 -10 L 0 -10" stroke="#fff" strokeWidth={1.8} />
        </g>
      );
    case "teapot":
      return (
        <g>
          <path d="M-14 -6 Q -22 -10 -24 -18" fill="none" stroke={INK} strokeWidth={4.5} strokeLinecap="round" />
          <path d="M-14 -6 Q -22 -10 -24 -18" fill="none" stroke={color ?? "#9fc6d8"} strokeWidth={2.5} strokeLinecap="round" />
          <path d="M12 -18 Q 22 -16 14 -6" fill="none" stroke={INK} strokeWidth={4.5} />
          <path d="M12 -18 Q 22 -16 14 -6" fill="none" stroke={color ?? "#9fc6d8"} strokeWidth={2.5} />
          <ellipse cx={0} cy={-11} rx={15} ry={11} fill={color ?? "#9fc6d8"} {...line} />
          <path d="M-8 -21 Q 0 -27 8 -21" fill={color ?? "#9fc6d8"} {...line} />
          <circle cx={0} cy={-26} r={2.4} fill={color ?? "#9fc6d8"} {...line} />
          <path d="M-8 -12 Q 0 -8 8 -12" fill="none" stroke="#fff" strokeWidth={1.4} opacity={0.8} />
        </g>
      );
    case "puff":
      return (
        <g>
          <path d="M0 0 Q 2 -12 0 -22" fill="none" stroke="#6b8f4e" strokeWidth={1.8} />
          <circle cx={0} cy={-26} r={7} fill="#fffdf4" stroke="#cfc8b8" strokeWidth={1.2} strokeDasharray="1.6 1.6" />
          <circle cx={0} cy={-26} r={1.6} fill="#c9b27a" />
        </g>
      );
    case "sunflower":
      return (
        <g>
          <path d="M0 0 L 0 -34" stroke="#5f9a6e" strokeWidth={2.6} />
          <path d="M0 -14 Q 8 -18 10 -12 Q 4 -10 0 -14 Z" fill="#8cc084" {...line} strokeWidth={1.2} />
          <Blob
            circles={[0, 1, 2, 3, 4, 5, 6, 7].map((i) => [
              Math.cos((i * Math.PI) / 4) * 6,
              -40 + Math.sin((i * Math.PI) / 4) * 6,
              4,
            ])}
            color={color ?? "#f6c945"}
          />
          <circle cx={0} cy={-40} r={4.6} fill="#8a5a3c" {...line} strokeWidth={1.2} />
        </g>
      );
    case "house":
      return (
        <g>
          <path d="M-10 0 L -9 -18 L 9 -18 L 10 0 Z" fill="#f6eedc" {...line} />
          <path d="M-3 0 L -3 -8 Q 0 -11 3 -8 L 3 0 Z" fill="#a8743f" {...line} strokeWidth={1.3} />
          <circle cx={6} cy={-12} r={1.8} fill="#f6d65b" stroke={INK} strokeWidth={1} />
          <path d="M-22 -16 Q 0 -48 22 -16 Z" fill={color ?? "#d9534f"} {...line} />
          <circle cx={-8} cy={-26} r={3} fill="#fff" />
          <circle cx={7} cy={-30} r={2.4} fill="#fff" />
          <circle cx={12} cy={-21} r={1.8} fill="#fff" />
        </g>
      );
    case "rose":
      return (
        <g>
          <Blob
            circles={[
              [-9, -9, 9],
              [9, -9, 9],
              [0, -15, 10],
            ]}
            color="#6f9e6a"
          />
          {[
            [-8, -12],
            [5, -18],
            [9, -8],
            [-2, -6],
          ].map(([x, y], i) => (
            <circle key={i} cx={x} cy={y} r={2.6} fill={color ?? "#e05a6b"} stroke={INK} strokeWidth={1} />
          ))}
        </g>
      );
    case "fence":
      return (
        <g>
          <path d="M-18 -10 L 18 -10 M -18 -18 L 18 -18" stroke={INK} strokeWidth={4.6} strokeLinecap="round" />
          <path d="M-18 -10 L 18 -10 M -18 -18 L 18 -18" stroke={color ?? "#c99a6b"} strokeWidth={2.6} strokeLinecap="round" />
          {[-14, 0, 14].map((x) => (
            <path key={x} d={`M${x - 2.5} 0 L ${x - 2.5} -22 L ${x} -25 L ${x + 2.5} -22 L ${x + 2.5} 0 Z`} fill={color ?? "#c99a6b"} {...line} strokeWidth={1.4} />
          ))}
        </g>
      );
    case "cloud":
      return (
        <Blob
          circles={[
            [-12, -7, 7],
            [12, -7, 7],
            [0, -12, 10],
            [-4, -5, 6],
            [5, -5, 6],
          ]}
          color={color ?? "#ffffff"}
        />
      );
    case "pot":
      return (
        <g>
          <path d="M-9 0 L -11 -14 L 11 -14 L 9 0 Z" fill={color ?? "#d98b5f"} {...line} />
          <rect x={-13} y={-18} width={26} height={5} rx={1.5} fill={color ?? "#d98b5f"} {...line} />
          <path d="M0 -18 Q -2 -28 -8 -32 M 0 -18 Q 3 -30 9 -33 M 0 -18 L 1 -34" fill="none" stroke="#5f9a6e" strokeWidth={2.2} strokeLinecap="round" />
          <circle cx={-8} cy={-32} r={3} fill="#8cc084" stroke={INK} strokeWidth={1} />
          <circle cx={9} cy={-33} r={3} fill="#8cc084" stroke={INK} strokeWidth={1} />
          <circle cx={1} cy={-35} r={3.2} fill="#8cc084" stroke={INK} strokeWidth={1} />
        </g>
      );
  }
}

/** The height of hillPath's skyline at x. */
export function hillY(seed: number, base: number, amp: number, period: number, x: number) {
  const waves = [
    [1 + (seed % 2), amp, seed * 1.7],
    [3 + (seed % 3), amp * 0.45, seed * 2.9],
    [7, amp * 0.15, seed * 0.6],
  ];
  return base - waves.reduce((sum, [k, a, p]) => sum + a * Math.sin((2 * Math.PI * k * x) / period + p), 0);
}

/**
 * A rolling skyline that repeats every `period` px, from x = 0 to `width`,
 * closed down to `bottom`. Whole-number wave counts keep the loop seamless.
 */
export function hillPath(seed: number, base: number, amp: number, period: number, width: number, bottom: number) {
  const y = (x: number) => hillY(seed, base, amp, period, x);
  let d = `M0 ${bottom} L 0 ${y(0).toFixed(1)}`;
  for (let x = 8; x <= width; x += 8) d += ` L ${x} ${y(x).toFixed(1)}`;
  return `${d} L ${width} ${bottom} Z`;
}

/** Jagged mountains (with snowy tops) repeating every `period` px. */
export function peaksPath(base: number, period: number, width: number, bottom: number) {
  const tops: [number, number][] = [
    [60, 48],
    [170, 70],
    [280, 40],
    [400, 62],
    [520, 52],
  ];
  let d = `M0 ${bottom} L 0 ${base}`;
  for (let off = 0; off < width; off += period) {
    for (const [x, h] of tops) d += ` L ${off + x - 50} ${base} L ${off + x} ${base - h} L ${off + x + 50} ${base}`;
  }
  return `${d} L ${width} ${base} L ${width} ${bottom} Z`;
}

/** The snowy caps for peaksPath. */
export function snowCaps(base: number, period: number, width: number) {
  const tops: [number, number][] = [
    [60, 48],
    [170, 70],
    [280, 40],
    [400, 62],
    [520, 52],
  ];
  let d = "";
  for (let off = 0; off < width; off += period) {
    for (const [x, h] of tops) {
      const t = base - h;
      const s = h * 0.28;
      const w = (50 * s) / h;
      d += ` M ${off + x} ${t} L ${off + x + w} ${t + s} L ${off + x + w * 0.3} ${t + s * 0.75} L ${off + x - w * 0.2} ${t + s} L ${off + x - w} ${t + s} Z`;
    }
  }
  return d;
}
