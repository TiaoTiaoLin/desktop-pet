import { useEffect, useRef, useState } from "react";
import type { Anim } from "./Pet";

/**
 * Turning round, in 3D. Mochi is a ball seen from the front: its outline never
 * changes, and everything on it (face, belly, arms, feet, ears, tail) slides
 * around it. Angles are in degrees, 0 looking straight at you, negative to the
 * drawing's left, which is the way the art faces.
 */

/** How far round Mochi stands when it faces a side. */
const REST = -11;
const TURN_MS = 360;

export type Turn = {
  /** Where the face points. */
  yaw: number;
  /** The leaf on top turns with Mochi, but has further to go: it points sideways. */
  leaf: number;
};

const ease = (k: number) => (k < 0.5 ? 2 * k * k : 1 - (2 - 2 * k) ** 2 / 2);

/** The yaw `ms` into a pose that turns by itself, or null for one that doesn't. */
export function poseTurn(anim: Anim, ms: number): Turn | null {
  switch (anim) {
    case "spin": {
      // Twice round, quick in the middle.
      const by = -720 * ease(Math.min(1, ms / 1700));
      return { yaw: REST + by, leaf: by };
    }
    case "look_around": {
      // Over one shoulder, then the other.
      const k = ms / 3200;
      const yaw = k < 0.4 ? -46 * Math.sin((k / 0.4) * Math.PI) : k < 0.92 ? 52 * Math.sin(((k - 0.4) / 0.52) * Math.PI) : 0;
      return { yaw: REST + yaw, leaf: yaw };
    }
    case "dance": {
      const yaw = 26 * Math.sin((ms / 1000) * Math.PI);
      return { yaw: REST + yaw, leaf: yaw };
    }
    default:
      return null;
  }
}

/** Where Mochi has turned to. The drawing is mirrored at once when it changes
 * sides; starting from the mirrored angle, that shows nothing by itself. */
export function useTurn(anim: Anim, facing: number): Turn {
  const [turn, setTurn] = useState<Turn>({ yaw: REST, leaf: 0 });
  const side = useRef(facing);
  // The first frame after changing sides must already be the mirrored one.
  const flipped = side.current !== facing;
  useEffect(() => {
    const changed = side.current !== facing;
    side.current = facing;
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (still || (!changed && !poseTurn(anim, 0))) {
      setTurn({ yaw: REST, leaf: 0 });
      return;
    }
    const start = performance.now();
    const step = () => {
      const ms = performance.now() - start;
      const posed = poseTurn(anim, ms);
      const left = changed ? 1 - ease(Math.min(1, ms / TURN_MS)) : 0;
      const base = posed ?? { yaw: REST, leaf: 0 };
      setTurn({ yaw: base.yaw - 2 * REST * left, leaf: base.leaf + 180 * left });
      if (!posed && left === 0) clearInterval(timer);
    };
    const timer = setInterval(step, anim === "dance" ? 66 : 33);
    step();
    return () => clearInterval(timer);
  }, [anim, facing]);
  return flipped ? { yaw: -REST, leaf: 180 } : turn;
}

const sin = (d: number) => Math.sin((d * Math.PI) / 180);
const cos = (d: number) => Math.cos((d * Math.PI) / 180);
const n = (v: number) => Math.round(v * 100) / 100;

/** Where everything on Mochi goes at this angle, in its drawing's units. */
export function bodyAt({ yaw, leaf }: Turn) {
  /** Moves a patch drawn centred on `from` round a ball of radius `r`. */
  const patch = (from: number, r: number) => `translate(${n(60 + r * sin(yaw))} 0) scale(${n(Math.max(0, cos(yaw)))} 1) translate(${-from} 0)`;
  // The arms are on its sides, the ears nearly so, the feet under it, toes forward.
  const arm = (at: number) => ({ x: n(60 + 45 * sin(yaw + at)), front: cos(yaw + at) > -0.35 });
  return {
    face: patch(55, 44),
    /** Things held at the mouth follow it without being squeezed. */
    mouth: `translate(${n(5 + 44 * sin(yaw))} 0)`,
    belly: patch(58, 41),
    front: cos(yaw) > 0.02,
    /** Turned far enough that its face reaches the outline. */
    edge: Math.abs(sin(yaw)) > 0.4,
    ears: [n(60 - 25 * cos(yaw)), n(60 + 25 * cos(yaw))],
    armL: arm(-90),
    armR: arm(90),
    feet: [n(60 - 21 * cos(yaw) + 9 * sin(yaw)), n(60 + 21 * cos(yaw) + 9 * sin(yaw))],
    tail: { x: n(60 - 49 * sin(yaw)), front: cos(yaw) < 0 },
    leaf: n(cos(leaf)),
  };
}
