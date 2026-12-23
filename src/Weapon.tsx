import { Gloss, Shade } from "./Shading";
/**
 * Mochi's cozy weapons, drawn with the grip at (0, 0) pointing up, about 36
 * units tall. Used in Mochi's hand (Pet.tsx) and in the journal.
 */
export type WeaponId = "twig_sword" | "wooden_spoon" | "bubble_wand" | "leaf_shield" | "toy_hammer" | "dandelion_staff";

const INK = "#3b2f4a";

/** A thick outlined stroke: the ink line underneath, the colour on top. */
function Stick({ d, color, width = 3.6 }: { d: string; color: string; width?: number }) {
  return (
    <>
      <path d={d} fill="none" stroke={INK} strokeWidth={width + 2.4} strokeLinecap="round" strokeLinejoin="round" />
      <path d={d} fill="none" stroke={color} strokeWidth={width} strokeLinecap="round" strokeLinejoin="round" />
      <path d={d} fill="none" stroke="#fff" strokeOpacity="0.450" strokeWidth={width * 0.300} strokeLinecap="round" transform={`translate(${-width * 0.200} 0)`} />
    </>
  );
}

const outline = { stroke: INK, strokeWidth: 1.8, strokeLinejoin: "round" as const };

export function WeaponArt({ id }: { id: string }) {
  switch (id) {
    case "twig_sword":
      return (
        <g>
          <Stick d="M0 4 L 0 -32" color="#a9774a" />
          <Stick d="M-7 -6 L 7 -6" color="#a9774a" width={3} />
          <path d="M0 -22 C 6 -26, 11 -24, 11 -20 C 7 -18, 3 -19, 0 -22 Z" fill="#8cc084" {...outline} />
          <path d="M2 -22 L 8 -21.500 M -1.200 -13 l 2.200 1.500 M -1 -27 l 2 1.300" stroke="#5f4a2c" strokeWidth="1" strokeLinecap="round" />
        </g>
      );
    case "wooden_spoon":
      return (
        <g>
          <Stick d="M0 4 L 0 -18" color="#d9a066" />
          <ellipse cx="0" cy="-26" rx="6.5" ry="8.5" fill="#d9a066" {...outline} />
          <Shade d="M4 -32.500 C 9 -26, 5 -17.500, 0 -17.500 C -2.500 -17.500, -4.500 -19.500, -5.500 -21.500 C 1 -20.500, 5 -25, 4 -32.500 Z" />
          <ellipse cx="-1.5" cy="-27" rx="2.5" ry="4" fill="#ecc08f" />
        </g>
      );
    case "bubble_wand":
      return (
        <g>
          <Stick d="M0 4 L 0 -20" color="#f2a7c3" width={3} />
          <circle cx="0" cy="-27" r="6.5" fill="none" stroke={INK} strokeWidth="4.2" />
          <circle cx="0" cy="-27" r="6.5" fill="rgba(190, 225, 255, 0.45)" stroke="#f2a7c3" strokeWidth="2" />
          <Gloss d="M-3.500 -27.500 Q -3 -30 -0.800 -30.700" />
          <Gloss d="M7.500 -38.500 q 0.200 -1 1 -1.300" w={1} />
          <circle cx="9" cy="-38" r="3.2" fill="rgba(190, 225, 255, 0.6)" stroke={INK} strokeWidth="1.2" />
          <circle cx="-5" cy="-42" r="2.2" fill="rgba(190, 225, 255, 0.6)" stroke={INK} strokeWidth="1.2" />
        </g>
      );
    case "leaf_shield":
      return (
        <g>
          <path d="M0 -30 C 15 -22, 15 0, 0 8 C -15 0, -15 -22, 0 -30 Z" fill="#7dbb6e" {...outline} />
          <Shade d="M0 -30 C 15 -22, 15 0, 0 8 Z" o={0.130} />
          <Gloss d="M-8.500 -10 Q -8.500 -17 -4.500 -21.500" />
          <path d="M0 -26 L 0 5 M 0 -14 L 7 -19 M 0 -14 L -7 -19 M 0 -4 L 7 -9 M 0 -4 L -7 -9" fill="none" stroke="#4e8a45" strokeWidth="1.4" strokeLinecap="round" />
        </g>
      );
    case "toy_hammer":
      return (
        <g>
          <Stick d="M0 4 L 0 -22" color="#f4d35e" />
          <rect x="-11" y="-35" width="22" height="13" rx="4" fill="#e8645a" {...outline} />
          <path d="M-4 -35 L -4 -22 M 4 -35 L 4 -22" stroke="#fff" strokeOpacity="0.7" strokeWidth="2" />
          <Shade d="M-10.500 -26 H 10.800 V -25 Q 10.500 -22 7 -22 H -7 Q -10.500 -22 -10.500 -26 Z" />
          <Gloss d="M-8 -31.500 h 2" />
        </g>
      );
    case "dandelion_staff":
      return (
        <g>
          <Stick d="M0 4 Q -2 -12 0 -24" color="#8cc084" width={3} />
          <circle cx="0" cy="-31" r="8" fill="#fffdf6" {...outline} />
          <Shade d="M7.600 -33 A 8 8 0 0 1 -6 -25.800 C 1 -24.500, 6.500 -27, 7.600 -33 Z" o={0.120} />
          {[0, 45, 90, 135, 180, 225, 270, 315].map((a) => (
            <circle key={a} cx={Math.cos((a * Math.PI) / 180) * 4.5} cy={-31 + Math.sin((a * Math.PI) / 180) * 4.5} r="0.9" fill="#c9b98a" />
          ))}
          <circle cx="0" cy="-31" r="1.4" fill="#c9b98a" />
        </g>
      );
    default:
      return null;
  }
}

/** A weapon as a small stand-alone picture (for the journal). */
export function WeaponIcon({ id, size = 28 }: { id: string; size?: number }) {
  return (
    <svg viewBox="-16 -46 32 54" width={size * (32 / 54)} height={size} aria-hidden>
      <WeaponArt id={id} />
    </svg>
  );
}
