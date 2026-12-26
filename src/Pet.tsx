import type { CSSProperties } from "react";
import HeldItem, { type Kind } from "./HeldItem";
import { Gloss, Shade } from "./Shading";
import { bodyAt, useTurn } from "./turn";
import { WeaponArt } from "./Weapon";
import { HatArt } from "./Hat";
import { Bubblegum, Hoop, Juggling, PaperPlane, Parachute, Teacup } from "./Tricks";
import { Book, CharmPlay, GearPlay, HatExtras, Ladybug } from "./Moments";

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
  | "jump"
  // Weather moments
  | "splash"
  | "shake"
  | "catch_snow"
  | "snowman"
  | "shiver"
  | "fan"
  | "melt"
  | "butterfly"
  // Music and toys
  | "dance"
  | "chase"
  | "kick"
  // Garden
  | "fetch"
  | "carry"
  | "eat"
  | "dig"
  // Adventures
  | "depart"
  | "away"
  | "return"
  | "stash"
  | "cook"
  // Picking a word off the screen: looking down at it, holding it, tucking it away.
  | "peek"
  | "hold_word"
  | "tuck_word"
  | "tucked"
  | "tuck_peek"
  // Adventure mode: walking a trip on the spot while the place goes by.
  | "trek"
  // Mochi's own little moments (Moments.tsx).
  | "read"
  | "bug"
  | "gear_play"
  | "charm_play"
  | "hat_play"
  // Showing off.
  | "stretch"
  | "spin"
  | "roll"
  | "sneeze"
  | "zoomies"
  | "peekaboo"
  | "bubblegum"
  | "juggle"
  | "hula"
  | "tea"
  | "plane"
  | "headstand"
  /** Dropping in on another screen, under a leaf. */
  | "float"
  /** Hide and seek: half behind the screen's edge, waiting to be found. */
  | "hide"
  /** Eating a slice of cake you baked with the focus timer. */
  | "cake"
  // "Catch me!" play mode.
  | "play_bounce"
  | "play_launch"
  | "play_charge"
  | "play_float"
  | "play_roll"
  | "play_frenzy"
  | "play_frenzy_slow"
  | "pout"
  | "play_wall_land"
  | "play_wall_run"
  | "play_squish";

/** Which screen boundary Mochi's feet are planted on during Catch me!. */
export type PlayWall = "floor" | "left" | "right" | "top";

/** How Mochi feels, from its mood: shown in its face and sprout. */
export type Feel = "happy" | "content" | "lonely";

/** What Mochi wears for the weather (opt-in, see Settings). */
export type Outfit = "rain" | "snow" | "cold" | "hot" | "sunny";

/** Where the eyes look, in tenths: x and y in -10..=10 (screen directions). */
export type Gaze = [number, number];

type Props = {
  anim: Anim;
  facing: number;
  feel: Feel;
  tired: boolean;
  gaze: Gaze;
  outfit: Outfit | null;
  /** The equipped weapon, shown when Mochi sets off and comes home. */
  weapon: string | null;
  /** The equipped hat, worn on the trail in place of a weather hat. */
  hat: string | null;
  /** The weapon, charm or hat Mochi plays with in a gear moment. */
  item?: string | null;
  /** What Mochi has in its hands from the garden. */
  held: Kind | null;
  /** Every treasure found: Mochi wears its explorer's badge. */
  badge: boolean;
  /** "Hi Mochi" is listening: the ears perk up and twitch now and then. */
  listening?: boolean;
  /** Just heard "Hi Mochi": both ears flick up. */
  heard?: boolean;
  /** The word Mochi picked off the screen, on its card. */
  word?: WordCard | null;
  /** Gummy squish compression (0..=100) while held in Catch me!. */
  squish?: number;
  /** Which screen boundary Mochi's feet are planted on during wall/ceiling runs. */
  wall?: PlayWall;
};

/** A word on a little card: the English word and its Chinese meaning. */
export type WordCard = { text: string; zh: string };

/**
 * "Mochi": an original, chubby, always-sleepy creature, drawn facing left.
 * Placeholder art; swap for your own later.
 */
