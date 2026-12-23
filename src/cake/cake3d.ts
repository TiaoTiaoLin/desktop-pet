// The hero slice: a wedge of stacked slabs in 3D, projected orthographically and drawn as flat
// fills with piped ink edges. Scroll progress p (0..1) drives the whole build.
import { ellipse, hash, inked, rng, squiggle, type Pt } from "./ink";

export interface CakeColours { sponge: string; filling: string; frost: string; cream: string; cherry: string; stem: string; ink: string; plate: string }

const A = 0.5; // half-angle of the slice, rad
const PITCH = 0.36;
const CX = 0.62; // pivot along the slice
const LAYERS = [
  { h: 0.27, c: "sponge" as const, sq: true },
  { h: 0.07, c: "filling" as const, sq: false },
  { h: 0.27, c: "sponge" as const, sq: true },
  { h: 0.17, c: "frost" as const, sq: false, wavy: 0.07 },
];
const TOP = LAYERS.reduce((a, l) => a + l.h, 0);
export const YAW0 = 1.2, YAW1 = 3.32;

// Timeline windows within p.
const W = {
  layers: [[-1, 0], [0.03, 0.13], [0.11, 0.24], [0.24, 0.35]] as [number, number][],
  coat: [0.34, 0.5], cream: [0.49, 0.58], cherry: [0.57, 0.68], turn: [0.64, 0.92],
};
export const STEPS: [number, string][] = [[0, "Sponge"], [0.06, "Filling"], [0.15, "Sponge"], [0.27, "Frosting"], [0.5, "Whipped cream"], [0.58, "Cherry"], [0.7, "Slice"]];

const clamp = (x: number) => Math.max(0, Math.min(1, x));
const win = (p: number, [a, b]: [number, number] | number[]) => clamp((p - a) / (b - a));
const easeIn = (t: number) => t * t * t;
const easeOut = (t: number) => 1 - (1 - t) ** 3;
const easeIO = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2);
/** A soft squash right after landing, no overshoot. */
const squash = (t: number) => (t <= 0 || t >= 1 ? 0 : Math.sin(Math.PI * t) * (1 - t));

type V3 = [number, number, number];

export interface View { yaw: number; S: number; ox: number; oy: number }

function proj(v: View, [x, y, z]: V3): Pt {
  const X = x - CX;
  const c = Math.cos(v.yaw), s = Math.sin(v.yaw);
  const xr = X * c - z * s, zr = X * s + z * c;
  return [v.ox + v.S * xr, v.oy - v.S * (y * Math.cos(PITCH) - zr * Math.sin(PITCH))];
}
const facing = (v: View, nx: number, ny: number, nz: number) => (nx * Math.sin(v.yaw) + nz * Math.cos(v.yaw)) * Math.cos(PITCH) + ny * Math.sin(PITCH) > 0.001;
const arcPt = (phi: number, y: number, r = 1): V3 => [r * Math.cos(phi), y, r * Math.sin(phi)];

/** The visible slice of the outer wall, as a [lo, hi] range of phi, or null. */
function wallRange(yaw: number): [number, number] | null {
  for (const k of [-1, 0, 1]) {
    const lo = Math.max(-A, -yaw + 2 * Math.PI * k), hi = Math.min(A, Math.PI - yaw + 2 * Math.PI * k);
    if (hi - lo > 0.002) return [lo, hi];
  }
  return null;
}

/** Fits the whole turn into the box (x, y, w, h). */
export function fitView(x: number, y: number, w: number, h: number): Omit<View, "yaw"> {
  let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
  for (let i = 0; i <= 8; i++) {
    const v = { yaw: YAW0 + ((YAW1 - YAW0) * i) / 8, S: 1, ox: 0, oy: 0 };
    const pts: V3[] = [[0, 0, 0], [0, TOP + 0.62, 0]];
    for (let a = -A; a <= A; a += 0.1) pts.push(arcPt(a, 0), arcPt(a, TOP));
    for (let a = 0; a < 6.3; a += 0.3) pts.push([CX + 0.86 * Math.cos(a), 0, 0.86 * Math.sin(a)]);
    for (const p of pts) {
      const [px, py] = proj(v, p);
      x0 = Math.min(x0, px); x1 = Math.max(x1, px); y0 = Math.min(y0, py); y1 = Math.max(y1, py);
    }
  }
  const S = Math.min(w / (x1 - x0), h / (y1 - y0));
  return { S, ox: x + w / 2 - S * (x0 + x1) / 2, oy: y + h / 2 - S * (y0 + y1) / 2 };
}

