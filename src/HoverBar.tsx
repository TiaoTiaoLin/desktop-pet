import { forwardRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export type BarAction =
  | "chat"
  | "voice"
  | "look"
  | "focus"
  | "focus-stop"
  | "memories"
  | "journal"
  | "ball"
  | "strawberry"
  | "reset"
  | "forget"
  | "settings"
  | "quit";

/** What Windows' media controls say is playing. */
export type NowPlaying = { title: string; artist: string; playing: boolean };

type Props = {
  /** The voice models are installed. */
  canTalk: boolean;
  focusing: boolean;
  nowPlaying: NowPlaying | null;
  onAction: (action: BarAction) => void;
};

type Item = { action: BarAction; icon: string; label: string };

/** The row of icons that appears when you rest the cursor on Mochi. */
const HoverBar = forwardRef<HTMLDivElement, Props>(function HoverBar(
  { canTalk, focusing, nowPlaying, onAction },
  ref,
) {
  const [more, setMore] = useState(false);

  const main: Item[] = [
    { action: "chat", icon: "💬", label: "Chat with Mochi" },
    ...(canTalk ? [{ action: "voice" as const, icon: "🎤", label: "Talk out loud" }] : []),
    { action: "look", icon: "👁", label: "Ask about my screen" },
    focusing
      ? { action: "focus-stop", icon: "⏹", label: "Stop focus timer" }
      : { action: "focus", icon: "🍅", label: "Focus 25 min (Mochi goes exploring)" },
    { action: "memories", icon: "🧠", label: "What Mochi remembers" },
    { action: "journal", icon: "🗺", label: "Adventure journal" },
  ];
  const extra: Item[] = [
    { action: "ball", icon: "⚽", label: "Play ball (again to put it away)" },
    { action: "strawberry", icon: "🍓", label: "Give a strawberry (Mochi eats it or plants it)" },
    { action: "reset", icon: "↺", label: "Reset position" },
    { action: "forget", icon: "🧹", label: "Forget conversation" },
    { action: "settings", icon: "⚙", label: "Settings (language, voice)" },
    { action: "quit", icon: "⏻", label: "Quit Mochi" },
  ];

  return (
    <div ref={ref} className="bar-zone" onPointerDown={(e) => e.stopPropagation()}>
      {nowPlaying && (
        <div className="music" role="toolbar" aria-label="Music">
          <span className="music-title" title={nowPlaying.artist ? `${nowPlaying.title} — ${nowPlaying.artist}` : nowPlaying.title}>
            ♪ {nowPlaying.title}
          </span>
          <button className="music-btn" title="Previous" aria-label="Previous" onClick={() => invoke("media_control", { action: "previous" })}>
            ⏮
          </button>
          <button
            className="music-btn"
            title={nowPlaying.playing ? "Pause" : "Play"}
            aria-label={nowPlaying.playing ? "Pause" : "Play"}
            onClick={() => invoke("media_control", { action: "play_pause" })}
          >
            {nowPlaying.playing ? "⏸" : "▶"}
          </button>
          <button className="music-btn" title="Next" aria-label="Next" onClick={() => invoke("media_control", { action: "next" })}>
            ⏭
          </button>
        </div>
      )}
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
