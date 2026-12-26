import type { ReactNode } from "react";
import "./Icons.css";

/**
 * Mochi's own little icons, drawn in the same hand as Mochi and its room: a
 * soft fill and a rounded plum outline. They stand in for the buttons and tabs
 * that are always on screen, so the app doesn't lean on system emoji there.
 */
export type IconName =
  | "chat"
  | "list"
  | "cake"
  | "mic"
  | "eye"
  | "tomato"
  | "cup"
  | "stop"
  | "map"
  | "ball"
  | "catch"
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
  | "todo"
  | "clock"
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
  cake: (
    <>
      <path className="f-cream" d="M3.5 12.5v7.2h17v-9.2z" />
      <path className="f-pink" d="M3.5 16.9v-2l17-1v2z" />
      <path className="shade" d="M16.5 11.5 20.5 10.5v9.2h-4z" />
      <path className="f-pink" d="M3 13.5c-.6-3 1-4 3-4.5l12-2.5c2.5-.4 3.4 1 3 3.5-.3 1.6-1.9 1.9-2.6.7-.8 1.7-2.7 2-3.6.6-.9 1.8-3 2-3.9.6-.9 1.7-3.1 1.9-4 .6-.9 1.9-3.5 2.3-3.9 1z" />
      <path className="gloss" d="M5.4 11.2c.3-.6.9-.8 1.7-1" />
      <circle className="f-cherry" cx="12.5" cy="5.4" r="2.5" />
      <path className="gloss" d="M11.6 4.7l.5-.4" />
      <path className="line thin" d="M12.7 3c.2-1 .9-1.5 1.8-1.7" />
    </>
  ),
  list: <path className="line bare" d="M5 6.5h14M5 12h14M5 17.5h14" />,
  chat: (
    <>
      <path className="f-pink" d="M10.5 9.5h7.3a2.9 2.9 0 0 1 2.9 2.9v2.7a2.9 2.9 0 0 1-1.5 2.5l.3 2.9-3-2.5h-3.7a2.9 2.9 0 0 1-2.9-2.9z" />
      <path className="f-cream" d="M3 6.4A3.2 3.2 0 0 1 6.2 3.2h7.6A3.2 3.2 0 0 1 17 6.4v3.9a3.2 3.2 0 0 1-3.2 3.2H9.2l-3.8 3.3.3-3.4A3.2 3.2 0 0 1 3 10.3z" />
      <path className="shade" d="M5 12.8h8.8a3.2 3.2 0 0 0 3.2-3.2v.7a3.2 3.2 0 0 1-3.2 3.2H9.2l-3.8 3.3.3-3.4z" />
      <path className="gloss" d="M5 6.6c.1-.8.6-1.3 1.4-1.4" />
      <path className="heart" d="M10 11.3S6.9 9.5 6.9 7.5a1.6 1.6 0 0 1 3.1-.7 1.6 1.6 0 0 1 3.1.7c0 2-3.1 3.8-3.1 3.8Z" />
    </>
  ),
  mic: (
    <>
      <path className="line bare" d="M5.3 11.3a6.7 6.7 0 0 0 13.4 0M12 18v2.8" />
      <path className="line bare" d="M8.3 21h7.4" />
      <rect className="f-pink" x="8.2" y="2.5" width="7.6" height="12.6" rx="3.8" />
      <path className="f-cream" d="M8.2 10h7.6v1.3a3.8 3.8 0 0 1-7.6 0z" />
      <path className="shade" d="M13.3 2.8a3.8 3.8 0 0 1 2.5 3.5v5a3.8 3.8 0 0 1-2.5 3.5z" />
      <path className="line thin" d="M10.3 7.7h.01M13.5 7.7h.01M11.9 5.7h.01" />
      <path className="gloss" d="M10 5.4c.2-.6.5-.9 1-1" />
    </>
  ),
  eye: (
    <>
      <path className="f-steel" d="M3 5.5A2 2 0 0 1 5 3.5h14a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
      <path className="f-blue" d="M5.2 5.7h13.6v8.6H5.2z" />
      <path className="line" d="M12 16.7v3.3M8 20.5h8" />
      <path className="f-white" d="M6.8 10C9 6.7 15 6.7 17.2 10 15 13.3 9 13.3 6.8 10Z" />
      <circle className="f-plum" cx="12" cy="10" r="1.5" />
      <circle className="spark" cx="11.5" cy="9.4" r=".6" />
    </>
  ),
  tomato: (
    <>
      <path className="f-red" d="M12 7.4c4.7-1.6 8.5 1.2 8.5 5.7 0 4.3-3.5 7.7-8.5 7.7s-8.5-3.4-8.5-7.7c0-4.5 3.8-7.3 8.5-5.7Z" />
      <path className="shade" d="M20.3 11.5c.9 5.1-3 9.3-8.3 9.3-3 0-5.4-1.2-6.9-3.1 6 2.3 12.9.3 15.2-6.2Z" />
      <path className="gloss" d="M6 12.7c.1-1.5.8-2.5 2-3" />
      <path className="f-green" d="M12 8.6 8.2 10.7l.8-3-3.3-1.3 3.7-.5L12 3.5l2.6 2.4 3.7.5L15 7.7l.8 3z" />
      <path className="line" d="M12 6.5c0-1.8.5-3 1.7-4" />
    </>
  ),
  cup: (
    <>
      <path className="line bare thin steam" d="M8 6c-1-1.2.9-2 0-3.3M12 6c-1-1.2.9-2 0-3.3" />
      <path className="line" d="M15.8 10.5h1.3a2.4 2.4 0 0 1 0 4.8h-1.7" />
      <path className="f-cream" d="M4 8.7h12v4.8a5 5 0 0 1-5 5H9a5 5 0 0 1-5-5z" />
      <path className="f-brown" d="M4 8.7h12v1.9H4z" />
      <path className="shade" d="M13 10.6h3v2.9a5 5 0 0 1-5 5H9.5c2.5-1.5 3.5-4 3.5-7.9z" />
      <path className="gloss" d="M6.2 12.5c0 1.2.3 2 .9 2.7" />
      <path className="line" d="M3.5 20.8h13" />
    </>
  ),
  stop: (
    <>
      <rect className="f-lilac" x="5" y="5" width="14" height="14" rx="4" />
      <path className="shade" d="M19 11v4a4 4 0 0 1-4 4H9a4 4 0 0 1-3.3-1.7C12.5 18 17.5 16 19 11Z" />
      <path className="gloss" d="M7.3 10V9A1.8 1.8 0 0 1 9 7.2h1.2" />
    </>
  ),
  map: (
    <>
      <path className="f-sand" d="M2.8 6.5 8.8 4.3l6.4 2.2 6-2.2v13.2l-6 2.2-6.4-2.2-6 2.2z" />
      <path className="tint-green" d="M3.6 15.2c1.8-2.2 3.4-1.2 5.2-2.3v4l-5.2 1.9zM15.2 7.3l5.2-1.9v4c-1.6.2-3.6 1.5-5.2.6z" />
      <path className="shade" d="M8.8 4.3 15.2 6.5v13.2l-6.4-2.2z" />
      <path className="line thin" d="M8.8 4.5v13M15.2 6.7v12.8" />
      <path className="dash" d="M5.3 9.2c1.7-.9 3.2.2 4.6 1.7 1.5 1.7 2.7 2.2 4 1.7" />
      <path className="line cross" d="m16.7 11.8 2.6 2.6M19.3 11.8l-2.6 2.6" />
    </>
  ),
  ball: (
    <>
      <circle className="f-white" cx="12" cy="12" r="9" />
      <path className="tint-red" d="M12 12 12 3a9 9 0 0 1 7.8 13.5z" />
      <path className="tint-blue" d="m12 12 7.8 4.5a9 9 0 0 1-15.6 0z" />
      <path className="shade" d="M20.7 9.7C22 16 17.5 21 12 21c-3 0-5.6-1.5-7.2-3.7 6.7 1.7 13.7-.8 15.9-7.6Z" />
      <path className="line thin" d="M12 12V3M12 12l7.8 4.5M12 12l-7.8 4.5" />
      <circle className="line" cx="12" cy="12" r="9" />
      <circle className="f-yellow" cx="12" cy="12" r="2.2" />
      <path className="gloss" d="M5.7 10.3c.4-1.8 1.5-3.2 3-4" />
    </>
  ),
  catch: (
    <>
      <path className="line bare thin" d="M6 20.5c1.6-1.4 3.6-2.1 6-2.1s4.4.7 6 2.1" />
      <path className="line bare thin" d="M8.5 22.3c1.1-.8 2.2-1.2 3.5-1.2s2.4.4 3.5 1.2" />
      <path className="f-green" d="M12 5.4c-1.8-2.4-4.7-2.6-5.7-.9 1.6 1.5 3.7 1.8 5.7.9Z" />
      <path className="f-lilac" d="M12 5.4c4.5 0 7.5 3.7 7.5 7.2 0 2.9-2.7 4.2-7.5 4.2s-7.5-1.3-7.5-4.2c0-3.5 3-7.2 7.5-7.2Z" />
      <path className="shade" d="M18.6 9.8c1.4 2.7.7 5.7-2.2 6.6-1.7.5-4.8.6-7.7.2 4.9-.2 8.7-1.6 9.9-6.8Z" />
      <path className="gloss" d="M7.3 10.2c.5-1.2 1.4-2.1 2.5-2.6" />
      <path className="line thin" d="M8.4 11.4q1.1-1.3 2.2 0M13.4 11.4q1.1-1.3 2.2 0" />
      <circle className="f-pink" cx="7.4" cy="13.2" r="1.1" style={{ stroke: "none" }} />
      <circle className="f-pink" cx="16.6" cy="13.2" r="1.1" style={{ stroke: "none" }} />
      <path className="line bare thin" d="M20.4 3.4v2.6M19.1 4.7h2.6" />
    </>
  ),
  strawberry: (
    <>
      <path className="f-red" d="M12 21.3C6 18 3.7 12 6 8.8c2-2.5 10-2.5 12 0 2.3 3.2 0 9.2-6 12.5Z" />
      <path className="shade" d="M18.3 9.3c1.7 3.3-.6 9-6.3 12-1.6-.9-3-2.1-4-3.4 5.5-.4 9.5-3.3 10.3-8.6Z" />
      <path className="gloss" d="M6.9 12.3c-.1-1 .1-1.8.6-2.3" />
      <circle className="seed" cx="9" cy="12.6" r=".8" />
      <circle className="seed" cx="12.3" cy="13.7" r=".8" />
      <circle className="seed" cx="15.3" cy="12.3" r=".8" />
      <circle className="seed" cx="10.3" cy="16.6" r=".8" />
      <circle className="seed" cx="13.9" cy="16.7" r=".8" />
      <path className="f-green" d="M12 7.8 7 9.6l1.7-2.5L5.5 5.5l3.9.1L12 2.8l2.6 2.8 3.9-.1-3.2 1.6L17 9.6z" />
    </>
  ),
  notebook: (
    <>
      <path className="f-cream" d="M7 4.5h12.5v16.3H7z" />
      <rect className="f-blue" x="4" y="2.8" width="14.5" height="17" rx="2.3" />
      <path className="shade" d="M4 5a2.3 2.3 0 0 1 2.3-2.2h1.2v17H6.3A2.3 2.3 0 0 1 4 17.6z" />
      <path className="line thin" d="M7.5 3v16.6" />
      <path className="f-pink" d="M13 14.9s-3.5-2-3.5-4.3a1.8 1.8 0 0 1 3.5-.8 1.8 1.8 0 0 1 3.5.8c0 2.3-3.5 4.3-3.5 4.3Z" />
      <path className="f-red" d="M14.5 19.8h2.4v3l-1.2-1-1.2 1z" />
    </>
  ),
  folder: (
    <>
      <path className="f-brown" d="M3 7c0-1 .8-1.7 1.7-1.7h4.4l2 2.2h8.2c1 0 1.7.8 1.7 1.7v3H3z" />
      <path className="f-white" d="M5.5 8.2h13v5h-13z" />
      <path className="f-yellow" d="M2.7 11.2c-.1-.8.5-1.5 1.3-1.5h16c.8 0 1.4.7 1.3 1.5l-.9 7.3c-.1.8-.8 1.3-1.5 1.3H5.1c-.8 0-1.4-.5-1.5-1.3z" />
      <path className="shade" d="m21.2 11.5-.8 7c-.1.8-.8 1.3-1.5 1.3H5.1c-.8 0-1.4-.5-1.5-1.3v-.6c7 .5 14.3-1.5 17.6-6.4z" />
      <path className="gloss" d="M5.2 12h4" />
    </>
  ),
  broom: (
    <>
      <path className="thick" d="M19.5 3 13 10.3" />
      <path className="thick-in" d="M19.5 3 13 10.3" />
      <path className="f-yellow" d="m11.3 9.5 4.2 3.7c-.5 3.4-2.2 6.2-5 8.3-3.2-.3-6.7-3.2-7.5-6.3 3.3-1 6.2-2.8 8.3-5.7Z" />
      <path className="shade" d="M15.5 13.2c-.5 3.4-2.2 6.2-5 8.3-1-.1-2-.5-3-1 3.2-2.2 5-5 5.8-9.3z" />
      <path className="f-pink" d="m10.2 11 4.7 4.2.6-2-4.2-3.7z" />
      <path className="line thin" d="m6.3 18.8 3.2-3.7M9.3 20.7l2.7-3.6" />
    </>
  ),
  cog: (
    <>
      <path className="f-lilac" d={COG} />
      <path className="shade" d="M19.3 13.5A7.5 7.5 0 0 1 6 16.5c5.3 1 9.8-.6 11.9-6l1.5.4z" />
      <path className="gloss" d="M6.7 11.3c.2-1.9 1.2-3.3 2.8-4.1" />
      <circle className="f-cream" cx="12" cy="12" r="3.2" />
      <circle className="f-pink" cx="12" cy="12" r="1.1" />
    </>
  ),
  power: (
    <>
      <circle className="f-pink" cx="12" cy="12" r="9" />
      <path className="shade" d="M20.7 9.7C22 16 17.5 21 12 21c-3 0-5.6-1.5-7.2-3.7 6.7 1.7 13.7-.8 15.9-7.6Z" />
      <path className="line" d="M9 8.8a4.5 4.5 0 1 0 6 0M12 6.5v5" />
    </>
  ),
  speaker: (
    <>
      <path className="f-lilac" d="M3 9.3h3.8L12 4.7v14.6l-5.2-4.6H3z" />
      <path className="shade" d="M3 12.5h9v6.8l-5.2-4.6H3z" />
      <path className="gloss" d="m8.2 8.9 1.8-1.6" />
      <path className="line bare" d="M15 9.2a4 4 0 0 1 0 5.6M17.8 6.6a7.6 7.6 0 0 1 0 10.8" />
    </>
  ),
  prev: <path className="f-plum" d="M18 6v12l-8-6zM6.5 6v12" />,
  next: <path className="f-plum" d="M6 6v12l8-6zM17.5 6v12" />,
  play: <path className="f-plum" d="M8 5.5v13l10-6.5z" />,
  pause: <path className="f-plum" d="M7.5 6h3v12h-3zM13.5 6h3v12h-3z" />,
  book: (
    <>
      <path className="f-pink" d="M2.5 6.5 12 8l9.5-1.5v13.7L12 21.5l-9.5-1.3z" />
      <path className="f-cream" d="M12 6.8C9.7 5 6.7 4.4 3.9 4.9v13.2c2.8-.5 5.8.1 8.1 1.8 2.3-1.7 5.3-2.3 8.1-1.8V4.9C17.3 4.4 14.3 5 12 6.8Z" />
      <path className="shade" d="M12 6.8c.9-.7 2-1.2 3-1.5v13.2c-1 .3-2.1.8-3 1.4z" />
      <path className="line thin" d="M12 6.8v13M6.2 8.7c1.2 0 2.3.2 3.4.7M6.2 11.7c1.2 0 2.3.2 3.4.7M16.3 9.2c.7-.3 1.3-.4 1.9-.4" />
    </>
  ),
  gem: (
    <>
      <path className="f-blue" d="M6.5 4h11l4 5.5L12 21 2.5 9.5z" />
      <path className="tint-white" d="M6.5 4h5.5L8 9.5H2.5z" />
      <path className="shade" d="M16 9.5h5.5L12 21z" />
      <path className="line thin" d="M2.8 9.5h18.4M12 4 8 9.5 12 21l4-11.5z" />
      <path className="line bare thin" d="M20.5 2.5v3M19 4h3" />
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
      <path className="f-steel" d="M20.8 3.2 20 8.3l-8.6 8.6-4.3-4.3L15.7 4z" />
      <path className="shade" d="M20.8 3.2 20 8.3l-8.6 8.6L9.3 14.7z" />
      <path className="gloss" d="m10 12 6.3-6.3" />
      <path className="thick" d="m5.2 11.8 7 7M8.3 15.7 4.5 19.5" />
      <path className="thick-in" d="m5.2 11.8 7 7M8.3 15.7 4.5 19.5" />
      <circle className="f-red" cx="4.2" cy="19.8" r="1.7" />
    </>
  ),
  sprout: (
    <>
      <path className="line" d="M12 18V11" />
      <path className="f-green" d="M12 13C12 8.2 8.7 5.8 3.7 6.3 3.7 10.7 7 13.7 12 13Z" />
      <path className="tint-green" d="M12 10.8c0-4.5 3.4-7.3 8.3-6.8 0 4.3-3.3 7.4-8.3 6.8Z" />
      <path className="line" d="M12 10.8c0-4.5 3.4-7.3 8.3-6.8 0 4.3-3.3 7.4-8.3 6.8Z" />
      <path className="line thin" d="M6.5 8.5c2.2.6 3.9 1.9 5 3.7M17.5 6.2c-2.2.7-3.9 2-5 3.9" />
      <path className="f-brown" d="M4.5 21c.7-2.7 3.7-4 7.5-4s6.8 1.3 7.5 4z" />
      <path className="gloss" d="M8 19.2c.8-.5 1.7-.7 2.7-.8" />
    </>
  ),
  house: (
    <>
      <path className="f-red" d="M15.8 4.2h2.7v4h-2.7z" />
      <path className="f-peach" d="M4.5 10.5 12 4l7.5 6.5v10h-15z" />
      <path className="shade" d="M15 7l4.5 3.5v10H15z" />
      <path className="f-brown" d="M10 20.5V16a2 2 0 0 1 4 0v4.5z" />
      <circle className="f-yellow" cx="12" cy="10.9" r="1.7" />
      <path className="roof" d="M2.7 11.8 12 3.7l9.3 8.1" />
      <path className="roof-in" d="M2.7 11.8 12 3.7l9.3 8.1" />
    </>
  ),
  pot: (
    <>
      <path className="line bare thin steam" d="M9 6c-1-1.2.9-2 0-3.3M13.5 6c-1-1.2.9-2 0-3.3" />
      <path className="line" d="M4.8 13H2.6M19.2 13h2.2" />
      <path className="f-pink" d="M4.7 10.2h14.6v5.3a4.7 4.7 0 0 1-4.7 4.7H9.4a4.7 4.7 0 0 1-4.7-4.7z" />
      <path className="shade" d="M15.5 10.2h3.8v5.3a4.7 4.7 0 0 1-4.7 4.7H11c3-1.6 4.5-5 4.5-10z" />
      <path className="gloss" d="M7.2 13.6c0 1.5.4 2.6 1.2 3.3" />
      <path className="f-cream" d="M3.5 8h17v2.6h-17z" />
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
      <path className="f-brown" d="M2.5 5.5h2.7v14H2.5zM18.8 10.5h2.7v9h-2.7z" />
      <path className="f-white" d="M5.2 10.2a1.5 1.5 0 0 1 1.5-1.5h3.6a1.5 1.5 0 0 1 1.5 1.5v2.3H5.2z" />
      <path className="f-blue" d="M5.2 12.3h13.6v5H5.2z" />
      <path className="shade" d="M5.2 15.3h13.6v2H5.2z" />
      <path className="line thin" d="M9.5 12.5v2M13 12.5v2M16.3 12.5v2" />
    </>
  ),
  lamp: (
    <>
      <path className="glow" d="M12 12a7 7 0 1 0 .01 0z" />
      <path className="line" d="M12 10.5v9" />
      <path className="f-yellow" d="M8 3h8l3 8H5z" />
      <path className="shade" d="M13.5 3H16l3 8h-4z" />
      <path className="gloss" d="m8.3 8.6 1-3.2" />
      <path className="f-brown" d="M8 21c.3-1.5 1.8-2.3 4-2.3s3.7.8 4 2.3z" />
    </>
  ),
  rug: (
    <>
      <ellipse className="f-pink" cx="12" cy="13.5" rx="10" ry="5.8" />
      <ellipse className="f-cream" cx="12" cy="13.5" rx="6.6" ry="3.5" />
      <ellipse className="f-lilac" cx="12" cy="13.5" rx="3" ry="1.5" />
      <path className="line thin" d="m3.5 17-1 1.7M7 19l-.6 1.8M12 19.7v1.9M17 19l.6 1.8M20.5 17l1 1.7" />
    </>
  ),
  table: (
    <>
      <path className="f-brown" d="M5.3 11h2.6v9.5H5.3zM16.1 11h2.6v9.5h-2.6z" />
      <rect className="f-brown" x="2.5" y="8.3" width="19" height="3.7" rx="1.6" />
      <path className="shade" d="M3.5 10.5h18a1.6 1.6 0 0 1-1.6 1.5H4.1z" />
      <path className="f-pink" d="M9.5 4.8h5v3.5h-5z" />
      <path className="f-green" d="M12 4.8c-2.7.2-3-2-2.5-3 1.7 0 2.5 1.3 2.5 3Zm0 0c0-2 1.2-3 3-2.8.2 1.8-1 2.9-3 2.8Z" />
    </>
  ),
  frame: (
    <>
      <path className="line" d="M8 7l4-4 4 4" />
      <rect className="f-brown" x="3.5" y="6.8" width="17" height="14" rx="1.8" />
      <path className="f-blue" d="M6.3 9.5h11.4v8.6H6.3z" />
      <circle className="f-yellow" cx="14.8" cy="11.8" r="1.3" />
      <path className="tint-green" d="M6.3 18.1 10 13.3l2.7 2.9 1.8-1.7 3.2 3.6z" />
      <path className="line thin" d="M6.3 18.1 10 13.3l2.7 2.9 1.8-1.7 3.2 3.6" />
    </>
  ),
  window: (
    <>
      <rect className="f-cream" x="4" y="2.8" width="16" height="16.2" rx="2" />
      <path className="f-blue" d="M6.3 5.2h11.4v11.5H6.3z" />
      <path className="gloss" d="m8 9.3 2.3-2.3M14 14.6l2-2" />
      <path className="line" d="M12 5v11.7M6.3 11h11.4" />
      <path className="f-brown" d="M2.7 18.8h18.6v2.4H2.7z" />
    </>
  ),
  plant: (
    <>
      <path className="f-green" d="M12 13C12 8.7 9 6.3 4.7 6.8 4.7 10.4 7.7 13.4 12 13Z" />
      <path className="f-green" d="M12 13c0-5 3-8.2 7.5-7.7 0 4.2-3 8-7.5 7.7Z" />
      <path className="line thin" d="M7.3 8.7c1.9.5 3.4 1.7 4.4 3.5M17 7.6c-2 .9-3.6 2.5-4.6 4.5" />
      <path className="f-clay" d="M7.8 14.5h8.4l-1.2 7H9z" />
      <path className="shade" d="M13.7 14.5h2.5l-1.2 7h-2.3z" />
      <path className="f-clay" d="M6.7 12.6h10.6v2.6H6.7z" />
    </>
  ),
  cloud: (
    <>
      <circle className="f-yellow" cx="9" cy="8.5" r="4" />
      <path className="line bare thin" d="M9 2.7v-1M4.7 4.5l-.8-.8M3 8.7H1.9M13.4 4.4l.7-.7" />
      <path className="f-white" d="M7.2 20h10.6a3.9 3.9 0 0 0 .4-7.8 5.3 5.3 0 0 0-10.1.8A3.5 3.5 0 0 0 7.2 20Z" />
      <path className="shade" d="M21.6 15.5a3.9 3.9 0 0 1-3.8 4.5H7.2a3.5 3.5 0 0 1-3-1.7c6.3 1 13.3.6 17.4-2.8Z" />
    </>
  ),
  left: <path className="line" d="M14.5 6 8.5 12l6 6" />,
  right: <path className="line" d="m9.5 6 6 6-6 6" />,
  letters: (
    <>
      <rect className="f-peach" x="2.5" y="4.5" width="11.5" height="11.5" rx="2.6" transform="rotate(-7 8 10)" />
      <path className="line" d="m5.7 13.5 2.3-6.7 3.3 6.2M6.6 11.3l3.3-.4" />
      <rect className="f-blue" x="11" y="9.5" width="11" height="11" rx="2.6" transform="rotate(6 16 15)" />
      <path className="shade" d="M20.7 13.5l1 .2-.8 5.5a2 2 0 0 1-2.2 1.7l-6-.6c4.2-.3 7.2-2.5 8-6.8z" />
      <path className="line" d="m14.8 12.2-.7 5.7 2.3.2c2.2.1 2.3-2.8.2-3 1.9.1 2-2.6.2-2.7z" />
    </>
  ),
  pencil: (
    <>
      <path className="f-yellow" d="M5.5 15.2 15.7 5l3.6 3.6L9 18.8z" />
      <path className="shade" d="m7.7 17.4 10.1-10.2 1.5 1.4L9 18.8z" />
      <path className="gloss" d="m8 14.5 6.7-6.7" />
      <path className="f-pink" d="m15.7 5 1.5-1.5a1.7 1.7 0 0 1 2.4 0l1.2 1.2a1.7 1.7 0 0 1 0 2.4l-1.5 1.5z" />
      <path className="f-cream" d="m5.5 15.2-1.7 5.3L9 18.8z" />
      <path className="f-plum" d="m4.5 18.5-.7 2 2-.7z" />
      <path className="line bare thin" d="M12.5 21c1.3-1.2 2.3.8 3.7-.2s2.3.5 3.8-.3" />
    </>
  ),
  search: (
    <>
      <path className="thick" d="m15 15 5 5" />
      <path className="thick-in" d="m15 15 5 5" />
      <circle className="f-blue" cx="10.3" cy="10.3" r="6.5" />
      <path className="gloss" d="M6.5 10c.2-1.8 1.4-3 3-3.3" />
    </>
  ),
  todo: (
    <>
      <rect className="f-cream" x="4" y="3" width="16" height="18.5" rx="2.6" />
      <path className="shade" d="M16.5 3h.9A2.6 2.6 0 0 1 20 5.6v13.3a2.6 2.6 0 0 1-2.6 2.6H6.6a2.6 2.6 0 0 1-2.4-1.6c7 .3 11.6-4 12.3-16.9Z" />
      <path className="f-pink" d="M8.6 1.8h6.8v3.4H8.6z" />
      <path className="line" d="m7 10 1.4 1.5L10.8 8.7M7 16l1.4 1.5 2.4-2.8" />
      <path className="line thin" d="M13.4 10.3h3.4M13.4 16.3h3.4" />
    </>
  ),
  clock: (
    <>
      <path className="line" d="m6.6 18.6-1.8 2.2M17.4 18.6l1.8 2.2" />
      <circle className="f-pink" cx="5.6" cy="5.4" r="2.7" />
      <circle className="f-pink" cx="18.4" cy="5.4" r="2.7" />
      <circle className="f-cream" cx="12" cy="12.6" r="8.2" />
      <path className="shade" d="M20 11c1 5.4-3 9.8-8 9.8-2.9 0-5.3-1.3-6.7-3.4 6.4 1.5 12.4-.8 14.7-6.4Z" />
      <path className="line" d="M12 8.2v4.6l3 1.9" />
    </>
  ),
  bookmark: (
    <>
      <path className="f-pink" d="M6.5 3h11v18L12 17l-5.5 4z" />
      <path className="shade" d="M14 3h3.5v18L14 18.4z" />
      <path className="gloss" d="M8.8 5.5v4" />
    </>
  ),
  box: (
    <>
      <path className="f-peach" d="M4 8.5 12 12.5V22l-8-4z" />
      <path className="f-peach" d="M20 8.5 12 12.5V22l8-4z" />
      <path className="shade" d="M20 8.5 12 12.5V22l8-4z" />
      <path className="f-cream" d="m4 8.5 8-4 8 4-8 4z" />
      <path className="f-pink" d="m7.7 6.7 8 4v3.2l1.7-.9V9.8l-8-4z" />
    </>
  ),
};

/** One of Mochi's icons. It takes its size from the text around it. */
export function Icon({ name, className }: { name: IconName; className?: string }) {
  return (
    <svg className={`icon i-${name}${className ? ` ${className}` : ""}`} viewBox="0 0 24 24" aria-hidden>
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
