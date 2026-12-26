import type { ReactNode } from "react";
import MochiPortrait from "./MochiPortrait";
import type { Holiday, Season } from "./season";
import "./Home.css";

export type Spot = "bed" | "lamp" | "rug" | "table" | "wall" | "window" | "corner";
/** What's in each spot (null: left bare), and the keepsakes on the shelf. */
export type HomeLook = { placed: Partial<Record<Spot, string | null>>; keepsakes: string[] };

/** Evening and night, when the lamp is lit. */
export function isNight(date = new Date()) {
  const h = date.getHours();
  return h >= 18 || h < 6;
}

/** The colour each lamp glows. */
const GLOW: Record<string, string> = {
  candle: "#ffd27a",
  acorn_lamp: "#ffbe6b",
  crystal_lamp: "#bfe6ff",
  pumpkin_lamp: "#ffa04d",
};

// ---------- Mochi's room, for the journal ----------

/** Where each spot is in the room, for clicking it: x, y, width, height. */
const SPOT_AREAS: Record<Spot, [number, number, number, number]> = {
  window: [122, 10, 76, 72],
  wall: [214, 16, 54, 50],
  bed: [10, 96, 104, 58],
  lamp: [114, 84, 30, 70],
  table: [206, 100, 66, 54],
  corner: [272, 78, 46, 76],
  rug: [118, 150, 116, 30],
};

type RoomProps = {
  look: HomeLook;
  season: Season | null;
  night: boolean;
  /** The spot picked, outlined; clicking a spot picks it. */
  selected?: Spot;
  onPick?: (spot: Spot) => void;
};

/** The room, drawn with whatever is in each spot. */
export function Room({ look, season, night, selected, onPick }: RoomProps) {
  // A spot missing from the look has its starting piece; null is a bare spot.
  const p = { bed: "straw_bed", lamp: "candle", rug: "woven_mat", table: "crate_table", ...look.placed };
  const lamp = p.lamp ?? "candle";
  return (
    <svg className={`room${night ? " night" : ""}`} viewBox="0 0 320 190" role="img" aria-label="Mochi's room">
      <defs>
        <radialGradient id="room-glow">
          <stop offset="0" stopColor={GLOW[lamp] ?? "#ffd27a"} stopOpacity="0.75" />
          <stop offset="1" stopColor={GLOW[lamp] ?? "#ffd27a"} stopOpacity="0" />
        </radialGradient>
      </defs>
      {/* Wall and floor */}
      <rect className="r-wall" x="0" y="0" width="320" height="128" />
      <g className="r-dots">
        {Array.from({ length: 30 }, (_, i) => (
          <circle key={i} cx={14 + (i % 10) * 32 + (Math.floor(i / 10) % 2) * 16} cy={14 + Math.floor(i / 10) * 40} r="1.6" />
        ))}
      </g>
      <rect className="r-floor" x="0" y="128" width="320" height="62" />
      <path className="r-planks" d="M0 146 H 320 M 0 166 H 320 M 60 128 V 146 M 190 146 V 166 M 120 166 V 190 M 260 128 V 146 M 280 166 V 190" />
      <path className="r-skirting" d="M0 128 H 320" />

      <Window season={season} night={night} />
      {p.window && <WindowDecor id={p.window} />}
      <Shelf keepsakes={look.keepsakes} />
      {p.wall && <WallArt id={p.wall} />}
      {p.rug && <Rug id={p.rug} />}
      {p.corner && <Corner id={p.corner} />}
      {p.bed && <Bed id={p.bed} />}
      <Lamp id={lamp} />
      {p.table && <Table id={p.table} />}
      {/* Mochi, at home on its rug */}
      <g transform="translate(150 112)">
        <MochiPortrait size={54} />
      </g>
      {night && (
        <>
          <rect className="r-dusk" x="0" y="0" width="320" height="190" />
          <circle className="r-glow" cx="128" cy="122" r="70" fill="url(#room-glow)" />
        </>
      )}
      {onPick &&
        (Object.entries(SPOT_AREAS) as [Spot, [number, number, number, number]][]).map(([spot, [x, y, w, h]]) => (
          <rect
            key={spot}
            className={`r-hit${spot === selected ? " on" : ""}`}
            x={x}
            y={y}
            width={w}
            height={h}
            rx="6"
            onClick={() => onPick(spot)}
          >
            <title>{spot}</title>
          </rect>
        ))}
    </svg>
  );
}

