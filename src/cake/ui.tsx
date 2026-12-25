// Pastel Cake's controls, for Mochi's windows. Every one is a piece of fondant.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type MouseEvent, type PointerEvent, type ReactNode, type Ref } from "react";
import { Fondant } from "./Fondant";
import { sprinkle } from "./sprinkles";

/** Restart a one-shot CSS animation class. */
export function replay(el: Element | null, cls: string) {
  if (!el) return;
  el.classList.remove(cls);
  void (el as HTMLElement).offsetWidth;
  el.classList.add(cls);
}

/** Shakes sprinkles out of an element: something good happened. */
export function celebrate(el: Element | null, n = 16) {
  if (!el) return;
  let layer = document.querySelector<HTMLElement>(".pc-layer");
  if (!layer) {
    layer = document.createElement("div");
    layer.className = "pc-layer";
    layer.setAttribute("aria-hidden", "true");
    document.body.append(layer);
  }
  const r = el.getBoundingClientRect();
  sprinkle(layer, r.left + r.width / 2, r.top + r.height * 0.35, n);
}

type Tone = "cherry" | "sponge" | "frost" | "card";

export function Button({
  tone = "sponge", small = false, children, seed, className = "", ...rest
}: { tone?: Tone; small?: boolean; children: ReactNode; seed: string; className?: string; onClick?: (e: MouseEvent) => void; disabled?: boolean; elRef?: Ref<HTMLElement>; title?: string; type?: "button" | "submit"; [k: string]: unknown }) {
  return (
    <Fondant
      as="button" type="button" press className={`pc-btn ${tone}${small ? " small" : ""} ${className}`} bodyClass="pc-btn-body"
      fill={`var(--${tone})`} seed={seed} depth={small ? 3 : 4} radius={small ? 10 : 13} line={small ? 2 : 2.4} {...rest}
    >
      {children}
    </Fondant>
  );
}

export function Cherry({ size = 18 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true" style={{ overflow: "visible", flex: "none" }}>
      <path d="M12.5 10C12 6.5 13.5 3.5 16.5 1.5" fill="none" stroke="var(--ink)" strokeWidth="4.6" strokeLinecap="round" />
      <path d="M12.5 10C12 6.5 13.5 3.5 16.5 1.5" fill="none" stroke="var(--stem)" strokeWidth="1.8" strokeLinecap="round" />
      <ellipse cx="12" cy="15.5" rx="8" ry="7.5" fill="var(--cherry)" stroke="var(--ink)" strokeWidth="2.4" />
      <ellipse cx="15.2" cy="12.4" rx="1.8" ry="1.1" fill="#fff" />
    </svg>
  );
}

/** A second fondant with the same seed, laid over the first and revealed by a mask. */
function Over({ fill, seed, depth, radius, line, style }: { fill: string; seed: string; depth: number; radius: number; line?: number; style?: CSSProperties }) {
  return <Fondant className="pc-over" fill={fill} seed={seed} depth={depth} radius={radius} line={line} style={style} aria-hidden="true" />;
}

/** The switch alone; Row puts a name and a note beside it. */
function Switch({ on }: { on: boolean }) {
  const knob = useRef<HTMLElement>(null);
  const first = useRef(true);
  useEffect(() => {
    if (first.current) first.current = false;
    else replay(knob.current, "pc-stretch");
  }, [on]);
  return (
    <Fondant as="span" className={`pc-toggle${on ? " on" : ""}`} bodyClass="pc-toggle-body" seed="tg" depth={3} radius={14} line={2.1}>
      <Over fill="var(--sweet)" seed="tg" depth={3} radius={14} line={2.1} />
      <span className="pc-knob-slot">
        <Fondant as="span" elRef={knob} className="pc-knob" bodyClass="pc-knob-body" fill="var(--cream)" depth={2} radius={10} seed="knob" line={2} />
      </span>
    </Fondant>
  );
}

/** A setting you switch on or off: its name and a note on the left, the switch on the right. */
export function ToggleRow({ on, onChange, label, note, disabled = false, sub = false }: { on: boolean; onChange: (v: boolean) => void; label: ReactNode; note?: ReactNode; disabled?: boolean; sub?: boolean }) {
  return (
    <button type="button" role="switch" aria-checked={on} disabled={disabled} className={`pc-row-toggle${sub ? " sub" : ""}`} onClick={() => onChange(!on)}>
      <span className="pc-row-text">
        <span className="pc-row-label">{label}</span>
        {note && <span className="pc-note">{note}</span>}
      </span>
      <Switch on={on} />
    </button>
  );
}

