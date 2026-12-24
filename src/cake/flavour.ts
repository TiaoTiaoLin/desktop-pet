import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "@fontsource-variable/fredoka";
import "./cake.css";
import { inked, roundRect } from "./ink";

/** The two colour schemes, or "auto" to follow the system. */
export type Flavour = "strawberry" | "chocolate";
export type FlavourChoice = Flavour | "auto";

/** Fills that a piped frame can have. The same values as cake.css. */
const FILLS: Record<Flavour, Record<string, string>> = {
  strawberry: { card: "#FFFDF7", sponge: "#F6EAC2", frost: "#F4A7C3", filling: "#F9D5E1", cherry: "#D9262F", sweet: "#F4A7C3", good: "#CFEBCF", bad: "#F9CFD1" },
  chocolate: { card: "#3D271C", sponge: "#7C4D35", frost: "#4E2D20", filling: "#F0D9B8", cherry: "#D9262F", sweet: "#F0D9B8", good: "#2F5E3C", bad: "#74302F" },
};
const INK: Record<Flavour, string> = { strawberry: "#1A1212", chocolate: "#120A07" };

/** Frame sizes (buttons, rows, boxes): `slice` is the corner that never stretches. */
const FRAMES = [
  { name: "b", r: 10, slice: 13, depth: 3, line: 1.9, w: 92, h: 36 },
  { name: "s", r: 10, slice: 14, depth: 3, line: 2, w: 280, h: 60 },
  { name: "m", r: 14, slice: 20, depth: 4, line: 2.3, w: 320, h: 160 },
];

/**
 * A piped fondant surface as a 9-slice image, so plain CSS can use it:
 * `border-image: var(--piped-card-m)`. The corners keep their shape and the
 * wobble in the edges stretches to fit, so long lists cost no scripting.
 */
function frame(fill: string, ink: string, f: (typeof FRAMES)[number], down: boolean) {
  const pad = 2, { w, h, depth } = f;
  const y = pad + (down ? depth * 0.7 : 0);
  const base = inked(roundRect(pad, pad, w - pad * 2, h - pad * 2, f.r), { width: f.line, seed: 71, closed: true, jitter: 0.7 });
  const top = inked(roundRect(pad, y, w - pad * 2, h - pad * 2 - depth, f.r), { width: f.line, seed: 72, closed: true, jitter: 0.7 });
  // Pressed: only what's below the sunken top face shows of the block.
  const back = down
    ? inked(roundRect(pad, y, w - pad * 2, h - pad - y, f.r), { width: f.line, seed: 71, closed: true, jitter: 0.7 })
    : base;
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">` +
    [back, top].map((p) => `<path d="${p.fill}" fill="${fill}"/><path d="${p.ink}" fill="${ink}" fill-rule="evenodd"/>`).join("") +
    "</svg>";
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}") ${f.slice} fill / ${f.slice}px`;
}

let piped = false;
function pipeFrames() {
  if (piped) return;
  piped = true;
  const css = (Object.keys(FILLS) as Flavour[]).map((fl) => {
    const vars = Object.entries(FILLS[fl]).flatMap(([name, fill]) =>
      FRAMES.flatMap((f) => [
        `--piped-${name}-${f.name}:${frame(fill, INK[fl], f, false)}`,
        `--piped-${name}-${f.name}-down:${frame(fill, INK[fl], f, true)}`,
      ]),
    );
    return `html[data-flavour="${fl}"]{${vars.join(";")}}`;
  });
  const style = document.createElement("style");
  style.textContent = css.join("\n");
  document.head.append(style);
}

/** Dresses this window in the flavour chosen in Settings, and keeps it in step. */
export function useFlavour(): Flavour {
  const [choice, setChoice] = useState<FlavourChoice>("auto");
  const [dark, setDark] = useState(() => matchMedia("(prefers-color-scheme: dark)").matches);
  useEffect(() => {
    pipeFrames();
    const apply = (s: { flavour?: FlavourChoice }) => setChoice(s.flavour ?? "auto");
    invoke<{ flavour?: FlavourChoice }>("settings_get").then(apply);
    const off = listen<{ flavour?: FlavourChoice }>("settings-changed", (e) => apply(e.payload));
    const media = matchMedia("(prefers-color-scheme: dark)");
    const change = () => setDark(media.matches);
    media.addEventListener("change", change);
    return () => {
      off.then((f) => f());
      media.removeEventListener("change", change);
    };
  }, []);
  const flavour: Flavour = choice === "auto" ? (dark ? "chocolate" : "strawberry") : choice;
  useEffect(() => {
    document.documentElement.dataset.flavour = flavour;
  }, [flavour]);
  return flavour;
}
