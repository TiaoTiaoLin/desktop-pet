// Hand-piped ink: outlines are filled ribbons whose width and position drift along the edge.
// Everything is seeded, so a shape always draws the same way (still lines, no boiling).

export type Pt = [number, number];

export function rng(seed: number) {
  let s = (seed >>> 0) || 1;
  return () => {
    s ^= s << 13; s ^= s >>> 17; s ^= s << 5;
    return (s >>> 0) / 4294967296;
  };
}

export function hash(str: string) {
  let h = 2166136261;
  for (let i = 0; i < str.length; i++) h = Math.imul(h ^ str.charCodeAt(i), 16777619);
  return h >>> 0;
}

/** Smooth noise in [-1, 1]. With `period`, it loops exactly over that length. */
export function noise(seed: number, wavelength: number, period?: number) {
  const r = rng(seed);
  const comps = [1, 1.9, 3.1].map((m, i) => {
    let f = (Math.PI * 2 * m) / wavelength;
    if (period) f = (Math.PI * 2 * Math.max(1, Math.round((period * f) / (Math.PI * 2)))) / period;
    return { f, ph: r() * Math.PI * 2, a: [1, 0.4, 0.15][i] };
  });
  return (s: number) => (comps[0].a * Math.sin(comps[0].f * s + comps[0].ph) + comps[1].a * Math.sin(comps[1].f * s + comps[1].ph) + comps[2].a * Math.sin(comps[2].f * s + comps[2].ph)) / 1.55;
}

export interface InkOpts {
  width: number;
  seed: number;
  closed?: boolean;
  /** How far the line drifts off its path, px. */
  jitter?: number;
  /** Width variation, 0..1. */
  vary?: number;
  /** Arc-length params per point; keeps wobble stable when only part of an edge is drawn. */
  s?: number[];
}

const f1 = (n: number) => Math.round(n * 10) / 10;

function arcLengths(pts: Pt[], closed: boolean) {
  const s = [0];
  for (let i = 1; i < pts.length; i++) s.push(s[i - 1] + Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]));
  const L = closed ? s[s.length - 1] + Math.hypot(pts[0][0] - pts[pts.length - 1][0], pts[0][1] - pts[pts.length - 1][1]) : s[s.length - 1];
  return { s, L };
}

function normals(pts: Pt[], closed: boolean) {
  const n = pts.length;
  return pts.map((_, i) => {
    const a = pts[closed ? (i - 1 + n) % n : Math.max(0, i - 1)];
    const b = pts[closed ? (i + 1) % n : Math.min(n - 1, i + 1)];
    const tx = b[0] - a[0], ty = b[1] - a[1];
    const l = Math.hypot(tx, ty) || 1;
    return [-ty / l, tx / l] as Pt;
  });
}

/** Returns the wobbly centreline (for fills) and the ink ribbon (fill with evenodd). */
export function inked(pts: Pt[], o: InkOpts): { fill: string; ink: string } {
  const closed = !!o.closed;
  if (pts.length < 2) return { fill: "", ink: "" };
  const { s: s0, L } = arcLengths(pts, closed);
  const s = o.s ?? s0;
  const jit = o.jitter ?? 1.2, vary = o.vary ?? 0.32;
  const nj = noise(o.seed, 150, closed ? L : undefined);
  const nw = noise(o.seed + 7, 80, closed ? L : undefined);
  const N = normals(pts, closed);
  const centre: Pt[] = [], outer: Pt[] = [], inner: Pt[] = [];
  for (let i = 0; i < pts.length; i++) {
    const off = jit * nj(s[i]);
    let w = o.width * (1 + vary * nw(s[i]));
    if (!closed) {
      const end = Math.min(s0[i], L - s0[i]) / (o.width * 2.5);
      w *= 0.6 + 0.4 * Math.min(1, end);
    }
    const [nx, ny] = N[i], [x, y] = pts[i];
    centre.push([x + nx * off, y + ny * off]);
    outer.push([x + nx * (off + w / 2), y + ny * (off + w / 2)]);
    inner.push([x + nx * (off - w / 2), y + ny * (off - w / 2)]);
  }
  const line = (p: Pt[]) => p.map((q, i) => `${i ? "L" : "M"}${f1(q[0])} ${f1(q[1])}`).join("");
  const fill = line(centre) + "Z";
  if (closed) return { fill, ink: line(outer) + "Z" + line(inner) + "Z" };
  // Open ribbon with rounded caps.
  const cap = (i: number, dir: number, to: Pt) => {
    const j = Math.min(pts.length - 1, Math.max(0, i - dir));
    const tx = pts[i][0] - pts[j][0], ty = pts[i][1] - pts[j][1];
    const l = Math.hypot(tx, ty) || 1;
    const hw = Math.hypot(outer[i][0] - inner[i][0], outer[i][1] - inner[i][1]) * 0.75;
    const cx = centre[i][0] + (tx / l) * hw, cy = centre[i][1] + (ty / l) * hw;
    return `Q${f1(cx)} ${f1(cy)} ${f1(to[0])} ${f1(to[1])}`;
  };
  const last = pts.length - 1;
  const back = inner.slice().reverse();
  return {
    fill,
    ink: line(outer) + cap(last, 1, inner[last]) + back.map((q) => `L${f1(q[0])} ${f1(q[1])}`).join("") + cap(0, -1, outer[0]) + "Z",
  };
}

