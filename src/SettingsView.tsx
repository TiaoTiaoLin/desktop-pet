import { useEffect, useRef, useState, type ReactNode } from "react";
import { EarsIcon, Icon } from "./Icons";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Outfit } from "./Pet";
import type { PetSize } from "./petSize";
import { Speaker, type VoiceStatus } from "./voice";
import MochiPortrait, { type Pose } from "./MochiPortrait";
import { lowFpsAnimations } from "./lowFps";
import AiFolderRow from "./AiFolder";
import "./Memories.css";
import "./Settings.css";

type Language = "auto" | "zh" | "en";
export type Settings = {
  language: Language;
  voice_zh: number;
  voice_en: number;
  pitch: number;
  speed: number;
  weather: boolean;
  place: Place | null;
  adventure_mode: boolean;
  cottage: boolean;
  garden: boolean;
  hide_fullscreen: boolean;
  wake_word: boolean;
  wake_sensitivity: number;
  quiz_pops: "off" | "sometimes" | "often";
  word_level: string;
  /** The English voice for reading words, or -1 for Mochi's own. */
  word_voice: number;
  /** Which meanings Learn English shows. */
  meanings: "both" | "zh" | "en";
  /** Ask GitHub once a day whether a newer Mochi is out. */
  update_check: boolean;
  /** "Check this": Ctrl+Alt+M checks the English you selected. */
  check_shortcut: boolean;
  ai_folder: string;
  /** Now and then, a tip about something Mochi can do that you haven't tried. */
  tips: boolean;
  /** How big Mochi is on the desktop. */
  pet_size: PetSize;
};
type UpdateStatus = {
  current: string;
  available: string | null;
  checked_at: number | null;
  installing: boolean;
  error: string | null;
};
export type WakeState = {
  on: boolean;
  ready: boolean;
  paused: boolean;
  listening: boolean;
  error: string | null;
  waiting_for: string[];
  bluetooth: string | null;
};
type Progress =
  | { kind: "downloading" | "preparing"; file: string; done: number; total: number }
  | { kind: "finished" }
  | { kind: "cancelled" }
  | { kind: "failed"; message: string };
type Place = { name: string; lat: number; lon: number };
type WeatherStatus = { outfit: Outfit | null; summary: string | null; fetched_at: number | null; error: string | null };

const OUTFITS: Record<Outfit, string> = {
  rain: "a rain hat",
  snow: "a snow hat and scarf",
  cold: "a beanie and scarf",
  hot: "sunglasses",
  sunny: "nothing special (it's sunny)",
};
const PREVIEWS: { outfit: Outfit; label: string }[] = [
  { outfit: "rain", label: "Rain" },
  { outfit: "snow", label: "Snow" },
  { outfit: "cold", label: "Cold" },
  { outfit: "hot", label: "Hot" },
  { outfit: "sunny", label: "Sunny" },
];

/** Kokoro v1.1 speakers: 0–2 English, 3–57 Chinese female, 58–102 Chinese male. */
const ZH_VOICES = [
  ...Array.from({ length: 55 }, (_, i) => ({ id: 3 + i, name: `女声 ${i + 1}` })),
  ...Array.from({ length: 45 }, (_, i) => ({ id: 58 + i, name: `男声 ${i + 1}` })),
];
const EN_VOICES = [
  { id: 0, name: "Maple (US)" },
  { id: 1, name: "Sol (US)" },
  { id: 2, name: "Vale (UK)" },
];
const SAMPLE = {
  zh: "你好呀！今天也要好好休息，记得多喝水哦。",
  en: "Hi there! Don't forget to drink some water and take a little break.",
};

const sizes: { value: PetSize; label: string; hint: string }[] = [
  { value: "small", label: "Small", hint: "Takes up less room" },
  { value: "normal", label: "Normal", hint: "Just right" },
  { value: "large", label: "Large", hint: "Easier to see and grab" },
];

type Section = "voice" | "wake" | "weather" | "adventures" | "learning" | "startup" | "storage";
/** What Mochi is doing in each section's header. */
const POSES: Record<Section, { pose?: Pose; away?: boolean }> = {
  voice: { pose: "voice" },
  wake: { pose: "wake" },
  weather: { pose: "weather" },
  adventures: { away: true },
  learning: { pose: "study" },
  startup: { pose: "sleepy" },
  storage: { pose: "box" },
};
const SECTIONS: { id: Section; icon: ReactNode; label: string; title: string; blurb: string }[] = [
  { id: "voice", icon: <Icon name="speaker" />, label: "Voice", title: "Language & voice", blurb: "How Mochi listens, talks and sounds." },
  { id: "wake", icon: <EarsIcon perked />, label: "Hi Mochi", title: "Hi Mochi", blurb: "Wake Mochi just by saying hello." },
  { id: "weather", icon: <Icon name="cloud" />, label: "Weather", title: "Weather", blurb: "Mochi dresses for the day outside." },
  { id: "adventures", icon: <Icon name="plant" />, label: "Desktop", title: "On your desktop", blurb: "How big Mochi is, and what it brings onto your screen." },
  { id: "learning", icon: <Icon name="letters" />, label: "Learning", title: "Learning", blurb: "English words, with Mochi's pop quizzes." },
  { id: "startup", icon: <Icon name="power" />, label: "Startup", title: "Starting up", blurb: "When Mochi wakes up with your PC." },
  { id: "storage", icon: <Icon name="box" />, label: "Storage", title: "Storage", blurb: "What Mochi keeps, and backing it up." },
];

