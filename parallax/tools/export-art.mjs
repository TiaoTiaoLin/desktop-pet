// Writes assets/art.json: the web app's own drawings as SVG markup, by name.
// Run it after changing a drawing in ../src:  node tools/export-art.mjs
import { writeFileSync, rmSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { dirname, join } from "node:path";
import { createRequire } from "node:module";

const here = dirname(fileURLToPath(import.meta.url));
const src = join(here, "../../src");
const require = createRequire(join(src, "x.js"));
const { rolldown } = await import(pathToFileURL(require.resolve("rolldown")));

// Small parts that their files keep to themselves.
const PRIVATE = {
  "ui.tsx": ["BigCherry"],
  "Pet.tsx": ["Eyes", "Mouth", "momentFace", "HeldWord", "Signpost", "CakeSlice"],
  "GardenView.tsx": ["PlantArt", "SeasonTouch", "HolidayTouch", "Shelby", "FriendVisit"],
  "ToyView.tsx": ["Ball"],
  "Home.tsx": ["GLOW", "Window", "WindowDecor", "WallArt", "Rug", "Corner", "Bed", "Lamp", "Table", "Shelf"],
  "TrailView.tsx": ["THEMES", "SEASONLESS", "SEASON_LINES", "HOLIDAY_LINES", "seasonal"],
};

const entry = `
import { renderToStaticMarkup as r } from "react-dom/server.edge";
import { createElement as h } from "react";
import { Eyes, Mouth, momentFace, Signpost, CakeSlice } from "${src}/Pet.tsx";
import HeldItem from "${src}/HeldItem.tsx";
import { WeaponArt } from "${src}/Weapon.tsx";
import { HatArt } from "${src}/Hat.tsx";
import * as T from "${src}/Tricks.tsx";
import { CharmArt } from "${src}/Charm.tsx";
import * as M from "${src}/Moments.tsx";
import { Icon, EarsIcon } from "${src}/Icons.tsx";
// scenery
import * as G from "${src}/GardenView.tsx";
import { Ball } from "${src}/ToyView.tsx";
import Strawberry from "${src}/Strawberry.tsx";
import { SpriteArt, hillY } from "${src}/Scenery.tsx";
import { CritterArt, DRAWN } from "${src}/Critters.tsx";
import { THEMES, SEASONLESS, SEASON_LINES, HOLIDAY_LINES, seasonal } from "${src}/TrailView.tsx";
import { Cottage, GLOW } from "${src}/Home.tsx";
import MochiPortrait from "${src}/MochiPortrait.tsx";
import { BigCherry, Cherry } from "${src}/cake/ui.tsx";
// journal
import * as H from "${src}/Home.tsx";
export const out = {};
const put = (name, C, props = {}) => { try { out[name] = r(h(C, props)); } catch (e) { console.error(name, e.message); } };
const ANIMS = ${JSON.stringify(anims())};
const WEAPONS = ["twig_sword", "wooden_spoon", "bubble_wand", "leaf_shield", "toy_hammer", "dandelion_staff"];
const HATS = ${JSON.stringify(ids("Hat.tsx"))};
const CHARMS = ${JSON.stringify(ids("Charm.tsx"))};
const PLANTS = ${JSON.stringify(kinds())}, SPRITES = ${JSON.stringify(union("Scenery.tsx", "Sprite"))};
for (const anim of ANIMS) {
  put("eyes/" + anim, Eyes, { anim });
  for (const feel of ["happy", "content", "lonely"]) put("mouth/" + anim + "/" + feel, Mouth, { anim, feel });
}
for (const id of [...WEAPONS, ...HATS, ...CHARMS]) out["face/" + id] = ["gear_play", "hat_play", "charm_play"].map((a) => { const f = momentFace(a, id); return [f.eyes, f.mouth].join(" "); }).join(",");
for (const id of WEAPONS) { put("weapon/" + id, WeaponArt, { id }); put("gear_play/" + id, M.GearPlay, { id }); }
for (const id of HATS) { put("hat/" + id, HatArt, { id }); put("hat_play/" + id, M.HatExtras, { id }); }
for (const id of CHARMS) put("charm/" + id, CharmArt, { id });
for (const id of CHARMS) put("charm_play/" + id, M.CharmPlay, { id });
for (const kind of ${JSON.stringify(kinds())}) { put("held/" + kind, HeldItem, { kind }); put("held/" + kind + "/seed", HeldItem, { kind, seed: true }); }
for (const [k, C] of Object.entries({ ...T, Book: M.Book, Ladybug: M.Ladybug, Signpost, CakeSlice })) put("part/" + k, C);
put("part/HoopBack", T.Hoop, { back: true });
for (const name of ${JSON.stringify(icons())}) put("icon/" + name, Icon, { name });
for (const pose of ["plain", "voice", "weather", "study", "box", "cheer", "away"]) for (const talking of [false, true]) put("portrait/" + pose + (talking ? "/talking" : ""), MochiPortrait, pose === "away" ? { away: true, talking } : { pose, talking });
put("cherry", Cherry);
put("cherry/big", BigCherry);
out["icon/cross"] = '<svg class="icon" viewBox="0 0 24 24"><path class="line bare" d="M5 5L19 19M19 5L5 19" style="stroke-width:3.6"></path></svg>';
put("icon/ears", EarsIcon, { perked: true });
put("icon/ears-rest", EarsIcon, { perked: false });
// scenery: the garden, the toys and the trail
for (const kind of PLANTS) for (const stage of ["seed", "sprout", "bush", "flower", "fruit"]) for (const fruits of stage === "fruit" ? [0, 1, 2, 3] : [0])
  for (const open of kind === "moonflower" && stage === "fruit" ? [false, true] : [false]) for (const dormant of [false, true])
    put(["plant", kind, stage, fruits, open ? "open" : "shut", dormant ? "rests" : "grows"].join("/"), G.PlantArt, { plant: { id: 0, x: 0, kind, stage, fruits, open, dormant } });
const SEASONS = ["spring", "summer", "autumn", "winter"], HOLIDAYS = ["new_year", "spring_festival", "halloween", "christmas"];
for (const season of SEASONS) for (const i of [0, 1]) put("season/" + season + "/" + i, G.SeasonTouch, { season, i });
for (const holiday of HOLIDAYS) for (const i of [0, 2, 4, 6, 8, 10]) put("holiday/" + holiday + "/" + i, G.HolidayTouch, { holiday, i });
out["test/hills"] = JSON.stringify([5, 31, 640, 996].flatMap((seed) => [0, 77, 320, 611].map((x) => [seed, x, hillY(seed, 112, 14, 640, x)])));
put("shelby", G.Shelby, { x: 0 });
for (const id of DRAWN) { put("friend/" + id, G.FriendVisit, { id, icon: "", x: 0 }); put("critter/" + id, CritterArt, { id }); }
put("friend/", G.FriendVisit, { id: "", icon: "ICON", x: 0 });
put("toy/ball", Ball);
put("toy/strawberry", Strawberry, { y: -1, scale: 1.25 });
for (const kind of SPRITES) { put("sprite/" + kind, SpriteArt, { kind }); put("sprite/" + kind + "/own", SpriteArt, { kind, color: "var(--own)" }); }
// Each place as it looks in each season, with its words.
for (const [place, theme] of Object.entries(THEMES)) for (const season of [undefined, ...SEASONS]) {
  const t = seasonal(theme, place, season);
  out["place/" + place + "/" + (season ?? "")] = JSON.stringify({ ...t, lines: [...t.lines, ...(season && !t.cave && !SEASONLESS.has(place) ? [SEASON_LINES[season]] : [])] });
}
for (const holiday of HOLIDAYS) out["words/" + holiday] = HOLIDAY_LINES[holiday];
{
  // The cottage and what each season, holiday and room adds to it.
  const look = (o) => r(h(Cottage, { look: null, season: null, holiday: null, night: false, ...o }));
  const bare = look({});
  const added = (o) => {
    const with_ = look(o);
    let a = 0, z = 0;
    while (a < bare.length && bare[a] === with_[a]) a++;
    while (z < bare.length - a && bare[bare.length - 1 - z] === with_[with_.length - 1 - z]) z++;
    // Back to where that tag opens.
    const back = a - bare.lastIndexOf("<", a - 1);
    const open = bare.lastIndexOf("<", a) === a ? 0 : back;
    return with_.slice(a - open, with_.length - z - open);
  };
  out["cottage"] = bare;
  for (const season of SEASONS) out["cottage/" + season] = added({ season });
  for (const holiday of HOLIDAYS) out["cottage/" + holiday] = added({ holiday });
  for (const window of ["lace_curtains", "paper_lanterns", "shell_mobile", "seaside_garland"]) out["cottage/" + window] = added({ look: { placed: { window }, keepsakes: [] } });
  for (const [lamp, glow] of Object.entries(GLOW)) out["glow/" + lamp] = glow;
}
// journal
for (const season of [null, ...SEASONS]) for (const night of [false, true]) put("room/view/" + season + (night ? "/night" : ""), H.Window, { season, night });
for (const [spot, C] of Object.entries({ bed: H.Bed, lamp: H.Lamp, rug: H.Rug, table: H.Table, wall: H.WallArt, window: H.WindowDecor, corner: H.Corner }))
  for (const id of ${JSON.stringify(pieces())}[spot]) put("room/" + spot + "/" + id, C, { id });
put("room/shelf", H.Shelf, { keepsakes: [] });
{
  // The walls and floor: what comes before the window.
  const all = r(h(H.Room, { look: { placed: { bed: null, rug: null, table: null }, keepsakes: [] }, season: null, night: false }));
  out["room/back"] = all.slice(all.indexOf("</defs>") + 7, all.indexOf(out["room/view/null"]));
  // The cottage for each season and holiday, with what its window can show apart: journal::room::cottage puts them together.
  const cottage = (season, holiday, window) => r(h(H.Cottage, { look: { placed: { window }, keepsakes: [] }, season, holiday, night: false }));
  const bare = cottage(null, null, null);
  for (const season of [null, ...SEASONS]) for (const holiday of [null, ...HOLIDAYS]) out["cottage/" + season + "/" + holiday] = cottage(season, holiday, null);
  for (const id of ${JSON.stringify(pieces())}.window) {
    const with_ = cottage(null, null, id);
    let a = 0;
    while (with_[a] === bare[a]) a++;
    a = with_.lastIndexOf("<", a);
    out["cottage_window/" + id] = with_.slice(a, a + with_.length - bare.length);
  }
}
`;

/** The furniture of each spot, from the room's own switches (the plain one last). */
function pieces() {
  const all = read("Home.tsx");
  const of = (f) => [...all.split("function " + f + "(")[1].split("\n}\n")[0].matchAll(/(?:case |id === )"(\w+)"/g)].map((m) => m[1]);
  return { bed: [...of("Bed"), "straw_bed"], lamp: [...of("Lamp"), "candle"], rug: [...of("Rug"), "woven_mat"], table: [...of("Table"), "crate_table"], wall: of("WallArt"), window: of("WindowDecor"), corner: of("Corner") };
}
function read(f) { return require("node:fs").readFileSync(join(src, f), "utf8"); }
function union(f, name) { return [...read(f).match(new RegExp(`type ${name} =([^;]*);`))[1].matchAll(/"([\w-]+)"/g)].map((m) => m[1]); }
function anims() { return union("Pet.tsx", "Anim"); }
function kinds() { return union("HeldItem.tsx", "Kind"); }
function icons() { return union("Icons.tsx", "IconName"); }
function ids(f) { return [...new Set([...read(f).matchAll(/case "(\w+)"/g)].map((m) => m[1]))]; }

const bundle = await rolldown({
  input: "virtual:entry",
  platform: "node",
  external: [/^@tauri-apps/],
  plugins: [{
    name: "art",
    resolveId: (id) => (id === "virtual:entry" ? id : id.startsWith("react") ? require.resolve(id) : null),
    load: (id) => (id === "virtual:entry" ? entry : id.endsWith(".css") ? { code: "", moduleType: "js" } : null),
    transform(code, id) {
      const names = PRIVATE[id.split("/").pop()];
      return names ? `${code}\nexport { ${names.filter((n) => !new RegExp(`export (default )?function ${n}\\b`).test(code)).join(", ")} };` : null;
    },
  }],
});
const tmp = join(here, ".art.mjs");
await bundle.write({ file: tmp, format: "esm" });
const { out } = await import(pathToFileURL(tmp));
rmSync(tmp);
writeFileSync(join(here, "../assets/art.json"), JSON.stringify(out, null, 0).replaceAll('","', '",\n"') + "\n");
console.log(`${Object.keys(out).length} drawings`);
