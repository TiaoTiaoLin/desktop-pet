import type { ReactNode } from "react";
import "./Icons.css";

/**
 * Mochi's own little icons, drawn in the same hand as Mochi and its room: a
 * soft fill and a rounded plum outline. They stand in for the buttons and tabs
 * that are always on screen, so the app doesn't lean on system emoji there.
 */
export type IconName =
  | "chat"
  | "mic"
  | "eye"
  | "tomato"
  | "cup"
  | "stop"
  | "map"
  | "ball"
  | "strawberry"
  | "notebook"
  | "broom"
  | "cog"
  | "power"
  | "speaker"
  | "prev"
  | "next"
  | "play"
  | "pause"
  | "book"
  | "gem"
  | "paw"
  | "sword"
  | "sprout"
  | "house"
  | "pot"
  | "snail"
  | "bed"
  | "lamp"
  | "rug"
  | "table"
  | "frame"
  | "window"
  | "plant"
  | "cloud"
  | "box"
  | "folder"
  | "letters"
  | "pencil"
  | "search"
  | "bookmark"
  | "left"
  | "right";

/** A cog's outline: eight rounded teeth around a ring. */
const COG = (() => {
  const pts: string[] = [];
  const teeth = 8;
  for (let i = 0; i < teeth * 4; i++) {
    const a = (i / (teeth * 4)) * Math.PI * 2 - Math.PI / 2;
    const r = i % 4 === 0 || i % 4 === 1 ? 9.6 : 7.4;
    pts.push(`${(12 + r * Math.cos(a)).toFixed(2)} ${(12 + r * Math.sin(a)).toFixed(2)}`);
  }
  return `M${pts.join(" L")} Z`;
})();

