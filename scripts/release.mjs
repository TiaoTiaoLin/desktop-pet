// Builds a signed release of Mochi and the latest.json its updater reads.
//
//   npm run release
//
// Signs with the private key at %USERPROFILE%\.tauri\mochi-updater.key (or the
// file named by MOCHI_UPDATER_KEY). The key never goes in the repo: back it up
// somewhere safe, since installed copies only take updates signed with it.
//
// Then upload both files from src-tauri/target/release/bundle/nsis to the
// GitHub release: Mochi_<version>_x64-setup.exe and latest.json.

import { execSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const repo = "TiaoTiaoLin/desktop-pet";
const version = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8")).version;

const keyFile = process.env.MOCHI_UPDATER_KEY ?? join(homedir(), ".tauri", "mochi-updater.key");
if (!existsSync(keyFile)) {
  console.error(`No signing key at ${keyFile}. Set MOCHI_UPDATER_KEY to where it is.`);
  process.exit(1);
}

execSync("npm run tauri build", {
  cwd: root,
  stdio: "inherit",
  env: {
    ...process.env,
    TAURI_SIGNING_PRIVATE_KEY: readFileSync(keyFile, "utf8").trim(),
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? "",
  },
});

const nsis = join(root, "src-tauri", "target", "release", "bundle", "nsis");
const installer = `Mochi_${version}_x64-setup.exe`;
const signature = readFileSync(join(nsis, `${installer}.sig`), "utf8").trim();
const latest = {
  version,
  notes: `See https://github.com/${repo}/releases/tag/v${version}`,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature,
      url: `https://github.com/${repo}/releases/download/v${version}/${installer}`,
    },
  },
};
writeFileSync(join(nsis, "latest.json"), JSON.stringify(latest, null, 2) + "\n");

console.log(`\nReady to upload to the v${version} release on GitHub:`);
console.log(`  ${join(nsis, installer)}`);
console.log(`  ${join(nsis, "latest.json")}`);