/** The settings window: one section at a time, picked from the sidebar. */
export default function SettingsView() {
  const [section, setSection] = useState<Section>("voice");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [voice, setVoice] = useState<VoiceStatus>({ listen: false, speak: false });
  const [playing, setPlaying] = useState(false);
  useEffect(() => lowFpsAnimations(10, { endlessOnly: true, background: true }), []);
  const [error, setError] = useState<string | null>(null);
  const speaker = useRef<Speaker | null>(null);
  speaker.current ??= new Speaker(setPlaying);

  useEffect(() => {
    invoke<Settings>("settings_get").then(setSettings).catch((e) => setError(String(e)));
    invoke<VoiceStatus>("voice_status").then(setVoice);
    return () => speaker.current?.stop();
  }, []);

  if (!settings) return <main className="mem settings">{error ?? "Loading…"}</main>;

  async function save(change: Partial<Settings>) {
    const next = { ...settings!, ...change };
    setSettings(next);
    try {
      setSettings(await invoke<Settings>("settings_set", { settings: next }));
    } catch (e) {
      setError(String(e));
    }
  }

  function preview(lang: "zh" | "en", s: Settings) {
    setError(null);
    // Preview exactly the voice being picked, even before it is saved.
    speaker.current?.say(SAMPLE[lang], { ...s, language: lang }).catch((e) => setError(String(e)));
  }

  /** Picks a voice and plays it, so you can browse by ear. */
  function pickVoice(lang: "zh" | "en", id: number) {
    const change = lang === "zh" ? { voice_zh: id } : { voice_en: id };
    save(change);
    preview(lang, { ...settings!, ...change });
  }

  function voicePicker(lang: "zh" | "en") {
    const list = lang === "zh" ? ZH_VOICES : EN_VOICES;
    const current = lang === "zh" ? settings!.voice_zh : settings!.voice_en;
    const index = Math.max(0, list.findIndex((v) => v.id === current));
    const step = (by: number) => pickVoice(lang, list[(index + by + list.length) % list.length].id);
    return (
      <div className="voice-row">
        <span className="voice-lang">{lang === "zh" ? "中文" : "English"}</span>
        <button onClick={() => step(-1)} aria-label="Previous voice">
          <Icon name="left" />
        </button>
        <select value={current} onChange={(e) => pickVoice(lang, Number(e.target.value))}>
          {list.map((v) => (
            <option key={v.id} value={v.id}>
              {v.name}
            </option>
          ))}
        </select>
        <button onClick={() => step(1)} aria-label="Next voice">
          <Icon name="right" />
        </button>
        <button className="play" onClick={() => (playing ? speaker.current?.stop() : preview(lang, settings!))}>
          {playing ? "Stop" : "Play"}
        </button>
      </div>
    );
  }

  const languages: { value: Language; label: string; hint: string }[] = [
    { value: "auto", label: "Auto", hint: "Follow whichever language you use" },
    { value: "zh", label: "中文", hint: "只听中文，也只说中文" },
    { value: "en", label: "English", hint: "Listen for English only, and reply in English" },
  ];

  const current = SECTIONS.find((x) => x.id === section)!;
  return (
    <div className="settings-app">
      <nav className="side" aria-label="Settings sections">
        {SECTIONS.map((x) => (
          <button
            key={x.id}
            className={x.id === section ? "on" : ""}
            aria-current={x.id === section ? "page" : undefined}
            title={x.title}
            onClick={() => setSection(x.id)}
          >
            <span className="side-icon">{x.icon}</span>
            <span className="side-label">{x.label}</span>
          </button>
        ))}
      </nav>
      <main className="mem settings" key={section}>
        <header className="pane-head">
          <MochiPortrait size={50} talking={playing} {...POSES[section]} />
          <div>
            <h1>{current.title}</h1>
            <span className="meta">{current.blurb}</span>
          </div>
        </header>
        {error && <p className="error">{error}</p>}

        {section === "voice" && (
          <>
            <h2>Language</h2>
            <div className="choices">
              {languages.map((l) => (
                <label key={l.value} className={settings.language === l.value ? "choice on" : "choice"}>
                  <input
                    type="radio"
                    name="language"
                    checked={settings.language === l.value}
                    onChange={() => save({ language: l.value })}
                  />
                  <span className="choice-label">{l.label}</span>
                  <span className="meta">{l.hint}</span>
                </label>
              ))}
            </div>
            <p className="hint">
              Picking one language makes speech recognition much more reliable with accents, and Mochi always answers in
              it.
            </p>

            <h2>Voice</h2>
            {!voice.speak ? (
              <p className="hint">The voice model isn't installed. Run scripts/fetch-ai.ps1 to add it.</p>
            ) : (
              <>
                {settings.language !== "en" && voicePicker("zh")}
                {settings.language !== "zh" && voicePicker("en")}

                <label className="slider">
                  <span>Cuteness</span>
                  <input
                    type="range"
                    min={1}
                    max={1.6}
                    step={0.05}
                    value={settings.pitch}
                    onChange={(e) => setSettings({ ...settings, pitch: Number(e.target.value) })}
                    onPointerUp={() => save({})}
                    onKeyUp={() => save({})}
                  />
                  <span className="meta">{settings.pitch <= 1.02 ? "natural" : `+${Math.round((settings.pitch - 1) * 100)}% pitch`}</span>
                </label>
                <label className="slider">
                  <span>Speed</span>
                  <input
                    type="range"
                    min={0.7}
                    max={1.4}
                    step={0.05}
                    value={settings.speed}
                    onChange={(e) => setSettings({ ...settings, speed: Number(e.target.value) })}
                    onPointerUp={() => save({})}
                    onKeyUp={() => save({})}
                  />
                  <span className="meta">{settings.speed.toFixed(2)}×</span>
                </label>
                <p className="hint">Mochi speaks out loud when you talk to it with the microphone. Press Play to hear a change.</p>
              </>
            )}
          </>
        )}

        {section === "wake" && <WakeSection settings={settings} save={save} canListen={voice.listen} />}

        {section === "weather" && <WeatherSection settings={settings} save={save} />}

        {section === "adventures" && (
          <>
            <h2>Mochi's size</h2>
            <div className="choices">
              {sizes.map((s) => (
                <label key={s.value} className={settings.pet_size === s.value ? "choice on" : "choice"}>
                  <input type="radio" name="pet_size" checked={settings.pet_size === s.value} onChange={() => save({ pet_size: s.value })} />
                  <span className="choice-label">{s.label}</span>
                  <span className="meta">{s.hint}</span>
                </label>
              ))}
            </div>
            <p className="hint">Its toys, garden, cottage and trips change size with it. Chat, bubbles and the menu bar stay as they are.</p>

            <h2>Around Mochi</h2>
            <div className="desktop-choices">
              <div className={settings.garden ? "desktop-group on" : "desktop-group"}>
                <label className={settings.garden ? "choice wide on" : "choice wide"}>
                  <input type="checkbox" checked={settings.garden} onChange={(e) => save({ garden: e.target.checked })} />
                  <span className="choice-label">Garden</span>
                  <span className="meta">
                    Strawberries and seeds from Mochi's trips grow along the bottom of your screen. Off: they keep growing
                    out of sight.
                  </span>
                </label>
                <label className={settings.garden && settings.cottage ? "choice wide sub on" : "choice wide sub"}>
                  <input
                    type="checkbox"
                    checked={settings.garden && settings.cottage}
                    disabled={!settings.garden}
                    onChange={(e) => save({ cottage: e.target.checked })}
                  />
                  <span className="choice-label">Cottage</span>
                  <span className="meta">
                    {settings.garden
                      ? "Mochi's little home at the garden's left end, where it sometimes naps. Its window shows the room you furnish in the journal."
                      : "Lives in the garden, so it's hidden too. Your room stays in the journal."}
                  </span>
                </label>
              </div>
              <label className={settings.adventure_mode ? "choice wide on" : "choice wide"}>
                <input type="checkbox" checked={settings.adventure_mode} onChange={(e) => save({ adventure_mode: e.target.checked })} />
                <span className="choice-label">Trips on the taskbar</span>
                <span className="meta">
                  Watch Mochi walk its trips while the place goes by around it. Off: a signpost stands in for it, and it finds
                  just as much. Uses a little more CPU.
                </span>
              </label>
              <label className={settings.hide_fullscreen ? "choice wide on" : "choice wide"}>
                <input type="checkbox" checked={settings.hide_fullscreen} onChange={(e) => save({ hide_fullscreen: e.target.checked })} />
                <span className="choice-label">Step aside for games and videos</span>
                <span className="meta">
                  While a game, video or presentation fills the screen, Mochi and everything above hide, and come back when
                  it's done. Notices wait for you.
                </span>
              </label>
              <label className={settings.tips ? "choice wide on" : "choice wide"}>
                <input type="checkbox" checked={settings.tips} onChange={(e) => save({ tips: e.target.checked })} />
                <span className="choice-label">Tips from Mochi</span>
                <span className="meta">
                  At most once a day, Mochi points out something it can do that you haven't tried yet. They stop once
                  you've seen them all.
                </span>
              </label>
            </div>
            <p className="hint">With the garden and trips off, only Mochi stays on your desktop.</p>
          </>
        )}

        {section === "learning" && <LearningSection settings={settings} save={save} />}

        {section === "startup" && <StartupSection settings={settings} save={save} />}

        {section === "storage" && <StorageSection />}
      </main>
    </div>
  );
}

