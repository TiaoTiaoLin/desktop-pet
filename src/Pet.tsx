import type { CSSProperties } from "react";

export type Anim = "idle" | "walk" | "sit" | "sleep" | "fall" | "drag" | "happy";

/**
 * "Mochi": an original, chubby, always-sleepy creature, drawn facing left.
 * Placeholder art; swap for your own later.
 */
export default function Pet({ anim, facing }: { anim: Anim; facing: number }) {
  return (
    <div className={`pet anim-${anim}`} style={{ "--facing": facing } as CSSProperties}>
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
            <Eyes anim={anim} />
            <ellipse className="blush" cx="32" cy="54" rx="6" ry="3" />
            <ellipse className="blush" cx="78" cy="54" rx="6" ry="3" />
            <Mouth anim={anim} />
          </g>
        </g>
        {anim === "sleep" && (
          <g className="zzz">
            <text x="86" y="22">z</text>
            <text x="98" y="12">Z</text>
          </g>
        )}
      </svg>
    </div>
  );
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
    case "happy":
      return (
        <g className="line">
          <path d="M35 48 Q 41 41 47 48" />
          <path d="M63 48 Q 69 41 75 48" />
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
          <path className="ink" d="M36 45 A 5 5 0 0 0 46 45 Z" />
          <path className="ink" d="M64 45 A 5 5 0 0 0 74 45 Z" />
          <g className="line">
            <path d="M34 45 L 48 45" />
            <path d="M62 45 L 76 45" />
          </g>
        </g>
      );
  }
}

function Mouth({ anim }: { anim: Anim }) {
  if (anim === "fall" || anim === "drag") {
    return <ellipse className="mouth-o" cx="55" cy="58" rx="3.5" ry="4" />;
  }
  if (anim === "sleep") {
    return (
      <g>
        <path className="line-path" d="M51 57 Q 55 60 59 57" />
        <circle className="sleep-bubble" cx="48" cy="52" r="3" />
      </g>
    );
  }
  return <path className="line-path" d="M50 56 Q 55 61 60 56" />;
}