/** The cherry slides along a frosting tube. Rubber-bands past the ends, stretches as it moves. */
export function Slider({ value, min, max, step, onChange, onDone, label, format }: {
  value: number; min: number; max: number; step: number; onChange: (v: number) => void;
  /** Let go: time to save. */
  onDone?: (v: number) => void;
  label: string; format: (v: number) => string;
}) {
  const el = useRef<HTMLDivElement>(null);
  const knob = useRef<HTMLDivElement>(null);
  const over = useRef<HTMLSpanElement>(null);
  const frac = (value - min) / (max - min);
  const S = useRef({ drag: false, x: 0, t: 0, offset: 0, stretch: 1, dir: 1, raf: 0, v: frac, out: value }).current;
  if (!S.drag) S.v = frac;
  const paint = () => {
    if (!el.current) return;
    const w = el.current.clientWidth;
    const x = S.v * w + S.offset;
    knob.current!.style.transform = `translateX(${x.toFixed(1)}px) scaleX(${S.stretch.toFixed(3)}) scaleY(${(1 - (S.stretch - 1) * 0.4).toFixed(3)})`;
    knob.current!.style.transformOrigin = S.dir > 0 ? "30% 70%" : "70% 70%";
    over.current!.style.clipPath = `inset(-6px ${Math.max(0, w - x).toFixed(1)}px -6px -6px)`;
  };
  const settle = () => {
    S.offset *= 0.78;
    S.stretch = 1 + (S.stretch - 1) * 0.75;
    paint();
    if (S.drag) return;
    if (Math.abs(S.offset) > 0.2 || S.stretch > 1.002) S.raf = requestAnimationFrame(settle);
    else {
      S.offset = 0;
      S.stretch = 1;
      paint();
    }
  };
  useLayoutEffect(paint);
  useEffect(() => {
    const ro = new ResizeObserver(paint);
    ro.observe(el.current!);
    return () => {
      ro.disconnect();
      cancelAnimationFrame(S.raf);
    };
  }, []);
  const snap = (f: number) => {
    const v = min + Math.round((f * (max - min)) / step) * step;
    return Number(Math.max(min, Math.min(max, v)).toFixed(4));
  };
  const move = (e: PointerEvent) => {
    const r = el.current!.getBoundingClientRect();
    const x = e.clientX - r.left;
    const past = x < 0 ? x : x > r.width ? x - r.width : 0;
    // At most this far past an end, so the cherry never leaves the bar.
    const d = 6;
    S.offset = past === 0 ? 0 : Math.sign(past) * (1 - 1 / ((Math.abs(past) * 0.55) / d + 1)) * d;
    const now = performance.now();
    const vx = (e.clientX - S.x) / Math.max(8, now - S.t);
    if (Math.abs(vx) > 0.02) S.dir = Math.sign(vx);
    S.stretch = Math.min(1.12, 1 + Math.abs(vx) * 0.06);
    S.x = e.clientX;
    S.t = now;
    S.v = Math.max(0, Math.min(1, x / r.width));
    S.out = snap(S.v);
    onChange(S.out);
    paint();
  };
  const end = () => {
    if (!S.drag) return;
    S.drag = false;
    S.v = (S.out - min) / (max - min);
    S.raf = requestAnimationFrame(settle);
    onDone?.(S.out);
  };
  const nudge = (v: number) => {
    const next = Number(Math.max(min, Math.min(max, v)).toFixed(4));
    onChange(next);
    onDone?.(next);
  };
  return (
    <div className="pc-slider-row">
      <span className="pc-row-label">{label}</span>
      <div
        ref={el} className="pc-slider" role="slider" tabIndex={0} aria-label={label} aria-valuemin={min} aria-valuemax={max} aria-valuenow={value} aria-valuetext={format(value)}
        onPointerDown={(e) => {
          S.drag = true;
          cancelAnimationFrame(S.raf);
          S.x = e.clientX;
          S.t = performance.now();
          e.currentTarget.setPointerCapture(e.pointerId);
          move(e);
        }}
        onPointerMove={(e) => S.drag && move(e)}
        onPointerUp={end}
        onPointerCancel={end}
        onKeyDown={(e) => {
          const by = { ArrowRight: step, ArrowUp: step, ArrowLeft: -step, ArrowDown: -step, PageUp: step * 4, PageDown: -step * 4 }[e.key];
          if (by) nudge(value + by);
          else if (e.key === "Home") nudge(min);
          else if (e.key === "End") nudge(max);
          else return;
          e.preventDefault();
        }}
      >
        <Fondant className="pc-track" bodyClass="pc-track-body" seed="track" depth={3} radius={8} line={2.1}>
          <span ref={over} className="pc-over"><Over fill="var(--sweet)" seed="track" depth={3} radius={8} line={2.1} /></span>
        </Fondant>
        <div ref={knob} className="pc-cherry-knob"><BigCherry /></div>
      </div>
      <span className="pc-value">{format(value)}</span>
    </div>
  );
}