type WordsStatus = { ready: boolean; levels: [string, string][] };

/** Learning English: how often Mochi asks a word, and from which list. */
function LearningSection({ settings, save }: { settings: Settings; save: (change: Partial<Settings>) => void }) {
  const [status, setStatus] = useState<WordsStatus | null>(null);
  const [canSpeak, setCanSpeak] = useState(false);
  const [playing, setPlaying] = useState(false);
  /** Whether Ctrl+Alt+M is really ours (another app may have it). */
  const [shortcutOk, setShortcutOk] = useState(true);
  const speaker = useRef<Speaker | null>(null);
  speaker.current ??= new Speaker(setPlaying);
  useEffect(() => {
    // The shortcut is (un)registered a moment after the setting is saved.
    const t = setTimeout(() => invoke<boolean>("check_shortcut_ok").then(setShortcutOk).catch(() => {}), 400);
    return () => clearTimeout(t);
  }, [settings.check_shortcut]);
  useEffect(() => {
    invoke<WordsStatus>("words_status").then(setStatus);
    invoke<VoiceStatus>("voice_status").then((v) => setCanSpeak(v.speak));
    return () => speaker.current?.stop();
  }, []);
  /** Plays a sample word the way Learn English will read it. */
  const sample = (s: Settings) =>
    speaker.current
      ?.say("serendipity", { ...s, language: "en", pitch: 1, speed: 1, voice_en: s.word_voice >= 0 ? s.word_voice : s.voice_en })
      .catch(() => {});
  const pickVoice = (id: number) => {
    save({ word_voice: id });
    sample({ ...settings, word_voice: id });
  };
  const pops: { value: Settings["quiz_pops"]; label: string; hint: string }[] = [
    { value: "off", label: "Off", hint: "Only when you practise" },
    { value: "sometimes", label: "Now and then", hint: "About every hour and a half" },
    { value: "often", label: "Often", hint: "About every half hour" },
  ];
  return (
    <>
      <h2>Pop quizzes</h2>
      <div className="choices">
        {pops.map((p) => (
          <label key={p.value} className={settings.quiz_pops === p.value ? "choice on" : "choice"}>
            <input type="radio" name="quiz_pops" checked={settings.quiz_pops === p.value} onChange={() => save({ quiz_pops: p.value })} />
            <span className="choice-label">{p.label}</span>
            <span className="meta">{p.hint}</span>
          </label>
        ))}
      </div>
      <p className="hint">
        Mochi pops up with one word to answer, starting with the saved words that are due for review. Never during a focus
        session, and never while you're typing or away. "Not now" is always fine.
      </p>

      <h2>New words from</h2>
      <select className="level-select" value={settings.word_level} onChange={(e) => save({ word_level: e.target.value })}>
        <option value="">Everyday words</option>
        {status?.levels.map(([tag, name]) => (
          <option key={tag} value={tag}>
            {name}
          </option>
        ))}
      </select>
      <p className="hint">When nothing is due, quizzes pick a new word from this list.</p>

      <h2>Meanings</h2>
      <div className="choices">
        {(
          [
            { value: "both", label: "中文 + English", hint: "Chinese meanings, then English definitions" },
            { value: "zh", label: "中文", hint: "Chinese meanings, with English examples" },
            { value: "en", label: "English", hint: "English definitions only" },
          ] as const
        ).map((m) => (
          <label key={m.value} className={settings.meanings === m.value ? "choice on" : "choice"}>
            <input type="radio" name="meanings" checked={settings.meanings === m.value} onChange={() => save({ meanings: m.value })} />
            <span className="choice-label">{m.label}</span>
            <span className="meta">{m.hint}</span>
          </label>
        ))}
      </div>
      <p className="hint">How a word you look up in Learn English is explained. Words with no English definition always show their Chinese meaning.</p>

      <h2>Voice for words</h2>
      {canSpeak ? (
        <>
          <div className="voice-row">
            <select value={settings.word_voice} onChange={(e) => pickVoice(Number(e.target.value))}>
              <option value={-1}>Mochi's English voice</option>
              {EN_VOICES.map((v) => (
                <option key={v.id} value={v.id}>
                  {v.name}
                </option>
              ))}
            </select>
            <button className="play" onClick={() => (playing ? speaker.current?.stop() : sample(settings))}>
              {playing ? "Stop" : "Play"}
            </button>
          </div>
          <p className="hint">Words are read at a natural pitch and speed, whatever Mochi's own voice is set to.</p>
        </>
      ) : (
        <p className="hint">Reading words aloud needs the Voice part (Settings → Storage).</p>
      )}

      <h2>Help with selected text</h2>
      <label className={settings.check_shortcut ? "choice wide on" : "choice wide"}>
        <input type="checkbox" checked={settings.check_shortcut} onChange={(e) => save({ check_shortcut: e.target.checked })} />
        <span className="choice-label">Ctrl+Alt+M helps with the text I've selected</span>
      </label>
      {settings.check_shortcut && !shortcutOk && (
        <p className="hint warning">Another app is using Ctrl+Alt+M, so it won't reach Mochi. "Help with copied text" in Mochi's ⋯ menu still works.</p>
      )}
      <p className="hint">
        Select text in any app and press the shortcut. One word shows its dictionary card; English you're writing is checked;
        English you're reading is translated into Chinese, and Chinese into English. The bubble can switch between checking and
        translating. Mochi reads only that text, only when you press it, never password boxes, and uses its own AI on this computer.
      </p>

      {status && !status.ready && (
        <p className="hint">
          Quizzes need the dictionary.{" "}
          <button className="link-btn" onClick={() => invoke("open_learn", { word: null })}>
            Open Learn English
          </button>{" "}
          to download it.
        </p>
      )}
    </>
  );
}

