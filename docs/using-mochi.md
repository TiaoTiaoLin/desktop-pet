# 🏠 Using Mochi

[← Back to the README](../README.md)

## Life on your desktop

Mochi waddles along the taskbar, hops onto your windows and climbs the screen edges.
- **Play with it:** drag it anywhere; toss it and it gets dizzy; rub it with the cursor to pet it.
- **Its days:** it naps late at night, waves when you come back, and its face shows how it feels.
- **Little moments:** now and then it reads a book (more so in the evening), watches a ladybug crawl by, or plays with its gear, mostly what it has on and now and then something else from its collection: blowing bubbles, folding its paper hat into a plane, ringing its tiny bell, holding up its lantern after dark. Swap its gear in the journal and its moments change too.
- **Happiness and energy:** the menu shows both.
  - Energy runs down over about 45 minutes awake, and a 5-minute nap fills it up again. Strawberries and cake help too.
  - Petting, treats and finished focus sessions make Mochi happier. Left alone, it slowly settles back to calm. A happy Mochi has a little more power on its [adventures](adventures.md).
- **More than one screen:** Mochi walks, hops or floats down under a leaf to your other screens. Its garden stays on its home screen, the one you last put it on. It comes to you when you've been working on another screen for a while, and moves over when something goes fullscreen. To keep it on one screen, turn off **Visit other screens** in Settings.
- **Hiding for a while:** drag Mochi past the left or right edge of the screen and let go. It tucks in there, peeking out, and the garden, cottage and travellers hide until you click it or drag it back out. Reminders and the focus timer still show; other notices wait.
- **Getting it back:** if it ever ends up somewhere you can't reach, choose **Bring Mochi back** from the taskbar icon's menu.

### How much it uses

Measured with v0.9.1 on a laptop with an Intel i7-14650HX, an RTX 5070 and a 240 Hz screen. CPU is a share of **one** core (this laptop has 24 logical ones), so yours will differ.

| Mochi is… | CPU | Graphics |
|---|---|---|
| napping, garden out | 7–8% | about 1% |
| sitting about, garden out (with or without a notice waiting) | about 11% | 1–2% |
| sitting with the chat left open | about 12% | not measured |
| away on a trip, leaving a signpost | 6–9% | about 1% |
| walking a trip on the taskbar | about 15% | about 5% |

- **To save power on trips,** turn off **Show trips** in Settings → Mochi. Mochi leaves a signpost instead.
- **"Hi Mochi"** made no difference we could measure in a quiet room: its model only wakes when there's sound.
- **Memory:** about 300 MB, and about 60 MB more during a trip on the taskbar.
- **Chat:** the AI took about 4.1 GB of graphics memory. The first reply started after about 6 seconds while it loaded, and the next one in under half a second. It isn't loaded until you chat.

## The hover bar and the menu

Hover over Mochi for its tray: **Chat**, **Focus**, **Trips**, **Boing** and **Menu**. Right-click Mochi to open the menu straight away. It has:
- how happy and energetic Mochi is
- the focus timer, with its length: 15, 25, 45 or 60 minutes
- **Talk**, **My screen** (ask about it), **Fix a text** (check or translate text you copied), **English** and **Memories**
- **To-do**, your list
- play ball, or give a strawberry or a slice of cake
- settings, under the cog, and, if you use "Hi Mochi", a little Mochi face beside it that hushes it: Mochi's ears shrink until you turn it back on

While music plays, the tray also has buttons for previous, pause and next (not on a Mac).

Near the top of the screen, the tray, the menu and Mochi's bubbles open under its feet instead.

The **taskbar icon's menu** (right-click it) has much of this too, along with Bring Mochi back, Forget conversation, Download AI files and Quit.

## Your to-do list ✅

Choose **To-do** in Mochi's menu. Type something and press Enter, or press the clock first to be reminded.
- **Or just tell Mochi,** typed or out loud: *"add buy milk to my list"*, *"remind me on Friday at 3 to call mum"*, *"明天下午三点提醒我开会"*. What it saved shows under its reply. A day without a time means 9:00.
- **When it's time,** Mochi hops up with **Done**, **In 10 min** and **Later**. If Mochi was closed, it tells you when it's back.
- **Nothing gets lost:** only ticking something finishes it. Until then it stays on the list, as overdue once its time has passed.
- **Click an item** to change its words or time, or to delete it. Ticked items wait under **Done** in case you want one back.
- **The tomato** starts a focus session of your usual length.

Mochi can't tick, change or delete items from the chat. It can't repeat a reminder yet, either.

## Focus sessions 🍅

