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

A few tests need the downloaded models, the internet or your screen, and are marked `#[ignore]`. Run one with `cargo test --lib <name> -- --ignored --nocapture`. For example, `diagnose_focus` prints what Windows reports about the text selected in an app, which helps when Ctrl+Alt+M misreads one.

## Project layout

| Path | What's there |
|---|---|
| `src-tauri/src/pet.rs` | The pet's body: physics, behaviour, window climbing, toys, garden chores and picking words off the screen |
| `src-tauri/src/brain.rs`, `llm.rs`, `actions.rs` | Chat, persona, memory, and the llama-server process |
| `src-tauri/src/voice.rs`, `numbers.rs` | Listening and speaking |
| `src-tauri/src/wake.rs`, `mic.rs` | The opt-in "Hi Mochi" wake word, and which apps are using the mic |
| `src-tauri/src/check.rs` | "Help with this": the Ctrl+Alt+M shortcut, reading your selection with UI Automation, checking or translating it, and the clipboard |
| `src-tauri/src/screen.rs` | Screen capture and Windows OCR, for asking about your screen and picking a word off it |
| `src-tauri/src/words/` | Learn English: the dictionary, word book, quizzes, chunks, sentences, sentence expansion and Write & Polish |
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
| `src/` | The React views: the pet, chat, hover bar, toy, garden, cottage and room, trail, journal, Learn English, memories and settings, and Mochi's drawn icons (`Icons.tsx`) |
| `scripts/fetch-ai.ps1` | Downloads the AI runtime and models for dev mode |
| `scripts/release.mjs` | Builds a signed release and its `latest.json` (`npm run release`) |