/** The window: the real season outside, by day or night. */
function Window({ season, night }: { season: Season | null; night: boolean }) {
  return (
    <g>
      <rect className={`r-sky${night ? " night" : ""}`} x="130" y="18" width="60" height="56" rx="4" />
      <clipPath id="sky-clip">
        <rect x="130" y="18" width="60" height="56" rx="4" />
      </clipPath>
      <g clipPath="url(#sky-clip)">
        {night ? (
          <>
            <circle className="r-moon" cx="174" cy="32" r="6" />
            {[
              [140, 28],
              [152, 44],
              [182, 52],
              [146, 60],
            ].map(([x, y]) => (
              <circle key={x} className="r-star" cx={x} cy={y} r="1" />
            ))}
          </>
        ) : (
          <circle className="r-sun" cx="176" cy="32" r="6" />
        )}
        <path className={`r-hill ${season ?? ""}`} d="M126 74 Q 150 56 170 66 T 196 62 V 78 H 126 Z" />
        {season === "winter" &&
          [
            [138, 30],
            [158, 24],
            [150, 46],
            [184, 44],
            [166, 56],
            [140, 58],
          ].map(([x, y]) => <circle key={`${x}${y}`} className="r-snow" cx={x} cy={y} r="1.4" />)}
        {season === "spring" &&
          [
            [140, 34],
            [160, 50],
            [182, 40],
          ].map(([x, y]) => <ellipse key={x} className="r-petal" cx={x} cy={y} rx="2" ry="1.3" />)}
        {season === "autumn" &&
          [
            [142, 36],
            [168, 48],
          ].map(([x, y]) => <path key={x} className="r-leaf" d={`M${x} ${y} l 3 -3 l 3 3 l -3 3 Z`} />)}
      </g>
      <rect className="r-frame" x="130" y="18" width="60" height="56" rx="4" />
      <path className="r-bars" d="M160 18 V 74 M 130 46 H 190" />
      <rect className="r-sill" x="124" y="74" width="72" height="6" rx="2" />
    </g>
  );
}

/** A shelf above the bed with the keepsakes Mochi has found. */
function Shelf({ keepsakes }: { keepsakes: string[] }) {
  return (
    <g>
      <rect className="r-wood" x="16" y="46" width="98" height="5" rx="1.5" />
      <path className="r-bracket" d="M26 51 L 26 58 L 32 51 M 104 51 L 104 58 L 98 51" />
      {keepsakes.slice(0, 8).map((icon, i) => (
        <text key={i} className="r-keepsake" x={24 + i * 11.5} y="44">
          {icon}
        </text>
      ))}
    </g>
  );
}

function Bed({ id }: { id: string }) {
  switch (id) {
    case "feather_quilt":
      return (
        <g>
          <rect className="r-wood" x="12" y="104" width="8" height="48" rx="2" />
          <rect className="r-wood" x="12" y="126" width="100" height="18" rx="3" />
          <rect className="r-sheet" x="22" y="114" width="22" height="12" rx="5" />
          <path className="r-quilt" d="M40 122 H 108 Q 112 122 112 128 V 136 H 40 Z" />
          {[56, 76, 96].map((x) => (
            <path key={x} className="r-feather" d={`M${x - 6} 132 Q ${x} 122 ${x + 6} 126`} />
          ))}
          <rect className="r-wood" x="106" y="120" width="6" height="32" rx="2" />
        </g>
      );
    case "shell_bed":
      return (
        <g>
          <path className="r-shell" d="M14 136 Q 10 100 40 98 Q 64 98 62 120 Q 60 134 46 132" />
          <path className="r-spiral" d="M40 118 C 46 118, 46 110, 40 110 C 32 110, 32 122, 41 123" />
          <rect className="r-shellbase" x="14" y="126" width="98" height="20" rx="9" />
          <path className="r-blanket" d="M50 126 H 104 Q 112 126 112 134 V 138 H 50 Z" />
          <ellipse className="r-sheet" cx="40" cy="124" rx="11" ry="6" />
        </g>
      );
    default:
      // The straw bed.
      return (
        <g>
          <rect className="r-straw" x="14" y="128" width="96" height="20" rx="8" />
          <path className="r-strands" d="M22 136 l 8 -3 M 40 140 l 9 -4 M 62 136 l 8 -3 M 82 141 l 9 -4 M 98 135 l 6 -2" />
          <ellipse className="r-sheet" cx="32" cy="126" rx="12" ry="6" />
          <path className="r-blanket" d="M52 128 H 100 Q 108 128 108 134 V 138 H 52 Z" />
        </g>
      );
  }
}