export default function Pet({
  anim,
  facing,
  feel,
  tired,
  gaze,
  outfit,
  weapon,
  hat,
  item = null,
  held,
  badge,
  listening = false,
  heard = false,
  word = null,
  squish = 0,
  wall = "floor",
}: Props) {
  const at = bodyAt(useTurn(anim, facing));
  if (anim === "away") return <Signpost />;
  const warm = outfit === "cold" || outfit === "snow";
  // Setting out, on the trail and coming home, Mochi wears its adventure hat.
  const trail = anim === "depart" || anim === "return" || anim === "trek";
  // Playing with its gear: each weapon, charm and hat has its own moment (Moments.css).
  const playing = anim === "gear_play" || anim === "charm_play" || anim === "hat_play" ? item : null;
  const gearHat = trail ? hat : anim === "hat_play" ? playing : null;
  const gearClass = !playing ? "" : anim === "gear_play" ? ` w-${playing}` : anim === "hat_play" ? ` h-${playing}` : ` c-${playing}`;
  const eyesShut = ["sleep", "yawn", "dizzy", "shake", "melt"].includes(anim);
  const rollingBall = anim === "play_roll";
  // Real SVG path morph for plump mochi squish: keeps strokes, ears and face crisp & cute!
  const s = anim === "play_squish" ? Math.max(0, Math.min(1, squish / 100)) : anim === "play_charge" ? 0.32 : 0;
  const sq = mochiMorph(s);
  const deepSquish = anim === "play_squish" && squish >= 60;
  // The art is mirrored when facing right, so flip the horizontal gaze to match.
  const style = {
    "--facing": facing,
    "--gx": (-gaze[0] / 10) * facing * 3,
    "--gy": (gaze[1] / 10) * 2,
    "--squish": s,
  } as CSSProperties;
  return (
    <div
      className={`pet anim-${anim} feel-${feel} orient-${wall}${gearClass}${tired ? " tired" : ""}${listening ? " listening" : ""}${heard ? " heard" : ""}${anim === "play_squish" && squish >= 70 ? " squish-max" : ""}`}
      style={style}
    >
      <svg viewBox="0 0 120 100" className="pet-svg" aria-hidden>
        <clipPath id="mochi-body">
          <path d={sq.body} />
        </clipPath>
        {rollingBall && (
          <clipPath id="mochi-ball">
            <circle cx="60" cy="57" r="37.6" />
          </clipPath>
        )}
        <g className="pet-orient">
        <ellipse className="shadow" cx="60" cy="97" rx={rollingBall ? 31 : 44 + 14 * s} ry="4" />
        <g className="facing">
          {rollingBall ? (
            <>
              <g className="roll-shell">
                <g className="roll-ball">
                  <circle className="skin" cx="60" cy="57" r="39" />
                  <g clipPath="url(#mochi-ball)">
                    <ellipse className="belly" cx="58" cy="79" rx="28" ry="15" />
                    <g transform="translate(5 3)">
                      <g className="eyes">
                        <Eyes anim="play_roll" />
                      </g>
                      <ellipse className="blush" cx="32" cy="54" rx="6" ry="3" />
                      <ellipse className="blush" cx="78" cy="54" rx="6" ry="3" />
                      <Mouth anim="play_roll" feel={feel} />
                    </g>
                    <ellipse className="skin roll-paw" cx="43" cy="74" rx="8" ry="5" transform="rotate(22 43 74)" />
                    <ellipse className="skin roll-paw" cx="77" cy="74" rx="8" ry="5" transform="rotate(-22 77 74)" />
                  </g>
                  <circle className="roll-rim" cx="60" cy="57" r="39" />
                  <g className="roll-sprout">
                    <path className="stem" d="M60 19 Q 57 17.5 54 18" />
                    <path className="leaf" d="M55 18.5 C 48 15.5, 42 18, 43 21.5 C 47.5 23, 53 21.5, 55 18.5 Z" />
                    <path className="leaf-vein" d="M52 19 Q 48 18.5 45.5 20" />
                  </g>
                </g>
                {/* Stationary 3D spherical lighting: always lit from screen top-left. */}
                <g clipPath="url(#mochi-ball)" transform={facing > 0 ? "matrix(-1 0 0 1 120 0)" : undefined}>
                  <Shade d="M87.6 29.4 A 39 39 0 0 1 32.4 84.6 C 70 93, 93 70, 87.6 29.4 Z" o={0.14} />
                  <Gloss d="M32 45 Q 36 33 48 29" w={3.4} o={0.44} />
                  <circle cx="54" cy="27.5" r="1.8" fill="#fff" opacity="0.52" stroke="none" />
                </g>
              </g>
              <g className="roll-trails">
                <path d="M104 82 H 115" />
                <path d="M107 90 H 116" />
              </g>
            </>
          ) : (
            <>
          {anim === "snowman" && (
            <g className="snowman">
              <circle cx="138" cy="86" r="10" />
              <circle cx="138" cy="70" r="7" />
              <circle className="coal" cx="135.5" cy="68.5" r="1.1" />
              <circle className="coal" cx="140.5" cy="68.5" r="1.1" />
              <path className="carrot" d="M138 71 L 131 72.5 L 138 73 Z" />
            </g>
          )}
          {anim === "fan" && (
            <g className="fan">
              <path d="M6 54 L -8 32 A 26 26 0 0 1 20 32 Z" />
              <path className="folds" d="M6 54 L -2 30 M 6 54 L 6 28 M 6 54 L 14 30" />
            </g>
          )}
          {anim === "shiver" && (
            <g className="breath">
              <circle cx="46" cy="58" r="3" />
              <circle cx="46" cy="58" r="2.4" />
            </g>
          )}
          {anim === "butterfly" && (
            <g className="butterfly">
              <g className="wings">
                <path d="M0 0 C -6 -7, -10 -1, -1 2 Z" />
                <path d="M0 0 C 6 -7, 10 -1, 1 2 Z" />
              </g>
              <path className="body" d="M0 -2 L 0 3" />
            </g>
          )}
          <g className="body-group">
            {(anim === "float" || anim === "play_float") && <Parachute />}
            {anim === "hula" && <Hoop back />}
            {/* Leaf sprout */}
            <g transform={s > 0 ? `translate(0 ${sq.headDy})` : undefined}>
              <g transform={`translate(58 0) scale(${at.leaf} 1) translate(-58 0)`}>
                <g className="sprout">
                  <path className="stem" d="M58 20 Q 57 12 52 7" />
                  <path className="leaf" d="M52 8 C 44 2, 36 6, 36 10 C 42 14, 50 13, 52 8 Z" />
                  <path className="leaf-vein" d="M49 8.500 Q 44 7.500 40 9" />
                </g>
              </g>
            </g>
            {!at.tail.front && <Tail x={at.tail.x} />}
            {!at.armL.front && <Arm side="l" x={at.armL.x - sq.armDx} y={sq.armDy} />}
            {!at.armR.front && <Arm side="r" x={at.armR.x + sq.armDx} y={sq.armDy} />}
            {/* Ears sit behind the body */}
            <g transform={`translate(${at.ears[0] - 35 - sq.earDx} ${sq.earDy})`}>
              <circle className="skin ear ear-left" cx="35" cy="28" r="8" />
            </g>
            <g transform={`translate(${at.ears[1] - 85 + sq.earDx} ${sq.earDy})`}>
              <circle className="skin ear ear-right" cx="85" cy="28" r="8" />
            </g>
            {/* Feet */}
            <g transform={`translate(${at.feet[0] - 38 - sq.footDx} 0)`}>
              <ellipse className="foot" cx="38" cy="94" rx="12" ry="5" />
            </g>
            <g transform={`translate(${at.feet[1] - 80 + sq.footDx} 0)`}>
              <ellipse className="foot foot-r" cx="80" cy="94" rx="12" ry="5" />
            </g>
            {/* Body */}
            <path className="skin" d={sq.body} />
            {at.front && (
              <g clipPath="url(#mochi-body)">
                <ellipse className="belly" cx="58" cy={sq.bellyCy} rx={sq.bellyRx} ry={sq.bellyRy} transform={at.belly} />
              </g>
            )}
            {/* Lit from the screen's top left, whichever way it faces. */}
            <g transform={facing > 0 ? "matrix(-1 0 0 1 120 0)" : undefined}>
              <Shade d={sq.shade} o={0.12} />
              <Gloss d={sq.gloss} w={3.2} o={0.38} />
            </g>
            {at.tail.front && <Tail x={at.tail.x} />}
            {warm && (
              <g className="scarf" transform={s > 0 ? `translate(60 ${70 + sq.faceDy * 0.7}) scale(${1 + 0.28 * s} 1) translate(-60 -70)` : undefined}>
                <path d="M82 70 L 86 89 L 95 86 L 89 68 Z" />
                <path d="M17 63 Q 60 74 103 63 L 103 71 Q 60 82 17 71 Z" />
                <path className="scarf-stripe" d="M86 77 L 93 75 M 88 83 L 94 81" />
              </g>
            )}
            {badge && (
              <g className="badge" transform={`translate(${36 - 8 * s} ${78 + 4 * s})`}>
                <path className="ribbon" d="M-3 -2 L -5 6 L -1 4 L 1 6 Z M 3 -2 L 5 6 L 1 4 L -1 6 Z" />
                <circle className="medal" r="4.6" />
                <path className="medal-star" d="M0.00 -3.20 L 0.82 -1.13 L 3.04 -0.99 L 1.33 0.43 L 1.88 2.59 L 0.00 1.40 L -1.88 2.59 L -1.33 0.43 L -3.04 -0.99 L -0.82 -1.13 Z" />
              </g>
            )}
            {weapon && trail && (
              <g className="held-weapon" transform="translate(13 66) rotate(-18)">
                <WeaponArt id={weapon} />
              </g>
            )}
            {anim === "read" && <Book />}
            {/* Stubby arms */}
            {at.armL.front && <Arm side="l" x={at.armL.x - sq.armDx} y={sq.armDy} />}
            {at.armR.front && <Arm side="r" x={at.armR.x + sq.armDx} y={sq.armDy} />}
            {at.front && (
              <g clipPath={at.edge ? "url(#mochi-body)" : undefined}>
                <g transform={s > 0 ? `translate(0 ${sq.faceDy})` : undefined}>
                  <g transform={at.face}>
                    <g className="eyes">
                      <Eyes anim={momentFace(anim, playing).eyes} deepSquish={deepSquish} />
                    </g>
                    <ellipse className="blush" cx={32 - 3 * s} cy="54" rx={6 + 2.8 * s} ry={3 + 1.6 * s} />
                    <ellipse className="blush" cx={78 + 3 * s} cy="54" rx={6 + 2.8 * s} ry={3 + 1.6 * s} />
                    <Mouth anim={momentFace(anim, playing).mouth} feel={feel} />
                  </g>
                </g>
              </g>
            )}
            {anim === "gear_play" && playing && <GearPlay id={playing} />}
            {anim === "charm_play" && playing && <CharmPlay id={playing} />}
            {anim === "catch_snow" && <ellipse className="tongue" cx="55" cy="61" rx="2.6" ry="2.2" transform={at.mouth} />}
            {anim === "carry" && (
              <HeldItem kind={held ?? "strawberry"} seed={held !== null && held !== "strawberry"} x={10} y={50} scale={0.9} />
            )}
            {anim === "eat" && (
              <g transform={at.mouth}>
                <g className="munch">
                  <HeldItem kind={held ?? "strawberry"} x={55} y={62} scale={held === "pumpkin" ? 1 : 0.8} />
                </g>
              </g>
            )}
            {anim === "cake" && <CakeSlice />}
            {anim === "bubblegum" && (
              <g transform={at.mouth}>
                <Bubblegum />
              </g>
            )}
            {anim === "hula" && <Hoop />}
            {anim === "tea" && <Teacup />}
            {anim === "stash" && (
              <g className="stash">
                <HeldItem kind={held ?? "mint"} x={60} y={6} scale={0.9} />
              </g>
            )}
            {warm && !gearHat && (
              <g className="beanie" transform={s > 0 ? `translate(0 ${sq.headDy})` : undefined}>
                <path className="knit" d="M33 33 C 36 8, 84 8, 87 33 Z" />
                <path className="band" d="M31 33 Q 60 26 89 33 L 88 39 Q 60 32 32 39 Z" />
                <circle className="pompom" cx="70" cy="12" r="5" />
              </g>
            )}
            {outfit === "rain" && !gearHat && (
              <g className="souwester" transform={s > 0 ? `translate(0 ${sq.headDy})` : undefined}>
                <path d="M38 31 C 40 12, 80 12, 82 31 Z" />
                <path d="M24 33 Q 60 24 96 33 Q 98 39 90 38 Q 60 30 30 38 Q 22 39 24 33 Z" />
              </g>
            )}
            {outfit === "hot" && !eyesShut && at.front && (
              <g transform={s > 0 ? `translate(0 ${sq.faceDy})` : undefined}>
                <g className="shades" transform={at.face}>
                  <path d="M33 40 H 49 V 45 Q 49 50 44 50 H 38 Q 33 50 33 45 Z" />
                  <path d="M61 40 H 77 V 45 Q 77 50 72 50 H 66 Q 61 50 61 45 Z" />
                  <path className="bridge" d="M49 42 Q 55 39 61 42" />
                  <path className="glint" d="M36 43 L 39 41 M 64 43 L 67 41" />
                </g>
              </g>
            )}
            {outfit === "hot" && <path className="sweat" d="M92 30 Q 95 36 92 38 Q 89 36 92 30 Z" transform={s > 0 ? `translate(${sq.earDx} ${sq.earDy})` : undefined} />}
            {gearHat && (
              <g className="gear-hat" transform={s > 0 ? `translate(0 ${sq.headDy})` : undefined}>
                <HatArt id={gearHat} />
              </g>
            )}
            {anim === "hat_play" && playing && <HatExtras id={playing} />}
          </g>
          {anim === "sneeze" && (
            <g className="puff">
              {[[-22, -4], [-26, 6], [-16, 10]].map(([dx, dy]) => (
                <circle key={dx} cx="40" cy="62" r="4" style={{ "--dx": `${dx}px`, "--dy": `${dy}px` } as CSSProperties} />
              ))}
            </g>
          )}
          {anim === "zoomies" && (
            <g className="speed">
              <path d="M116 46 H 134" />
              <path d="M120 64 H 142" />
              <path d="M116 82 H 132" />
            </g>
          )}
          {anim === "juggle" && <Juggling />}
          {anim === "plane" && <PaperPlane />}
          {anim === "bug" && <Ladybug />}
          {anim === "cook" && (
            <g className="cooking">
              <g className="steam">
                <path d="M34 74 q -3 -5 0 -9 q 3 -4 0 -8" />
                <path d="M42 72 q -3 -5 0 -9 q 3 -4 0 -8" />
                <path d="M50 74 q -3 -5 0 -9 q 3 -4 0 -8" />
              </g>
              {/* The spoon goes in behind the pot's front, so only the handle shows. */}
              <g className="stir">
                <g transform="translate(27 58) rotate(144)">
                  <WeaponArt id="wooden_spoon" />
                </g>
              </g>
              <ellipse className="pot" cx="42" cy="89" rx="16" ry="9" />
              <ellipse className="pot-rim" cx="42" cy="81" rx="16" ry="3.5" />
              <ellipse className="soup" cx="42" cy="81" rx="13" ry="2.2" />
            </g>
          )}
            </>
          )}
        </g>
        {anim === "eat" && (
          <text className="nom" x="78" y="40">
            nom
          </text>
        )}
        {anim === "dig" && (
          <g className="dirt">
            <circle cx="30" cy="92" r="2.4" />
            <circle cx="24" cy="90" r="2" />
            <circle cx="36" cy="93" r="1.8" />
          </g>
        )}
        {anim === "dance" && (
          <g className="notes">
            <text x="96" y="26">♪</text>
            <text x="14" y="20">♫</text>
            <text x="104" y="6">♪</text>
          </g>
        )}
        {(anim === "splash" || anim === "melt") && <ellipse className="puddle" cx="60" cy="96" rx="44" ry="5" />}
        {anim === "splash" && (
          <g className="splash">
            {[-1, -0.4, 0.4, 1].map((d) => (
              <circle key={d} cx={60 + d * 30} cy="94" r="2.4" style={{ "--dx": `${d * 14}px` } as CSSProperties} />
            ))}
          </g>
        )}
        {anim === "shake" && (
          <g className="flung">
            {[
              [8, 40, -14, -8],
              [112, 40, 14, -8],
              [4, 70, -16, 2],
              [116, 70, 16, 2],
              [30, 20, -8, -14],
              [90, 20, 8, -14],
            ].map(([x, y, dx, dy]) => (
              <circle key={`${x},${y}`} cx={x} cy={y} r="2" style={{ "--dx": `${dx}px`, "--dy": `${dy}px` } as CSSProperties} />
            ))}
          </g>
        )}
        {outfit === "rain" && (
          <g className="raindrops">
            {[8, 30, 52, 74, 96, 114].map((x, i) => (
              <path key={x} d={`M${x} -8 l -2 7`} style={{ animationDelay: `${(i * 0.37) % 1.1}s` }} />
            ))}
          </g>
        )}
        {outfit === "snow" && (
          <g className="snowflakes">
            {[10, 34, 58, 82, 106].map((x, i) => (
              <circle key={x} cx={x} cy={-6} r={2.2} style={{ animationDelay: `${(i * 0.9) % 3.5}s` }} />
            ))}
          </g>
        )}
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
        {anim === "return" && (
          <g className="sparkles">
            <text x="18" y="22">✦</text>
            <text x="96" y="30">✦</text>
            <text x="64" y="6">✦</text>
          </g>
        )}
        {anim === "play_squish" && (
          <g className="squish-hearts" transform={`translate(0 ${sq.headDy})`}>
            <path className="squish-heart" d={heart(26, 22)} />
            <path className="squish-heart" d={heart(94, 20)} />
            {squish >= 55 && <path className="squish-heart" d={heart(60, 8)} />}
          </g>
        )}
        {anim === "play_launch" && (
          <g className="boing-lines">
            <path d="M24 88 L 12 96" />
            <path d="M96 88 L 108 96" />
            <path d="M60 95 L 60 105" />
          </g>
        )}
        {(anim === "play_frenzy" || anim === "play_frenzy_slow" || anim === "pout") && (
          <g className="frenzy-fx">
            {/* Cute manga pop mark (+ crackling energy sparks during full-speed frenzy) */}
            <g className="frenzy-mark" transform="translate(94 22)">
              <path d="M-5 -2 Q -2 -2 -2 -5" />
              <path d="M2 -5 Q 2 -2 5 -2" />
              <path d="M-5 2 Q -2 2 -2 5" />
              <path d="M2 5 Q 2 2 5 2" />
            </g>
            {anim === "play_frenzy" && (
              <path className="frenzy-spark" d="M12 34 L 2 26 M 10 56 L -1 58 M 108 46 L 119 40 M 106 72 L 118 78 M 20 82 L 10 92" />
            )}
          </g>
        )}
        {anim === "wave" && (
          <text className="hello" x="92" y="20">
            !
          </text>
        )}
        {/* Outside the mirrored group, so the word never reads backwards. */}
        {anim === "hold_word" && word && <HeldWord word={word} />}
        {anim === "tuck_word" && word && (
          <g className="tuck">
            <g className="tuck-card">
              <HeldWord word={word} paws={false} />
            </g>
            <g className="tuck-bookmark">
              <path d="M54 30 H 66 V 48 L 60 43 L 54 48 Z" />
            </g>
            <g className="sparkles tuck-sparkles">
              <text x="40" y="26">✦</text>
              <text x="76" y="22">✦</text>
            </g>
          </g>
        )}
        </g>
      </svg>
      {/* The word again, big enough to read and above the head, where the
          cursor (which grabs Mochi lower down) never covers it. */}
      {(anim === "hold_word" || anim === "tuck_word") && word && (
        <div className={`word-tag${anim === "tuck_word" ? " leaving" : ""}`}>
          <b>{word.text}</b>
          <span>{word.zh}</span>
        </div>
      )}
    </div>
  );
}