function BigCherry() {
  return (
    <svg viewBox="0 0 44 56" aria-hidden="true">
      <path d="M22 30C21 22 23 14 30 8" fill="none" stroke="var(--ink)" strokeWidth="7" strokeLinecap="round" />
      <path d="M22 30C21 22 23 14 30 8" fill="none" stroke="var(--stem)" strokeWidth="3" strokeLinecap="round" />
      <ellipse cx="22" cy="38" rx="14" ry="13" fill="var(--cherry)" stroke="var(--ink)" strokeWidth="3.2" />
      <ellipse cx="27.5" cy="32.5" rx="3.2" ry="2" fill="#fff" />
    </svg>
  );
}

/** Pick one of a few: a fondant tray with a frosting tile that slides to your choice. */
export function Tabs<T extends string>({ items, value, onChange, seed, label }: { items: { value: T; label: ReactNode }[]; value: T; onChange: (v: T) => void; seed: string; label: string }) {
  const inner = useRef<HTMLElement>(null);
  const at = Math.max(0, items.findIndex((i) => i.value === value));
  const pick = (i: number) => {
    const next = items[(i + items.length) % items.length];
    if (next.value === value) return;
    onChange(next.value);
    replay(inner.current, "pc-stretch");
  };
  return (
    <Fondant className="pc-tabs" seed={seed} depth={4} radius={14}>
      <span
        className="pc-tabs-body" role="radiogroup" aria-label={label} style={{ "--n": items.length, "--at": at } as CSSProperties}
        onKeyDown={(e) => {
          const by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
          if (!by) return;
          e.preventDefault();
          pick(at + by);
          (e.currentTarget.querySelectorAll("button")[(at + by + items.length) % items.length] as HTMLElement).focus();
        }}
      >
        <span className="pc-tab-ind"><Fondant as="span" elRef={inner} fill="var(--sweet)" seed={seed + "i"} depth={0} radius={10} line={2} /></span>
        {items.map((t, i) => (
          <button key={t.value} type="button" role="radio" aria-checked={i === at} tabIndex={i === at ? 0 : -1} onClick={() => pick(i)}>{t.label}</button>
        ))}
      </span>
    </Fondant>
  );
}

/** A baked bar: how far along, or how full. */
export function Meter({ value, label, seed, fill = "var(--sweet)" }: { value: number; label: string; seed: string; fill?: string }) {
  const pct = Math.max(0, Math.min(100, value * 100));
  return (
    <Fondant className="pc-meter" bodyClass="pc-meter-body" seed={seed} depth={3} radius={8} line={2.1} role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(pct)}>
      <Over fill={fill} seed={seed} depth={3} radius={8} line={2.1} style={{ clipPath: `inset(-6px ${(100 - pct).toFixed(1)}% -6px -6px)` }} />
    </Fondant>
  );
}

/** A native picker on a fondant face, so long lists keep the system's own menu and typing. */
export function Select<T extends string | number>({ value, onChange, options, label, seed }: { value: T; onChange: (v: T) => void; options: { value: T; label: string }[]; label: string; seed: string }) {
  return (
    <Fondant as="span" className="pc-select" bodyClass="pc-select-body" seed={seed} depth={3} radius={11} line={2.1} fill="var(--card)">
      <select aria-label={label} value={value} onChange={(e) => onChange(options[e.target.selectedIndex].value)}>
        {options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
      </select>
      <svg className="pc-caret" width="12" height="12" viewBox="0 0 14 14" aria-hidden="true"><path d="M3 5l4 4 4-4" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round" /></svg>
    </Fondant>
  );
}

/** Drops in from below, says one thing, and leaves. */
export function Toast({ text }: { text: string | null }) {
  const [last, setLast] = useState("");
  useEffect(() => {
    if (text) setLast(text);
  }, [text]);
  return (
    <Fondant className={`pc-toast${text ? " open" : ""}`} bodyClass="pc-toast-body" seed="toast" depth={5} fill="var(--frost)" role="status">
      <Cherry size={18} /> {text ?? last}
    </Fondant>
  );
}