const SENSITIVITY = ["", "strict", "careful", "normal", "eager", "very eager"];

/** "Hi Mochi": the opt-in wake word. */
function WakeSection({ settings, save, canListen }: { settings: Settings; save: (change: Partial<Settings>) => void; canListen: boolean }) {
  const [wake, setWake] = useState<WakeState | null>(null);
  /** The default mic, if it's a Bluetooth headset (checked when Settings opens). */
  const [bluetooth, setBluetooth] = useState<string | null>(null);
  const [progress, setProgress] = useState<number | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    invoke<WakeState>("wake_state").then((w) => {
      setWake(w);
      setBluetooth(w.bluetooth);
    });
    const offs = [
      listen<WakeState>("wake-state", (e) => setWake(e.payload)),
      listen<Progress>("setup-progress", (e) => {
        const p = e.payload;
        if (p.kind === "downloading" || p.kind === "preparing") setProgress(p.total ? p.done / p.total : 0);
        else {
          setProgress(null);
          if (p.kind === "failed") setProblem(p.message);
          invoke<WakeState>("wake_state").then((w) => {
            setWake(w);
            // Downloaded to turn it on: turn it on.
            if (p.kind === "finished" && w.ready) save({ wake_word: true });
          });
        }
      }),
    ];
    return () => offs.forEach((off) => off.then((f) => f()));
  }, []);

  function download() {
    setProblem(null);
    setProgress(0);
    invoke("setup_start", { parts: ["wake"] });
  }

  const status = !wake?.on
    ? null
    : wake.error
      ? wake.error
      : wake.paused
        ? "Paused from the hover bar."
        : wake.waiting_for.length > 0
          ? `Waiting while ${wake.waiting_for.join(", ")} ${wake.waiting_for.length === 1 ? "uses" : "use"} the microphone.`
          : wake.listening
          ? "Listening for “Hi Mochi”."
          : "Not listening right now (Mochi is talking or listening, or a fullscreen app is up).";

  return (
    <>
      <label className={settings.wake_word ? "choice wide on" : "choice wide"}>
        <input
          type="checkbox"
          checked={settings.wake_word}
          disabled={!canListen || !wake?.ready}
          onChange={(e) => save({ wake_word: e.target.checked })}
        />
        <span className="choice-label">Wake Mochi by saying “Hi Mochi”</span>
        <span className="meta">Keeps the microphone on</span>
      </label>
      {!canListen ? (
        <p className="hint">Needs the voice models: download Voice in “Set up Mochi” first.</p>
      ) : (
        wake &&
        !wake.ready && (
          <div className="voice-row">
            <span className="meta">The “Hi Mochi” listener is a small extra download (33 MB).</span>
            <button onClick={download} disabled={progress !== null}>
              {progress !== null ? `Downloading… ${Math.round(progress * 100)}%` : "Download"}
            </button>
          </div>
        )
      )}
      {problem && <p className="error">{problem}</p>}
      {bluetooth && (
        <p className="warning">
          Your microphone is a Bluetooth headset ({bluetooth}). While “Hi Mochi” listens, Windows switches the headset
          to hands-free mode, and music, videos and games sound like a phone call. Use your computer's own or a wired
          mic as the default for best sound, or keep this off.
        </p>
      )}
      {settings.wake_word && (
        <label className="slider">
          <span>Sensitivity</span>
          <input
            type="range"
            min={1}
            max={5}
            step={1}
            value={settings.wake_sensitivity}
            onChange={(e) => save({ wake_sensitivity: Number(e.target.value) })}
          />
          <span className="meta">{SENSITIVITY[settings.wake_sensitivity]}</span>
        </label>
      )}
      {status && <p className="hint">{status}</p>}
      <p className="hint">
        Say “Hi Mochi”, “Hey Mochi” or “你好 Mochi” and the chat opens, listening. A tiny model on your computer
        listens for that phrase only: nothing is recorded, saved or sent anywhere. Windows shows its microphone icon
        while it's on. It steps aside while another app uses the microphone (a call, a recording, voice typing), while
        Mochi talks, while a fullscreen app or game is up, and whenever you pause it from the hover bar. If Mochi misses you, raise the sensitivity; if it wakes by mistake, lower it.
      </p>
    </>
  );
}

