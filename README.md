# Mochi 🌱

**A sleepy little creature that lives on your Windows desktop, chats with you, and wanders off on adventures while you focus. Its AI runs entirely on your own computer.**

![Mochi walking through the mossy woods on the taskbar](docs/trail-woods.png)

No account, no cloud, nothing sent anywhere. The only exception is an optional weather forecast, which stays off unless you turn it on.

Mochi is light, too: at rest, with the garden out and "Hi Mochi" listening, it uses about 7% of one CPU core. It slows down while it naps, and the wake word only wakes its model when there's sound.

## What Mochi does

### 🏠 Lives on your desktop
Waddles along the taskbar, hops onto your windows and climbs the screen edges. Toss it and it gets dizzy; rub it with the cursor to pet it. It naps late at night, waves when you come back, and its face shows how it feels.

### 💬 Talks with you
- **Chat** in a bubble above its head. It remembers you and your recent chats.
- **Talk out loud**, and it answers in its own voice (English or 中文).
- **Say "Hi Mochi"** to start talking hands-free (off by default). Mochi perks up its ears while it listens, and steps aside while another app uses the mic.
- **Ask about your screen**: translate, summarise or explain whatever's showing.
- **Reminders and focus timers** in plain words: *"remind me at 3 to call mum"*.
- A good-morning hello with today's reminders, and a nudge when you've sat too long.

### 🎵 Plays
Dances to your music, chases a ⚽, and dresses for the weather (☔ 🧣 😎) if you let it check the forecast.

### 🗺 Goes on adventures
Start a focus session and Mochi sets off exploring. It comes home with treasures, gear and seeds, plus a short story of its trip written by the local AI.

![Mochi in the crystal caves](docs/trail-caves.png)
![Mochi at the moonlit pond at night](docs/trail-pond.png)

- **Cozy by design:** trips never fail, and nothing is lost while you're away.
- **Adventure mode** (in Settings): watch Mochi walk the trip right on your taskbar, through 16 hand-drawn places.
- **Gear:** a weapon, a charm and a hat, which get stronger as you find them again or polish them with extra treasures.

  ![Mochi in its five hats](docs/hats.png)
- **Power** opens far-off places ⛰ ☁, finds rarer things ✨ and makes for braver stories.
- **Make friends** 🐿️ 🦉 🦇: a critter lives in each place. Bring along what it likes (gear, a snack, a garden helper) and it joins your friends album and helps on every trip after. Now and then a friend visits the garden for the day, with a little gift that fits how it helps.
- **Meet travellers** 🦡 🤖 ☁️: wanderers with lives of their own, made up by the local AI as Mochi meets them. They help out on the road, sometimes ask for a spare treasure (giving is always up to you) and come back to say thank you, and one day they move on to faraway places.

  <img src="docs/travellers.png" alt="Travellers Mochi met on the road, in the journal" width="380">
- **Collect** every treasure for a satchel and a badge, make wishes at the wishing well 🌠, and cook treats for the road 🍳.
- **Shelby the traveling snail** 🐌 visits the garden every few days. Trade your extra treasures for rare seeds, gear you can't find anywhere else, furniture, or a map to a hidden place.

### 🍂 Follows the seasons
The trails and the garden change with the real calendar: blossoms in spring, falling leaves in autumn, snow in winter (flipped below the equator if you set a weather city). Each season has a keepsake Mochi can only find then, and a plant that only grows then. On New Year, Spring Festival, Halloween and Christmas, Mochi greets you specially, decorates the garden and brings you a little gift.

### 🌻 Tends a garden
Plants grow along the bottom of your screen in real time, even while Mochi is closed.

| | Gives |
|---|---|
| 🍓 Strawberry | Energy |
| 🫐 Blueberry | Happiness |
| 🌿 Mint | +1 find next trip |
| 🌻 Sunflower | +1 power next trip |
| 🌙 Moonflower | Rarer finds (opens after dark) |
| 🎃 Pumpkin | A feast, or cooking |
| 🌷 Tulip *(spring)* | A friend comes along on the next trip |
| 🍉 Watermelon *(summer)* | A picnic: full energy |
| 🍇 Grapes *(autumn)* | Wins over any shy critter on the next trip |
| 🌲 Little fir *(winter)* | Treasures turn up under it |

Season-only plants rest out of their season. Mochi plants and harvests on its own, and makes room when the garden is full; from the journal you can pull up a plant or pick which seed goes in next.

### 🏠 Has a little home
A cottage stands at the end of the garden, and Mochi sometimes naps by its door. Inside is a room you furnish from the journal: pick a bed, lamp, rug, table, something for the wall, the window and the corner. Pieces are made from extra treasures, traded from Shelby, or inspired by the season's and holidays' keepsakes, which sit on the shelf. The cottage's window shows your curtains and glows with your lamp in the evening. Purely cozy, and you can hide the cottage in Settings.

<img src="docs/home-room.png" alt="Mochi's furnished room" width="520">

## Privacy

