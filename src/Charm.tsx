/**
 * Mochi's charms, drawn centred on where its paw holds them (0, 0), about 22
 * units tall and rising above it. Used in Mochi's paw for its charm moments
 * (Moments.tsx) and in the journal.
 */

const INK = "#3b2f4a";
const outline = { stroke: INK, strokeWidth: 1.6, strokeLinejoin: "round" as const };
const line = { fill: "none", stroke: INK, strokeWidth: 1.3, strokeLinecap: "round" as const };

/** A five-pointed star of radius r, centred on (cx, cy). */
function star(cx: number, cy: number, r: number) {
  const pts = Array.from({ length: 10 }, (_, i) => {
    const a = (i * Math.PI) / 5 - Math.PI / 2;
    const d = i % 2 === 0 ? r : r * 0.45;
    return `${(cx + d * Math.cos(a)).toFixed(2)} ${(cy + d * Math.sin(a)).toFixed(2)}`;
  });
  return `M${pts.join(" L ")} Z`;
}

export function CharmArt({ id }: { id: string }) {
  switch (id) {
    case "lucky_clover":
      return (
        <g>
          <path d="M0 4 Q 2 -3 0 -9" fill="none" stroke={INK} strokeWidth={3.6} strokeLinecap="round" />
          <path d="M0 4 Q 2 -3 0 -9" fill="none" stroke="#6aa85e" strokeWidth={1.8} strokeLinecap="round" />
          <g className="clover-leaves">
            {[0, 90, 180, 270].map((a) => (
              <path
                key={a}
                d="M0 -13 C -2 -17, -8 -17, -7 -12 C -8 -9, -3 -9, 0 -13 Z"
                transform={`rotate(${a} 0 -13) rotate(-45 0 -13)`}
                fill="#7dbb6e"
                {...outline}
              />
            ))}
            <circle cx="0" cy="-13" r="1.4" fill="#4e8a45" />
          </g>
        </g>
      );
    case "tiny_bell":
      return (
        <g>
          <circle cx="0" cy="-17" r="2.2" fill="none" stroke={INK} strokeWidth={1.4} />
          <path d="M-7 -1 C -7 -12, -4 -15, 0 -15 C 4 -15, 7 -12, 7 -1 L 9 2 L -9 2 Z" fill="#f2c94c" {...outline} />
          <path d="M-3 -11 Q -4 -6 -4 -2" fill="none" stroke="#fff3b8" strokeWidth={1.6} strokeLinecap="round" />
          <circle cx="0" cy="4" r="2" fill="#c98f2a" {...outline} />
          <path d="M-4 -14 L 0 -12 L 4 -14 L 4 -10 L 0 -12 L -4 -10 Z" fill="#e8645a" stroke={INK} strokeWidth={1} />
        </g>
      );
    case "berry_basket":
      return (
        <g>
          <path d="M-8 -6 Q 0 -21 8 -6" {...line} strokeWidth={1.8} />
          <circle cx="-4" cy="-7" r="3" fill="#e8524a" {...outline} />
          <circle cx="2" cy="-8.5" r="3" fill="#e8524a" {...outline} />
          <circle cx="6" cy="-6.5" r="2.6" fill="#7b5ea7" {...outline} />
          <path d="M-10 -6 L 10 -6 L 7 6 L -7 6 Z" fill="#c99a6b" {...outline} />
          <path d="M-8.5 -1 L 8.5 -1 M -5 -6 L -4 6 M 0 -6 L 0 6 M 5 -6 L 4 6" fill="none" stroke="#9c7149" strokeWidth={1} />
        </g>
      );
    case "compass":
      return (
        <g>
          <circle cx="0" cy="-19" r="2" fill="none" stroke={INK} strokeWidth={1.3} />
          <circle cx="0" cy="-8" r="9" fill="#e6c06a" {...outline} />
          <circle cx="0" cy="-8" r="6.4" fill="#fffaf0" stroke="#c9a24f" strokeWidth={1} />
          <g className="compass-needle">
            <path d="M0 -13.5 L 1.8 -8 L -1.8 -8 Z" fill="#e8524a" />
            <path d="M0 -2.5 L 1.8 -8 L -1.8 -8 Z" fill="#7a8fb0" />
          </g>
          <circle cx="0" cy="-8" r="1" fill={INK} />
        </g>
      );
    case "paper_lantern":
      return (
        <g>
          <circle className="lantern-glow" cx="0" cy="-8" r="14" fill="#ffe9a0" opacity={0.45} />
          <path d="M0 -22 L 0 -17" {...line} />
          <rect x="-4" y="-17.5" width="8" height="3" rx="1" fill={INK} />
          <ellipse cx="0" cy="-8" rx="8" ry="8.5" fill="#e8645a" {...outline} />
          <path d="M-4 -15 Q -7 -8 -4 -1 M 4 -15 Q 7 -8 4 -1 M 0 -16.5 L 0 0.5" fill="none" stroke="#b8453d" strokeWidth={1} />
          <ellipse cx="-2.5" cy="-11" rx="1.6" ry="3" fill="#ffd0a8" opacity={0.8} />
          <rect x="-4" y="-0.5" width="8" height="3" rx="1" fill={INK} />
          <path d="M0 2.5 L 0 6" stroke="#e8645a" strokeWidth={1.4} strokeLinecap="round" />
        </g>
      );
    case "star_pin":
      return (
        <g>
          <path d={star(0, -8, 9)} fill="#ffe27a" {...outline} />
          <path d={star(0, -8, 4.4)} fill="#fff6c4" />
          <circle cx="-2.5" cy="-11" r="1.2" fill="#fff" />
        </g>
      );
    case "explorers_satchel":
      return (
        <g>
          <path d="M-8 -6 Q 0 -20 8 -6" {...line} strokeWidth={2} />
          <rect x="-10" y="-7" width="20" height="14" rx="3" fill="#b5855a" {...outline} />
          <path d="M-10 -5 Q -10 -8 -7 -8 L 7 -8 Q 10 -8 10 -5 L 10 0 Q 0 3 -10 0 Z" fill="#8f6440" {...outline} />
          <rect x="-2" y="-1" width="4" height="4" rx="1" fill="#e7c95b" stroke={INK} strokeWidth={1} />
        </g>
      );
    case "spiral_charm":
      return (
        <g>
          <circle cx="0" cy="-17" r="2" fill="none" stroke={INK} strokeWidth={1.3} />
          <g className="spiral-swirl">
            <circle cx="0" cy="-7" r="8" fill="#e9b97a" {...outline} />
            <path d="M0 -7 C 2 -7, 2 -10, 0 -10 C -3.5 -10, -3.5 -4, 0 -3.8 C 5 -3.5, 5.5 -12, 0 -12.6" fill="none" stroke="#a8743f" strokeWidth={1.4} strokeLinecap="round" />
          </g>
        </g>
      );
    default:
      return null;
  }
}

/** A charm as a small stand-alone picture (for the journal). */
export function CharmIcon({ id, size = 28 }: { id: string; size?: number }) {
  return (
    <svg viewBox="-13 -24 26 32" width={size * (26 / 32)} height={size} aria-hidden>
      <CharmArt id={id} />
    </svg>
  );
}
