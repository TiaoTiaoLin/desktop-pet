import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { EarsIcon, Icon } from "./Icons";
import { Fondant } from "./cake/Fondant";
import { Button, Meter, Tabs } from "./cake/ui";
import BakingCake, { bakingStep } from "./cake/BakingCake";
import { focusProgress, type FocusSession } from "./FocusTimer";
import type { BarAction } from "./HoverBar";

type Status = { happiness: number; energy: number; slices: number };

type Props = {
  canTalk: boolean;
  /** Mochi can look at this computer's screen. */
  canLook: boolean;
  focus: FocusSession | null;
  focusMinutes: number;
  onFocusMinutes: (minutes: number) => void;
  /** "Hi Mochi" is on: null if it's off, else whether it's paused. */
  wakePaused: boolean | null;
  onAction: (action: BarAction) => void;
  onClose: () => void;
};

const LENGTHS = ["15", "25", "45", "60"];

/** How Mochi is, in a few words. */
function feeling({ happiness, energy }: Status) {
  const mood = happiness < 30 ? "A little lonely" : happiness < 60 ? "Content" : "Very happy";
  return `${mood}, ${energy < 25 ? "very sleepy" : energy < 60 ? "a bit drowsy" : "wide awake"}`;
}

/** Mochi's menu: how it's doing, a focus session, and everything you can do together. */
export default function MenuCard({ canTalk, canLook, focus, focusMinutes, onFocusMinutes, wakePaused, onAction, onClose }: Props) {
  const [status, setStatus] = useState<Status | null>(null);
  const [now, setNow] = useState(() => Date.now() / 1000);
  const card = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const load = () => invoke<Status>("pet_status").then(setStatus).catch(() => {});
    load();
    const every = setInterval(() => {
      load();
      setNow(Date.now() / 1000);
    }, 1000);
    card.current?.focus();
    return () => clearInterval(every);
  }, []);

  /** Esc closes; the arrows walk the buttons in the grid. */
  function onKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape") return onClose();
    const by = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: 3, ArrowUp: -3 }[e.key];
    if (!by || (e.target as HTMLElement).getAttribute("role") === "radio") return;
    const items = [...card.current!.querySelectorAll<HTMLElement>(".menu-item:not(:disabled)")];
    const at = items.indexOf(document.activeElement as HTMLElement);
    e.preventDefault();
    items[at < 0 ? 0 : Math.max(0, Math.min(items.length - 1, at + by))]?.focus();
  }

  const item = (action: BarAction, icon: ReactNode, label: string, title?: string, disabled = false) => (
    <button className="menu-item" title={title} disabled={disabled} onClick={() => onAction(action)}>
      {icon}
      <span>{label}</span>
    </button>
  );
  const left = focus ? Math.max(0, Math.round(focus.ends_at - now)) : 0;
  const clock = `${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")}`;
  const progress = focus ? focusProgress(focus, now) : 0;
  const slices = status?.slices ?? 0;

  return (
    <Fondant className="menu" bodyClass="menu-body" fill="var(--card)" frost={42} depth={5} radius={18} seed="menu" onPointerDown={(e: PointerEvent) => e.stopPropagation()}>
      <div ref={card} role="dialog" aria-label="Mochi's menu" tabIndex={-1} onKeyDown={onKeyDown}>
        <header className="menu-head">
          <span>{status ? feeling(status) : "Mochi"}</span>
          {wakePaused !== null && (
            <button
              title={wakePaused ? "Listen for “Hi Mochi” again" : "Hush: pause “Hi Mochi”"}
              aria-label={wakePaused ? "Listen for Hi Mochi again" : "Pause Hi Mochi"}
              onClick={() => onAction(wakePaused ? "wake-resume" : "wake-pause")}
            >
              <EarsIcon perked={!wakePaused} />
            </button>
          )}
          <button title="Settings" aria-label="Settings" onClick={() => onAction("settings")}>
            <Icon name="cog" />
          </button>
          <button title="Close" aria-label="Close" onClick={onClose}>
            <svg viewBox="0 0 14 14" width="13" height="13" aria-hidden>
              <path d="M3 3l8 8M11 3l-8 8" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" />
            </svg>
          </button>
        </header>

        {focus ? (
          <div className="menu-baking">
            <BakingCake progress={progress} size={84} />
            <div>
              <strong>{clock}</strong>
              <span>{focus.phase === "break" ? "Break time, cake's ready" : bakingStep(progress)}</span>
              <Button small seed="stop-focus" onClick={() => onAction("focus-stop")}>
                Stop
              </Button>
            </div>
          </div>
        ) : (
          <>
          <div className="menu-meters">
            <span>Happiness</span>
            <Meter seed="happy" label="Happiness" value={(status?.happiness ?? 0) / 100} />
            <span>Energy</span>
            <Meter seed="energy" label="Energy" value={(status?.energy ?? 0) / 100} />
          </div>
          <div className="menu-focus">
            <Tabs
              seed="minutes"
              label="Focus minutes"
              value={LENGTHS.includes(String(focusMinutes)) ? String(focusMinutes) : "25"}
              onChange={(v) => onFocusMinutes(Number(v))}
              items={LENGTHS.map((value) => ({ value, label: value }))}
            />
            <Button tone="cherry" seed="start-focus" title={`Focus for ${focusMinutes} minutes and bake a slice`} onClick={() => onAction("focus")}>
              Focus
            </Button>
          </div>
          </>
        )}

        <div className="menu-grid">
          {canTalk ? item("voice", <Icon name="mic" />, "Talk") : item("chat", <Icon name="chat" />, "Chat")}
          {canLook && item("look", <Icon name="eye" />, "My screen", "Ask about what's on your screen")}
          {item("todo", <Icon name="todo" />, "To-do", "Your to-do list and reminders")}
          {item("check", <Icon name="pencil" />, "Fix a text", "Check or translate the text you copied")}
          {item("learn", <Icon name="letters" />, "English", "Learn English")}
          {item("memories", <Icon name="notebook" />, "Memories", "What Mochi remembers")}
          {item("ball", <Icon name="ball" />, "Play ball")}
          {item("strawberry", <Icon name="strawberry" />, "Strawberry", "Give Mochi a strawberry")}
          {item("slice", <Icon name="cake" />, slices ? `Cake × ${slices}` : "No cake yet", slices ? "Share a slice you baked" : "Finish a focus session to bake a slice", slices === 0)}
        </div>
      </div>
    </Fondant>
  );
}