/** The lamp stands between the bed and the window. Its glow at night is drawn by Room. */
function Lamp({ id }: { id: string }) {
  switch (id) {
    case "acorn_lamp":
      return (
        <g>
          <path className="r-pole" d="M128 150 V 106" />
          <ellipse className="r-wood" cx="128" cy="150" rx="8" ry="2.5" />
          <circle className="r-bulb" cx="128" cy="106" r="6" />
          <path className="r-acorn" d="M117 104 Q 128 86 139 104 Z" />
          <path className="r-stem" d="M128 92 V 88" />
        </g>
      );
    case "crystal_lamp":
      return (
        <g>
          <path className="r-pole" d="M128 150 V 108" />
          <ellipse className="r-wood" cx="128" cy="150" rx="8" ry="2.5" />
          <path className="r-crystal" d="M128 90 L 137 102 L 128 112 L 119 102 Z" />
          <path className="r-facet" d="M119 102 H 137 M 128 90 L 125 102 L 128 112" />
          <path className="r-rays" d="M114 94 l -4 -2 M 142 94 l 4 -2 M 112 106 l -5 1 M 144 106 l 5 1" />
        </g>
      );
    case "pumpkin_lamp":
      return (
        <g>
          <ellipse className="r-pumpkin" cx="128" cy="141" rx="13" ry="10" />
          <path className="r-ribs" d="M128 131 V 151 M 121 133 Q 117 141 121 150 M 135 133 Q 139 141 135 150" />
          <path className="r-face" d="M121 139 l 3 -3 l 3 3 Z M 129 139 l 3 -3 l 3 3 Z M 121 145 Q 128 150 135 145" />
          <path className="r-stem" d="M128 131 Q 129 126 132 125" />
        </g>
      );
    default:
      // The candle, on a little stool.
      return (
        <g>
          <rect className="r-wood" x="118" y="136" width="20" height="5" rx="1.5" />
          <path className="r-pole" d="M121 141 V 151 M 135 141 V 151" />
          <rect className="r-candle" x="124" y="118" width="8" height="18" rx="2" />
          <path className="r-flame" d="M128 106 Q 133 113 128 117 Q 123 113 128 106 Z" />
        </g>
      );
  }
}

