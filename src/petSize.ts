import { useEffect, useLayoutEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** How big Mochi is on the desktop, times its normal size, kept in step with Settings. */
export function usePetSize(): number {
  const [size, setSize] = useState(1);
  useEffect(() => {
    const apply = (s: { size: number }) => setSize(s.size ?? 1);
    invoke<{ size: number }>("settings_get").then(apply);
    const off = listen<{ size: number }>("settings-changed", (e) => apply(e.payload));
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