/** Starting with Windows, and the AI files download. */
function StartupSection({ settings, save }: { settings: Settings; save: (change: Partial<Settings>) => void }) {
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [update, setUpdate] = useState<UpdateStatus | null>(null);
  const [checking, setChecking] = useState(false);
  useEffect(() => {
    invoke<boolean | null>("autostart_get").then(setAutostart);
    invoke<UpdateStatus>("update_status").then(setUpdate);
    const off = listen<UpdateStatus>("update-changed", (e) => setUpdate(e.payload));
    return () => {
      off.then((f) => f());
    };
  }, []);

  async function checkNow() {
    setChecking(true);
    try {
      setUpdate(await invoke<UpdateStatus>("update_check"));
    } finally {
      setChecking(false);
    }
  }

  const checked = update?.checked_at
    ? new Date(update.checked_at * 1000).toLocaleString([], { dateStyle: "medium", timeStyle: "short" })
    : null;

  async function toggle(on: boolean) {
    try {
      setAutostart(await invoke<boolean>("autostart_set", { on }));
    } catch {
      setAutostart(null);
    }
  }

  return (
    <>
      <label className={autostart ? "choice wide on" : "choice wide"}>
        <input type="checkbox" checked={!!autostart} disabled={autostart === null} onChange={(e) => toggle(e.target.checked)} />
        <span className="choice-label">Start Mochi when Windows starts</span>
        {autostart === null && <span className="meta">Only in the installed app</span>}
      </label>

      <h2>Updates</h2>
      <label className={settings.update_check ? "choice wide on" : "choice wide"}>
        <input type="checkbox" checked={settings.update_check} onChange={(e) => save({ update_check: e.target.checked })} />
        <span className="choice-label">Tell me when a new Mochi is out</span>
      </label>
      <p className="hint">
        Once a day Mochi asks GitHub for one small file to see whether there's a newer version. Nothing about you is sent,
        and nothing installs until you press Update.
      </p>
      {update && (
        <div className="update-now">
          <div>
            This is Mochi {update.current}.
            {update.available
              ? ` Mochi ${update.available} is ready to install.`
              : checked && !update.error
                ? " It's the newest version."
                : ""}
          </div>
          {checked && <div className="meta">Last checked {checked}</div>}
          {update.error && <div className="error">{update.error}</div>}
          <div className="row">
            {update.available && (
              <button className="primary" disabled={update.installing} onClick={() => invoke("update_install")}>
                {update.installing ? "Updating…" : `Update to ${update.available}`}
              </button>
            )}
            <button disabled={checking || update.installing} onClick={checkNow}>
              {checking ? "Checking…" : "Check now"}
            </button>
          </div>
          {update.available && (
            <p className="hint">
              Mochi closes for a moment while the update installs, then opens again. Your save and AI files stay.
            </p>
          )}
        </div>
      )}
    </>
  );
}