function Rug({ id }: { id: string }) {
  switch (id) {
    case "button_rug":
      return (
        <g>
          <ellipse className="r-rug-cream" cx="176" cy="164" rx="58" ry="14" />
          {[
            [140, 162, "#f08aa8"],
            [158, 168, "#7fb3d5"],
            [176, 158, "#f5c542"],
            [194, 168, "#8fd18b"],
            [212, 162, "#b9a7d6"],
          ].map(([x, y, c]) => (
            <g key={x as number}>
              <circle className="r-button" cx={x} cy={y} r="4" style={{ fill: c as string }} />
              <circle className="r-hole" cx={(x as number) - 1.2} cy={y} r="0.7" />
              <circle className="r-hole" cx={(x as number) + 1.2} cy={y} r="0.7" />
            </g>
          ))}
        </g>
      );
    case "patchwork_rug":
      return (
        <g>
          <rect className="r-patch" x="120" y="152" width="112" height="24" rx="6" />
          <path className="r-patch-lines" d="M148 152 V 176 M 176 152 V 176 M 204 152 V 176 M 120 164 H 232" />
          <rect className="r-patch-b" x="148" y="152" width="28" height="12" />
          <rect className="r-patch-b" x="176" y="164" width="28" height="12" />
          <rect className="r-patch-c" x="204" y="152" width="28" height="12" />
          <rect className="r-patch-c" x="120" y="164" width="28" height="12" />
          <rect className="r-patch-edge" x="120" y="152" width="112" height="24" rx="6" />
        </g>
      );
    case "maple_rug":
      return (
        <g>
          <ellipse className="r-rug-maple" cx="176" cy="164" rx="58" ry="14" />
          {[142, 176, 210].map((x, i) => (
            <path key={x} className="r-maple" d={`M${x} ${158 + (i % 2) * 8} l 4 -4 l 1 4 l 4 -1 l -3 4 l 3 3 l -5 0 l -1 3 l -2 -3 l -4 0 l 3 -3 l -3 -4 l 4 1 Z`} />
          ))}
        </g>
      );
    default:
      // The woven mat.
      return (
        <g>
          <ellipse className="r-rug-woven" cx="176" cy="164" rx="58" ry="14" />
          <ellipse className="r-rug-ring" cx="176" cy="164" rx="44" ry="9" />
          <ellipse className="r-rug-ring" cx="176" cy="164" rx="28" ry="5" />
        </g>
      );
  }
}

function Table({ id }: { id: string }) {
  const cup = (
    <g>
      <path className="r-cup" d="M232 110 h 10 v 5 q 0 4 -5 4 q -5 0 -5 -4 Z" />
      <path className="r-steam" d="M235 106 q -2 -3 0 -6 M 239 106 q -2 -3 0 -6" />
    </g>
  );
  if (id === "mushroom_table") {
    return (
      <g>
        <rect className="r-mush-stem" x="232" y="124" width="16" height="28" rx="5" />
        <path className="r-mush-cap" d="M210 126 Q 212 110 240 110 Q 268 110 270 126 Z" />
        {[
          [222, 120],
          [240, 116],
          [258, 121],
        ].map(([x, y]) => (
          <ellipse key={x} className="r-mush-spot" cx={x} cy={y} rx="3.5" ry="2.2" />
        ))}
        <g transform="translate(-2 -10)">{cup}</g>
      </g>
    );
  }
  // The crate table.
  return (
    <g>
      <rect className="r-crate" x="214" y="120" width="52" height="32" rx="2" />
      <path className="r-slats" d="M214 130 H 266 M 214 141 H 266 M 222 120 V 152 M 258 120 V 152" />
      <path className="r-berry-stamp" d="M240 140 Q 233 134 235 130 Q 240 128 245 130 Q 247 134 240 140 Z" />
      <path className="r-berry-leaf" d="M236 130 L 240 127 L 244 130" />
      {cup}
    </g>
  );
}

function WallArt({ id }: { id: string }) {
  const frame = (inside: ReactNode, cls = "r-canvas") => (
    <g>
      <path className="r-nail" d="M240 20 L 226 28 M 240 20 L 254 28" />
      <rect className="r-wood" x="218" y="28" width="44" height="34" rx="2" />
      <rect className={cls} x="222" y="32" width="36" height="26" />
      {inside}
    </g>
  );
  switch (id) {
    case "feather_painting":
      return frame(
        <g>
          <path className="r-feather-big" d="M230 54 Q 236 34 252 36 Q 248 50 230 54 Z" />
          <path className="r-quill" d="M228 56 L 250 37" />
        </g>,
      );
    case "golden_wreath":
      return (
        <g>
          <path className="r-nail" d="M240 18 V 24" />
          <circle className="r-wreath" cx="240" cy="42" r="15" />
          {Array.from({ length: 8 }, (_, i) => {
            const a = (i / 8) * Math.PI * 2;
            return <ellipse key={i} className="r-gold-leaf" cx={240 + Math.cos(a) * 15} cy={42 + Math.sin(a) * 15} rx="4.5" ry="2.4" transform={`rotate(${(a * 180) / Math.PI + 90} ${240 + Math.cos(a) * 15} ${42 + Math.sin(a) * 15})`} />;
          })}
          <path className="r-bow" d="M240 58 l -5 4 l 0 -6 Z M 240 58 l 5 4 l 0 -6 Z" />
        </g>
      );
    case "star_chart":
      return frame(
        <g>
          <path className="r-constellation" d="M228 52 L 236 42 L 246 46 L 252 36" />
          {[
            [228, 52],
            [236, 42],
            [246, 46],
            [252, 36],
            [232, 36],
            [254, 54],
          ].map(([x, y]) => (
            <circle key={`${x}${y}`} className="r-star" cx={x} cy={y} r="1.3" />
          ))}
        </g>,
        "r-canvas night",
      );
    case "firework_painting":
      return frame(
        <g>
          {[
            [232, 42, "#f5c542"],
            [249, 48, "#f08aa8"],
          ].map(([x, y, c]) => (
            <g key={x as number} className="r-burst" style={{ stroke: c as string }}>
              {Array.from({ length: 8 }, (_, i) => {
                const a = (i / 8) * Math.PI * 2;
                return <path key={i} d={`M${(x as number) + Math.cos(a) * 2} ${(y as number) + Math.sin(a) * 2} l ${Math.cos(a) * 5} ${Math.sin(a) * 5}`} />;
              })}
            </g>
          ))}
        </g>,
        "r-canvas night",
      );
    default:
      return null;
  }
}

