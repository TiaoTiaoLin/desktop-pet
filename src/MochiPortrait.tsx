import "./MochiPortrait.css";

/**
 * What Mochi is up to in a window's header:
 * - voice: headphones on, humming a note
 * - wake: eyes bright, waving, one ear listening
 * - weather: under a little umbrella in the rain
 * - study: round glasses and an open book
 * - sleepy: nightcap, one eye open, just waking up
 * - box: carrying a cardboard box
 * - cheer: paws up, with sparkles
 */
export type Pose = "plain" | "voice" | "wake" | "weather" | "study" | "sleepy" | "box" | "cheer";

type Props = {
  size?: number;
  pose?: Pose;
  /** Out on a trip: a little backpack, eyes bright with adventure. */
  away?: boolean;
  /** Talking: the mouth opens and closes (for voice previews). */
  talking?: boolean;
};

/**
 * Mochi's face for window headers: the same chubby creature as on the
 * desktop, drawn on its own so other windows don't need the pet's styles.
 */
export default function MochiPortrait({ size = 64, pose = "plain", away = false, talking = false }: Props) {
  const cls = ["portrait", `pose-${pose}`, away ? "away" : "", talking ? "talking" : ""].filter(Boolean).join(" ");
  const bright = away || pose === "wake" || pose === "cheer";
  return (
    <svg className={cls} width={size} height={size * 0.86} viewBox="0 0 120 103" aria-hidden>
      <ellipse className="p-shadow" cx="60" cy="99" rx="40" ry="4" />

      {pose === "weather" && (
        <g className="p-rain">
          <path className="p-drop" d="M10 26 q-3 5 0 7 q3 -2 0 -7 Z" />
          <path className="p-drop" d="M18 4 q-3 5 0 7 q3 -2 0 -7 Z" />
          <path className="p-drop" d="M4 50 q-3 5 0 7 q3 -2 0 -7 Z" />
          <path className="p-drop" d="M114 26 q-3 5 0 7 q3 -2 0 -7 Z" />
        </g>
      )}
      {pose === "cheer" && (
        <g className="p-sparkles">
          <path className="p-spark" d="M10 14 l2 5 5 2 -5 2 -2 5 -2 -5 -5 -2 5 -2 Z" />
          <path className="p-spark" d="M108 6 l1.6 4 4 1.6 -4 1.6 -1.6 4 -1.6 -4 -4 -1.6 4 -1.6 Z" />
          <path className="p-spark small" d="M116 40 l1.2 3 3 1.2 -3 1.2 -1.2 3 -1.2 -3 -3 -1.2 3 -1.2 Z" />
        </g>
      )}

      <g className="p-body">
        {pose !== "sleepy" && pose !== "weather" && (
          <>
            <path className="p-stem" d="M58 20 Q 57 12 52 7" />
            <path className="p-leaf" d="M52 8 C 44 2, 36 6, 36 10 C 42 14, 50 13, 52 8 Z" />
          </>
        )}
        <circle className="p-skin" cx="34" cy="28" r="8" />
        <circle className="p-skin" cx="84" cy="28" r="8" />
        {away && <rect className="p-pack" x="88" y="46" width="22" height="30" rx="7" />}
        {pose === "cheer" && (
          <>
            <ellipse className="p-skin" cx="14" cy="42" rx="7" ry="9" transform="rotate(-25 14 42)" />
            <ellipse className="p-skin" cx="106" cy="42" rx="7" ry="9" transform="rotate(25 106 42)" />
          </>
        )}
        <ellipse className="p-foot" cx="38" cy="94" rx="12" ry="5" />
        <ellipse className="p-foot" cx="80" cy="94" rx="12" ry="5" />
        <path
          className="p-skin"
          d="M60 18 C 90 18, 108 50, 108 72 C 108 90, 90 96, 60 96 C 30 96, 12 90, 12 72 C 12 50, 30 18, 60 18 Z"
        />
        <ellipse className="p-belly" cx="58" cy="72" rx="34" ry="20" />
        {away && <path className="p-strap" d="M84 36 Q 92 52 90 74" />}
        {pose === "wake" && (
          <g transform="rotate(-30 20 50)">
            <ellipse className="p-skin p-wave" cx="20" cy="50" rx="7" ry="9" />
          </g>
        )}
        <ellipse className="p-cheek" cx="36" cy="58" rx="7" ry="4" />
        <ellipse className="p-cheek" cx="82" cy="58" rx="7" ry="4" />

        {/* Eyes. */}
        {pose === "sleepy" ? (
          <>
            <path className="p-eye" d="M38 48 Q 45 51 52 48" />
            <circle className="p-eye-dot" cx="73" cy="47" r="2.6" />
          </>
        ) : bright ? (
          <>
            <circle className="p-eye-dot" cx="45" cy="48" r="3.2" />
            <circle className="p-eye-dot" cx="73" cy="48" r="3.2" />
          </>
        ) : (
          <path className="p-eye" d="M38 48 Q 45 45 52 48 M 66 48 Q 73 45 80 48" />
        )}

        {/* Mouth. */}
        {pose === "sleepy" ? (
          <ellipse className="p-yawn" cx="59" cy="60" rx="3.2" ry="4" />
        ) : pose === "cheer" || pose === "wake" ? (
          <path className="p-grin" d="M52 57 Q 59 66 66 57 Z" />
        ) : (
          <path className="p-mouth" d="M53 58 Q 59 63 65 58" />
        )}
        {talking && <ellipse className="p-mouth-open" cx="59" cy="60" rx="4" ry="3" />}

        {pose === "voice" && (
          <>
            <path className="p-band" d="M24 44 C 20 4, 98 4, 94 44" />
            <rect className="p-cup" x="15" y="36" width="14" height="22" rx="6" />
            <rect className="p-cup" x="89" y="36" width="14" height="22" rx="6" />
          </>
        )}

        {pose === "study" && (
          <>
            <circle className="p-lens" cx="45" cy="48" r="9" />
            <circle className="p-lens" cx="73" cy="48" r="9" />
            <path className="p-line thin" d="M54 47 Q 59 44 64 47" />
            <path className="p-page" d="M34 70 Q 46 68 58 74 L 58 92 Q 46 86 34 88 Z" />
            <path className="p-page right" d="M58 74 Q 70 68 82 70 L 82 88 Q 70 86 58 92 Z" />
            <path className="p-line thin" d="M39 76 Q 46 75 53 78 M39 81 Q 46 80 53 83 M63 78 Q 70 75 77 76 M63 83 Q 70 80 77 81" />
            <ellipse className="p-skin" cx="33" cy="84" rx="6" ry="5" />
            <ellipse className="p-skin" cx="83" cy="84" rx="6" ry="5" />
          </>
        )}

        {pose === "sleepy" && (
          <>
            <path className="p-cap" d="M28 34 C 30 8, 76 2, 98 16 C 106 22, 110 32, 106 42 C 98 28, 66 22, 28 34 Z" />
            <path className="p-cap-band" d="M27 35 C 50 24, 80 22, 100 32" />
            <circle className="p-pompom" cx="107" cy="44" r="6" />
          </>
        )}

        {pose === "box" && (
          <>
            <rect className="p-box" x="32" y="64" width="54" height="30" rx="3" />
            <path className="p-flap" d="M32 64 L 26 56 L 52 56 L 56 64 M86 64 L 92 56 L 66 56 L 62 64" />
            <path className="p-tape" d="M52 64 H 66 V 94 H 52 Z" />
            <ellipse className="p-skin" cx="31" cy="78" rx="6" ry="7" />
            <ellipse className="p-skin" cx="87" cy="78" rx="6" ry="7" />
          </>
        )}

        {pose === "weather" && (
          <>
            <path className="p-handle" d="M72 -12 L 88 66 Q 90 73 84 72" />
            <path
              className="p-umbrella"
              d="M30 14 Q 66 -30 114 4 Q 104 0 98 9 Q 89 -1 79 6 Q 70 -2 60 7 Q 50 1 41 11 Q 36 9 30 14 Z"
            />
            <path className="p-line thin" d="M72 -12 Q 58 -2 60 7 M72 -12 Q 84 -4 79 6" />
            <ellipse className="p-skin" cx="88" cy="60" rx="6" ry="7" />
          </>
        )}
      </g>

      {pose === "voice" && <path className="p-note" d="M108 26 V 10 L 116 8 M108 26 a3.4 2.8 -20 1 1 -1 -1" />}
      {pose === "wake" && <path className="p-listen" d="M96 18 q 6 6 0 13 M102 13 q 10 11 0 23" />}
      {pose === "sleepy" && <path className="p-z" d="M100 2 h 8 l -8 8 h 8" />}
    </svg>
  );
}