/**
 * The word card in Mochi's paws: it rises from under Mochi's feet (where the
 * word was on the screen) and Mochi hugs it to its belly.
 */
/** An arm from Mochi's shoulder to a paw on the card. */
function HugArm({ from: [sx, sy], to: [px, py] }: { from: [number, number]; to: [number, number] }) {
  const [dx, dy] = [px - sx, py - sy];
  const [cx, cy] = [(sx + px) / 2, (sy + py) / 2];
  // An ellipse along the shoulder–paw line, a little longer so it tucks under the paw.
  const angle = (Math.atan2(-dx, dy) * 180) / Math.PI;
  return (
    <>
      <ellipse className="skin" cx={cx} cy={cy} rx={6.5} ry={Math.hypot(dx, dy) / 2 + 3} transform={`rotate(${angle} ${cx} ${cy})`} />
      <ellipse className="skin" cx={px} cy={py} rx={6} ry={5.5} />
    </>
  );
}

function HeldWord({ word, paws = true }: { word: WordCard; paws?: boolean }) {
  const text = word.text.length > 16 ? `${word.text.slice(0, 15)}…` : word.text;
  const zh = word.zh.length > 8 ? `${word.zh.slice(0, 7)}…` : word.zh;
  // Wide enough for the word, between a small card and Mochi's width.
  // About 6.1 units a letter in the card's bold type, 7.5 a Chinese character.
  const w = Math.min(98, Math.max(40, 14 + text.length * 6.1, 14 + zh.length * 7.5));
  const x = 60 - w / 2;
  const squeeze = text.length * 6.1 > w - 14 ? { textLength: w - 14, lengthAdjust: "spacingAndGlyphs" as const } : {};
  return (
    <>
      <g className="word-card">
        <g className="card" transform="rotate(-4 60 72)">
          <rect className="card-paper" x={x} y={58} width={w} height={zh ? 27 : 19} rx={4} />
          <path className="card-ribbon" d={`M${x + w - 12} 58 V 66 L ${x + w - 9} 63.5 L ${x + w - 6} 66 V 58 Z`} />
          <text className="card-word" x={60} y={70.5} textAnchor="middle" {...squeeze}>
            {text}
          </text>
          {zh && (
            <text className="card-zh" x={60} y={80} textAnchor="middle">
              {zh}
            </text>
          )}
        </g>
      </g>
      {paws && (
        // Outside the rising card: the arms reach to its corners, whatever
        // its width, and the card rises into the paws.
        <g className="hug">
          <HugArm from={[16, 58]} to={[x + 1, 73]} />
          <HugArm from={[104, 58]} to={[x + w - 1, 70]} />
        </g>
      )}
    </>
  );
}

