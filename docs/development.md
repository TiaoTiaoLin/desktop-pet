# 🛠 Building and changing Mochi

[← Back to the README](../README.md)

Mochi is built with [Tauri 2](https://tauri.app/) (Rust) and React + TypeScript.
- **Chat:** a local [llama.cpp](https://github.com/ggml-org/llama.cpp) server running Qwen3.5 4B (Unsloth's GGUF), which also reads the screen.
- **Speech:** [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx), with SenseVoice for listening, Kokoro for Mochi's voice, and a small keyword spotter for "Hi Mochi".

## Build from source

You need [Rust](https://rustup.rs/), [Node.js](https://nodejs.org/) 20+ and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```powershell
npm install
powershell -ExecutionPolicy Bypass -File scripts/fetch-ai.ps1   # AI runtime and models, ~4.7 GB, resumable
npm run tauri dev                                                # run Mochi
```

On a Mac or Linux, skip the script: Mochi downloads its AI files itself, from its setup window. To build the app:

```sh
npx tauri build --bundles app --config '{"bundle":{"createUpdaterArtifacts":false}}'   # macOS; on Linux: deb, rpm or appimage
```

To get both without a Mac or a Linux PC, start [packages.yml](../.github/workflows/packages.yml) on GitHub: **Actions → Packages → Run workflow**, or `gh workflow run packages.yml`. It builds the packages and keeps them with the run for 14 days, but publishes nothing. They aren't signed for updates, and the Mac ones aren't notarized by Apple, so a Mac asks you to allow Mochi in **System Settings → Privacy & Security**.

Linux also needs `libgtk-layer-shell` when it runs on Wayland; without it, Mochi goes through XWayland.

## Releases

Build a release for others to download with `npm run release`. A plain `npm run tauri build` fails, because the installer must be signed for updates.

`npm run release` does two things:
- It signs the installer with the update key, `%USERPROFILE%\.tauri\mochi-updater.key`, which is kept out of the repo.
- It writes the `latest.json` file that installed copies check for updates.

Upload both files to the GitHub release. Leave the release marked as the latest release, not a pre-release, because Mochi looks for updates there.

## Make it your own

- **Personality:** edit [src-tauri/persona.md](../src-tauri/persona.md), or drop your own `persona.md` into `%APPDATA%\com.desktoppet.app\` without rebuilding.
- **Art:**
  - Mochi is drawn as SVG in [src/Pet.tsx](../src/Pet.tsx), with its animations in [src/App.css](../src/App.css).
  - The critters and travellers are drawn in [src/Critters.tsx](../src/Critters.tsx).
  - The buttons' icons are in [src/Icons.tsx](../src/Icons.tsx).

## Tests

```powershell
cd src-tauri
cargo test --lib
```

Every pull request is built and tested on Windows, macOS and Linux ([check.yml](../.github/workflows/check.yml)).

To try Mochi in awkward places, start it with `PET_START="x,y"` (where to begin), `PET_TOUR=1` (keeps visiting the other screens) or `PET_HANG=1` (hangs at the top of the screen's edge; `tuck` tucks it in there).

A few tests need the downloaded models, the internet or your screen, and are marked `#[ignore]`. Run one with `cargo test --lib <name> -- --ignored --nocapture`. For example, `diagnose_focus` prints what Windows reports about the text selected in an app, which helps when Ctrl+Alt+M misreads one.

## Measuring performance

The figures in [Using Mochi](using-mochi.md#how-much-it-uses) come from a release build. To measure again without touching your own Mochi, build a copy with its own data folder:

```powershell
npx tauri build --no-bundle --config '{"identifier":"com.desktoppet.perf","bundle":{"createUpdaterArtifacts":false}}'
```

- Add up the CPU time of `desktop-pet.exe` and all its `msedgewebview2.exe` children: most of the work is in the web view.
- Note what Mochi is doing. A nap costs less than sitting about, and anything open above its head can change the frame rate, so check for notices too.
- Any view that stays on screen should step its animations with `lowFpsAnimations` ([src/lowFps.ts](../src/lowFps.ts)). Otherwise it redraws at the screen's full refresh rate.

## Testing to-do phrases

`jot.rs` has a list of things people might say, in English and 中文, and what each should put on the to-do list. After changing its prompt or the chat model, run it against the real model:

```powershell
runtime\llama\llama-server.exe -m models\Qwen3.5-4B-Q4_K_M.gguf --port 8123 -ngl 99 -c 16384 -np 1 --jinja --reasoning off
# in another window, from src-tauri
$env:MOCHI_EVAL_PORT = 8123; cargo test --lib todo_phrases -- --ignored --nocapture
```

## Project layout

| Path | What's there |
|---|---|
| `src-tauri/src/pet.rs` | The pet's body: physics, behaviour, window climbing, toys, garden chores and picking words off the screen |
| `src-tauri/src/brain.rs`, `llm.rs`, `actions.rs` | Chat, persona, memory, and the llama-server process |
| `src-tauri/src/todo.rs`, `jot.rs` | The to-do list and its reminders, and hearing to-dos in what you say |
| `src-tauri/src/voice.rs`, `numbers.rs` | Listening and speaking |
| `src-tauri/src/wake.rs`, `mic.rs` | The opt-in "Hi Mochi" wake word, and which apps are using the mic |
| `src-tauri/src/check.rs` | "Help with this": the Ctrl+Alt+M shortcut, reading your selection with UI Automation, checking or translating it, and the clipboard |
| `src-tauri/src/screen.rs` | Screen capture and Windows OCR, for asking about your screen and picking a word off it |
| `src-tauri/src/words/` | Learn English: the dictionary, word book, quizzes, chunks, sentences, sentence expansion and Write & Polish |
| `src-tauri/src/screens.rs` | Which screens there are, and how Mochi gets from one to the next |
| `src-tauri/src/desktop.rs`, `mac_windows.rs`, `input.rs` | What differs between Windows, macOS and Linux: floating windows, click-through, the cursor |
| `src-tauri/src/platforms.rs` | Finding the window tops Mochi can stand on |
| `src-tauri/src/focus.rs`, `greeting.rs`, `notice.rs` | Focus timer, break nudges, morning greeting and notices |
| `src-tauri/src/weather.rs`, `media.rs`, `toy.rs` | Weather, music and toys |
| `src-tauri/src/adventure/`, `garden.rs` | Adventures (trips, gear catalog, finds, critters and their visits, travellers, Shelby's shop, Mochi's home, save), wishes and cooking; the garden |
| `src-tauri/src/season.rs` | Seasons and holidays from the calendar |
| `src-tauri/src/update.rs` | Checking for and installing signed updates |
| `src-tauri/src/db.rs`, `settings.rs`, `mood.rs` | Storage, settings and mood |
| `src-tauri/src/setup.rs` | The installed app's AI file downloader |
| `src-tauri/src/fullscreen.rs` | Spotting a fullscreen game, video or presentation, so Mochi steps aside and stops listening |
| `src-tauri/src/files.rs` | Where the AI files live, and moving them to a folder you pick (links, like a dev setup's junctions, are never moved) |
| `src/` | The React views: the pet, chat, hover bar, toy, garden, cottage and room, trail, journal, Learn English, the to-do list, memories and settings, and Mochi's drawn icons (`Icons.tsx`) |
| `src/cake/` | The Pastel Cake look: its colours, piped frames and the slice that focus sessions bake |
| `src/turn.ts` | Turning Mochi round in 3D |
| `scripts/fetch-ai.ps1` | Downloads the AI runtime and models for dev mode |
| `scripts/release.mjs` | Builds a signed release and its `latest.json` (`npm run release`) |
