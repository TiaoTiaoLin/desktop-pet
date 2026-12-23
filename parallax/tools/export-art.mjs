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
const PRIVATE = { "Pet.tsx": ["Eyes", "Mouth", "momentFace", "HeldWord", "Signpost", "CakeSlice"] };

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
import MochiPortrait from "${src}/MochiPortrait.tsx";
import { Icon, EarsIcon } from "${src}/Icons.tsx";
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
// learn
for (const pose of ["plain", "study", "cheer"]) put("portrait/" + pose, MochiPortrait, { size: 120, pose });
// /learn
`;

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
