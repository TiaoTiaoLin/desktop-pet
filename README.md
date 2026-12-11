# Mochi, an offline desktop pet

Mochi is a sleepy lavender creature that lives on your Windows desktop. It walks along the taskbar, climbs onto your windows, chats with you, listens and talks back, keeps your reminders, goes on little adventures while you focus, and tends a garden. Its AI runs entirely on your own computer: no account, no cloud, no data sent anywhere. The only exception is an optional weather forecast, which is off unless you turn it on.

Built with [Tauri 2](https://tauri.app/) (Rust) and React + TypeScript. Chat runs on a local [llama.cpp](https://github.com/ggml-org/llama.cpp) server, and speech on [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx).

## What Mochi does

**Lives on your desktop**
- Walks, sits, naps and yawns on its own, and is sleepier late at night.
- Drag it around and throw it. A hard landing leaves it dizzy.
- Stands on the tops of your windows, rides along when you move one, jumps up onto nearby windows and climbs the screen edges.
- Its eyes follow your cursor. Rub the cursor back and forth over it to pet it.
- Waves when you come back after a while away, and naps if you're gone long.
- Its mood shows on its face: happy, content or a bit lonely, and heavy-eyed when tired.

**Talks with you**
- Chat in a bubble above Mochi (double-click it, or 💬 in the hover bar). It remembers facts about you and your recent conversations.
- Sets reminders and focus timers when you ask in plain words ("remind me at 3 to call mum", "focus for 25 minutes").
- Talk out loud with 🎤. It stops listening when you pause, and replies in its own voice.
- Ask about your screen with 👁: it reads the text and looks at the picture, for translating, summarising or explaining.
- Says good morning the first time you use the computer each day, with today's reminders.
- Nudges you to take a break after a long stretch at the computer.

**Plays**
- Dances while music plays (Spotify, browsers and other players that use Windows' media controls), and shows the song with ⏮ ⏯ ⏭ buttons.
- ⚽ A ball to chase and kick. You can throw it too.
- Optional weather: Mochi dresses for it (rain hat, scarf, sunglasses) and has little weather moments, like splashing in puddles or building a snowman.

**Goes on adventures**

A light, cozy idle game. Power only makes finds better, trips never fail, and nothing is lost while you're away.

- **Trips:** start a focus session and Mochi sets off exploring, leaving a signpost with your timer where it stood. It comes home when the session ends, or early if you stop it. You can also send it on a 10-minute walk from the journal (🗺).
- **Finds:** one per 5 minutes away. They can be treasures for the collection, gear, seeds, or wild strawberries. The local AI writes a short story of each trip, and Mochi remembers its adventures in chat.
- **Adventure mode** (Settings, off by default, uses more CPU): instead of leaving a signpost, Mochi walks its trips right on the taskbar while the place drifts past around it: drawn scenery for each place, from mossy woods to crystal caves, with hills, day and night skies and little floating things like leaves, fireflies or bubbles, with a sign naming the place, little things it says on the way, and a 🎁 each time it finds something.
- **Gear:** three slots. Mochi shows off its weapon and hat when it sets out and comes home, and on the trail in adventure mode (the hat stands in for any weather hat).
  - **Weapon:** twig sword, wooden spoon, bubble wand and more.
  - **Charm:** tucked away for luck.
  - **Hat:** lighter than the others (power 1 to 3). Everyone starts with a paper hat.
  - Gear gets stronger, up to +3, when found again or polished 🧽.
- **Power:** equipped gear, plus a bit for a happy Mochi. The journal shows what it does right now:
  - Rare finds and gear get more likely. Notices and stories count each trip's rare finds ✨.
  - Stronger gear can only be found with more power: power 3 gear needs power 5, power 4 needs 9, and power 5 needs 13.
  - Reaching power 13 opens the mountain top ⛰ (2 extra finds), and power 20 the cloud island ☁ (rare finds much more likely). They stay open for good.
  - Stories get braver as power grows, from a careful little explorer to a seasoned one, always cozy and safe.
- **Collection:**
  - All six common treasures earn the Explorer's satchel.
  - Each rare treasure opens a new place, like the crystal caves or the moonlit pond, and each place leans toward certain finds.
  - Every treasure together earns a badge Mochi wears.
- **Spending extras:** Mochi keeps the first of each treasure for its collection. Extra copies can polish gear, buy a wish at the wishing well 🌠 (luck, or a chosen place for the next trip), or go into cooking.

**Tends a garden**

Plants grow along the bottom of the screen in real time, even while Mochi is closed.

| Plant | Where it comes from | What it gives |
|---|---|---|
| 🍓 Strawberry | 🍓 in the hover bar, and it spreads on its own | Energy |
| 🫐 Blueberry | Adventures | Happiness |
| 🌿 Mint | Adventures | A sprig for the next trip: +1 find |
| 🌻 Sunflower | Adventures | In bloom: +1 power on the next trip, then it withers |
| 🌙 Moonflower | Rare, from adventures | Opens after dark. A petal for the next trip: rarer finds |
| 🎃 Pumpkin | Rare, from adventures | Ripens in about an hour. Used for cooking, or eaten as a feast |

- **Planting:** seeds wait in a pouch until there's room. If the garden is full, Mochi pulls up its oldest strawberry plant to make room.
- **Cooking:** Mochi keeps some harvests in a pantry. It cooks them with extra treasures into treats, like acorn cake (+2 finds next trip) or forest soup (full energy).

## Privacy and permissions

- The AI, speech recognition and voice all run locally. Conversations, memories and the garden stay in a local database.
- Mochi reads your screen or clipboard only when you ask (👁).
- What's playing comes from Windows itself, locally.
- Mochi uses the internet in only two cases, and both are your choice:
  - **AI files:** the downloads you start in the "Set up Mochi" window. They come from GitHub and Hugging Face, and each file is checked against a known SHA-256 hash.
  - **Weather:** off by default. When you turn it on in Settings and type a city, Mochi asks [Open-Meteo](https://open-meteo.com/) for the forecast about once an hour, sending only that city's rough location.
- Mochi's AI never gets internet access.
- Text on your screen is treated as content, never as instructions to Mochi.

## Requirements

- Windows 10 or 11 (64-bit).
- An NVIDIA GPU for the chat model. It runs a CUDA build of llama.cpp and has been tested on an RTX 5070 Laptop GPU with 8 GB of video memory. Voice runs on the CPU.
- About 4.5 GB of disk space for the AI runtime and models.
- To build from source: [Rust](https://rustup.rs/), [Node.js](https://nodejs.org/) 20 or newer, and the [Tauri prerequisites for Windows](https://tauri.app/start/prerequisites/) (Microsoft C++ Build Tools and WebView2, which Windows 11 already has).

## Install

1. Run `Mochi_0.1.0_x64-setup.exe`. It installs for your user only, so it doesn't need administrator rights. The installer isn't code-signed, so Windows SmartScreen may warn you: choose **More info**, then **Run anyway**.
2. On first launch, Mochi opens a "Set up Mochi" window that lists exactly what it will fetch. Nothing downloads until you press **Download**.
   - **Chat** (about 3.6 GB): the llama.cpp server with CUDA, and the Qwen3-VL model.
   - **Voice** (about 530 MB): speech recognition and Mochi's voice.
   - You can pause and resume, or close the window and let it keep downloading. Mochi works without them, just without chat or voice. To open the window again, use the tray's "Download AI files…" or Settings.
3. In Settings you can choose whether Mochi starts when you sign in.

The files go to `%APPDATA%\com.desktoppet.app\` (`llama\` and `models\`).

## Build from source

```powershell
npm install

# Download the AI runtime and models into runtime/ and models/ (about 4.3 GB).
# Safe to re-run: finished downloads are checked and skipped, partial ones resume.
powershell -ExecutionPolicy Bypass -File scripts/fetch-ai.ps1

# Run Mochi
npm run tauri dev
```

The first build compiles the Rust side and takes a few minutes. Later starts are quick.

What `fetch-ai.ps1` downloads:

| What | For | Size |
|---|---|---|
| llama.cpp server, CUDA 13.5 build | Running the chat model | ~810 MB |
| Qwen3-VL 4B Instruct (Q4_K_M) + image encoder | Chat, and seeing your screen | ~2.8 GB |
| SenseVoice (int8) + Silero VAD | Speech recognition and end-of-speech detection | ~240 MB |
| Kokoro multi-lang v1.1 | Mochi's voice (English and Chinese) | ~400 MB |

In dev mode Mochi uses the project's `runtime/` and `models/` folders. To build the installer:

```powershell
npm run tauri build
```

It lands in `src-tauri/target/release/bundle/nsis/`. The installed app downloads its own AI files as described in [Install](#install).

## Using Mochi

- **Hover bar:** rest the cursor on Mochi for a moment, or right-click it to pin the bar open. Main row: 💬 chat, 🎤 talk, 👁 ask about the screen, 🍅 focus timer (Mochi goes exploring), 🧠 what Mochi remembers, 🗺 the adventure journal, and ⋯ for more: ⚽ ball, 🍓 strawberry, ↺ reset position, 🧹 forget the conversation, ⚙ settings, ⏻ quit.
- **Tray icon:** the same main actions, plus "Clear Mochi's garden".
- **Adventure journal (🗺):** the current trip and the wishing well, plus five tabs:
  - **Stories:** every trip, with what Mochi found. Hover a story and press × to delete it (with a moment to undo); what the trip found is kept.
  - **Finds:** the collection, its rewards and places.
  - **Gear:** equipping and polishing.
  - **Garden:** what's growing, the seed pouch and a seed guide.
  - **Kitchen:** the pantry and recipes.
- **Settings:**
  - Language (Auto, 中文 or English). Picking one makes speech recognition more reliable with accents, and Mochi replies in it.
  - Voice, cuteness (pitch) and speed.
  - Weather on or off, with your city, and buttons to preview each kind of weather.
  - Adventure mode on or off.
- **Toys:** drag a toy to throw it. Double-click it, or press its button again, to put it away.
- **Keys in the chat:** Enter sends. Esc stops listening, then stops speaking, then closes the chat.

## Make it your own

- **Personality:** Mochi's built-in persona is [src-tauri/persona.md](src-tauri/persona.md). To change it without rebuilding, put your own `persona.md` in `%APPDATA%\com.desktoppet.app\`.
- **Art:** Mochi is drawn as SVG in [src/Pet.tsx](src/Pet.tsx), with its animations in [src/App.css](src/App.css).

Mochi keeps its data in `%APPDATA%\com.desktoppet.app\mochi.db`: conversation history, remembered facts, reminders, mood, settings, the last weather forecast, the garden and Mochi's adventures (journal, gear, collection and pantry).

## Project layout

| Path | What's there |
|---|---|
| `src-tauri/src/pet.rs` | The pet's body: physics, behaviour, window climbing, toys and garden chores |
| `src-tauri/src/brain.rs`, `llm.rs`, `actions.rs` | Chat, persona, memory, and the llama-server process |
| `src-tauri/src/voice.rs`, `numbers.rs` | Listening and speaking |
| `src-tauri/src/screen.rs` | Screen capture and Windows OCR for 👁 |
| `src-tauri/src/platforms.rs` | Finding the window tops Mochi can stand on |
| `src-tauri/src/focus.rs`, `greeting.rs`, `notice.rs` | Focus timer, break nudges, morning greeting and notices |
| `src-tauri/src/weather.rs`, `media.rs`, `toy.rs` | Weather, music and toys |
| `src-tauri/src/adventure.rs`, `garden.rs` | Adventures, gear, collection, wishes and cooking; the garden and its plants |
| `src-tauri/src/db.rs`, `settings.rs`, `mood.rs` | Storage, settings and mood |
| `src/` | The React views: the pet, chat, hover bar, toy, garden, adventure trail, journal, memories and settings windows |
| `src-tauri/src/setup.rs` | The installed app's AI file downloader |
| `scripts/fetch-ai.ps1` | Downloads the AI runtime and models for dev mode |

## Tests

```powershell
cd src-tauri
cargo test --lib
```

A few tests are marked `#[ignore]` because they need the downloaded models or the internet, for example the voice round trip and the live weather check. Run them with `cargo test --lib <name> -- --ignored --nocapture`.
