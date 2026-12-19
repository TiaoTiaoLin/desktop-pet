import { useEffect, useLayoutEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type PetSize = "small" | "normal" | "large";

/** Times Mochi's normal size. The pet loop uses the same numbers (settings.rs). */
export const SIZES: Record<PetSize, number> = { small: 0.8, normal: 1, large: 1.25 };

/** How big Mochi is on the desktop, kept in step with Settings. */
export function usePetSize(): number {
  const [size, setSize] = useState(1);
  useEffect(() => {
    const apply = (s: { pet_size: PetSize }) => setSize(SIZES[s.pet_size] ?? 1);
    invoke<{ pet_size: PetSize }>("settings_get").then(apply);
    const off = listen<{ pet_size: PetSize }>("settings-changed", (e) => apply(e.payload));
    return () => {
      off.then((f) => f());
    };
  }, []);
  return size;
}

/**
 * Draws this whole window at Mochi's size, for the windows that are all
 * Mochi's world: its toy, its garden and its trips. Text that must stay
 * readable undoes a shrink with `--size`.
 */
export function useZoomedPage(): number {
  const size = usePetSize();
  useLayoutEffect(() => {
    const page = document.documentElement.style;
    page.setProperty("zoom", String(size));
    page.setProperty("--size", String(size));
  }, [size]);
  return size;
}