const SHAPES: Record<IconName, ReactNode> = {
  chat: (
    <>
      <path className="f-cream" d="M4 7a3.5 3.5 0 0 1 3.5-3.5h9A3.5 3.5 0 0 1 20 7v5.5a3.5 3.5 0 0 1-3.5 3.5H11l-4.5 4v-4A3 3 0 0 1 4 13z" />
      <circle className="dot" cx="8.6" cy="9.9" r="1.1" />
      <circle className="dot" cx="12" cy="9.9" r="1.1" />
      <circle className="dot" cx="15.4" cy="9.9" r="1.1" />
    </>
  ),
  mic: (
    <>
      <rect className="f-pink" x="8.5" y="2.8" width="7" height="12" rx="3.5" />
      <path className="line" d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3M9 21h6" />
    </>
  ),
  eye: (
    <>
      <path className="f-white" d="M2.5 12C6 6 18 6 21.5 12 18 18 6 18 2.5 12Z" />
      <circle className="f-blue" cx="12" cy="12" r="3.4" />
      <circle className="dot" cx="12" cy="12" r="1.3" />
    </>
  ),
  tomato: (
    <>
      <circle className="f-red" cx="12" cy="13.5" r="7.5" />
      <path className="f-green" d="M12 7.2 8.6 5.4l1.6 2.8L7.5 9.5l3.6-.4L12 11l.9-1.9 3.6.4-2.7-1.3 1.6-2.8z" />
      <path className="line" d="M12 6.8V3.5" />
    </>
  ),
  cup: (
    <>
      <path className="f-cream" d="M4.5 9.5h11v4.5a4.5 4.5 0 0 1-4.5 4.5H9a4.5 4.5 0 0 1-4.5-4.5z" />
      <path className="line" d="M15.5 11h1.3a2.2 2.2 0 0 1 0 4.4h-1.6M8.5 3.5c-.8 1 .8 2-.1 3.2M12 3.5c-.8 1 .8 2-.1 3.2M3.5 20.5h13" />
    </>
  ),
  stop: <rect className="f-lilac" x="6" y="6" width="12" height="12" rx="3" />,
  map: (
    <>
      <path className="f-sand" d="M3.5 6.5 9 4.5l6 2 5.5-2v13l-5.5 2-6-2-5.5 2z" />
      <path className="line" d="M9 4.5v13M15 6.5v13" />
      <path className="dash" d="M5.5 15c1.5-1 2.5-3 4.5-3s2.5 1.5 4.5.5 2.5-3 3.5-4.5" />
    </>
  ),
  ball: (
    <>
      <circle className="f-white" cx="12" cy="12" r="8.5" />
      <path className="f-lilac" d="m12 8.6 3 2.2-1.1 3.5h-3.8L9 10.8z" />
      <path className="line thin" d="M12 8.6V3.6M15 10.8l4.6-1.6M13.9 14.3l2.9 4M10.1 14.3l-2.9 4M9 10.8 4.4 9.2" />
    </>
  ),
  strawberry: (
    <>
      <path className="f-red" d="M12 20.5C6.5 17.5 4.5 12 6.6 9.2c1.8-2.2 9-2.2 10.8 0C19.5 12 17.5 17.5 12 20.5Z" />
      <path className="f-green" d="M12 8.6 9 6.2l1.3 2.6-3 .1 3.1 1.3L12 11l1.6-.8 3.1-1.3-3-.1L15 6.2z" />
      <circle className="seed" cx="9.6" cy="13" r=".7" />
      <circle className="seed" cx="14.4" cy="13" r=".7" />
      <circle className="seed" cx="12" cy="15.6" r=".7" />
    </>
  ),
  notebook: (
    <>
      <rect className="f-blue" x="5" y="3" width="14" height="18" rx="2.5" />
      <path className="f-pink" d="M12 16.2s-3.4-2-3.4-4.3a1.8 1.8 0 0 1 3.4-.8 1.8 1.8 0 0 1 3.4.8c0 2.3-3.4 4.3-3.4 4.3Z" />
      <path className="line" d="M8 3v18" />
    </>
  ),
  folder: (
    <>
      <path className="f-yellow" d="M3.5 7.2c0-1 .8-1.7 1.7-1.7h4.1l2 2.2h7.5c1 0 1.7.8 1.7 1.7v8.4c0 1-.8 1.7-1.7 1.7H5.2c-1 0-1.7-.8-1.7-1.7z" />
      <path className="line thin" d="M3.8 10.2h16.4" />
    </>
  ),
  broom: (
    <>
      <path className="line" d="M18.5 3.5 12 11" />
      <path className="f-yellow" d="m10.5 9.8 4 3.5-4.2 6.2c-2.4.4-5.6-2.4-6.3-4.8z" />
      <path className="line thin" d="m7.5 17.7 3-3.6M9.6 19l2.4-3" />
    </>
  ),
  cog: (
    <>
      <path className="f-lilac" d={COG} />
      <circle className="f-white" cx="12" cy="12" r="3" />
    </>
  ),
  power: <path className="line" d="M7.6 7.4a6.5 6.5 0 1 0 8.8 0M12 3.8v7.4" />,
  speaker: (
    <>
      <path className="f-lilac" d="M3.5 9.5H7l4.5-4v13L7 14.5H3.5z" />
      <path className="line" d="M15 9.2a4 4 0 0 1 0 5.6M17.8 6.6a7.6 7.6 0 0 1 0 10.8" />
    </>
  ),
  prev: <path className="f-plum" d="M18 6v12l-8-6zM6.5 6v12" />,
  next: <path className="f-plum" d="M6 6v12l8-6zM17.5 6v12" />,
  play: <path className="f-plum" d="M8 5.5v13l10-6.5z" />,
  pause: <path className="f-plum" d="M7.5 6h3v12h-3zM13.5 6h3v12h-3z" />,
  book: (
    <>
      <path className="f-lilac" d="M12 6.5C9.5 5 6.3 4.8 3.5 5.5v13c2.8-.7 6-.5 8.5 1 2.5-1.5 5.7-1.7 8.5-1v-13c-2.8-.7-6-.5-8.5 1Z" />
      <path className="line" d="M12 6.5v13" />
    </>
  ),
  gem: (
    <>
      <path className="f-blue" d="M7 4.5h10l4 5-9 10.5-9-10.5z" />
      <path className="line thin" d="M3 9.5h18M9.6 4.5l-2 5L12 20l4.4-10.5-2-5" />
    </>
  ),
  paw: (
    <>
      <path className="f-peach" d="M12 12.2c2.8 0 5.6 3.2 5.6 5.4 0 1.8-1.7 2.4-3 2.1-1.2-.3-1.7-.7-2.6-.7s-1.4.4-2.6.7c-1.3.3-3-.3-3-2.1 0-2.2 2.8-5.4 5.6-5.4Z" />
      <ellipse className="f-peach" cx="5.6" cy="10.6" rx="1.9" ry="2.4" />
      <ellipse className="f-peach" cx="9.4" cy="6.4" rx="1.9" ry="2.5" />
      <ellipse className="f-peach" cx="14.6" cy="6.4" rx="1.9" ry="2.5" />
      <ellipse className="f-peach" cx="18.4" cy="10.6" rx="1.9" ry="2.4" />
    </>
  ),
  sword: (
    <>
      <path className="f-steel" d="M19.8 4.2 19 8.1l-8.4 8.4-3.1-3.1L15.9 5z" />
      <path className="line" d="m5.8 12.4 5.8 5.8M8.3 16.2l-3.8 3.8" />
    </>
  ),
  sprout: (
    <>
      <path className="line" d="M12 20.5V11M7 20.5h10" />
      <path className="f-green" d="M12 12.5C12 8.5 9 6.5 5 7c0 3.5 3 6 7 5.5Z" />
      <path className="f-green" d="M12 10.5c0-3.8 3-6.3 7-5.8 0 3.5-3 6.2-7 5.8Z" />
    </>
  ),
  house: (
    <>
      <path className="f-peach" d="M5 10.5 12 4.6l7 5.9v9H5z" />
      <path className="f-brown" d="M10 19.5v-5h4v5z" />
      <path className="line" d="M3 11.8 12 4.2l9 7.6" />
    </>
  ),
  pot: (
    <>
      <path className="f-pink" d="M5 10.5h14v5a4 4 0 0 1-4 4H9a4 4 0 0 1-4-4z" />
      <path className="line" d="M3.5 10.5h17M5 12.5H3M19 12.5h2M9 3.5c-.7.9.7 1.8 0 2.8M12.5 3.5c-.7.9.7 1.8 0 2.8" />
    </>
  ),
  snail: (
    <>
      <path className="f-cream" d="M3.5 18.5c0-3.5.8-7 2.6-7s2.4 2 2.4 4v3z" />
      <circle className="f-yellow" cx="13.8" cy="13" r="5.6" />
      <path className="line thin" d="M13.8 13a1.1 1.1 0 1 1 1.6.9 2.6 2.6 0 1 1-3.8-2.6" />
      <path className="line" d="M3 18.5h17.5M5.3 11.7 4.4 8.6M7 11.8l.6-3.2" />
    </>
  ),
  bed: (
    <>
      <rect className="f-blue" x="3" y="12.5" width="18" height="4.5" rx="1.5" />
      <rect className="f-white" x="4.5" y="9.8" width="5.5" height="2.7" rx="1.3" />
      <path className="line" d="M3 19.5v-13M21 12.5v7" />
    </>
  ),
  lamp: (
    <>
      <path className="f-yellow" d="M8 3.5h8l2.5 6.5h-13z" />
      <path className="line" d="M12 10v9.5M8.5 20h7" />
    </>
  ),
  rug: (
    <>
      <ellipse className="f-pink" cx="12" cy="14" rx="9.5" ry="5" />
      <ellipse className="line thin" cx="12" cy="14" rx="5.2" ry="2.4" />
    </>
  ),
  table: (
    <>
      <rect className="f-brown" x="3" y="8" width="18" height="3.5" rx="1.5" />
      <path className="line" d="M6.5 11.5v8M17.5 11.5v8" />
    </>
  ),
  frame: (
    <>
      <path className="line" d="M8.5 7 12 3.5 15.5 7" />
      <rect className="f-sand" x="4.5" y="7" width="15" height="12.5" rx="1.5" />
      <path className="f-green" d="M7 17.5 10.5 13l2.5 2.5 2-2 2 4z" />
    </>
  ),
  window: (
    <>
      <rect className="f-blue" x="5" y="3.5" width="14" height="15" rx="1.5" />
      <path className="line" d="M12 3.5v15M5 11h14M3.5 20.5h17" />
    </>
  ),
  plant: (
    <>
      <path className="f-green" d="M12 12.5C12 9 9.5 7 6 7.4c0 3 2.6 5.4 6 5.1Z" />
      <path className="f-green" d="M12 12.5c0-4 2.6-6.6 6.2-6.2 0 3.4-2.6 6.4-6.2 6.2Z" />
      <path className="f-clay" d="M7.5 12.5h9l-1.3 8H8.8z" />
    </>
  ),
  cloud: (
    <>
      <circle className="f-yellow" cx="9" cy="8.5" r="3.8" />
      <path className="f-white" d="M7.5 19.5h10a3.6 3.6 0 0 0 .4-7.2 5 5 0 0 0-9.5.8 3.2 3.2 0 0 0-.9 6.4Z" />
    </>
  ),
  left: <path className="line" d="M14.5 6 8.5 12l6 6" />,
  right: <path className="line" d="m9.5 6 6 6-6 6" />,
  letters: (
    <>
      <rect className="f-peach" x="3" y="5" width="18" height="14" rx="3" />
      <path className="line" d="m6.6 15.6 2.7-7.2 2.7 7.2M7.6 13.2h3.4" />
      <circle className="line" cx="15.6" cy="13.9" r="1.7" />
      <path className="line" d="M17.3 11.9v3.7" />
    </>
  ),
  pencil: (
    <>
      <path className="f-yellow" d="M6 15.2 15.6 5.6a2 2 0 0 1 2.8 0l0 0a2 2 0 0 1 0 2.8L8.8 18z" />
      <path className="f-peach" d="m6 15.2-1.4 4.2 4.2-1.4z" />
      <path className="line thin" d="m13.8 7.4 2.8 2.8" />
    </>
  ),
  search: (
    <>
      <circle className="f-blue" cx="10.5" cy="10.5" r="5.6" />
      <path className="line" d="m14.8 14.8 4.6 4.6" />
    </>
  ),
  bookmark: <path className="f-pink" d="M7 4h10v16l-5-3.6L7 20z" />,
  box: (
    <>
      <path className="f-peach" d="m4 8 8-4 8 4v9l-8 4-8-4z" />
      <path className="line" d="m4 8 8 4 8-4M12 12v9" />
    </>
  ),
};

/** One of Mochi's icons. It takes its size from the text around it. */
export function Icon({ name, className }: { name: IconName; className?: string }) {
  return (
    <svg className={className ? `icon ${className}` : "icon"} viewBox="0 0 24 24" aria-hidden>
      {SHAPES[name]}
    </svg>
  );
}

/** A tiny Mochi, as the "Hi Mochi" button: ears perked and eyes open while
 * it listens; ears drooped and eyes shut while it's paused. */
export function EarsIcon({ perked }: { perked: boolean }) {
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