/** Stands where Mochi was while it's out exploring. */
function Signpost() {
  return (
    <div className="pet anim-away">
      <svg viewBox="0 0 120 100" className="pet-svg" aria-hidden>
        <ellipse className="shadow" cx="60" cy="97" rx="30" ry="3.5" />
        <g className="footprints">
          {[
            [24, 95],
            [14, 92],
            [5, 95],
          ].map(([x, y]) => (
            <ellipse key={x} cx={x} cy={y} rx="3" ry="1.6" />
          ))}
        </g>
        <rect className="post" x="56" y="44" width="8" height="52" rx="2" />
        <g className="board">
          <path d="M20 26 H 96 L 104 38 L 96 50 H 20 Q 16 50 16 46 V 30 Q 16 26 20 26 Z" />
          <text x="58" y="42">exploring!</text>
        </g>
        <g className="sprout sign-sprout">
          <path className="stem" d="M28 26 Q 27 18 22 13" />
          <path className="leaf" d="M22 14 C 14 8, 6 12, 6 16 C 12 20, 20 19, 22 14 Z" />
        </g>
      </svg>
    </div>
  );
}

/** The slice of cake in Mochi's paws, drawn like the ones the focus timer bakes. */
function CakeSlice() {
  return (
    <g className="slice" stroke="#1a1212" strokeWidth="1.8" strokeLinejoin="round">
      <path d="M36 88 V 68 L 74 64 V 88 Z" fill="#f6eac2" />
      <path d="M36 80 V 76 L 74 74 V 78.5 Z" fill="#f9d5e1" />
      <path d="M34 70 Q 34 62 42 61 L 72 58 Q 77 58 76 66 Q 74 71 70 67 Q 66 73 61 68 Q 56 75 51 69 Q 46 75 42 70 Q 37 75 34 70 Z" fill="#f4a7c3" />
      <Shade d="M62 66 L 74 64 V 88 H 62 Z" />
      <Gloss d="M41 66 Q 43 64.500 47 64" />
      <circle cx="55" cy="55" r="5" fill="#d9262f" />
      <Gloss d="M52.500 54.500 q 0.300 -1.600 1.700 -2" />
      <path d="M55 50 Q 55 45 60 43" fill="none" />
    </g>
  );
}