function WindowDecor({ id }: { id: string }) {
  switch (id) {
    case "shell_mobile":
      return (
        <g>
          <path className="r-string" d="M160 18 V 24 M 148 24 H 172 M 148 24 V 34 M 160 24 V 40 M 172 24 V 32" />
          {[
            [148, 37],
            [160, 43],
            [172, 35],
          ].map(([x, y]) => (
            <g key={x}>
              <circle className="r-mini-shell" cx={x} cy={y} r="3.2" />
              <path className="r-spiral" d={`M${x} ${y} c 1.5 0, 1.5 -2, 0 -2 c -2 0, -2 3, 0.3 3`} />
            </g>
          ))}
        </g>
      );
    case "lace_curtains":
      return (
        <g>
          <path className="r-lace" d="M126 14 H 146 Q 140 40 146 76 Q 136 72 130 76 Q 126 50 126 14 Z" />
          <path className="r-lace" d="M194 14 H 174 Q 180 40 174 76 Q 184 72 190 76 Q 194 50 194 14 Z" />
          <rect className="r-rod" x="122" y="12" width="76" height="3" rx="1.5" />
        </g>
      );
    case "paper_lanterns":
      return (
        <g>
          <path className="r-string" d="M126 16 Q 160 26 194 16" />
          {[138, 182].map((x) => (
            <g key={x}>
              <ellipse className="r-lantern" cx={x} cy="30" rx="7" ry="8" />
              <path className="r-lantern-ribs" d={`M${x} 22 V 38 M ${x - 4} 23 Q ${x - 7} 30 ${x - 4} 37 M ${x + 4} 23 Q ${x + 7} 30 ${x + 4} 37`} />
              <path className="r-tassel" d={`M${x} 38 V 43`} />
            </g>
          ))}
        </g>
      );
    case "seaside_garland":
      return (
        <g>
          <path className="r-string" d="M128 20 Q 160 34 192 20" />
          {[
            [138, 25, true],
            [152, 30, false],
            [168, 30, true],
            [182, 25, false],
          ].map(([x, y, star]) =>
            star ? (
              <path key={x as number} className="r-starfish" d={starPath(x as number, (y as number) + 3, 4.5, 2)} />
            ) : (
              <circle key={x as number} className="r-mini-shell" cx={x as number} cy={(y as number) + 3} r="2.6" />
            ),
          )}
        </g>
      );
    default:
      return null;
  }
}

