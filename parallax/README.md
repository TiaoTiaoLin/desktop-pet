# Mochi on Parallax

The same Mochi, drawn natively with [Parallax](https://crates.io/crates/parallax) instead of a web view. It is a test, to compare with the Tauri app. **It runs on macOS only for now.**

```sh
cd parallax
cargo run            # or: cargo build --release
```

Rust 1.100 is pinned in `rust-toolchain.toml`. It keeps its data in its own folder, so it never touches the Tauri app's.

## How it's put together

| Part | What it is |
|---|---|
| `../src-tauri` | Mochi's behaviour, unchanged: the pet loop, reminders, chat, voice, garden and trips. It is compiled here as a library. |
| `shim/` | Stand-ins for `tauri` and its plugins, with the same names. They put the backend's windows, events and commands on Parallax. |
| `src/` | The views, in Rust: Mochi, the tray and menu, chat, notices, the garden, toys and trips, and every window. |
| `src/art/` | Draws SVG markup, and follows the web app's own CSS for looks and motion. |
| `src/cake/` | The Pastel Cake surfaces and controls. |
| `assets/art.json` | The web app's drawings, exported. After changing one in `../src`, run `node tools/export-art.mjs`. |

A fix in `src-tauri`, a drawing or its CSS reaches both apps. A change to a window's layout has to be made twice.

## Different from the Tauri app

- Colours, sizes and switches change at once instead of sliding, and the ears and eyes don't ease between poses.
- There's no to-do window yet: **To-do list…** opens Memories, which shows the to-dos that have a time.
- There are no italics: Fredoka has none, and the web view fakes them.
- Text in the windows can't be selected.
- Linux and Windows need their own window code in `shim/tauri/src` (`mac.rs` is the Mac's).

## For developers

| Variable | What it does |
|---|---|
| `MOCHI_DATA=x` | Uses a separate practice data folder |
| `MOCHI_SHOW=menu` | Opens something at the start: `menu`, `bar`, `chat`, `notice`, `quiz`, `help`, `word`, `open_settings`, `open_journal`… |
| `MOCHI_SECTION=Voice` | Which section of Settings to open |
| `MOCHI_SCROLL=300` | Opens windows scrolled that far |
| `MOCHI_GALLERY=1` | Every animation on one sheet (`scenery` for the garden and trips) |
