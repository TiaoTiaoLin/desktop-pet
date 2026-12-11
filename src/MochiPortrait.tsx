import "./MochiPortrait.css";

type Props = {
  size?: number;
  /** Out on a trip: a little backpack, eyes bright with adventure. */
  away?: boolean;
  /** Talking: the mouth opens and closes (for voice previews). */
  talking?: boolean;
};

/**
 * Mochi's face for window headers: the same chubby creature as on the
 * desktop, drawn on its own so other windows don't need the pet's styles.
 */
export default function MochiPortrait({ size = 64, away = false, talking = false }: Props) {
  const cls = ["portrait", away ? "away" : "", talking ? "talking" : ""].filter(Boolean).join(" ");
  return (
    <svg className={cls} width={size} height={size * 0.86} viewBox="0 0 120 103" aria-hidden>
      <ellipse className="p-shadow" cx="60" cy="99" rx="40" ry="4" />
      <g className="p-body">
        <path className="p-stem" d="M58 20 Q 57 12 52 7" />
        <path className="p-leaf" d="M52 8 C 44 2, 36 6, 36 10 C 42 14, 50 13, 52 8 Z" />
        <circle className="p-skin" cx="34" cy="28" r="8" />
        <circle className="p-skin" cx="84" cy="28" r="8" />
        {away && <rect className="p-pack" x="88" y="46" width="22" height="30" rx="7" />}
        <ellipse className="p-foot" cx="38" cy="94" rx="12" ry="5" />
        <ellipse className="p-foot" cx="80" cy="94" rx="12" ry="5" />
        <path
          className="p-skin"
          d="M60 18 C 90 18, 108 50, 108 72 C 108 90, 90 96, 60 96 C 30 96, 12 90, 12 72 C 12 50, 30 18, 60 18 Z"
        />
        <ellipse className="p-belly" cx="58" cy="72" rx="34" ry="20" />
        {away && <path className="p-strap" d="M84 36 Q 92 52 90 74" />}
        <ellipse className="p-cheek" cx="36" cy="58" rx="7" ry="4" />
        <ellipse className="p-cheek" cx="82" cy="58" rx="7" ry="4" />
        {away ? (
          <>
            <circle className="p-eye-dot" cx="45" cy="48" r="3.2" />
            <circle className="p-eye-dot" cx="73" cy="48" r="3.2" />
          </>
        ) : (
          <path className="p-eye" d="M38 48 Q 45 45 52 48 M 66 48 Q 73 45 80 48" />
        )}
        <path className="p-mouth" d="M53 58 Q 59 63 65 58" />
        {talking && <ellipse className="p-mouth-open" cx="59" cy="60" rx="4" ry="3" />}
      </g>
    </svg>
  );
}