function Corner({ id }: { id: string }) {
  switch (id) {
    case "pebble_pot":
      return (
        <g>
          <path className="r-moss" d="M282 126 Q 286 108 296 112 Q 306 104 310 124 Z" />
          <path className="r-sprig" d="M296 112 Q 294 98 288 94 M 296 108 Q 302 96 306 96" />
          <path className="r-pot" d="M280 124 H 312 L 307 150 H 285 Z" />
          {[
            [288, 136],
            [298, 140],
            [304, 132],
          ].map(([x, y]) => (
            <ellipse key={x} className="r-pebble" cx={x} cy={y} rx="3" ry="2" />
          ))}
        </g>
      );
    case "armchair":
      return (
        <g>
          <rect className="r-chair" x="274" y="104" width="40" height="34" rx="10" />
          <rect className="r-chair-arm" x="270" y="118" width="12" height="30" rx="5" />
          <rect className="r-chair-arm" x="306" y="118" width="12" height="30" rx="5" />
          <rect className="r-chair-seat" x="280" y="128" width="28" height="12" rx="4" />
          <path className="r-pole" d="M276 148 V 153 M 312 148 V 153" />
        </g>
      );
    case "blossom_branch":
      return (
        <g>
          <path className="r-branch" d="M296 128 Q 292 104 280 88 M 294 112 Q 304 98 312 90 M 287 100 Q 282 96 276 98" />
          {[
            [280, 88],
            [312, 90],
            [276, 98],
            [300, 100],
            [288, 106],
            [306, 110],
          ].map(([x, y]) => (
            <circle key={`${x}${y}`} className="r-blossom" cx={x} cy={y} r="3.4" />
          ))}
          <path className="r-vase" d="M288 126 H 304 Q 310 138 302 150 H 290 Q 282 138 288 126 Z" />
        </g>
      );
    case "little_tree":
      return (
        <g>
          <rect className="r-trunk" x="291" y="138" width="8" height="12" />
          <path className="r-fir" d="M295 82 L 312 112 H 304 L 316 138 H 274 L 286 112 H 278 Z" />
          {[
            [288, 118, "#f08aa8"],
            [302, 124, "#f5c542"],
            [294, 104, "#7fb3d5"],
            [304, 132, "#f08aa8"],
          ].map(([x, y, c]) => (
            <circle key={`${x}${y}`} className="r-bauble" cx={x as number} cy={y as number} r="2.4" style={{ fill: c as string }} />
          ))}
          <path className="r-tree-star" d={starPath(295, 82, 5, 2.2)} />
          <rect className="r-present" x="300" y="140" width="13" height="11" rx="1.5" />
          <path className="r-ribbon" d="M306.5 140 V 151 M 300 145 H 313" />
        </g>
      );
    case "snow_globe":
      return (
        <g>
          <rect className="r-wood" x="282" y="128" width="28" height="22" rx="3" />
          <circle className="r-globe" cx="296" cy="112" r="15" />
          <path className="r-globe-hill" d="M282 118 Q 296 110 310 118 Q 306 126 296 127 Q 286 126 282 118 Z" />
          <path className="r-mini-fir" d="M296 100 L 301 112 H 291 Z" />
          {[
            [288, 104],
            [304, 102],
            [292, 96],
            [302, 110],
          ].map(([x, y]) => (
            <circle key={`${x}${y}`} className="r-snow" cx={x} cy={y} r="1.2" />
          ))}
          <path className="r-glint" d="M287 104 Q 288 99 292 97" />
        </g>
      );
    default:
      return null;
  }
}

/** A five-pointed star centred on (x, y). */
function starPath(x: number, y: number, outer: number, inner: number) {
  const pts = Array.from({ length: 10 }, (_, i) => {
    const r = i % 2 ? inner : outer;
    const a = -Math.PI / 2 + (i * Math.PI) / 5;
    return `${(x + Math.cos(a) * r).toFixed(1)} ${(y + Math.sin(a) * r).toFixed(1)}`;
  });
  return `M${pts.join(" L ")} Z`;
}

// ---------- The cottage, at the left end of the desktop garden ----------

/** Mochi's little cottage in the garden: its window shows the room's
 * curtains or lanterns, lit by the room's lamp in the evening. */
