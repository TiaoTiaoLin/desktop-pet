import { useId, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ElementType, type ReactNode, type Ref } from "react";
import { frostEdge, hash, inked, rng, roundRect, squiggle } from "./ink";

export interface FondantProps {
  as?: ElementType;
  /** Colour of the top and side faces (any CSS colour or var). */
  fill?: string;
  /** Height of the visible side face, px. */
  depth?: number;
  radius?: number;
  line?: number;
  seed?: number | string;
  /** Frosting band on the top face, px tall, with a drippy edge. */
  frost?: number;
  frostFill?: string;
  /** Number of sponge squiggles, and the area they fall in (fractions of the top face). */
  squiggles?: number;
  squiggleArea?: [number, number, number, number];
  /** Pressing pushes the top face into the side face. */
  press?: boolean;
  bodyClass?: string;
  bodyStyle?: CSSProperties;
  elRef?: Ref<HTMLElement>;
  children?: ReactNode;
  className?: string;
  style?: CSSProperties;
  [k: string]: unknown;
}

/** A fondant surface: flat top face over a same-colour side face, both traced in ink. */
export function Fondant({
  as: Tag = "div", fill = "var(--sponge)", depth = 5, radius = 14, line = 2.4, seed = 1, frost = 0, frostFill = "var(--frost)",
  squiggles = 0, squiggleArea = [0.1, 0.4, 0.9, 0.9], press = false, bodyClass = "", bodyStyle, elRef, children, className = "", style, ...rest
}: FondantProps) {
  const ref = useRef<HTMLElement | null>(null);
  const [[w, h], setSize] = useState<[number, number]>([0, 0]);
  const clip = "fd" + useId().replace(/[^a-zA-Z0-9]/g, "");
  const sd = typeof seed === "string" ? hash(seed) : seed * 7919;

  useLayoutEffect(() => {
    const el = ref.current!;
    const set = () => setSize((s) => (s[0] === el.offsetWidth && s[1] === el.offsetHeight ? s : [el.offsetWidth, el.offsetHeight]));
    set();
    const ro = new ResizeObserver(set);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const [ax, ay, bx, by] = squiggleArea;
  const g = useMemo(() => {
    if (!w || !h) return null;
    const th = h - depth;
    const r = Math.min(radius, th / 2);
    const jitter = Math.min(1.1, line * 0.38);
    const base = inked(roundRect(0, 0, w, h, r), { width: line, seed: sd, closed: true, jitter });
    const top = inked(roundRect(0, 0, w, th, r), { width: line, seed: sd + 1, closed: true, jitter });
    let frostFillD = "", frostInk = "";
    if (frost > 0) {
      const edge = frostEdge(-6, w + 6, frost, sd + 2, Math.min(4, frost * 0.1), w > 200 ? 3 : 1, Math.min(12, frost * 0.35));
      frostFillD = `M-6 -6L${w + 6} -6` + edge.slice().reverse().map((p) => `L${p[0].toFixed(1)} ${p[1].toFixed(1)}`).join("") + "Z";
      frostInk = inked(edge, { width: line * 0.9, seed: sd + 3, jitter: 0.6 }).ink;
    }
    const R = rng(sd + 4);
    const sq = Array.from({ length: squiggles }, (_, i) => {
      const cx = (ax + (bx - ax) * R()) * w, cy = (ay + (by - ay) * R()) * th;
      return inked(squiggle(i, 4 + R() * 2, R() * 6, ([x, y]) => [cx + x, cy + y]), { width: line * 0.8, seed: sd + 10 + i, jitter: 0.2, vary: 0.2 }).ink;
    });
    return { base, top, frostFillD, frostInk, sq };
  }, [w, h, depth, radius, line, sd, frost, squiggles, ax, ay, bx, by]);

  return (
    <Tag
      ref={(el: HTMLElement | null) => {
        ref.current = el;
        if (typeof elRef === "function") elRef(el);
        else if (elRef) elRef.current = el;
      }}
      className={`fd${press ? " fd-press" : ""} ${className}`}
      style={{ "--d": `${depth}px`, ...style }}
      {...rest}
    >
      {g && (
        <svg className="fd-svg" aria-hidden="true">
          <defs><clipPath id={clip}><path d={g.top.fill} /></clipPath></defs>
          <g>
            <path d={g.base.fill} style={{ fill }} />
            <path d={g.base.ink} className="fd-ink" />
          </g>
          <g className="fd-top">
            <path d={g.top.fill} style={{ fill }} />
            {g.frostFillD && <path d={g.frostFillD} style={{ fill: frostFill }} clipPath={`url(#${clip})`} />}
            {g.sq.map((d, i) => <path key={i} d={d} className="fd-ink" />)}
            {g.frostInk && <path d={g.frostInk} className="fd-ink" clipPath={`url(#${clip})`} />}
            <path d={g.top.ink} className="fd-ink" />
          </g>
        </svg>
      )}
      <span className={`fd-body ${bodyClass}`} style={bodyStyle}>{children}</span>
    </Tag>
  );
}
