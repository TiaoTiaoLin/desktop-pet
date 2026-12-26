import { forwardRef, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Icon } from "./Icons";
import { Fondant } from "./cake/Fondant";

export type BarAction =
  | "chat"
  | "voice"
  | "look"
  | "focus"
  | "focus-stop"
  | "todo"
  | "memories"
  | "journal"
  | "learn"
  | "catch"
  | "ball"
  | "strawberry"
  | "slice"
  | "check"
  | "settings"
  | "menu"
  | "wake-pause"
  | "wake-resume";

/** What the system's media controls say is playing. */
export type NowPlaying = { title: string; artist: string; playing: boolean };

type Props = {
  focusing: boolean;
  exploring: boolean;
  focusMinutes: number;
  nowPlaying: NowPlaying | null;
  onAction: (action: BarAction) => void;
};

/** The tray that appears when you rest the cursor on Mochi: the everyday
 * things by name, and the menu for the rest. */
const HoverBar = forwardRef<HTMLDivElement, Props>(function HoverBar({ focusing, exploring, focusMinutes, nowPlaying, onAction }, ref) {
  const button = (action: BarAction, icon: ReactNode, label: string, title?: string, disabled = false) => (
    <button className="bar-btn" title={title} disabled={disabled} onClick={() => onAction(action)}>
      {icon}
      <span>{label}</span>
    </button>
  );
  const media = (action: string, icon: "prev" | "play" | "pause" | "next", label: string) => (
    <button className="music-btn" title={label} aria-label={label} onClick={() => invoke("media_control", { action })}>
      <Icon name={icon} />
    </button>
  );
  return (
    <div ref={ref} className="bar-zone" onPointerDown={(e) => e.stopPropagation()}>
      {nowPlaying && (
        <Fondant className="music" bodyClass="music-body" fill="var(--sponge)" depth={2} radius={10} line={1.9} seed="music" role="toolbar" aria-label="Music">
          <span className="music-title" title={nowPlaying.artist ? `${nowPlaying.title}, ${nowPlaying.artist}` : nowPlaying.title}>
            {nowPlaying.title}
          </span>
          {media("previous", "prev", "Previous")}
          {media("play_pause", nowPlaying.playing ? "pause" : "play", nowPlaying.playing ? "Pause" : "Play")}
          {media("next", "next", "Next")}
        </Fondant>
      )}
      <Fondant className="bar" bodyClass="bar-body" fill="var(--card)" depth={4} radius={14} line={2.2} seed="bar" role="toolbar" aria-label="Mochi">
        {button("chat", <Icon name="chat" />, "Chat")}
        {focusing
          ? button("focus-stop", <Icon name="stop" />, "Stop", "Stop the focus timer")
          : button("focus", <Icon name="tomato" />, "Focus", `Focus for ${focusMinutes} minutes`)}
        {button("journal", <Icon name="map" />, "Trips", "Adventure journal")}
        {button(
          "catch",
          <Icon name="catch" />,
          "Boing",
          exploring ? "Mochi is out exploring" : "Boing! Click to catch, hold to squish — miss to end",
          exploring,
        )}
        {button("menu", <Icon name="list" />, "Menu", "Everything else (or right-click Mochi)")}
      </Fondant>
    </div>
  );
});

export default HoverBar;
