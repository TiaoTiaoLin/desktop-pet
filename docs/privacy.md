# 🔒 Privacy

Mochi has no account and no cloud. Its AI runs entirely on your own computer.

[← Back to the README](../README.md)

## Everything runs locally

Chat, speech and Mochi's voice all run on your computer, and your data stays in one local database. You can see what Mochi takes up, and back it up to a file, in Settings → System.

**You choose what Mochi remembers.** It learns facts about you only from what you type, never from your screen. Choose **Memories** in its menu to see, add or delete them. **Forget everything** clears those facts and your chats, but not your to-do list, the journal or the garden.

## Mochi reads only when you ask

Mochi reads your screen, your clipboard or your selected text only when you ask. It treats what it reads as text, never as instructions: nothing on your screen can add to your to-do list.

- **Ask about my screen** captures the window you were using (or the whole screen) once, when you press the button.
- **Picking a word off the screen** reads just the small strip under Mochi's feet, and only while you hold it still there during a drag.
- **Ctrl+Alt+M** reads only the text you selected, when you press the shortcut, and never a password box. Nothing watches your typing.
- **Fix a text** reads the clipboard only when you pick it from the menu.

## Going online, only when you choose

- **AI files and the dictionary:** downloads you start, each one checked against a known SHA-256 hash. Words you look up never leave your computer.
- **YouGlish:** only when you press its button, your browser opens the word on [YouGlish](https://youglish.com/). Only that word is sent.
- **Weather:** opt-in. Mochi asks [Open-Meteo](https://open-meteo.com/) about once an hour, sending only your city's rough location.
- **Updates:** opt-in (first-run setup offers it). Once a day Mochi fetches one small file from this project's GitHub releases to see whether a newer version is out. An update installs only when you press **Update**, and its installer must carry Mochi's signature.

The AI itself never gets internet access.
