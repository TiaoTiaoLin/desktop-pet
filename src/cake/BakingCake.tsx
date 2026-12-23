import { useEffect, useRef, useState } from "react";
import { drawCake, fitView, type CakeColours } from "./cake3d";

const STEPS: [number, string][] = [
  [0, "Baking the sponge"],
  [0.06, "Spreading the filling"],
  [0.15, "Another layer of sponge"],
  [0.27, "Frosting it"],
  [0.5, "Whipping the cream"],
  [0.58, "A cherry on top"],
  [0.7, "Nearly ready to serve"],
];

/** What's going on the slice at this point (0 to 1). */
export function bakingStep(p: number): string {
  let name = STEPS[0][1];
  for (const [at, step] of STEPS) if (p >= at) name = step;
  return name;
}

/** A slice of cake, baked as far as `progress`: sponge, filling, frosting, cream, cherry. */
export default function BakingCake({ progress, size, className }: { progress: number; size: number; className?: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [flavour, setFlavour] = useState(document.documentElement.dataset.flavour);
  useEffect(() => {
    const watch = new MutationObserver(() => setFlavour(document.documentElement.dataset.flavour));
    watch.observe(document.documentElement, { attributeFilter: ["data-flavour"] });
    return () => watch.disconnect();
  }, []);
  // The slice changes slowly, so it's drawn again only when it's 0.2% further.
  const p = Math.round(progress * 500) / 500;
  useEffect(() => {
    const canvas = ref.current!;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const dpr = Math.max(1, window.devicePixelRatio);
    canvas.width = canvas.height = Math.round(size * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, size, size);
    const css = getComputedStyle(canvas);
    const get = (name: string) => css.getPropertyValue(name).trim();
    const colours: CakeColours = {
      sponge: get("--cake-sponge"), filling: get("--filling"), frost: get("--frost"), cream: get("--cream"),
      cherry: get("--cherry"), stem: get("--stem"), ink: get("--ink"), plate: get("--plate"),
    };
    drawCake(ctx, fitView(3, 3, size - 6, size - 6), p, colours, size < 80 ? 1.5 : 2.2);
  }, [p, size, flavour]);
  return <canvas ref={ref} className={className} style={{ width: size, height: size }} aria-hidden />;
}