/** Mochi's outline, the same from every side. */
const BODY = "M60 18 C 90 18, 108 50, 108 72 C 108 90, 90 96, 60 96 C 30 96, 12 90, 12 72 C 12 50, 30 18, 60 18 Z";

/**
 * Volume-preserving mochi daifuku squish geometry for `s` in `0..1`.
 * Morphs the actual SVG path so the 3px ink outline, ears, sprout and face
 * stay plump and crisp instead of getting crushed by affine scaling.
 */
function mochiMorph(s: number) {
  if (s <= 0) {
    return {
      body: BODY,
      shade: "M101 47 C 111 66, 112 84, 94 91 C 80 96, 42 97, 26 91 C 58 92, 98 86, 101 47 Z",
      gloss: "M27 47 Q 32 36 41 29.500",
      bellyCy: 72,
      bellyRx: 34,
      bellyRy: 20,
      headDy: 0,
      faceDy: 0,
      earDx: 0,
      earDy: 0,
      armDx: 0,
      armDy: 0,
      footDx: 0,
    };
  }
  const f = (v: number) => Math.round(v * 10) / 10;
  const topY = f(18 + 25 * s);
  const topCx = f(30 + 18 * s);
  const sideX = f(48 + 18 * s);
  const sideY = f(72 + 7 * s);
  const upCy = f(50 + 10 * s);
  const loCy = f(90 + 3 * s);
  const botCx = f(30 + 18 * s);
  const rx = f(60 + sideX);
  const lx = f(60 - sideX);
  const body =
    `M60 ${topY} ` +
    `C ${f(60 + topCx)} ${topY}, ${rx} ${upCy}, ${rx} ${sideY} ` +
    `C ${rx} ${loCy}, ${f(60 + botCx)} 96, 60 96 ` +
    `C ${f(60 - botCx)} 96, ${lx} ${loCy}, ${lx} ${sideY} ` +
    `C ${lx} ${upCy}, ${f(60 - topCx)} ${topY}, 60 ${topY} Z`;
  const shade =
    `M${f(101 + 17 * s)} ${f(47 + 15 * s)} ` +
    `C ${f(111 + 16 * s)} ${f(66 + 10 * s)}, ${f(112 + 16 * s)} ${f(84 + 5 * s)}, ${f(94 + 16 * s)} ${f(91 + 2 * s)} ` +
    `C ${f(80 + 12 * s)} 96, ${f(42 - 12 * s)} 97, ${f(26 - 16 * s)} ${f(91 + 2 * s)} ` +
    `C ${f(58 + 4 * s)} 92, ${f(98 + 15 * s)} ${f(86 + 3 * s)}, ${f(101 + 17 * s)} ${f(47 + 15 * s)} Z`;
  const gloss = `M${f(27 - 15 * s)} ${f(47 + 16 * s)} Q ${f(32 - 12 * s)} ${f(36 + 16 * s)} ${f(41 - 7 * s)} ${f(29.5 + 18.5 * s)}`;
  return {
    body,
    shade,
    gloss,
    bellyCy: f(72 + 8 * s),
    bellyRx: f(34 + 12 * s),
    bellyRy: f(20 - 5 * s),
    headDy: f(25 * s),
    faceDy: f(17 * s),
    earDx: f(13 * s),
    earDy: f(22 * s),
    armDx: f(17 * s),
    armDy: f(13 * s),
    footDx: f(12 * s),
  };
}

