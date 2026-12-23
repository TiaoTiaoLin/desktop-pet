import { Gloss, Shade } from "./Shading";
/**
 * Mochi's adventure hats, drawn in the pet's own coordinates (its head is
 * centred at x = 60, the brim sits around y = 32). Used on Mochi (Pet.tsx)
 * and, framed around the head, in the journal.
 */

const INK = "#3b2f4a";
const outline = { stroke: INK, strokeWidth: 2.2, strokeLinejoin: "round" as const };

export function HatArt({ id }: { id: string }) {
  switch (id) {
    case "paper_hat":
      return (
        <g>
          <path d="M34 32 L 60 5 L 86 32 Z" fill="#f4eedc" {...outline} />
          <Shade d="M60 5 L 86 32 H 62 Z" o={0.120} />
          {/* Bits of the old map it was folded from */}
          <path d="M50 22 Q 56 17 62 21 T 72 20" fill="none" stroke="#9fb6d6" strokeWidth={1.4} strokeDasharray="2 2" />
          <circle cx="66" cy="26" r="1.4" fill="#d9534f" />
          <path d="M30 31 L 90 31 L 88 38 L 32 38 Z" fill="#e7dcc0" {...outline} />
        </g>
      );
    case "straw_hat":
      return (
        <g>
          <ellipse cx="60" cy="33" rx="41" ry="7" fill="#e6c06a" {...outline} />
          <path d="M40 32 C 41 12, 79 12, 80 32 Z" fill="#f0d07e" {...outline} />
          <Shade d="M69 18 C 76 21, 79.500 26, 80 32 H 70 C 72 27, 71.500 22, 69 18 Z" />
          <Gloss d="M45 24 Q 47 20 51 18.500" w={2} />
          <path d="M40 27 Q 60 23 80 27 L 80 32 Q 60 28 40 32 Z" fill="#d9534f" {...outline} />
          <path d="M46 18 L 50 22 M 58 15 L 58 20 M 70 17 L 67 21" stroke="#c9a24f" strokeWidth={1.2} />
        </g>
      );
    case "acorn_cap":
      return (
        <g>
          <path d="M60 13 L 63 4" fill="none" stroke={INK} strokeWidth={4.4} strokeLinecap="round" />
          <path d="M60 13 L 63 4" fill="none" stroke="#8a5a2b" strokeWidth={2.2} strokeLinecap="round" />
          <path d="M32 34 C 32 10, 88 10, 88 34 Q 60 27 32 34 Z" fill="#a8743f" {...outline} />
          <Shade d="M72 18 C 83 21, 88 27, 88 34 Q 79 30.500 70 29.500 Q 74 24 72 18 Z" />
          <Gloss d="M38 26 Q 41 20 47 18" w={2} />
          {/* The scaly cap */}
          <path
            d="M40 27 L 46 21 L 52 27 L 58 21 L 64 27 L 70 21 L 76 27 L 82 21 M 46 21 L 52 15 L 58 21 L 64 15 L 70 21"
            fill="none"
            stroke="#7c5129"
            strokeWidth={1.3}
          />
        </g>
      );
    case "explorers_hat":
      return (
        <g>
          <path d="M40 30 C 39 12, 81 12, 80 30 Z" fill="#c99a6b" {...outline} />
          <Shade d="M70 17 C 77 20, 80 25, 80 30 H 70 Q 72.500 24 70 17 Z" />
          <Gloss d="M44.500 23 Q 46 19 50 17.500" w={2} />
          <path d="M52 13 Q 60 19 68 13" fill="none" stroke="#9c7149" strokeWidth={1.6} />
          <path d="M40 26 Q 60 22 80 26 L 80 30 Q 60 26 40 30 Z" fill="#6b4a33" {...outline} />
          <path d="M20 31 Q 26 25 40 28 Q 60 32 80 28 Q 94 25 100 31 Q 96 38 82 35 Q 60 39 38 35 Q 24 38 20 31 Z" fill="#b5855a" {...outline} />
          <path d="M70 25 L 76 19" stroke="#e7c95b" strokeWidth={2} strokeLinecap="round" />
        </g>
      );
    case "miners_helmet":
      return (
        <g>
          <circle className="hat-lamp-glow" cx="60" cy="19" r="13" fill="#fff3a8" opacity={0.45} />
          <path d="M33 33 C 33 7, 87 7, 87 33 Z" fill="#f2c230" {...outline} />
          <Shade d="M72 15 C 83 19, 87 26, 87 33 H 75 Q 77 24 72 15 Z" />
          <Gloss d="M39 25 Q 41 18 48 15.500" w={2.200} />
          <path d="M60 9 L 60 30" stroke="#d9a520" strokeWidth={2} />
          <path d="M29 32 L 91 32 L 89 38 L 31 38 Z" fill="#e0ad1f" {...outline} />
          <circle cx="60" cy="20" r="6.5" fill="#8d8a86" {...outline} />
          <circle cx="60" cy="20" r="4" fill="#fffbe0" />
        </g>
      );
    case "shell_helmet":
      // Shelby's spare shell: a spiral dome, worn like a helmet.
      return (
        <g>
          <path d="M32 34 C 30 8, 90 6, 88 34 Z" fill="#e9b97a" {...outline} />
          <Shade d="M76 15 C 85 20, 88.500 27, 88 34 L 77 32 Q 80 23 76 15 Z" />
          <Gloss d="M38 25 Q 39 19 45 16.500" w={2.200} />
          <path d="M60 31 C 48 31, 44 20, 52 15 C 60 10, 72 15, 71 24 C 70 30, 60 31, 58 25 C 57 21, 63 19, 64 23" fill="none" stroke="#a8743f" strokeWidth={2} strokeLinecap="round" />
          <path d="M28 33 Q 60 28 92 33 L 90 39 Q 60 34 30 39 Z" fill="#d79a55" {...outline} />
        </g>
      );
    default:
      return null;
  }
}

/** A hat framed on its own, for the journal. */
export function HatIcon({ id, size = 28 }: { id: string; size?: number }) {
  return (
    <svg viewBox="16 0 88 44" width={size * 1.6} height={size} aria-hidden>
      <HatArt id={id} />
    </svg>
  );
}