Start one from the tray, the menu or the chat, and Mochi sets off on an [adventure](adventures.md) while you work.
- **When it ends,** there's a slice of cake to share from the menu and a 5-minute break. After the break, Mochi offers another round.
- **If you stop early,** Mochi comes home with what it has found so far, but there's no cake.

## Talking with Mochi 💬

- **Chat** in a bubble above its head; double-click Mochi to open it. Mochi remembers you and your recent chats. To start fresh, press the 🧹 broom at the top of the chat. It asks first, and what Mochi remembers about you stays.
- **Talk out loud**, and it answers in its own voice (English or 中文).
- **Say "Hi Mochi"** to start talking hands-free (off by default). Mochi perks up its ears while it listens, and steps aside while another app uses the mic.
- **Ask about your screen:** translate, summarise or explain whatever's showing.
- **To-dos, reminders and focus timers** in plain words: *"remind me at 3 to call mum"*. See [your to-do list](#your-to-do-list-).
- **On its own,** Mochi says a good-morning hello with what's on your list for today, and nudges you when you've sat too long.
- **Tips:** at most once a day, Mochi points out something it can do that you haven't tried yet. Press **No more tips** on one, or turn them off in Settings → Mochi.

The chat's AI leaves your graphics card's memory after 15 minutes without use, so the next reply takes a little longer to start.

**Keys in the chat:** Enter sends. Esc stops listening, then speaking, then closes the chat.

### What Mochi remembers

Mochi picks up facts about you from what you type, never from your screen. Choose **Memories** in its menu to see them, add one or delete one. **Forget everything** clears those facts and your chats; your to-do list, the journal and the garden stay.

## Play 🎵

**Boing** is a game of catch: press it in the tray and Mochi bounces all over your screen.
- **Click Mochi** to score. Hold to squish it, then let go to launch it. Quick catches in a row build a streak.
- **Miss once** and the round is over. Your best score is kept.
- **Leave it alone for 15 seconds** and it goes into a frenzy: much faster, with sudden slow-motion moments. The round then ends on your third miss instead, and catching Mochi calms it down.
- **To stop,** press the ✕ on the score, or right-click Mochi.
- **On Linux with Wayland,** clicks during a round go to the game, not to the apps behind it. A right-click anywhere stops it.

Mochi can't play while it's out on a trip or during a focus session.

Mochi dances to your music, chases a ⚽ and eats the strawberries you give it.

It also dresses for the weather (☔ 🧣 😎) if you let it check the forecast. That's off by default; see [privacy](privacy.md).

## The journal

The journal is Mochi's notebook:
- stories of its trips
- a sticker album of finds and keepsakes
- friends and travellers
- gear
- the garden
- Mochi's home
- the kitchen
- Shelby's shop

See [Adventures](adventures.md) and [The garden and home](garden-and-home.md).

## Settings

- **Mochi**
  - its size, from 70% to 150%. Its toys, garden, cottage and trips follow, while chat and bubbles stay the same.
  - its energy (how playful it is), and the strawberry (light) or chocolate (dark) flavour
  - what shows on your desktop: the garden, its corner and compact mode, its cottage, and trips on the taskbar. Turn them off for just Mochi.
  - stepping aside for fullscreen games, videos and presentations, visiting other screens, and tips
- **Voice:** language, voices, how cute (high) and how fast Mochi speaks, and "Hi Mochi" with how easily it hears you.
- **Weather:** your city for the forecast.
- **Learning:**
  - pop quizzes and the word list
  - meanings shown in lookups
  - the voice for words
  - the Ctrl+Alt+M shortcut
- **System**
  - start with your computer, and updates
  - see what Mochi takes up
  - choose where the AI files are kept (they're several GB, so another drive is fine); the ones already downloaded move with them
  - remove an AI part
  - look through or clear the practice Mochi's AI has written
  - back Mochi up, or restore a backup

### Backing up and restoring

**Back up…** in Settings → System saves one file with everything Mochi knows and has: its memories, your to-do list, its journal, gear and garden. The AI files aren't in it; they can be downloaded again.

**Restore…** replaces what Mochi has now with the backup, then restarts Mochi. What you had before is kept beside it, as `mochi.db.before-restore`.

## On a Mac or Linux

Mochi is newest here, and some things work only on Windows:
- **Only on Windows:** picking words off your screen, and stepping aside when another app uses the mic.
- **Mac:** Mochi doesn't dance to your music. Asking about your screen needs the Screen Recording permission, and reading selected text needs Accessibility.
- **Linux:** Mochi can't stand on your windows. On Wayland, desktops with layer-shell (KDE, Sway, Hyprland) show it directly; GNOME shows it through XWayland, and can't give it pictures of your screen. The shortcut works on X11 only. When you drag Mochi to another screen on Wayland, it moves over once you let go.
