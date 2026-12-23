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
const PRIVATE = { "Pet.tsx": ["Eyes", "Mouth", "momentFace", "HeldWord", "Signpost", "CakeSlice"], "Home.tsx": ["Window", "WindowDecor", "WallArt", "Rug", "Corner", "Bed", "Lamp", "Table", "Shelf"] };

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
// journal
import * as H from "${src}/Home.tsx";
import MochiPortrait from "${src}/MochiPortrait.tsx";
import { CritterArt, DRAWN } from "${src}/Critters.tsx";
export const out = {};
const put = (name, C, props = {}) => { try { out[name] = r(h(C, props)); } catch (e) { console.error(name, e.message); } };
const ANIMS = ${JSON.stringify(anims())};
const WEAPONS = ["twig_sword", "wooden_spoon", "bubble_wand", "leaf_shield", "toy_hammer", "dandelion_staff"];
const HATS = ${JSON.stringify(ids("Hat.tsx"))};
const CHARMS = ${JSON.stringify(ids("Charm.tsx"))};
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
out["icon/cross"] = '<svg class="icon" viewBox="0 0 24 24"><path class="line bare" d="M5 5L19 19M19 5L5 19" style="stroke-width:3.6"></path></svg>';
put("icon/ears", EarsIcon, { perked: true });
put("icon/ears-rest", EarsIcon, { perked: false });
// journal
for (const id of DRAWN) put("critter/" + id, CritterArt, { id });
put("portrait/plain", MochiPortrait);
put("portrait/away", MochiPortrait, { away: true });
const SEASONS = [null, "spring", "summer", "autumn", "winter"];
for (const season of SEASONS) for (const night of [false, true]) put("room/view/" + season + (night ? "/night" : ""), H.Window, { season, night });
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
  for (const season of SEASONS) for (const holiday of [null, "new_year", "spring_festival", "halloween", "christmas"]) out["cottage/" + season + "/" + holiday] = cottage(season, holiday, null);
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
