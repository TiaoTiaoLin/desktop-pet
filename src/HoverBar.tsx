import { forwardRef, useState } from "react";

export type BarAction = "chat" | "voice" | "look" | "focus" | "focus-stop" | "memories" | "sleep" | "wake" | "reset" | "forget" | "settings" | "quit";

type Props = {
  asleep: boolean;
  /** The voice models are installed. */
  canTalk: boolean;
  focusing: boolean;
  onAction: (action: BarAction) => void;
};

type Item = { action: BarAction; icon: string; label: string };

/** The row of icons that appears when you rest the cursor on Mochi. */
const HoverBar = forwardRef<HTMLDivElement, Props>(function HoverBar({ asleep, canTalk, focusing, onAction }, ref) {
  const [more, setMore] = useState(false);

  const main: Item[] = [
    { action: "chat", icon: "💬", label: "Chat with Mochi" },
    ...(canTalk ? [{ action: "voice" as const, icon: "🎤", label: "Talk out loud" }] : []),
    { action: "look", icon: "👁", label: "Ask about my screen" },
    focusing
      ? { action: "focus-stop", icon: "⏹", label: "Stop focus timer" }
      : { action: "focus", icon: "🍅", label: "Focus 25 min" },
    { action: "memories", icon: "🧠", label: "What Mochi remembers" },
    asleep ? { action: "wake", icon: "☀️", label: "Wake up" } : { action: "sleep", icon: "💤", label: "Sleep" },
  ];
  const extra: Item[] = [
    { action: "reset", icon: "↺", label: "Reset position" },
    { action: "forget", icon: "🧹", label: "Forget conversation" },
    { action: "settings", icon: "⚙", label: "Settings (language, voice)" },
    { action: "quit", icon: "⏻", label: "Quit Mochi" },
  ];

  return (
    <div ref={ref} className="bar-zone" onPointerDown={(e) => e.stopPropagation()}>
      <div className="bar" role="toolbar" aria-label="Mochi">
        {(more ? extra : main).map((item) => (
          <button
            key={item.action}
            className={item.action === "quit" ? "bar-btn danger" : "bar-btn"}
            title={item.label}
            aria-label={item.label}
            onClick={() => onAction(item.action)}
          >
            {item.icon}
          </button>
        ))}
        <button
          className="bar-btn more"
          title={more ? "Back" : "More"}
          aria-label={more ? "Back" : "More"}
          onClick={() => setMore((m) => !m)}
        >
          {more ? "‹" : "⋯"}
        </button>
      </div>
    </div>
  );
});

export default HoverBar;
