import type { ReactNode } from "react";
import "./Critters.css";

/**
 * Mochi's critter friends, drawn in Mochi's own hand: chubby and round, a
 * thick plum outline, a soft belly, pink cheeks and a little smile.
 */

/** The face most critters share: dot eyes with a glint, cheeks and a smile. */
function Face({ x, y, gap = 20, cheeks = true, s = 1 }: { x: number; y: number; gap?: number; cheeks?: boolean; s?: number }) {
  const l = x - gap / 2;
  const r = x + gap / 2;
  return (
    <g transform={s === 1 ? undefined : `translate(${x} ${y}) scale(${s}) translate(${-x} ${-y})`}>
      {cheeks && (
        <>
          <ellipse className="c-cheek" cx={l - 6} cy={y + 8} rx="5" ry="3" />
          <ellipse className="c-cheek" cx={r + 6} cy={y + 8} rx="5" ry="3" />
        </>
      )}
      <circle className="c-eye" cx={l} cy={y} r="3.4" />
      <circle className="c-eye" cx={r} cy={y} r="3.4" />
      <circle className="c-glint" cx={l - 1.1} cy={y - 1.2} r="1.1" />
      <circle className="c-glint" cx={r - 1.1} cy={y - 1.2} r="1.1" />
      <path className="c-line" d={`M${x - 4} ${y + 8} Q ${x} ${y + 12} ${x + 4} ${y + 8}`} />
    </g>
  );
}

/** The chubby body most critters share, centred on x 50. */
const BODY = "M50 24c22 0 32 22 32 40 0 18-14 24-32 24S18 82 18 64c0-18 10-40 32-40Z";

/** Fluffy wool: puffs around an ellipse, outlined only on the outside. */
function Wool({ cx, cy, rx, ry, n, r, className }: { cx: number; cy: number; rx: number; ry: number; n: number; r: number; className: string }) {
  const puffs = Array.from({ length: n }, (_, i) => {
    const a = (i / n) * Math.PI * 2;
    return [cx + rx * Math.cos(a), cy + ry * Math.sin(a)] as const;
  });
  return (
    <>
      {puffs.map(([x, y], i) => (
        <circle key={i} className={className} cx={x} cy={y} r={r} />
      ))}
      <ellipse className={`${className} c-patch`} cx={cx} cy={cy} rx={rx + r * 0.55} ry={ry + r * 0.55} />
    </>
  );
}

/** A hedgehog's spiky coat: a ring of points over an arc. */
function spikes(cx: number, cy: number, r: number, from: number, to: number, n: number) {
  const pt = (a: number, rr: number) => `${(cx + rr * Math.cos(a)).toFixed(1)} ${(cy + rr * Math.sin(a)).toFixed(1)}`;
  const rad = (d: number) => (d * Math.PI) / 180;
  let d = `M${pt(rad(from), r - 6)}`;
  for (let i = 0; i < n; i++) {
    const a0 = from + ((to - from) * i) / n;
    const a1 = from + ((to - from) * (i + 1)) / n;
    d += ` L${pt(rad((a0 + a1) / 2), r + 7)} L${pt(rad(a1), r - 6)}`;
  }
  return `${d} L${pt(rad(to), r - 12)} L${pt(rad(from), r - 12)} Z`;
}

/** A plump five-pointed star. */
function star(cx: number, cy: number, R: number, r: number) {
  const pts = Array.from({ length: 10 }, (_, i) => {
    const a = -Math.PI / 2 + (i * Math.PI) / 5;
    const rr = i % 2 === 0 ? R : r;
    return `${(cx + rr * Math.cos(a)).toFixed(1)} ${(cy + rr * Math.sin(a)).toFixed(1)}`;
  });
  return `M${pts.join(" L")} Z`;
}

