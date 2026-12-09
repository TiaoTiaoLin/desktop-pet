import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import Pet, { type Anim } from "./Pet";
import "./App.css";

type PetState = { anim: Anim; facing: number };

export default function App() {
  const [state, setState] = useState<PetState>({ anim: "fall", facing: -1 });
  const hitRef = useRef<HTMLDivElement>(null);

  // Animation state comes from the Rust pet loop.
  useEffect(() => {
    const unlisten = listen<PetState>("pet-state", (e) => setState(e.payload));
    unlisten.then(() => invoke("pet_ready"));
    return () => {
      unlisten.then((off) => off());
    };
  }, []);

  // Tell Rust where the pet is, so clicks anywhere else pass through the window.
  useEffect(() => {
    const el = hitRef.current;
    if (!el) return;
    const report = () => {
      const r = el.getBoundingClientRect();
      invoke("set_hit_regions", { regions: [{ x: r.x, y: r.y, w: r.width, h: r.height }] });
    };
    report();
    const observer = new ResizeObserver(report);
    observer.observe(el);
    window.addEventListener("resize", report);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", report);
    };
  }, []);

  return (
    <div className="stage" onContextMenu={(e) => e.preventDefault()}>
      <div
        ref={hitRef}
        className="hitbox"
        onPointerDown={(e) => e.button === 0 && invoke("pointer_down")}
        onPointerUp={(e) => e.button === 0 && invoke("pointer_up")}
      >
        <Pet anim={state.anim} facing={state.facing} />
      </div>
    </div>
  );
}
