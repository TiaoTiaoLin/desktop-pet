import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import Pet, { type Anim } from "./Pet";
import ChatPanel from "./ChatPanel";
import "./App.css";

type PetState = { anim: Anim; facing: number };

export default function App() {
  const [state, setState] = useState<PetState>({ anim: "fall", facing: -1 });
  const [chatOpen, setChatOpen] = useState(false);
  const hitRef = useRef<HTMLDivElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);

  const setChat = useCallback((open: boolean) => {
    setChatOpen(open);
    invoke("chat_open", { open });
  }, []);

  // Animation state comes from the Rust pet loop; the tray can open the chat.
  useEffect(() => {
    const offState = listen<PetState>("pet-state", (e) => setState(e.payload));
    offState.then(() => invoke("pet_ready"));
    const offChat = listen("open-chat", () => setChat(true));
    return () => {
      offState.then((off) => off());
      offChat.then((off) => off());
    };
  }, [setChat]);

  // Tell Rust where the pet and chat are, so clicks anywhere else pass through.
  useEffect(() => {
    const elements = [hitRef.current, panelRef.current].filter((el): el is HTMLDivElement => !!el);
    const report = () => {
      const regions = elements.map((el) => {
        const r = el.getBoundingClientRect();
        return { x: r.x, y: r.y, w: r.width, h: r.height };
      });
      invoke("set_hit_regions", { regions });
    };
    report();
    const observer = new ResizeObserver(report);
    elements.forEach((el) => observer.observe(el));
    window.addEventListener("resize", report);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", report);
    };
  }, [chatOpen]);

  return (
    <div className="stage" onContextMenu={(e) => e.preventDefault()}>
      {chatOpen && <ChatPanel panelRef={panelRef} onClose={() => setChat(false)} />}
      <div
        ref={hitRef}
        className="hitbox"
        title="Double-click to talk"
        onPointerDown={(e) => e.button === 0 && invoke("pointer_down")}
        onPointerUp={(e) => e.button === 0 && invoke("pointer_up")}
        onDoubleClick={() => setChat(true)}
      >
        <Pet anim={state.anim} facing={state.facing} />
      </div>
    </div>
  );
}