const ART: Record<string, ReactNode> = {
  squirrel: (
    <>
      <path className="c-squirrel-tail" d="M64 86C90 88 99 62 90 42 82 24 62 20 58 34c13-3 22 9 19 24-3 13-13 16-13 28Z" />
      <path className="c-squirrel-tip" d="M84 30c-7-7-18-8-24 0 10-1 17 4 20 10 2-4 3-7 4-10Z" />
      <path className="c-squirrel" d="M28 32c-5-11-2-20 5-20 5 2 7 9 7 16zM56 28c0-7 3-15 8-16 7 0 8 9 3 20z" />
      <ellipse className="c-squirrel-dark" cx="36" cy="89" rx="9" ry="4.5" />
      <ellipse className="c-squirrel-dark" cx="60" cy="89" rx="9" ry="4.5" />
      <path className="c-squirrel" d="M48 24c22 0 32 22 32 40 0 18-14 24-32 24S16 82 16 64c0-18 10-40 32-40Z" />
      <ellipse className="c-cream" cx="48" cy="70" rx="20" ry="15" />
      <Face x={48} y={50} />
      {/* An acorn hugged to its belly. */}
      <ellipse className="c-acorn" cx="48" cy="77.5" rx="5" ry="5.8" />
      <path className="c-acorn-cap" d="M42.2 74.5c1-4.5 10.6-4.5 11.6 0z" />
      <path className="c-line thin" d="M48 70.2v-2" />
    </>
  ),
  owl: (
    <>
      <path className="c-owl" d="M22 30 17 10l17 11zM78 30l5-20-17 11z" />
      <ellipse className="c-owl-foot" cx="40" cy="90" rx="6" ry="3" />
      <ellipse className="c-owl-foot" cx="60" cy="90" rx="6" ry="3" />
      <path className="c-owl" d="M50 16c26 0 36 24 36 44 0 22-16 30-36 30S14 82 14 60c0-20 10-44 36-44Z" />
      <ellipse className="c-owl-belly" cx="50" cy="72" rx="21" ry="15" />
      <path className="c-line thin" d="m41 67 3 3 3-3M53 67l3 3 3-3M47 76l3 3 3-3" />
      <path className="c-owl-wing" d="M16 54c-6 11-3 25 8 30 1-11-2-21-8-30ZM84 54c6 11 3 25-8 30-1-11 2-21 8-30Z" />
      <circle className="c-owl-disc" cx="37" cy="44" r="12" />
      <circle className="c-owl-disc" cx="63" cy="44" r="12" />
      <circle className="c-eye" cx="37" cy="44" r="5.2" />
      <circle className="c-eye" cx="63" cy="44" r="5.2" />
      <circle className="c-glint" cx="35.3" cy="42.2" r="1.7" />
      <circle className="c-glint" cx="61.3" cy="42.2" r="1.7" />
      <ellipse className="c-cheek" cx="27" cy="58" rx="4.5" ry="2.8" />
      <ellipse className="c-cheek" cx="73" cy="58" rx="4.5" ry="2.8" />
      <path className="c-beak" d="M45.5 53h9L50 60z" />
    </>
  ),
  snail: (
    <>
      <path className="c-line" d="M33 46 28 31M41 46l4-15" />
      <path className="c-snail" d="M14 87c-5 0-5-7 1-9l11-4c-2-13 0-28 10-30 10 0 12 12 10 26v8h42c6 0 6 9 0 9Z" />
      <circle className="c-white" cx="28" cy="29" r="4.6" />
      <circle className="c-white" cx="45" cy="29" r="4.6" />
      <circle className="c-eye" cx="28.6" cy="29.4" r="2.4" />
      <circle className="c-eye" cx="45.6" cy="29.4" r="2.4" />
      <ellipse className="c-cheek" cx="29" cy="62" rx="3.6" ry="2.4" />
      <ellipse className="c-cheek" cx="44" cy="62" rx="3.6" ry="2.4" />
      <path className="c-line" d="M33 60q3.5 4 7 0" />
      <circle className="c-snail-shell" cx="67" cy="58" r="21" />
      <path className="c-line thin" d="M67 58a3 3 0 0 1 6 0 6 6 0 0 1-12 0 9.5 9.5 0 0 1 19 0 13 13 0 0 1-26 0" />
      <path className="c-shell-shine" d="M56 44q5-4 11-4" />
    </>
  ),
  frog: (
    <>
      <circle className="c-frog" cx="33" cy="38" r="12" />
      <circle className="c-frog" cx="67" cy="38" r="12" />
      <ellipse className="c-frog-dark" cx="28" cy="89" rx="10" ry="4" />
      <ellipse className="c-frog-dark" cx="72" cy="89" rx="10" ry="4" />
      <path className="c-frog" d="M50 36c24 0 36 16 36 32 0 16-16 22-36 22S14 84 14 68c0-16 12-32 36-32Z" />
      <circle className="c-frog c-patch" cx="33" cy="38" r="10.4" />
      <circle className="c-frog c-patch" cx="67" cy="38" r="10.4" />
      <ellipse className="c-frog-belly" cx="50" cy="74" rx="22" ry="12" />
      <circle className="c-white" cx="33" cy="37" r="7" />
      <circle className="c-white" cx="67" cy="37" r="7" />
      <circle className="c-eye" cx="34" cy="38" r="3.4" />
      <circle className="c-eye" cx="66" cy="38" r="3.4" />
      <ellipse className="c-cheek" cx="27" cy="60" rx="5" ry="3" />
      <ellipse className="c-cheek" cx="73" cy="60" rx="5" ry="3" />
      <path className="c-line" d="M39 56q11 8 22 0" />
    </>
  ),
  caterpillar: (
    <>
      <circle className="c-cater" cx="84" cy="80" r="9" />
      <circle className="c-cater-b" cx="70" cy="78" r="11" />
      <circle className="c-cater" cx="54" cy="75" r="13" />
      <path className="c-line" d="M23 40 17 26M37 40l4-14" />
      <circle className="c-cater-dot" cx="17" cy="25" r="3.5" />
      <circle className="c-cater-dot" cx="41" cy="25" r="3.5" />
      <circle className="c-cater-b" cx="30" cy="56" r="18" />
      <circle className="c-cater-spot" cx="56" cy="70" r="3" />
      <circle className="c-cater-spot" cx="72" cy="74" r="2.5" />
      <path className="c-line thin" d="M48 88v3M60 88v3M66 89v2.5M76 89v2.5" />
      <Face x={30} y={53} gap={14} s={0.85} />
    </>
  ),
  butterfly: (
    <>
      <path className="c-line" d="M46 25c-2-8-8-12-12-10M54 25c2-8 8-12 12-10" />
      <path className="c-wing" d="M46 46C30 20 6 22 9 43c2 16 25 17 37 11Z" />
      <path className="c-wing" d="M54 46c16-26 40-24 37-3-2 16-25 17-37 11Z" />
      <path className="c-wing-low" d="M46 58c-16 1-29 13-22 25 8 9 20-4 23-16Z" />
      <path className="c-wing-low" d="M54 58c16 1 29 13 22 25-8 9-20-4-23-16Z" />
      <circle className="c-wing-dot" cx="24" cy="39" r="4.5" />
      <circle className="c-wing-dot" cx="76" cy="39" r="4.5" />
      <circle className="c-wing-dot" cx="30" cy="74" r="3" />
      <circle className="c-wing-dot" cx="70" cy="74" r="3" />
      <ellipse className="c-lilac" cx="50" cy="62" rx="7" ry="21" />
      <circle className="c-lilac" cx="50" cy="36" r="12" />
      <Face x={50} y={35} gap={10} s={0.7} />
    </>
  ),
  bunny: (
    <>
      <path className="c-bunny" d="M37 30c-7-12-9-26-2-27 7-1 11 13 11 27zM54 30c0-14 4-28 11-27 7 1 5 15-2 27z" />
      <path className="c-bunny-ear" d="M39 26c-4-8-5-17-2-18 3 0 5 9 5 18zM58 26c0-9 2-18 5-18 3 1 2 10-2 18z" />
      <circle className="c-bunny" cx="82" cy="76" r="6.5" />
      <ellipse className="c-bunny" cx="37" cy="89" rx="9" ry="4.5" />
      <ellipse className="c-bunny" cx="63" cy="89" rx="9" ry="4.5" />
      <path className="c-bunny" d={BODY} />
      <ellipse className="c-white c-patch" cx="50" cy="70" rx="19" ry="14" />
      <Face x={50} y={51} />
      <ellipse className="c-nose" cx="50" cy="57" rx="2.6" ry="1.8" />
    </>
  ),
  mouse: (
    <>
      <path className="c-line" d="M78 82c12 2 16-8 9-14" />
      <circle className="c-mouse" cx="27" cy="32" r="13" />
      <circle className="c-mouse" cx="73" cy="32" r="13" />
      <circle className="c-mouse-ear" cx="27" cy="32" r="7.5" />
      <circle className="c-mouse-ear" cx="73" cy="32" r="7.5" />
      <ellipse className="c-mouse-dark" cx="38" cy="89" rx="8" ry="4" />
      <ellipse className="c-mouse-dark" cx="62" cy="89" rx="8" ry="4" />
      <path className="c-mouse" d={BODY} />
      <ellipse className="c-mouse-belly" cx="50" cy="71" rx="18" ry="13" />
      <Face x={50} y={52} />
      <ellipse className="c-nose" cx="50" cy="58" rx="2.8" ry="2" />
      <path className="c-line hair" d="M36 61h-9M36 65l-8 2M64 61h9M64 65l8 2" />
    </>
  ),
  bee: (
    <>
      <path className="c-line" d="M44 27c-2-8-7-12-11-10M56 27c2-8 7-12 11-10" />
      <ellipse className="c-bee-wing" cx="28" cy="38" rx="11" ry="15" transform="rotate(-30 28 38)" />
      <ellipse className="c-bee-wing" cx="72" cy="38" rx="11" ry="15" transform="rotate(30 72 38)" />
      <ellipse className="c-bee-dark" cx="39" cy="89" rx="7" ry="3.5" />
      <ellipse className="c-bee-dark" cx="61" cy="89" rx="7" ry="3.5" />
      <path className="c-bee" d={BODY} />
      <path className="c-stripe" d="M23 66q27-8 54 0M27 79q23-7 46 0" />
      <Face x={50} y={48} />
    </>
  ),
  ladybug: (
    <>
      <path className="c-line" d="M43 22c-3-8-8-11-12-9M57 22c3-8 8-11 12-9" />
      <circle className="c-bug-head" cx="50" cy="34" r="15" />
      <ellipse className="c-bug-dark" cx="36" cy="89" rx="6" ry="3" />
      <ellipse className="c-bug-dark" cx="64" cy="89" rx="6" ry="3" />
      <ellipse className="c-bug" cx="50" cy="64" rx="31" ry="26" />
      <path className="c-line" d="M50 39v51" />
      <circle className="c-bug-spot" cx="35" cy="57" r="5" />
      <circle className="c-bug-spot" cx="65" cy="57" r="5" />
      <circle className="c-bug-spot" cx="37" cy="75" r="4" />
      <circle className="c-bug-spot" cx="63" cy="75" r="4" />
      <circle className="c-white" cx="44" cy="30" r="3.6" />
      <circle className="c-white" cx="56" cy="30" r="3.6" />
      <circle className="c-eye" cx="44.5" cy="30.5" r="1.8" />
      <circle className="c-eye" cx="56.5" cy="30.5" r="1.8" />
      <ellipse className="c-cheek" cx="39" cy="37" rx="3.2" ry="2" />
      <ellipse className="c-cheek" cx="61" cy="37" rx="3.2" ry="2" />
    </>
  ),
  crab: (
    <>
      <path className="c-line" d="M40 46 37 32M60 46l3-14M24 70 13 78M26 78l-8 10M76 70l11 8M74 78l8 10M27 58 17 52M73 58l10-6" />
      <path className="c-crab" d="M10 50c-6-8-1-18 8-17 6 1 9 7 7 13l-7-3 2 8c-4 2-8 2-10-1ZM90 50c6-8 1-18-8-17-6 1-9 7-7 13l7-3-2 8c4 2 8 2 10-1Z" />
      <circle className="c-white" cx="37" cy="30" r="5" />
      <circle className="c-white" cx="63" cy="30" r="5" />
      <circle className="c-eye" cx="37.5" cy="30.5" r="2.5" />
      <circle className="c-eye" cx="63.5" cy="30.5" r="2.5" />
      <ellipse className="c-crab" cx="50" cy="66" rx="30" ry="21" />
      <ellipse className="c-crab-belly" cx="50" cy="73" rx="18" ry="9" />
      <ellipse className="c-cheek" cx="35" cy="62" rx="5" ry="3" />
      <ellipse className="c-cheek" cx="65" cy="62" rx="5" ry="3" />
      <path className="c-line" d="M45 60q5 5 10 0" />
    </>
  ),
  bat: (
    <>
      <path className="c-bat-wing" d="M34 54C22 40 7 41 3 52c6 1 8 6 7 11 6-2 10 2 10 8 6-6 11-6 16-4ZM66 54c12-14 27-13 31-2-6 1-8 6-7 11-6-2-10 2-10 8-6-6-11-6-16-4Z" />
      <path className="c-bat" d="M33 42 30 22l14 12zM67 42l3-20-14 12z" />
      <circle className="c-bat" cx="50" cy="59" r="22" />
      <ellipse className="c-bat-belly" cx="50" cy="68" rx="13" ry="10" />
      <Face x={50} y={53} gap={16} s={0.9} />
      <path className="c-fang" d="M46.5 62.5 48 66l1.5-3.5M50.5 62.5 52 66l1.5-3.5" />
      <path className="c-line thin" d="M44 81v4M56 81v4" />
    </>
  ),
  duckling: (
    <>
      <ellipse className="c-beak" cx="40" cy="90" rx="8" ry="3.5" />
      <ellipse className="c-beak" cx="62" cy="90" rx="8" ry="3.5" />
      <ellipse className="c-duck" cx="53" cy="70" rx="29" ry="20" />
      <path className="c-duck-wing" d="M66 62c10 2 14 10 10 17-8 1-14-4-14-10Z" />
      <circle className="c-duck" cx="44" cy="42" r="17" />
      <path className="c-line" d="M44 25c0-6 4-9 8-8" />
      <circle className="c-duck c-patch" cx="46" cy="55" r="9" />
      <Face x={44} y={40} gap={14} s={0.9} />
      <ellipse className="c-beak" cx="44" cy="49" rx="6.5" ry="3.4" />
    </>
  ),
  hedgehog: (
    <>
      <ellipse className="c-hedge-dark" cx="36" cy="89" rx="8" ry="4" />
      <ellipse className="c-hedge-dark" cx="64" cy="89" rx="8" ry="4" />
      <path className="c-hedge-spikes" d={spikes(50, 64, 33, 160, 380, 11)} />
      <path className="c-hedge" d="M50 38c19 0 27 14 27 29 0 15-10 21-27 21S23 82 23 67c0-15 8-29 27-29Z" />
      <circle className="c-hedge" cx="31" cy="42" r="6" />
      <circle className="c-hedge" cx="69" cy="42" r="6" />
      <path className="c-hedge c-patch" d="M50 41c16 0 24 12 24 26 0 13-9 18-24 18s-24-5-24-18c0-14 8-26 24-26Z" />
      <Face x={50} y={58} gap={18} />
      <ellipse className="c-nose dark" cx="50" cy="64" rx="3" ry="2.2" />
    </>
  ),
  goat: (
    <>
      <path className="c-horn" d="M38 29c-3-11-11-17-18-15 6 3 9 9 9 17zM62 29c3-11 11-17 18-15-6 3-9 9-9 17z" />
      <ellipse className="c-goat" cx="17" cy="44" rx="10" ry="5" transform="rotate(20 17 44)" />
      <ellipse className="c-goat" cx="83" cy="44" rx="10" ry="5" transform="rotate(-20 83 44)" />
      <ellipse className="c-hoof" cx="37" cy="89" rx="8" ry="4" />
      <ellipse className="c-hoof" cx="63" cy="89" rx="8" ry="4" />
      <path className="c-goat" d={BODY} />
      <ellipse className="c-goat-belly" cx="50" cy="72" rx="19" ry="13" />
      <Face x={50} y={50} />
      <path className="c-goat" d="M46.8 64.5c.8 4.5 2 7.5 3.2 7.5s2.4-3 3.2-7.5" />
    </>
  ),
  sheep: (
    <>
      <ellipse className="c-hoof" cx="37" cy="90" rx="6" ry="3.5" />
      <ellipse className="c-hoof" cx="63" cy="90" rx="6" ry="3.5" />
      <path className="c-line thick" d="M37 80v8M63 80v8" />
      <Wool cx={50} cy={60} rx={27} ry={22} n={13} r={9} className="c-wool" />
      <ellipse className="c-sheep-ear" cx="27" cy="48" rx="8" ry="4.5" transform="rotate(25 27 48)" />
      <ellipse className="c-sheep-ear" cx="73" cy="48" rx="8" ry="4.5" transform="rotate(-25 73 48)" />
      <ellipse className="c-sheep-face" cx="50" cy="56" rx="15" ry="17" />
      <Wool cx={50} cy={38} rx={9} ry={3} n={5} r={6} className="c-wool" />
      <Face x={50} y={56} gap={13} s={0.85} />
    </>
  ),
  // ---- travellers ----
  badger: (
    <>
      <circle className="c-badger" cx="29" cy="33" r="7" />
      <circle className="c-badger" cx="71" cy="33" r="7" />
      <ellipse className="c-badger-dark" cx="37" cy="89" rx="9" ry="4.5" />
      <ellipse className="c-badger-dark" cx="63" cy="89" rx="9" ry="4.5" />
      <path className="c-badger" d={BODY} />
      <ellipse className="c-badger-belly" cx="50" cy="72" rx="19" ry="13" />
      <path className="c-badger-stripe" d="M34 30c-3 8-3 18 3 26 5 1 8-3 7-8-1-7-3-14-10-18ZM66 30c3 8 3 18-3 26-5 1-8-3-7-8 1-7 3-14 10-18Z" />
      <circle className="c-white" cx="40" cy="48" r="3.8" />
      <circle className="c-white" cx="60" cy="48" r="3.8" />
      <circle className="c-eye" cx="40.5" cy="48.5" r="2" />
      <circle className="c-eye" cx="60.5" cy="48.5" r="2" />
      <ellipse className="c-cheek" cx="31" cy="60" rx="4.5" ry="2.8" />
      <ellipse className="c-cheek" cx="69" cy="60" rx="4.5" ry="2.8" />
      <ellipse className="c-nose dark" cx="50" cy="57" rx="3" ry="2.2" />
      <path className="c-line" d="M46 61q4 3.5 8 0" />
    </>
  ),
  fox: (
    <>
      <path className="c-fox" d="M66 86c22 2 32-16 26-32-4-10-14-12-18-6 8 2 10 10 6 18-3 7-12 10-14 20Z" />
      <path className="c-white c-patch" d="M92 58c-2-6-6-9-10-8 3 3 4 7 3 12 3 0 5-1 7-4Z" />
      <path className="c-fox" d="M27 38 24 13l18 15zM73 38l3-25-18 15z" />
      <path className="c-fox-dark c-patch" d="m27 22 1 9 6-5zM73 22l-1 9-6-5z" />
      <ellipse className="c-fox-dark" cx="37" cy="89" rx="8" ry="4" />
      <ellipse className="c-fox-dark" cx="63" cy="89" rx="8" ry="4" />
      <path className="c-fox" d={BODY} />
      <path className="c-white c-patch" d="M50 54c-9 0-16 4-16 12 0 9 7 18 16 18s16-9 16-18c0-8-7-12-16-12Z" />
      <Face x={50} y={48} />
      <ellipse className="c-nose dark" cx="50" cy="55" rx="2.6" ry="1.9" />
    </>
  ),
  raccoon: (
    <>
      <path className="c-raccoon" d="M68 84c18 2 26-8 24-20-1-6-6-8-9-4 1 8-4 14-16 16Z" />
      <path className="c-stripe thin-stripe" d="M80 66l3 9M87 64l1 9" />
      <circle className="c-raccoon" cx="29" cy="32" r="8" />
      <circle className="c-raccoon" cx="71" cy="32" r="8" />
      <ellipse className="c-raccoon-dark" cx="37" cy="89" rx="8" ry="4" />
      <ellipse className="c-raccoon-dark" cx="63" cy="89" rx="8" ry="4" />
      <path className="c-raccoon" d={BODY} />
      <ellipse className="c-raccoon-belly" cx="50" cy="72" rx="18" ry="12" />
      <path className="c-raccoon-mask" d="M26 48c4-6 14-7 24-3 10-4 20-3 24 3-2 6-9 9-16 7-4-1-6-3-8-3s-4 2-8 3c-7 2-14-1-16-7Z" />
      <circle className="c-white" cx="40" cy="49" r="3.6" />
      <circle className="c-white" cx="60" cy="49" r="3.6" />
      <circle className="c-eye" cx="40.5" cy="49.5" r="1.9" />
      <circle className="c-eye" cx="60.5" cy="49.5" r="1.9" />
      <ellipse className="c-nose dark" cx="50" cy="59" rx="3" ry="2.2" />
      <path className="c-line" d="M46 63q4 3.5 8 0" />
    </>
  ),
  otter: (
    <>
      <path className="c-otter" d="M62 86c16 4 28-2 30-10-8 4-18 4-26 0Z" />
      <circle className="c-otter" cx="32" cy="30" r="6" />
      <circle className="c-otter" cx="68" cy="30" r="6" />
      <ellipse className="c-otter-dark" cx="39" cy="90" rx="7" ry="3.5" />
      <ellipse className="c-otter-dark" cx="61" cy="90" rx="7" ry="3.5" />
      <path className="c-otter" d="M50 22c18 0 26 16 26 34 0 22-8 32-26 32S24 78 24 56c0-18 8-34 26-34Z" />
      <path className="c-otter-face c-patch" d="M50 40c-13 0-19 7-19 15 0 14 8 28 19 28s19-14 19-28c0-8-6-15-19-15Z" />
      <Face x={50} y={44} gap={18} />
      <ellipse className="c-nose dark" cx="50" cy="51" rx="3" ry="2" />
      <path className="c-line hair" d="M38 55h-9M38 58l-8 2M62 55h9M62 58l8 2" />
    </>
  ),
  beaver: (
    <>
      <ellipse className="c-beaver-tail" cx="76" cy="82" rx="18" ry="8" transform="rotate(-18 76 82)" />
      <path className="c-line hair" d="M66 80l18-6M70 86l18-6M72 76l4 10M80 73l4 10" />
      <circle className="c-beaver" cx="30" cy="32" r="7" />
      <circle className="c-beaver" cx="70" cy="32" r="7" />
      <ellipse className="c-beaver-dark" cx="37" cy="89" rx="8" ry="4" />
      <ellipse className="c-beaver-dark" cx="63" cy="89" rx="8" ry="4" />
      <path className="c-beaver" d={BODY} />
      <ellipse className="c-beaver-belly" cx="50" cy="72" rx="18" ry="13" />
      <Face x={50} y={46} />
      <ellipse className="c-nose dark" cx="50" cy="53" rx="3.4" ry="2.4" />
      <path className="c-tooth" d="M46 58h8v6c0 1-1 2-2 2h-4c-1 0-2-1-2-2Z" />
      <path className="c-line hair" d="M50 58v8" />
    </>
  ),
  tortoise: (
    <>
      <ellipse className="c-tort" cx="28" cy="86" rx="8" ry="5" />
      <ellipse className="c-tort" cx="72" cy="86" rx="8" ry="5" />
      <circle className="c-tort" cx="22" cy="54" r="15" />
      <path className="c-tort-shell" d="M26 82c-6-24 6-46 30-46s34 22 28 46Z" />
      <path className="c-line thin" d="M42 50l14-6 14 6v14l-14 6-14-6ZM42 64l-12 12M70 64l12 12M56 70v12M42 50l-8-8M70 50l8-8" />
      <path className="c-tort-rim" d="M24 82h62c3 0 3 6 0 6H24c-3 0-3-6 0-6Z" />
      <Face x={22} y={51} gap={12} s={0.85} />
    </>
  ),
  penguin: (
    <>
      <ellipse className="c-beak" cx="39" cy="90" rx="8" ry="3.5" />
      <ellipse className="c-beak" cx="61" cy="90" rx="8" ry="3.5" />
      <path className="c-peng" d="M20 56c-6 8-6 18-2 24 6-2 8-10 8-18ZM80 56c6 8 6 18 2 24-6-2-8-10-8-18Z" />
      <path className="c-peng" d="M50 16c22 0 30 22 30 42 0 22-12 30-30 30S20 80 20 58c0-20 8-42 30-42Z" />
      <path className="c-white c-patch" d="M50 38c-6-6-20-6-22 6-2 8 0 24 4 32 4 7 12 9 18 9s14-2 18-9c4-8 6-24 4-32-2-12-16-12-22-6Z" />
      <Face x={50} y={50} gap={18} />
      <path className="c-beak" d="M45 56h10l-5 5z" />
    </>
  ),
  bear: (
    <>
      <circle className="c-bear" cx="27" cy="31" r="10" />
      <circle className="c-bear" cx="73" cy="31" r="10" />
      <circle className="c-bear-in" cx="27" cy="31" r="5" />
      <circle className="c-bear-in" cx="73" cy="31" r="5" />
      <ellipse className="c-bear-dark" cx="37" cy="89" rx="9" ry="4.5" />
      <ellipse className="c-bear-dark" cx="63" cy="89" rx="9" ry="4.5" />
      <path className="c-bear" d={BODY} />
      <ellipse className="c-bear-belly" cx="50" cy="74" rx="18" ry="12" />
      <ellipse className="c-bear-muzzle" cx="50" cy="58" rx="10" ry="7" />
      <Face x={50} y={47} cheeks />
      <ellipse className="c-nose dark" cx="50" cy="55" rx="3.2" ry="2.3" />
    </>
  ),
  ghost: (
    <>
      <ellipse className="c-ghost-shadow" cx="50" cy="93" rx="20" ry="3" />
      <path className="c-ghost" d="M22 82V52c0-18 12-30 28-30s28 12 28 30v30c-4 4-7 4-9 0-3 4-7 4-9.5 0-2.5 4-6.5 4-9.5 0-3 4-7 4-9.5 0-2.5 4-6.5 4-9.5 0Z" />
      <path className="c-ghost-arm" d="M22 58c-6 2-9 6-8 10 4 0 7-2 8-4ZM78 58c6 2 9 6 8 10-4 0-7-2-8-4Z" />
      <Face x={50} y={50} />
    </>
  ),
  cloud: (
    <>
      <path className="c-line" d="M34 88v4M50 90v4M66 88v4" />
      <Wool cx={50} cy={60} rx={26} ry={15} n={11} r={11} className="c-cloud" />
      <Face x={50} y={58} />
    </>
  ),
  fairy: (
    <>
      <ellipse className="c-fairy-wing" cx="28" cy="46" rx="13" ry="18" transform="rotate(-25 28 46)" />
      <ellipse className="c-fairy-wing" cx="72" cy="46" rx="13" ry="18" transform="rotate(25 72 46)" />
      <path className="c-line" d="M80 64 90 46" />
      <path className="c-star" d={star(91, 42, 7, 3.2)} />
      <path className="c-fairy-dress" d="M50 50c14 0 24 18 26 34 0 4-2 6-6 6H30c-4 0-6-2-6-6 2-16 12-34 26-34Z" />
      <circle className="c-fairy-hair" cx="50" cy="16" r="7" />
      <circle className="c-fairy-skin" cx="50" cy="38" r="18" />
      <path className="c-fairy-hair c-patch" d="M32 36c0-12 8-18 18-18s18 6 18 18c-6-6-12-8-18-8s-12 2-18 8Z" />
      <path className="c-line" d="M32 37c0-12 8-19 18-19s18 7 18 19" />
      <Face x={50} y={40} gap={14} s={0.9} />
    </>
  ),
  star: (
    <>
      <path className="c-star" d={star(50, 56, 40, 20)} />
      <ellipse className="c-cheek" cx="38" cy="64" rx="4.5" ry="2.8" />
      <ellipse className="c-cheek" cx="62" cy="64" rx="4.5" ry="2.8" />
      <circle className="c-eye" cx="43" cy="56" r="3.2" />
      <circle className="c-eye" cx="57" cy="56" r="3.2" />
      <circle className="c-glint" cx="42" cy="55" r="1.1" />
      <circle className="c-glint" cx="56" cy="55" r="1.1" />
      <path className="c-line" d="M46 64q4 3.5 8 0" />
    </>
  ),
  snow: (
    <>
      <path className="c-twig" d="M22 66 8 56M12 59l-2-6M78 66l14-10M88 59l2-6" />
      <circle className="c-snow" cx="50" cy="70" r="22" />
      <circle className="c-snow" cx="50" cy="36" r="17" />
      <path className="c-scarf" d="M34 47c10 6 22 6 32 0l2 6c-11 6-25 6-36 0ZM58 52l2 14 7-1-3-13Z" />
      <circle className="c-button" cx="50" cy="66" r="2.6" />
      <circle className="c-button" cx="50" cy="76" r="2.6" />
      <Face x={50} y={32} gap={13} s={0.85} />
      <path className="c-carrot" d="M50 37l9 2-9 2z" />
    </>
  ),
  robot: (
    <>
      <path className="c-line" d="M50 22v-9" />
      <circle className="c-bulb" cx="50" cy="11" r="4.5" />
      <path className="c-robot-arm" d="M22 62c-6 0-9 6-7 11 4 1 8-2 8-6ZM78 62c6 0 9 6 7 11-4 1-8-2-8-6Z" />
      <rect className="c-robot-dark" x="34" y="84" width="11" height="7" rx="3" />
      <rect className="c-robot-dark" x="55" y="84" width="11" height="7" rx="3" />
      <rect className="c-robot" x="26" y="56" width="48" height="30" rx="10" />
      <rect className="c-robot-panel" x="40" y="64" width="20" height="12" rx="3" />
      <circle className="c-bulb small" cx="45" cy="70" r="2" />
      <circle className="c-bulb green small" cx="55" cy="70" r="2" />
      <rect className="c-robot" x="22" y="22" width="56" height="38" rx="14" />
      <rect className="c-robot-screen" x="30" y="30" width="40" height="22" rx="8" />
      <circle className="c-screen-eye" cx="42" cy="40" r="3.4" />
      <circle className="c-screen-eye" cx="58" cy="40" r="3.4" />
      <path className="c-screen-line" d="M46 46q4 3.5 8 0" />
      <ellipse className="c-cheek" cx="35" cy="47" rx="3.5" ry="2" />
      <ellipse className="c-cheek" cx="65" cy="47" rx="3.5" ry="2" />
    </>
  ),
};

/** Ids that have drawings so far. */
export const DRAWN = Object.keys(ART);

/** A critter's drawing, or its emoji when it isn't drawn yet. */
export function CritterArt({ id, emoji, size = 40, className }: { id: string; emoji?: string; size?: number; className?: string }) {
  const art = ART[id];
  if (!art) return <span className={className}>{emoji}</span>;
  return (
    <svg className={className ? `critter-art ${className}` : "critter-art"} width={size} height={size} viewBox="0 0 100 100" aria-hidden>
      {art}
    </svg>
  );
}