export function Cottage({
  look,
  season,
  holiday,
  night,
  x = 40,
  flip = false,
}: {
  look: HomeLook | null;
  season: Season | null;
  holiday: Holiday | null;
  night: boolean;
  x?: number;
  flip?: boolean;
}) {
  const decor = look?.placed.window ?? null;
  const glow = GLOW[look?.placed.lamp ?? "candle"] ?? "#ffd27a";
  return (
    <g transform={flip ? `translate(${x} 58) scale(-1 1)` : `translate(${x} 58)`} className={`cottage${night ? " night" : ""}`}>
      {/* Chimney and smoke */}
      <rect className="c-chimney" x="10" y="-49" width="7" height="14" />
      <g className="c-smoke">
        <circle cx="14" cy="-52" r="2.2" />
        <circle cx="16" cy="-55" r="1.6" />
      </g>
      {/* Walls, roof and door */}
      <rect className="c-wall" x="-21" y="-28" width="42" height="28" />
      <path className="c-roof" d="M-27 -26 L 0 -46 L 27 -26 Z" />
      {season === "winter" && <path className="c-snowcap" d="M-27 -26 L 0 -46 L 27 -26 Q 20 -24 16 -28 Q 10 -24 4 -28 Q -2 -24 -8 -28 Q -14 -24 -20 -27 Z" />}
      {season === "spring" &&
        [
          [-14, -32],
          [-4, -39],
          [9, -36],
          [18, -30],
        ].map(([x, y]) => <circle key={x} className="c-blossom" cx={x} cy={y} r="1.8" />)}
      {season === "autumn" &&
        [
          [-12, -31],
          [6, -38],
          [16, -29],
        ].map(([x, y]) => <path key={x} className="c-leaf" d={`M${x} ${y} l 2 -2 l 2 2 l -2 2 Z`} />)}
      <path className="c-door" d="M-14 0 V -13 Q -14 -19 -8 -19 Q -2 -19 -2 -13 V 0 Z" />
      <circle className="c-knob" cx="-4.5" cy="-8" r="0.9" />
      {/* The window, showing the room inside */}
      <rect className="c-window" x="4" y="-21" width="12" height="11" rx="1" style={night ? { fill: glow } : undefined} />
      <path className="c-bars" d="M10 -21 V -10 M 4 -15.5 H 16" />
      {decor === "lace_curtains" && <path className="c-lace" d="M4 -21 H 8 Q 6 -16 8 -10 H 4 Z M 16 -21 H 12 Q 14 -16 12 -10 H 16 Z" />}
      {decor === "paper_lanterns" && <ellipse className="c-lantern" cx="10" cy="-6" rx="2.2" ry="2.6" />}
      {decor === "shell_mobile" && <circle className="c-shell" cx="10" cy="-17" r="1.6" />}
      {decor === "seaside_garland" && <path className="c-star" d={starPath(10, -17, 2.4, 1)} />}
      {season === "summer" && (
        <g>
          <rect className="c-box" x="3" y="-10" width="14" height="3" />
          {[5.5, 10, 14.5].map((x, i) => (
            <circle key={x} className="c-flower" cx={x} cy="-11" r="1.4" style={{ fill: ["#f08aa8", "#f5c542", "#f08aa8"][i] }} />
          ))}
        </g>
      )}
      {/* Holidays */}
      {holiday === "christmas" && (
        <g>
          <circle className="c-wreath" cx="-8" cy="-13" r="3" />
          <circle className="c-berry" cx="-8" cy="-10.5" r="0.9" />
        </g>
      )}
      {holiday === "halloween" && (
        <g>
          <ellipse className="c-pumpkin" cx="-19" cy="-3" rx="4" ry="3" />
          <path className="c-pumpkin-face" d="M-21 -4 h 1.2 M -18 -4 h 1.2 M -21 -2 q 2 1 4 0" />
        </g>
      )}
      {holiday === "spring_festival" && (
        <g>
          <path className="c-string" d="M-20 -26 V -22" />
          <ellipse className="c-red-lantern" cx="-20" cy="-19" rx="2.6" ry="3" />
        </g>
      )}
      {holiday === "new_year" && (
        <g>
          <path className="c-string" d="M0 -46 V -54" />
          <path className="c-flag" d="M0 -54 L 7 -52 L 0 -50 Z" />
        </g>
      )}
      <path className="c-step" d="M-16 0 H 0" />
    </g>
  );
}