/**
 * An arm, `x` along. Moved by a group around it, never by its own `cx`: the
 * browser loses a shape that changes while a CSS animation runs on it.
 */
function Arm({ side, x, y = 0 }: { side: "l" | "r"; x: number; y?: number }) {
  const cx = side === "l" ? 15 : 105;
  return (
    <g transform={`translate(${x - cx} ${y})`}>
      <ellipse className={`skin arm arm-${side}`} cx={cx} cy="64" rx="7" ry="11" />
    </g>
  );
}

/** The round tail, seen when it turns its back. */
function Tail({ x }: { x: number }) {
  return (
    <g>
      <circle className="skin" cx={x} cy="81" r="7" />
      <Gloss d={`M${x - 3.5} 79.500 q 0.800 -2 2.500 -2.600`} w={1.6} o={0.45} />
    </g>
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

/** The face for a moment: which eyes and mouth to borrow from other anims. */
function momentFace(anim: Anim, item: string | null): { eyes: Anim; mouth: Anim } {
  const wide = item === "miners_helmet" || item === "shell_helmet";
  const blowing = item === "bubble_wand" || item === "dandelion_staff";
  switch (anim) {
    case "bug":
      return { eyes: "peek", mouth: "peek" };
    case "gear_play":
      // A wish is made with eyes shut; bubbles and wishes are blown.
      return { eyes: item === "dandelion_staff" ? "sleep" : "happy", mouth: blowing ? "catch_snow" : "happy" };
    case "hat_play":
      return { eyes: wide ? "fall" : "happy", mouth: wide ? "peek" : "happy" };
    case "charm_play":
      // Dizzy from the spiral; studying the compass or the map; a berry to the mouth.
      if (item === "spiral_charm") return { eyes: "dizzy", mouth: "dizzy" };
      if (item === "compass" || item === "explorers_satchel") return { eyes: "peek", mouth: "peek" };
      return { eyes: "happy", mouth: item === "berry_basket" ? "catch_snow" : "happy" };
    default:
      return { eyes: anim, mouth: anim };
  }
}

function Eyes({ anim, deepSquish = false }: { anim: Anim; deepSquish?: boolean }) {
  switch (anim) {
    case "read":
      // Drowsy as ever, looking down at the page.
      return (
        <g transform="translate(-1 3)">
          <g className="eyes-drowsy">
            <path className="ink lid" d="M36 45 A 5 5 0 0 0 46 45 Z" />
            <path className="ink lid" d="M64 45 A 5 5 0 0 0 74 45 Z" />
            <g className="line">
              <path d="M34 45 L 48 45" />
              <path d="M62 45 L 76 45" />
            </g>
          </g>
        </g>
      );
    case "sleep":
    case "melt":
    case "tucked":
    case "stretch":
    case "tea":
      return (
        <g className="line">
          <path d="M35 46 Q 41 50 47 46" />
          <path d="M63 46 Q 69 50 75 46" />
        </g>
      );
    case "play_squish":
      // Cute happy arcs on light squish, dainty giggling > < when squished deep!
      return deepSquish ? (
        <g className="line">
          <path d="M36 43.5 Q 42 46 36 48.5" />
          <path d="M74 43.5 Q 68 46 74 48.5" />
        </g>
      ) : (
        <g className="line">
          <path d="M35 48 Q 41 42 47 48" />
          <path d="M63 48 Q 69 42 75 48" />
        </g>
      );
    case "yawn":
    case "shake":
    case "sneeze":
      // Squeezed shut.
      return (
        <g className="line">
          <path d="M35 43 L 46 46 L 35 49" />
          <path d="M75 43 L 64 46 L 75 49" />
        </g>
      );
    case "play_charge":
    case "play_float":
    case "play_roll":
    case "play_wall_land":
    case "play_wall_run":
    case "happy":
    case "spin":
    case "roll":
    case "zoomies":
    case "peekaboo":
    case "hula":
    case "headstand":
    case "float":
    case "cake":
    case "wave":
    case "loved":
    case "jump":
    case "splash":
    case "snowman":
    case "dance":
    case "chase":
    case "kick":
    case "fetch":
    case "carry":
    case "eat":
    case "depart":
    case "return":
    case "stash":
    case "cook":
    case "hold_word":
    case "tuck_word":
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
    case "tuck_peek":
      // Peeking out of its edge at you.
      return (
        <g>
          <circle className="ink" cx="40" cy="45" r="4.6" />
          <circle className="ink" cx="68" cy="45" r="4.6" />
          <circle className="shine" cx="38.6" cy="43.4" r="1.4" />
          <circle className="shine" cx="66.6" cy="43.4" r="1.4" />
        </g>
      );
    case "peek":
    case "bubblegum":
      // Wide awake, looking down at the word under its feet.
      return (
        <g>
          <circle className="ink" cx="40" cy="48" r="4.6" />
          <circle className="ink" cx="68" cy="48" r="4.6" />
          <circle className="shine" cx="39" cy="49.6" r="1.4" />
          <circle className="shine" cx="67" cy="49.6" r="1.4" />
        </g>
      );
    case "juggle":
    case "plane":
      // Following it up in the air.
      return (
        <g>
          <circle className="ink" cx="40" cy="44" r="4.6" />
          <circle className="ink" cx="68" cy="44" r="4.6" />
          <circle className="shine" cx="38.6" cy="41.8" r="1.5" />
          <circle className="shine" cx="66.6" cy="41.8" r="1.5" />
        </g>
      );
    case "play_frenzy":
    case "pout":
      // Fierce wide eyes with slanted angry-excited eyebrows!
      return (
        <g>
          <circle className="ink" cx="41" cy="46" r="5.2" />
          <circle className="ink" cx="69" cy="46" r="5.2" />
          <circle className="shine" cx="39.5" cy="44.2" r="2.1" />
          <circle className="shine" cx="67.5" cy="44.2" r="2.1" />
          <g className="line">
            <path d="M33 37 L 48 41.5" />
            <path d="M77 37 L 62 41.5" />
          </g>
        </g>
      );
    case "play_frenzy_slow":
      // Cheeky narrowed glaring eyes during the sudden slow-motion tease!
      return (
        <g>
          <ellipse className="ink" cx="41" cy="47" rx="5.2" ry="3.2" />
          <ellipse className="ink" cx="69" cy="47" rx="5.2" ry="3.2" />
          <circle className="shine" cx="39.5" cy="46" r="1.4" />
          <circle className="shine" cx="67.5" cy="46" r="1.4" />
          <g className="line">
            <path d="M33 39.5 L 48 43" />
            <path d="M77 39.5 L 62 43" />
          </g>
        </g>
      );
    case "fall":
    case "drag":
    case "play_bounce":
    case "play_launch":
      // Woken up and surprised (or bright-eyed and bouncing!).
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
    case "shiver":
    case "melt":
      return <path className="line-path" d="M48 59 Q 51.5 56 55 59 T 62 59" />;
    case "bubblegum":
      return null;
    case "sneeze":
    case "stretch":
    case "catch_snow":
      return <ellipse className="mouth-o" cx="55" cy="58" rx="4" ry="4.5" />;
    case "peek":
      // A small, curious "oh".
      return <ellipse className="mouth-o" cx="55" cy="59" rx="2.4" ry="2.8" />;
    case "hold_word":
    case "tuck_word":
    case "happy":
    case "spin":
    case "roll":
    case "zoomies":
    case "peekaboo":
    case "hula":
    case "juggle":
    case "plane":
    case "headstand":
    case "float":
    case "cake":
    case "wave":
    case "loved":
    case "jump":
    case "splash":
    case "snowman":
    case "dance":
    case "chase":
    case "kick":
    case "fetch":
    case "carry":
    case "depart":
    case "return":
    case "stash":
    case "cook":
    case "play_squish":
    case "play_float":
      // Adorable tiny puffy "ω" mochi smile!
      return <path className="line-path" d="M49 56 Q 52 60.5 55 56.5 Q 58 60.5 61 56" />;
    case "play_frenzy":
      // Wild excited roaring mouth!
      return <path className="mouth-open" d="M47 54 Q 55 52 63 54 Q 62 65 55 65 Q 48 65 47 54 Z" />;
    case "play_frenzy_slow":
      // Cheeky teasing smirk during sudden slow-mo!
      return <path className="line-path" d="M49 57 Q 56 61.5 62 55.5" />;
    case "pout":
      // Cute puffy indignant pout!
      return <path className="line-path" d="M49 59.5 Q 55 54 61 59.5" />;
    case "play_bounce":
    case "play_launch":
    case "play_charge":
    case "play_roll":
    case "play_wall_land":
    case "play_wall_run":
      // Open, beaming smile.
      return <path className="mouth-open" d="M49 55 Q 55 55 61 55 Q 60 62 55 62 Q 50 62 49 55 Z" />;
  }
  if (feel === "lonely") return <path className="line-path" d="M51 59 Q 55 56 59 59" />;
  if (feel === "happy") return <path className="line-path" d="M48 55 Q 55 62 62 55" />;
  return <path className="line-path" d="M50 56 Q 55 61 60 56" />;
}