type Part = "chat" | "voice" | "dict";
type PartInfo = {
  part: Part;
  installed: boolean;
  bytes: number;
  download_bytes: number;
  keep_reason: string | null;
  /** A newer model can be downloaded (Chat). */
  upgrade_bytes: number | null;
};
type StorageStatus = { parts: PartInfo[]; data_bytes: number; folder: string };

const PARTS: Record<Part, { name: string; what: string }> = {
  chat: { name: "Chat", what: "chatting and looking at the screen" },
  voice: { name: "Voice", what: "talking out loud and Mochi's voice" },
  dict: { name: "Dictionary", what: "looking up words and quizzes (your saved words stay)" },
};

type AiKind = "sentence" | "chunk" | "drill";
type AiItem = { kind: AiKind; id: number; label: string; text: string; zh: string; created_at: number };
type AiWritten = { sentences: number; chunks: number; drills: number; items: AiItem[] };
const AI_GROUPS: { kind: AiKind; title: string }[] = [
  { kind: "sentence", title: "Sentences for spelling and dictation" },
  { kind: "chunk", title: "Word chunks" },
  { kind: "drill", title: "Speaking drills" },
];

function plural(n: number, one: string, many = `${one}s`) {
  return `${n} ${n === 1 ? one : many}`;
}

function formatBytes(n: number) {
  if (n >= 1e9) return `${(n / 1e9).toFixed(1)} GB`;
  if (n >= 1e6) return `${Math.round(n / 1e6)} MB`;
  return `${Math.max(1, Math.round(n / 1e3))} KB`;
}