- 🔒 **Everything runs locally:** chat, speech and voice. Your data stays in one local database.
- 👁 Mochi reads your screen or clipboard **only when you ask**, and treats what it reads as text, never as instructions.
- 🌐 It goes online only when **you** choose to:
  - **AI files:** downloads you start, each one checked against a known SHA-256 hash.
  - **Weather:** opt-in. Asks [Open-Meteo](https://open-meteo.com/) about once an hour, sending only your city's rough location.
- The AI itself never gets internet access.

## Install

You need Windows 10 or 11 (64-bit), an NVIDIA GPU for chat (tested on an RTX 5070 Laptop with 8 GB; Mochi, its adventures and the garden work without one) and about 4.5 GB of disk space for the AI files.

1. Download `Mochi_0.2.0_x64-setup.exe` from [Releases](https://github.com/TiaoTiaoLin/desktop-pet/releases) and run it. It doesn't need admin rights. If SmartScreen warns you, choose **More info → Run anyway** (the installer isn't code-signed).
2. Mochi asks before downloading its AI files: **Chat** (~3.6 GB) and **Voice** (~530 MB). It works without them, just without chat or voice.

## Using Mochi

- **Hover** over Mochi for its menu bar (right-click pins it open): chat, talk, ask about your screen, a focus timer and the journal, with ⋯ for more (ball, strawberry, memories, forget the chat, settings and quit).
- **The journal** is Mochi's notebook: stories, a sticker album of finds and keepsakes, friends and travellers, gear, garden, Mochi's home, kitchen and Shelby's shop. Hover a story and press × to delete it.
- **Settings**: language and voice, Hi Mochi, weather, adventure mode and the cottage, start with Windows, and storage: see what Mochi takes up, remove an AI part, or back Mochi up to a file.
- **Keys in the chat:** Enter sends. Esc stops listening, then speaking, then closes the chat.

## Build from source

Needs [Rust](https://rustup.rs/), [Node.js](https://nodejs.org/) 20+ and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```powershell
npm install
powershell -ExecutionPolicy Bypass -File scripts/fetch-ai.ps1   # AI runtime and models, ~4.4 GB, resumable
npm run tauri dev                                                # run Mochi
npm run tauri build                                              # build the installer
```

Built with [Tauri 2](https://tauri.app/) (Rust) and React + TypeScript. Chat runs on a local [llama.cpp](https://github.com/ggml-org/llama.cpp) server with Qwen3-VL 4B, and speech on [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (SenseVoice for listening, Kokoro for Mochi's voice, a small keyword spotter for "Hi Mochi").

<details>
<summary><b>Project layout</b></summary>

| Path | What's there |
|---|---|
| `src-tauri/src/pet.rs` | The pet's body: physics, behaviour, window climbing, toys and garden chores |
| `src-tauri/src/brain.rs`, `llm.rs`, `actions.rs` | Chat, persona, memory, and the llama-server process |
| `src-tauri/src/voice.rs`, `numbers.rs` | Listening and speaking |
| `src-tauri/src/wake.rs`, `mic.rs` | The opt-in "Hi Mochi" wake word, and which apps are using the mic |
| `src-tauri/src/screen.rs` | Screen capture and Windows OCR, for asking about your screen |
| `src-tauri/src/platforms.rs` | Finding the window tops Mochi can stand on |
| `src-tauri/src/focus.rs`, `greeting.rs`, `notice.rs` | Focus timer, break nudges, morning greeting and notices |
| `src-tauri/src/weather.rs`, `media.rs`, `toy.rs` | Weather, music and toys |
| `src-tauri/src/adventure/`, `garden.rs` | Adventures (trips, gear catalog, finds, critters and their visits, travellers, Shelby's shop, Mochi's home, save), wishes and cooking; the garden |
| `src-tauri/src/season.rs` | Seasons and holidays from the calendar |
| `src-tauri/src/db.rs`, `settings.rs`, `mood.rs` | Storage, settings and mood |
| `src-tauri/src/setup.rs` | The installed app's AI file downloader |
| `src/` | The React views: the pet, chat, hover bar, toy, garden, cottage and room, trail, journal, memories and settings, and Mochi's drawn icons (`Icons.tsx`) |
| `scripts/fetch-ai.ps1` | Downloads the AI runtime and models for dev mode |

</details>

## Make it your own

- **Personality:** edit [src-tauri/persona.md](src-tauri/persona.md), or drop your own `persona.md` into `%APPDATA%\com.desktoppet.app\` without rebuilding.
- **Art:** Mochi is SVG in [src/Pet.tsx](src/Pet.tsx), with animations in [src/App.css](src/App.css). The critters and travellers are drawn in [src/Critters.tsx](src/Critters.tsx), and the buttons' icons in [src/Icons.tsx](src/Icons.tsx).

## Tests

```powershell
cd src-tauri
cargo test --lib
```

A few tests need the downloaded models or the internet and are marked `#[ignore]`. Run them with `cargo test --lib <name> -- --ignored --nocapture`.

## License

Mochi is under the [MIT License](LICENSE). The AI models it downloads keep their own licenses: see [THIRD_PARTY.md](THIRD_PARTY.md).