/** Points around a rounded rectangle, clockwise from the top-left. */
export function roundRect(x: number, y: number, w: number, h: number, r: number, step = 3): Pt[] {
  r = Math.max(0, Math.min(r, w / 2, h / 2));
  const out: Pt[] = [];
  const seg = (ax: number, ay: number, bx: number, by: number) => {
    const n = Math.max(1, Math.ceil(Math.hypot(bx - ax, by - ay) / step));
    for (let i = 0; i < n; i++) out.push([ax + ((bx - ax) * i) / n, ay + ((by - ay) * i) / n]);
  };
  const arc = (cx: number, cy: number, a0: number) => {
    const n = Math.max(2, Math.ceil((r * Math.PI) / 2 / step));
    for (let i = 0; i < n; i++) {
      const a = a0 + (Math.PI / 2) * (i / n);
      out.push([cx + Math.cos(a) * r, cy + Math.sin(a) * r]);
    }
  };
  seg(x + r, y, x + w - r, y);
  arc(x + w - r, y + r, -Math.PI / 2);
  seg(x + w, y + r, x + w, y + h - r);
  arc(x + w - r, y + h - r, 0);
  seg(x + w - r, y + h, x + r, y + h);
  arc(x + r, y + h - r, Math.PI / 2);
  seg(x, y + h - r, x, y + r);
  arc(x + r, y + r, Math.PI);
  return out;
}

export function ellipse(cx: number, cy: number, rx: number, ry: number, step = 3): Pt[] {
  const n = Math.max(12, Math.ceil((Math.PI * (rx + ry)) / step));
  return Array.from({ length: n }, (_, i) => {
    const a = (i / n) * Math.PI * 2;
    return [cx + Math.cos(a) * rx, cy + Math.sin(a) * ry] as Pt;
  });
}

/** A frosting edge from x0 to x1: a soft wave with a few rounded drips hanging off it. */
export function frostEdge(x0: number, x1: number, y: number, seed: number, amp = 5, drips = 2, dripDepth = 14): Pt[] {
  const r = rng(seed);
  const wv = noise(seed + 3, 120);
  const ds = Array.from({ length: drips }, () => ({ c: x0 + (0.15 + 0.7 * r()) * (x1 - x0), w: 9 + r() * 8, d: dripDepth * (0.6 + 0.5 * r()) }));
  const pts: Pt[] = [];
  for (let x = x0; x <= x1 + 0.01; x += 3) {
    let yy = y + amp * wv(x);
    for (const d of ds) yy += d.d * Math.exp(-(((x - d.c) / d.w) ** 4));
    pts.push([x, yy]);
  }
  return pts;
}

// Sponge air bubbles: three small strokes in unit space, like the marks on the reference cake.
const SQUIGGLES: ((t: number) => Pt)[] = [
  (t) => [-1 + 2 * t, -0.35 * Math.sin(Math.PI * 2 * t)],
  (t) => { const a = 0.4 * Math.PI + t * 1.5 * Math.PI; const rr = 0.45 + 0.5 * t; return [Math.cos(a) * rr, -Math.sin(a) * rr]; },
  (t) => [0.5 * Math.sin(Math.PI * 2 * t), -1 + 2 * t],
];

export function squiggle(kind: number, size: number, rot: number, map: (p: Pt) => Pt): Pt[] {
  const f = SQUIGGLES[kind % SQUIGGLES.length];
  const c = Math.cos(rot), s = Math.sin(rot);
  return Array.from({ length: 14 }, (_, i) => {
    const [x, y] = f(i / 13);
    return map([(x * c - y * s) * size, (x * s + y * c) * size]);
  });
}
