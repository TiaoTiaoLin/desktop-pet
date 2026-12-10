import type { CSSProperties } from "react";

export type Anim =
  | "idle"
  | "walk"
  | "sit"
  | "sleep"
  | "fall"
  | "drag"
  | "happy"
  | "yawn"
  | "look_around"
  | "wave"
  | "dizzy"
  | "loved"
  | "climb"
  | "hang"
  | "jump";

/** How Mochi feels, from its mood: shown in its face and sprout. */
export type Feel = "happy" | "content" | "lonely";

/** Where the eyes look, in tenths: x and y in -10..=10 (screen directions). */
export type Gaze = [number, number];

type Props = { anim: Anim; facing: number; feel: Feel; tired: boolean; gaze: Gaze };

/**
 * "Mochi": an original, chubby, always-sleepy creature, drawn facing left.
 * Placeholder art; swap for your own later.
 */
export default function Pet({ anim, facing, feel, tired, gaze }: Props) {
  // The art is mirrored when facing right, so flip the horizontal gaze to match.
  const style = {
    "--facing": facing,
    "--gx": (-gaze[0] / 10) * facing * 3,
    "--gy": (gaze[1] / 10) * 2,
  } as CSSProperties;
  return (
    <div className={`pet anim-${anim} feel-${feel}${tired ? " tired" : ""}`} style={style}>
      <svg viewBox="0 0 120 100" className="pet-svg" aria-hidden>
        <ellipse className="shadow" cx="60" cy="97" rx="44" ry="4" />
        <g className="facing">
          <g className="body-group">
            {/* Leaf sprout */}
            <g className="sprout">
              <path className="stem" d="M58 20 Q 57 12 52 7" />
              <path className="leaf" d="M52 8 C 44 2, 36 6, 36 10 C 42 14, 50 13, 52 8 Z" />
            </g>
            {/* Ears sit behind the body */}
            <circle className="skin" cx="34" cy="28" r="8" />
            <circle className="skin" cx="84" cy="28" r="8" />
            {/* Feet */}
            <ellipse className="foot" cx="38" cy="94" rx="12" ry="5" />
            <ellipse className="foot" cx="80" cy="94" rx="12" ry="5" />
            {/* Body */}
            <path
              className="skin"
              d="M60 18 C 90 18, 108 50, 108 72 C 108 90, 90 96, 60 96 C 30 96, 12 90, 12 72 C 12 50, 30 18, 60 18 Z"
            />
            <ellipse className="belly" cx="58" cy="72" rx="34" ry="20" />
            {/* Stubby arms */}
            <ellipse className="skin arm arm-l" cx="15" cy="64" rx="7" ry="11" />
            <ellipse className="skin arm arm-r" cx="105" cy="64" rx="7" ry="11" />
            <g className="eyes">
              <Eyes anim={anim} />
            </g>
            <ellipse className="blush" cx="32" cy="54" rx="6" ry="3" />
            <ellipse className="blush" cx="78" cy="54" rx="6" ry="3" />
            <Mouth anim={anim} feel={feel} />
          </g>
        </g>
        {anim === "sleep" && (
          <g className="zzz">
            <text x="86" y="22">z</text>
            <text x="98" y="12">Z</text>
          </g>
        )}
        {anim === "loved" && (
          <g className="hearts">
            <path className="heart" d={heart(30, 22)} />
            <path className="heart" d={heart(88, 18)} />
            <path className="heart" d={heart(60, 8)} />
          </g>
        )}
        {anim === "dizzy" && (
          <g className="stars">
            <text x="34" y="20">✦</text>
            <text x="78" y="20">✦</text>
            <text x="56" y="8">✦</text>
          </g>
        )}
        {anim === "wave" && (
          <text className="hello" x="92" y="20">
            !
          </text>
        )}
      </svg>
    </div>
  );
}

/** A small heart centred on (x, y). */
function heart(x: number, y: number) {
  return `M${x} ${y - 2} C ${x - 3} ${y - 7}, ${x - 9} ${y - 2}, ${x} ${y + 5} C ${x + 9} ${y - 2}, ${x + 3} ${y - 7}, ${x} ${y - 2} Z`;
}

/** A little spiral centred on (x, y), for dizzy eyes. */
function spiral(x: number, y: number) {
  return `M${x} ${y} m 0 -1 a 1 1 0 1 1 -1 1.5 a 2.5 2.5 0 1 1 3.5 -2.5 a 4.5 4.5 0 1 1 -6 4.5`;
}

function Eyes({ anim }: { anim: Anim }) {
  switch (anim) {
    case "sleep":
      return (
        <g className="line">
          <path d="M35 46 Q 41 50 47 46" />
          <path d="M63 46 Q 69 50 75 46" />
        </g>
      );
    case "yawn":
      // Squeezed shut.
      return (
        <g className="line">
          <path d="M35 43 L 46 46 L 35 49" />
          <path d="M75 43 L 64 46 L 75 49" />
        </g>
      );
    case "happy":
    case "wave":
    case "loved":
    case "jump":
      return (
        <g className="line">
          <path d="M35 48 Q 41 41 47 48" />
          <path d="M63 48 Q 69 41 75 48" />
        </g>
      );
    case "dizzy":
      return (
        <g className="line spin-eyes">
          <path d={spiral(41, 46)} />
          <path d={spiral(69, 46)} />
        </g>
      );
    case "fall":
    case "drag":
      // Woken up and surprised.
      return (
        <g>
          <circle className="ink" cx="41" cy="45" r="5" />
          <circle className="ink" cx="69" cy="45" r="5" />
          <circle className="shine" cx="39.5" cy="43.5" r="1.6" />
          <circle className="shine" cx="67.5" cy="43.5" r="1.6" />
        </g>
      );
    default:
      // Half-closed, permanently drowsy.
      return (
        <g className="eyes-drowsy">
          <path className="ink lid" d="M36 45 A 5 5 0 0 0 46 45 Z" />
          <path className="ink lid" d="M64 45 A 5 5 0 0 0 74 45 Z" />
          <g className="line">
            <path d="M34 45 L 48 45" />
            <path d="M62 45 L 76 45" />
          </g>
        </g>
      );
  }
}

function Mouth({ anim, feel }: { anim: Anim; feel: Feel }) {
  switch (anim) {
    case "fall":
    case "drag":
      return <ellipse className="mouth-o" cx="55" cy="58" rx="3.5" ry="4" />;
    case "yawn":
      return <ellipse className="mouth-o yawn-mouth" cx="55" cy="60" rx="5" ry="6" />;
    case "sleep":
      return (
        <g>
          <path className="line-path" d="M51 57 Q 55 60 59 57" />
          <circle className="sleep-bubble" cx="48" cy="52" r="3" />
        </g>
      );
    case "dizzy":
      return <path className="line-path" d="M48 59 Q 51.5 56 55 59 T 62 59" />;
    case "happy":
    case "wave":
    case "loved":
    case "jump":
      // Open, beaming smile.
      return <path className="mouth-open" d="M49 55 Q 55 55 61 55 Q 60 62 55 62 Q 50 62 49 55 Z" />;
  }
  if (feel === "lonely") return <path className="line-path" d="M51 59 Q 55 56 59 59" />;
  if (feel === "happy") return <path className="line-path" d="M48 55 Q 55 62 62 55" />;
  return <path className="line-path" d="M50 56 Q 55 61 60 56" />;
}
