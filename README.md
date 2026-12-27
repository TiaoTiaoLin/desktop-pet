# Mochi 🌱

**A sleepy little creature that lives on your desktop. It chats with you, tends a garden on your taskbar, wanders off on adventures while you focus, and helps you learn English. Its AI runs entirely on your own computer.**

![Mochi walks along the taskbar, hops onto a window and waves, gets tossed and lands dizzy, then sets off through the mossy woods when a focus timer starts](docs/demo.gif)

No account, no cloud, nothing sent anywhere unless you choose. And it's light: about 7% of one CPU core while it naps and 11% while it sits about ([measured](docs/using-mochi.md#how-much-it-uses)).

## What Mochi does

![Mochi waving, holding a word card, dancing, carrying a strawberry, and napping in a winter hat](docs/mochi.png)

- 🏠 **Lives on your desktop.** It waddles along the taskbar or Dock, hops onto your windows, climbs the screen edges and visits your other screens. Toss it and it gets dizzy; rub it with the cursor to pet it.
- 💬 **Talks with you**, typed or out loud, in English or 中文. It remembers you, keeps your to-do list, reminds you of things (*"remind me at 3 to call mum"*) and runs focus timers. [More →](docs/using-mochi.md)
- 🗺 **Goes on adventures** while you focus, and comes home with treasures, gear, new friends and a little story of its trip. [More →](docs/adventures.md)
- 🌻 **Tends a garden** of strawberries, sunflowers and seasonal plants that grow in real time, beside a cottage you can furnish. [More →](docs/garden-and-home.md)
- 🍂 **Follows the seasons:** blossoms in spring, snow in winter, and a little gift on Spring Festival and Christmas.
- 📖 **Helps you learn English** with an offline dictionary, a word book with spaced review, quizzes, and real-life speaking and writing practice set in Canada. [More →](docs/learn-english.md)
- 🖱 **Picks words off your screen:** drag Mochi onto a word, hold still, and it lifts the word on a little card and saves it.
- ✨ **Helps with any text:** select it and press **Ctrl+Alt+M** (⌃⌥M on a Mac). Mochi checks what you're writing, translates what you're reading, or shows a word's dictionary card.
- 🍰 **Bakes while you focus:** every focus session bakes a slice of cake.
- 🎵 **Plays:** it dances to your music, chases a ball, and dresses for the weather if you let it.

![Mochi walking through the mossy woods on the taskbar](docs/trail-woods.png)

## Install

You need Windows 10 or 11 (64-bit) and about 5 GB of disk space for the AI files.

**On a Mac or Linux,** try the [beta](https://github.com/TiaoTiaoLin/desktop-pet/releases/tag/v0.11.0-beta.mac-linux). It's new and barely tested, and can't update itself yet. You can also [build it from source](docs/development.md#build-from-source). See [what differs there](docs/using-mochi.md#on-a-mac-or-linux).

1. Download `Mochi_0.11.0_x64-setup.exe` from [Releases](https://github.com/TiaoTiaoLin/desktop-pet/releases) and run it. It doesn't need admin rights. If SmartScreen warns you, choose **More info → Run anyway** (the installer isn't code-signed).
2. Mochi asks before downloading its AI files:
   - **Chat:** about 4.1 GB on NVIDIA cards, or 3.5 GB on AMD and Intel graphics.
   - **Voice:** about 530 MB.
   - **Dictionary** for Learn English: about 77 MB, optional.

   Mochi works without them, just without chat or voice.

**Graphics card:** chat needs one with about 4 GB of memory or more. On NVIDIA, Mochi uses llama.cpp's CUDA build (tested on an RTX 5070 Laptop with 8 GB). On AMD or Intel graphics it uses the Vulkan build, which is slower on built-in graphics. Voice, the dictionary, adventures and the garden work without a graphics card.

## First steps

- **Hover** over Mochi for chat, a focus timer, trips and its menu. **Right-click** it to open the menu.
- **Double-click** Mochi to chat, or **drag** it anywhere.
- **Start a focus timer** 🍅 and Mochi sets off on an adventure.
- **Select text** in any app and press **Ctrl+Alt+M** for help with it.
- Lost Mochi? Right-click its taskbar icon and choose **Bring Mochi back**. That menu also has **Quit**.

## Privacy

- 🔒 **Chat, speech and voice run on your computer**, and your data stays in one local database.
- 👁 **Mochi reads your screen, clipboard or selected text only when you ask**, and never a password box. Nothing watches your typing.
- 🌐 **It goes online only when you choose to:** downloading its AI files (each checked against a known SHA-256 hash), the opt-in weather forecast, opt-in update checks, and YouGlish videos when you press that button.
- 🤖 **The AI itself never gets internet access.**

The details are in [docs/privacy.md](docs/privacy.md).

## Guides

- [Using Mochi](docs/using-mochi.md): the hover bar, chat and voice, "Hi Mochi", the journal and settings
- [Adventures](docs/adventures.md): trips, gear, friends, travellers and Shelby the snail
- [The garden and home](docs/garden-and-home.md): plants, seasons and Mochi's cottage
- [Learning English](docs/learn-english.md): the dictionary, your word book, practice, and Ctrl+Alt+M
- [Privacy](docs/privacy.md)
- [Building and changing Mochi](docs/development.md): build from source, releases, personality and art, tests, project layout
- Release notes: [docs/releases](docs/releases)

## License

Mochi is under the [MIT License](LICENSE). The AI models it downloads keep their own licenses: see [THIRD_PARTY.md](THIRD_PARTY.md).