/** How much room Mochi takes, removing an AI part, and backing Mochi up. */
function StorageSection() {
  const [status, setStatus] = useState<StorageStatus | null>(null);
  const [confirm, setConfirm] = useState<Part | "restore" | "ai" | null>(null);
  const [ai, setAi] = useState<AiWritten | null>(null);
  const [showAi, setShowAi] = useState(false);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<StorageStatus>("storage_status").then(setStatus);
    invoke<AiWritten>("words_ai_list").then(setAi);
    // After a download finishes in the setup window.
    const off = listen<{ kind: string }>("setup-progress", (e) => {
      if (e.payload.kind === "finished") invoke<StorageStatus>("storage_status").then(setStatus);
    });
    // The old model removed, once the new one has started.
    const offModels = listen("models-changed", () => invoke<StorageStatus>("storage_status").then(setStatus));
    return () => {
      off.then((f) => f());
      offModels.then((f) => f());
    };
  }, []);

  async function act<T>(cmd: string, args?: Record<string, unknown>): Promise<T | undefined> {
    setError(null);
    setNote(null);
    setBusy(true);
    try {
      return await invoke<T>(cmd, args);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
      setConfirm(null);
    }
  }

  async function remove(part: Part) {
    const next = await act<StorageStatus>("storage_remove", { part });
    if (next) {
      setStatus(next);
      setNote(`${PARTS[part].name} removed. You can download it again anytime.`);
    }
  }

  async function removeAi(item: AiItem) {
    const next = await act<AiWritten>("words_ai_remove", { kind: item.kind, id: item.id });
    if (next) setAi(next);
  }

  async function clearAi() {
    const next = await act<AiWritten>("words_ai_clear");
    if (next) {
      setAi(next);
      setShowAi(false);
      setNote("AI-written practice cleared. Mochi writes new ones when they're needed.");
    }
  }

  const aiTotal = ai ? ai.sentences + ai.chunks + ai.drills : 0;

  async function backup() {
    const path = await act<string | null>("storage_backup");
    if (path) setNote(`Backed up to ${path}`);
  }

  if (!status) return null;
  return (
    <>
      <AiFolderRow onMoved={() => invoke<StorageStatus>("storage_status").then(setStatus)} />
      <ul className="storage">
        {status.parts.map((p) => (
          <li key={p.part}>
            <div className="storage-text">
              <span className="choice-label">{PARTS[p.part].name}</span>
              <span className="meta">
                {p.installed ? `${formatBytes(p.bytes)} · for ${PARTS[p.part].what}` : `Not downloaded (${formatBytes(p.download_bytes)})`}
              </span>
              {p.installed && p.keep_reason && <span className="meta">{p.keep_reason}</span>}
              {p.upgrade_bytes !== null && (
                <span className="meta upgrade-note">
                  ✨ A smarter model is ready ({formatBytes(p.upgrade_bytes)}). The current one keeps working until it's in, then
                  it's removed.
                </span>
              )}
            </div>
            {confirm === p.part ? (
              <span className="storage-confirm">
                <span className="ask">Remove {formatBytes(p.bytes)}?</span>
                <button className="danger" disabled={busy} onClick={() => remove(p.part)}>
                  Remove
                </button>
                <button onClick={() => setConfirm(null)}>Cancel</button>
              </span>
            ) : p.installed ? (
              <span className="storage-buttons">
                {p.upgrade_bytes !== null && (
                  <button className="primary" disabled={busy} onClick={() => invoke("chat_upgrade")}>
                    Upgrade
                  </button>
                )}
                {!p.keep_reason && (
                  <button disabled={busy} onClick={() => setConfirm(p.part)}>
                    Remove
                  </button>
                )}
              </span>
            ) : (
              <button
                title={`Not on this computer. Opens ${p.part === "dict" ? "Learn English" : "Set up Mochi"} to download it.`}
                onClick={() => (p.part === "dict" ? invoke("open_learn", { word: null }) : invoke("open_setup"))}
              >
                Get it
              </button>
            )}
          </li>
        ))}
        <li>
          <div className="storage-text">
            <span className="choice-label">Mochi</span>
            <span className="meta">{formatBytes(status.data_bytes)} · chats, memories, reminders, journal, gear and garden</span>
          </div>
        </li>
        {ai && (
          <li>
            <div className="storage-text">
              <span className="choice-label">AI-written practice</span>
              <span className="meta">
                {aiTotal === 0
                  ? "None yet. Mochi's AI writes practice when the hand-written sets run short."
                  : [plural(ai.sentences, "sentence"), plural(ai.chunks, "word chunk"), plural(ai.drills, "speaking drill")].join(" · ")}
              </span>
            </div>
            {confirm === "ai" ? (
              <span className="storage-confirm">
                <span className="ask">Clear all {aiTotal}? Your words and progress stay.</span>
                <button className="danger" disabled={busy} onClick={clearAi}>
                  Clear
                </button>
                <button onClick={() => setConfirm(null)}>Cancel</button>
              </span>
            ) : (
              aiTotal > 0 && (
                <span className="storage-buttons">
                  <button onClick={() => setShowAi(!showAi)} aria-expanded={showAi}>
                    {showAi ? "Hide" : "See them"}
                  </button>
                  <button disabled={busy} onClick={() => setConfirm("ai")}>
                    Clear
                  </button>
                </span>
              )
            )}
            {showAi && aiTotal > 0 && confirm !== "ai" && (
              <div className="ai-list">
                {AI_GROUPS.map((g) => {
                  const items = ai.items.filter((i) => i.kind === g.kind);
                  if (items.length === 0) return null;
                  return (
                    <div key={g.kind} className="ai-group">
                      <h4>{g.title}</h4>
                      {items.map((i) => (
                        <div key={`${i.kind}-${i.id}`} className="ai-item">
                          <div className="ai-item-text">
                            <span>{i.text}</span>
                            <span className="meta">
                              {i.label}
                              {i.label && i.zh ? ` · ${i.zh}` : i.zh}
                            </span>
                          </div>
                          <button className="ai-remove" title="Remove this one" aria-label={`Remove: ${i.text}`} disabled={busy} onClick={() => removeAi(i)}>
                            ×
                          </button>
                        </div>
                      ))}
                    </div>
                  );
                })}
                {ai.items.length < aiTotal && <p className="meta">Showing the newest {ai.items.length}.</p>}
              </div>
            )}
          </li>
        )}
      </ul>

      <div className="storage-actions">
        <button onClick={() => act("storage_open_folder")}>Open folder</button>
        <button disabled={busy} onClick={backup}>
          Back up…
        </button>
        <button disabled={busy} onClick={() => setConfirm("restore")}>
          Restore…
        </button>
      </div>
      {confirm === "restore" && (
        <p className="storage-confirm wide">
          Restoring replaces Mochi's memories, journal, gear and garden with the backup, then restarts Mochi. (The current
          data is kept beside it as mochi.db.before-restore.){" "}
          <button className="danger" disabled={busy} onClick={() => act("storage_restore")}>
            Choose a backup…
          </button>
          <button onClick={() => setConfirm(null)}>Cancel</button>
        </p>
      )}
      {note && <p className="hint">{note}</p>}
      {error && <p className="error">{error}</p>}
      <p className="hint">
        A backup is one file with everything Mochi knows and has, for a new PC or a fresh install. The AI files aren't in
        it: those download again.
      </p>
    </>
  );
}

