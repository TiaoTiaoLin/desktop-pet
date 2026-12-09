import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import Pet, { type Anim } from "./Pet";
import ChatPanel from "./ChatPanel";
import NoticeCard, { type Notice } from "./NoticeCard";
import FocusTimer, { type FocusSession } from "./FocusTimer";
import "./App.css";

type PetState = { anim: Anim; facing: number };

export default function App() {
  const [state, setState] = useState<PetState>({ anim: "fall", facing: -1 });
  const [chatOpen, setChatOpen] = useState(false);
  const [notices, setNotices] = useState<Notice[]>([]);
  const [focus, setFocus] = useState<FocusSession | null>(null);
  const hitRef = useRef<HTMLDivElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);

  const openChat = useCallback(() => {
    setChatOpen(true);
    invoke("warm_up");
  }, []);

  // Events from Rust: animation state, tray "Talk", notices, focus timer.
  useEffect(() => {
    const offs = [
      listen<PetState>("pet-state", (e) => setState(e.payload)),
      listen("open-chat", openChat),
      // A newer notice with the same id (e.g. the focus timer) replaces the old one.
      listen<Notice>("notice", (e) => setNotices((n) => [...n.filter((x) => x.id !== e.payload.id), e.payload])),
      listen<FocusSession | null>("focus-state", (e) => setFocus(e.payload)),
    ];
    offs[0].then(() => invoke("pet_ready"));
    invoke<FocusSession | null>("focus_state").then(setFocus);
    return () => offs.forEach((off) => off.then((f) => f()));
  }, [openChat]);

  // Grow the window while the chat or a notice is showing. Only the chat
  // takes keyboard focus, so a reminder never interrupts your typing.
  const expanded = chatOpen || notices.length > 0;
  useEffect(() => {
    invoke("set_panel", { open: expanded, focus: chatOpen });
  }, [expanded, chatOpen]);

  // Tell Rust where the pet and panel are, so clicks anywhere else pass through.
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
  }, [expanded]);

  function answerNotice(notice: Notice, action: string) {
    setNotices((n) => n.filter((x) => x.id !== notice.id));
    if (action === "reply") openChat();
    else if (action !== "dismiss") invoke("notice_action", { action });
  }

  return (
    <div className="stage" onContextMenu={(e) => e.preventDefault()}>
      {expanded && (
        <div className="panel" ref={panelRef}>
          {notices.map((n) => (
            <NoticeCard key={n.id} notice={n} onAction={(a) => answerNotice(n, a)} />
          ))}
          {chatOpen && <ChatPanel onClose={() => setChatOpen(false)} />}
        </div>
      )}
      <div
        ref={hitRef}
        className="hitbox"
        title="Double-click to talk"
        onPointerDown={(e) => e.button === 0 && invoke("pointer_down")}
        onPointerUp={(e) => e.button === 0 && invoke("pointer_up")}
        onDoubleClick={openChat}
      >
        <Pet anim={state.anim} facing={state.facing} />
        {focus && <FocusTimer session={focus} />}
      </div>
    </div>
  );
}
