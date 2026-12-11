import { forwardRef, useState, type ReactNode } from "react";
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
  | "forget"
  | "settings"
  | "wake-pause"
  | "wake-resume"
  | "quit";

/** What Windows' media controls say is playing. */
export type NowPlaying = { title: string; artist: string; playing: boolean };

type Props = {
  /** The voice models are installed. */
  canTalk: boolean;
  focusing: boolean;
  /** "Hi Mochi" is on: null if it's off, else whether it's paused. */
  wakePaused: boolean | null;
  nowPlaying: NowPlaying | null;
  onAction: (action: BarAction) => void;
};

type Item = { action: BarAction; icon: ReactNode; label: string };

/** A tiny Mochi, as the "Hi Mochi" button: ears perked and eyes open while
 * it listens; ears drooped and eyes shut while it's paused. */
function EarsIcon({ perked }: { perked: boolean }) {
  return (
    <svg className={perked ? "ears-icon" : "ears-icon paused"} viewBox="0 0 24 24" aria-hidden>
      {perked ? (
        <>
          <circle className="ears-skin" cx="5.5" cy="6.5" r="3.6" />
          <circle className="ears-skin" cx="18.5" cy="6.5" r="3.6" />
        </>
      ) : (
        <>
          <ellipse className="ears-skin" cx="4" cy="11" rx="3.6" ry="3" />
          <ellipse className="ears-skin" cx="20" cy="11" rx="3.6" ry="3" />
        </>
      )}
      <ellipse className="ears-skin" cx="12" cy="14" rx="9.5" ry="8" />
      {perked ? (
        <>
          <circle className="ears-eye" cx="8.6" cy="13.5" r="1.2" />
          <circle className="ears-eye" cx="15.4" cy="13.5" r="1.2" />
        </>
      ) : (
        <path className="ears-shut" d="M7.2 14 H 10 M 14 14 H 16.8" />
      )}
    </svg>
  );
}

/** The row of icons that appears when you rest the cursor on Mochi. */
const HoverBar = forwardRef<HTMLDivElement, Props>(function HoverBar(
  { canTalk, focusing, wakePaused, nowPlaying, onAction },
  ref,
) {
  const [more, setMore] = useState(false);
  /** The button under the cursor, named in a little caption. */
  const [hovered, setHovered] = useState<string | null>(null);

  // The everyday things, in small groups; the rest are one tap away under ⋯.
  const talk: Item[] = [
    { action: "chat", icon: "💬", label: "Chat" },
    ...(canTalk ? [{ action: "voice" as const, icon: "🎤", label: "Talk out loud" }] : []),
    { action: "look", icon: "👁", label: "Ask about my screen" },
  ];
  const days: Item[] = [
    focusing
      ? { action: "focus-stop", icon: "⏹", label: "Stop focus timer" }
      : { action: "focus", icon: "🍅", label: "Focus 25 min" },
    { action: "journal", icon: "🗺", label: "Adventure journal" },
  ];
  const wake: Item[] =
    wakePaused === null
      ? []
      : wakePaused
        ? [{ action: "wake-resume", icon: <EarsIcon perked={false} />, label: "Listen for “Hi Mochi” again" }]
        : [{ action: "wake-pause", icon: <EarsIcon perked />, label: "Pause “Hi Mochi”" }];
  const main = [talk, days, wake].filter((g) => g.length > 0);
  const extra: Item[][] = [
    [
      { action: "ball", icon: "⚽", label: "Play ball" },
      { action: "strawberry", icon: "🍓", label: "Give a strawberry" },
    ],
    [
      { action: "memories", icon: "🧠", label: "What Mochi remembers" },
      { action: "forget", icon: "🧹", label: "Forget this chat" },
    ],
    [
      { action: "settings", icon: "⚙", label: "Settings" },
      { action: "quit", icon: "⏻", label: "Quit Mochi" },
    ],
  ];

  const button = (item: Item) => (
    <button
      key={item.action}
      className={item.action === "quit" ? "bar-btn danger" : "bar-btn"}
      aria-label={item.label}
      onPointerEnter={() => setHovered(item.label)}
      onPointerLeave={() => setHovered(null)}
      onClick={() => onAction(item.action)}
    >
      {item.icon}
    </button>
  );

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
      <div className={more ? "bar more-open" : "bar"} role="toolbar" aria-label="Mochi" key={more ? "more" : "main"}>
        {(more ? extra : main).map((group, i) => (
          <div key={i} className="bar-group">
            {group.map(button)}
          </div>
        ))}
        <button
          className="bar-btn more"
          aria-label={more ? "Back" : "More"}
          onPointerEnter={() => setHovered(more ? "Back" : "More")}
          onPointerLeave={() => setHovered(null)}
          onClick={() => {
            setMore((m) => !m);
            setHovered(null);
          }}
        >
          {more ? "‹" : "⋯"}
        </button>
      </div>
      {hovered && <div className="bar-caption">{hovered}</div>}
    </div>
  );
});

export default HoverBar;