/** Opt-in weather: the only thing Mochi goes online for. */
function WeatherSection({ settings, save }: { settings: Settings; save: (change: Partial<Settings>) => void }) {
  const [query, setQuery] = useState(settings.place?.name.split(",")[0] ?? "");
  const [found, setFound] = useState<Place[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [status, setStatus] = useState<WeatherStatus | null>(null);

  useEffect(() => {
    invoke<WeatherStatus>("weather_status").then(setStatus);
    const off = listen<WeatherStatus>("weather-changed", (e) => setStatus(e.payload));
    return () => {
      off.then((f) => f());
    };
  }, []);

  async function search() {
    setError(null);
    setSearching(true);
    try {
      setFound(await invoke<Place[]>("weather_find_place", { name: query }));
    } catch (e) {
      setError(String(e));
    } finally {
      setSearching(false);
    }
  }

  function pick(place: Place) {
    setFound(null);
    setQuery(place.name.split(",")[0]);
    save({ place });
  }

  return (
    <>
      <label className={settings.weather ? "choice wide on" : "choice wide"}>
        <input type="checkbox" checked={settings.weather} onChange={(e) => save({ weather: e.target.checked })} />
        <span className="choice-label">Dress for the weather</span>
        <span className="meta">Uses the internet</span>
      </label>
      {settings.weather && (
        <>
          <form
            className="city-row"
            onSubmit={(e) => {
              e.preventDefault();
              search();
            }}
          >
            <input value={query} placeholder="e.g. Sudbury, Ontario" onChange={(e) => setQuery(e.target.value)} />
            <button type="submit" disabled={searching || !query.trim()}>
              {searching ? "…" : "Find"}
            </button>
          </form>
          {found &&
            (found.length === 0 ? (
              <p className="hint">No city found by that name.</p>
            ) : (
              <div className="choices">
                {found.map((p) => (
                  <button key={`${p.lat},${p.lon}`} className="choice place" onClick={() => pick(p)}>
                    {p.name}
                  </button>
                ))}
              </div>
            ))}
          {error && <p className="error">{error}</p>}
          {settings.place && !found ? (
            <div className="weather-now">
              <div className="place-name">{settings.place.name}</div>
              {status?.summary && <div className="meta">{status.summary}</div>}
              <div>Mochi is wearing {status?.outfit ? OUTFITS[status.outfit] : "nothing special"}.</div>
              {status?.error && <div className="error">{status.error}</div>}
            </div>
          ) : (
            !found && <p className="hint">Type your city (add the region or country if needed) and press Find.</p>
          )}
        </>
      )}
      <div className="preview-row">
        <span className="meta">Preview:</span>
        {PREVIEWS.map((p) => (
          <button key={p.outfit} onClick={() => invoke("weather_preview", { outfit: p.outfit })}>
            {p.label}
          </button>
        ))}
      </div>
      <p className="hint">
        When on, Mochi asks open-meteo.com for the forecast about once an hour, sending only your city's rough location.
        Nothing else goes online, and Mochi's AI never does.
      </p>
    </>
  );
}
