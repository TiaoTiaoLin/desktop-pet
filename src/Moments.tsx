import type { CSSProperties } from "react";
import { WeaponArt } from "./Weapon";
import { HatArt } from "./Hat";
import "./Moments.css";

/**
 * Mochi's own little moments (pet.rs picks them now and then): reading a
 * book, watching a ladybug, and playing with the weapon or hat it has on.
 * All drawn in Mochi's coordinates (viewBox 0 0 120 100, facing left), inside
 * its mirrored group, so nothing here may be text that would read backwards.
 */

/** An arm from Mochi's shoulder to a paw at (px, py), drawn in place of its stubby arm. */
function Reach({ from: [sx, sy], to: [px, py] }: { from: [number, number]; to: [number, number] }) {
  const [dx, dy] = [px - sx, py - sy];
  const [cx, cy] = [(sx + px) / 2, (sy + py) / 2];
  const angle = (Math.atan2(-dx, dy) * 180) / Math.PI;
  return (
    <>
      <ellipse className="skin" cx={cx} cy={cy} rx={6.5} ry={Math.hypot(dx, dy) / 2 + 3} transform={`rotate(${angle} ${cx} ${cy})`} />
      <ellipse className="skin" cx={px} cy={py} rx={6} ry={5.5} />
    </>
  );
}

/** A little book, held open in both paws. */
export function Book() {
  return (
    <g className="book">
      <path className="book-cover" d="M31 66 Q 56 61 81 66 L 81 82 Q 56 78 31 82 Z" />
      <path className="book-page" d="M56 68 Q 45 64 34 66.5 L 34 79.5 Q 45 77 56 80.5 Z" />
      <path className="book-page" d="M56 68 Q 67 64 78 66.5 L 78 79.5 Q 67 77 56 80.5 Z" />
      <path className="book-lines" d="M38 70.5 Q 45 69 52 71 M 38 73.5 Q 45 72 52 74 M 38 76.5 Q 44 75.3 50 76.8" />
      <path className="book-lines" d="M60 71 Q 67 69 74 70.5 M 60 74 Q 67 72 74 73.5 M 60 77 Q 66 75.3 72 76.5" />
      {/* The page being turned, flipping over the spine halfway through. */}
      <path className="book-page page-turn" d="M56 68 Q 67 64 78 66.5 L 78 79.5 Q 67 77 56 80.5 Z" />
      <Reach from={[17, 60]} to={[32, 75]} />
      <Reach from={[103, 60]} to={[80, 75]} />
    </g>
  );
}

/** A ladybug that crawls up to Mochi's feet, gets a poke, and flies off. */
export function Ladybug() {
  return (
    <g className="ladybug">
      <g className="ladybug-wings">
        <ellipse cx="11" cy="85" rx="5" ry="3" transform="rotate(-25 11 85)" />
        <ellipse cx="17" cy="85" rx="5" ry="3" transform="rotate(25 17 85)" />
      </g>
      <g className="ladybug-crawl">
        <path className="ladybug-legs" d="M10 92 l -2 3 M 14 93 l 0 3 M 18 92 l 2 3" />
        <circle className="ladybug-head" cx="20" cy="91" r="2.6" />
        <ellipse className="ladybug-shell" cx="14" cy="90" rx="6" ry="4.6" />
        <path className="ladybug-line" d="M14 85.6 L 14 94.4" />
        <circle className="ladybug-dot" cx="11.4" cy="88.6" r="1.1" />
        <circle className="ladybug-dot" cx="16.6" cy="88.6" r="1.1" />
        <circle className="ladybug-dot" cx="11.8" cy="92" r="0.9" />
        <circle className="ladybug-dot" cx="16.2" cy="92" r="0.9" />
      </g>
    </g>
  );
}

/** The equipped weapon in Mochi's paw, doing its own thing (see Moments.css). */
export function GearPlay({ id }: { id: string }) {
  return (
    <g className="gear-play">
      <g className="gp-move">
        <g transform="translate(13 66) rotate(-18)">
          <WeaponArt id={id} />
        </g>
      </g>
      <GearExtras id={id} />
    </g>
  );
}

/** What each weapon makes: bubbles, wishes, taps, squeaks, sparkles. */
function GearExtras({ id }: { id: string }) {
  switch (id) {
    case "bubble_wand":
      return (
        <g className="bubbles">
          {[0, 1, 2, 3, 4].map((i) => (
            <circle
              key={i}
              cx="44"
              cy="55"
              r={2.2 + (i % 3) * 0.9}
              style={{ "--dx": `${-14 - i * 7}px`, "--dy": `${-18 - (i % 3) * 9}px`, animationDelay: `${0.9 + i * 0.55}s` } as CSSProperties}
            />
          ))}
        </g>
      );
    case "dandelion_staff":
      return (
        <g className="wishes">
          {[0, 1, 2, 3, 4, 5].map((i) => (
            <g
              key={i}
              style={{ "--dx": `${-20 - i * 9}px`, "--dy": `${-26 - (i % 3) * 10}px`, "--spin": `${-40 + i * 25}deg`, animationDelay: `${1.6 + i * 0.22}s` } as CSSProperties}
            >
              <path d="M44 52 L 44 48" />
              <circle cx="44" cy="46.6" r="1.6" />
            </g>
          ))}
        </g>
      );
    case "wooden_spoon":
      // Little tap marks where the spoon drums the ground.
      return (
        <g className="taps">
          <path d="M-8 90 l -3 -2 M -4 87 l 0 -3.5 M 0 90 l 3 -2" />
        </g>
      );
    case "toy_hammer":
      // The squeak: lines bursting from where the hammer lands.
      return (
        <g className="squeak">
          <path d="M-14 84 l -4 -3 M -8 80 l 0 -5 M -2 84 l 4 -3" />
        </g>
      );
    case "twig_sword":
      return (
        <g className="proud-spark">
          <path d="M2 18 l 1.4 3.4 l 3.4 1.4 l -3.4 1.4 l -1.4 3.4 l -1.4 -3.4 l -3.4 -1.4 l 3.4 -1.4 Z" />
        </g>
      );
    case "leaf_shield":
      // "Boo!": a burst of little lines as Mochi pops out.
      return (
        <g className="boo">
          <path d="M22 30 l -4 -3 M 28 26 l -1 -5 M 18 37 l -5 -1" />
        </g>
      );
    default:
      return null;
  }
}

/** What goes with each hat's moment: a beam, a paper plane, a fan, a sparkle. */
export function HatExtras({ id }: { id: string }) {
  switch (id) {
    case "miners_helmet":
      return <path className="lamp-beam" d="M56 19 L -34 2 Q -40 22 -34 42 Z" />;
    case "paper_hat":
      return (
        <g className="paper-plane">
          <path d="M8 50 L 26 44 L 21 50 Z" />
          <path d="M8 50 L 21 50 L 26 54 Z" />
        </g>
      );
    case "straw_hat":
      return (
        <g className="hat-fan">
          <g transform="translate(4 40) rotate(-25) scale(0.5) translate(-60 -30)">
            <HatArt id="straw_hat" />
          </g>
        </g>
      );
    case "explorers_hat":
    case "acorn_cap":
      return (
        <g className="hat-spark">
          <path d="M92 12 l 1.4 3.4 l 3.4 1.4 l -3.4 1.4 l -1.4 3.4 l -1.4 -3.4 l -3.4 -1.4 l 3.4 -1.4 Z" />
        </g>
      );
    default:
      return null;
  }
}