export function drawCake(ctx: CanvasRenderingContext2D, fit: Omit<View, "yaw">, p: number, col: CakeColours, minLine = 2.6) {
  const v: View = { ...fit, yaw: YAW0 + (YAW1 - YAW0) * easeIO(win(p, W.turn)) };
  const lw = Math.max(minLine, v.S * 0.016);
  const fillPath = (pts: Pt[], c: string) => {
    ctx.fillStyle = c;
    ctx.beginPath();
    pts.forEach((q, i) => (i ? ctx.lineTo(q[0], q[1]) : ctx.moveTo(q[0], q[1])));
    ctx.closePath();
    ctx.fill();
  };
  const inks: string[] = [];
  const flush = () => {
    ctx.fillStyle = col.ink;
    for (const d of inks) ctx.fill(new Path2D(d), "evenodd");
    inks.length = 0;
  };
  /** An ink edge sampled in 3D; `key` seeds the wobble so a shared edge always draws alike. */
  const edge = (key: string, f: (t: number) => V3, t0 = 0, t1 = 1, len = 1, closed = false, width = lw) => {
    const n = Math.max(2, Math.ceil(((t1 - t0) * len * v.S) / 4));
    const pts: Pt[] = [], s: number[] = [];
    for (let i = 0; i <= n; i++) {
      const t = t0 + ((t1 - t0) * i) / n;
      pts.push(proj(v, f(t)));
      s.push(t * len * v.S);
    }
    inks.push(inked(pts, { width, seed: hash(key), s, closed, jitter: width * 0.3, vary: 0.35 }).ink);
  };

  // Plate: a flat disc under the slice.
  {
    const pr = 0.86, th = 0.06;
    const ring = (y: number, a0: number, a1: number) => {
      const out: Pt[] = [];
      for (let i = 0; i <= 40; i++) {
        const a = a0 + ((a1 - a0) * i) / 40;
        // Circles are yaw-invariant, so points are taken in view space: a < pi is the front half.
        const xr = pr * Math.cos(a), zr = pr * Math.sin(a);
        out.push([v.ox + v.S * xr, v.oy - v.S * (y * Math.cos(PITCH) - zr * Math.sin(PITCH))]);
      }
      return out;
    };
    const top = ring(0, 0, Math.PI * 2);
    const sil = [...ring(-th, 0, Math.PI), ...ring(0, Math.PI, Math.PI * 2)];
    fillPath(sil, col.plate);
    inks.push(inked(sil, { width: lw, seed: 11, closed: true, jitter: lw * 0.3 }).ink);
    inks.push(inked(top, { width: lw * 0.85, seed: 12, closed: true, jitter: lw * 0.3 }).ink);
    flush();
  }

  // Slabs, bottom to top.
  let y = 0;
  const R = rng(5);
  LAYERS.forEach((L, li) => {
    const t = win(p, W.layers[li]);
    const yBase = y;
    y += L.h;
    if (t <= 0) return;
    const fall = 0.82;
    const drop = t < fall ? (1 - easeIn(t / fall)) * 2.6 : 0;
    const h = L.h * (1 - 0.28 * squash((t - fall) / (1 - fall)));
    const y0 = yBase + drop, y1 = y0 + h;
    const c = col[L.c];
    const sq = Array.from({ length: 8 }, () => [R(), R(), R()]);

    const wr = wallRange(v.yaw);
    if (wr) {
      const pts: Pt[] = [];
      for (let i = 0; i <= 20; i++) pts.push(proj(v, arcPt(wr[0] + ((wr[1] - wr[0]) * i) / 20, y1)));
      for (let i = 20; i >= 0; i--) pts.push(proj(v, arcPt(wr[0] + ((wr[1] - wr[0]) * i) / 20, y0)));
      fillPath(pts, c);
    }
    const wave = (u: number) => (L.wavy ? -L.wavy * (0.5 - 0.5 * Math.cos(Math.PI * 2 * 2.5 * u)) * Math.min(1, u * 6, (1 - u) * 6) : 0);
    for (const side of [-1, 1]) {
      const nx = -Math.sin(A), nz = side * Math.cos(A);
      if (!facing(v, nx, 0, nz)) continue;
      const dir = (u: number, yy: number): V3 => [u * Math.cos(A), yy, side * u * Math.sin(A)];
      const pts: Pt[] = [];
      for (let i = 0; i <= 24; i++) pts.push(proj(v, dir(i / 24, y0 + wave(i / 24))));
      pts.push(proj(v, dir(1, y1)), proj(v, dir(0, y1)));
      fillPath(pts, c);
      edge(`r${side}:${(yBase).toFixed(2)}`, (u) => dir(u, y0 + wave(u)));
      edge(`v0`, (yy) => dir(0, yy), y0, y1);
      edge(`v${side}`, (yy) => dir(1, yy), y0, y1);
      if (L.sq) {
        sq.forEach(([a, b, k], i) => {
          if ((i < 4) !== (side < 0)) return;
          const u = 0.12 + (i % 4) * 0.2 + a * 0.12, vv = 0.2 + b * 0.42;
          const sz = 0.034;
          const pts = squiggle(Math.floor(k * 3), 1, k * 4, ([qx, qy]) => proj(v, dir(u + qx * sz, y0 + vv * h - qy * sz)));
          inks.push(inked(pts, { width: lw * 0.85, seed: hash(`sq${li}${i}`), jitter: 0.3, vary: 0.2 }).ink);
        });
      }
    }
    if (wr) {
      edge(`ar:${yBase.toFixed(2)}`, (t) => arcPt(t - A, y0), wr[0] + A, wr[1] + A, 1);
      for (const ph of wr) if (Math.abs(Math.abs(ph) - A) > 0.003) edge(`sv`, (yy) => arcPt(ph, yy), y0, y1);
      for (const ph of wr) if (Math.abs(Math.abs(ph) - A) <= 0.003) edge(`v${Math.sign(ph)}`, (yy) => [Math.cos(A), yy, Math.sign(ph) * Math.sin(A)], y0, y1);
    }
    // Top face.
    const top: Pt[] = [proj(v, [0, y1, 0])];
    for (let i = 0; i <= 24; i++) top.push(proj(v, arcPt(-A + (2 * A * i) / 24, y1)));
    fillPath(top, c);
    edge(`ar:${(yBase + L.h).toFixed(2)}`, (t) => arcPt(t - A, y1), 0, 2 * A, 1);
    edge(`r-1:${(yBase + L.h).toFixed(2)}`, (u) => [u * Math.cos(A), y1, -u * Math.sin(A)]);
    edge(`r1:${(yBase + L.h).toFixed(2)}`, (u) => [u * Math.cos(A), y1, u * Math.sin(A)]);
    flush();
  });

  // Frosting coat pouring down the outer wall.
  const coat = easeOut(win(p, W.coat));
  const wr = wallRange(v.yaw);
  if (coat > 0 && wr) {
    const dr = rng(9);
    const drips = Array.from({ length: 4 }, () => ({ c: -A + 2 * A * dr(), w: 0.05 + dr() * 0.05, d: 0.06 + dr() * 0.07 }));
    const yc = (ph: number) => {
      let yy = TOP - coat * (TOP + 0.05) + 0.02 * Math.sin(ph * 17);
      for (const d of drips) yy -= d.d * Math.exp(-(((ph - d.c) / d.w) ** 4)) * Math.min(1, coat * 3);
      return Math.max(0, yy);
    };
    const pts: Pt[] = [];
    const n = 40;
    for (let i = 0; i <= n; i++) pts.push(proj(v, arcPt(wr[0] + ((wr[1] - wr[0]) * i) / n, TOP)));
    for (let i = n; i >= 0; i--) { const ph = wr[0] + ((wr[1] - wr[0]) * i) / n; pts.push(proj(v, arcPt(ph, yc(ph)))); }
    fillPath(pts, col.frost);
    edge(coat >= 1 ? `ar:0.00` : "coat", (ph) => arcPt(ph - A, yc(ph - A)), wr[0] + A, wr[1] + A, 1);
    for (const ph of wr) {
      const end = Math.abs(Math.abs(ph) - A) <= 0.003;
      edge(end ? `v${Math.sign(ph)}` : "sv", (yy) => arcPt(ph, yy), yc(ph), TOP);
    }
    edge(`ar:${TOP.toFixed(2)}`, (t) => arcPt(t - A, TOP), 0, 2 * A, 1);
    flush();
  }

  // Whipped cream and the cherry, drawn facing the viewer at a point on the top.
  const anchor = proj(v, [0.74, TOP, 0]);
  const k = v.S;
  const ct = easeOut(win(p, W.cream));
  if (ct > 0) {
    const puffs: [number, number, number, number][] = [[0, -0.06, 0.17, 0.085], [0.005, -0.165, 0.12, 0.07]];
    puffs.forEach(([dx, dy, rx, ry], i) => {
      const t = clamp(ct * 1.6 - i * 0.6);
      if (t <= 0) return;
      const sc = easeOut(t);
      const cx = anchor[0] + dx * k, cy = anchor[1] + dy * k * sc;
      const pts = ellipse(cx, cy, rx * k * (0.6 + 0.4 * sc), ry * k * sc, 3).map(([x, yy]) => [x, Math.min(yy, cy + ry * k * 0.8)] as Pt);
      fillPath(pts, col.cream);
      inks.push(inked(pts, { width: lw, seed: 40 + i, closed: true, jitter: lw * 0.3 }).ink);
      flush();
    });
  }
  const cht = win(p, W.cherry);
  if (cht > 0) {
    const land = 0.8;
    const ft = easeIO(Math.min(1, cht / land));
    const sq = squash((cht - land) / (1 - land));
    const end: Pt = [anchor[0], anchor[1] - 0.32 * k];
    const start: Pt = [end[0] - 0.9 * k, end[1] - 1.4 * k];
    const ctl: Pt = [end[0] - 0.25 * k, end[1] - 1.9 * k];
    const u = 1 - ft;
    const cx = u * u * start[0] + 2 * u * ft * ctl[0] + ft * ft * end[0];
    const cy = u * u * start[1] + 2 * u * ft * ctl[1] + ft * ft * end[1];
    const r = 0.1 * k;
    const sy = 1 - 0.22 * sq, sx = 1 + 0.12 * sq;
    const bottom = cy + r;
    const pc = (x: number, yy: number): Pt => [cx + x * sx, bottom - (bottom - yy) * sy];
    // Stem: an outlined green stroke.
    const stem: Pt[] = Array.from({ length: 16 }, (_, i) => {
      const t = i / 15;
      return pc(cx - r * 0.05 + Math.sin(t * 1.6) * r * 0.35 - cx, cy - r * 0.8 - t * r * 1.5);
    });
    inks.push(inked(stem, { width: lw * 3.2, seed: 50, jitter: 0.3, vary: 0.1 }).ink);
    flush();
    ctx.fillStyle = col.stem;
    ctx.fill(new Path2D(inked(stem, { width: lw * 1.3, seed: 51, jitter: 0.3, vary: 0.1 }).ink), "evenodd");
    const body = ellipse(cx, cy, r * 1.06, r, 2.5).map(([x, yy]) => pc(x - cx, yy));
    fillPath(body, col.cherry);
    const hl = ellipse(cx + r * 0.42, cy - r * 0.42, r * 0.2, r * 0.13, 2).map(([x, yy]) => pc(x - cx, yy));
    fillPath(hl, "#FFFFFF");
    inks.push(inked(body, { width: lw, seed: 52, closed: true, jitter: lw * 0.25 }).ink);
    flush();
  }
}
