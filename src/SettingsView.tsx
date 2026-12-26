import { useEffect, useRef, useState, type ReactNode } from "react";
import { EarsIcon, Icon } from "./Icons";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Outfit } from "./Pet";
import { Speaker, type VoiceStatus } from "./voice";
import MochiPortrait, { type Pose } from "./MochiPortrait";
import { lowFpsAnimations } from "./lowFps";
import AiFolderRow from "./AiFolder";
import type { FlavourChoice } from "./cake/flavour";
import { Button, celebrate, Select, Slider, Tabs, Toast, ToggleRow } from "./cake/ui";
import { FILES_NAME, OS_NAME, usePlatform } from "./platform";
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
  garden_side: "left" | "right";
  garden_compact: boolean;
  hide_fullscreen: boolean;
  roam: boolean;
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
  /** How big Mochi is on the desktop, times its normal size (0.7 to 1.5). */
  size: number;
  /** The windows' colours: strawberry (light), chocolate (dark), or like the system. */
  flavour: FlavourChoice;
  /** How often Mochi runs about, plays and shows off. */
  playful: "calm" | "normal" | "lively";
  /** How long a focus session is. */
  focus_minutes: number;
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

const FLAVOURS: { value: FlavourChoice; label: string }[] = [
  { value: "auto", label: "Match system" },
  { value: "strawberry", label: "Strawberry" },
  { value: "chocolate", label: "Chocolate" },
];
const PLAYFUL: { value: Settings["playful"]; label: string; hint: string }[] = [
  { value: "calm", label: "Calm", hint: "Mostly sits, reads and naps." },
  { value: "normal", label: "Normal", hint: "A stroll and a little show now and then." },
  { value: "lively", label: "Lively", hint: "Zoomies, hide and seek, and plenty of showing off." },
];
const LANGUAGES: { value: Language; label: string; hint: string }[] = [
  { value: "auto", label: "Auto", hint: "Follows whichever language you use." },
  { value: "zh", label: "中文", hint: "只听中文，也只说中文。" },
  { value: "en", label: "English", hint: "Listens for English only, and replies in English." },
];
const GARDEN_SIDES: { value: Settings["garden_side"]; label: string }[] = [
  { value: "left", label: "Bottom-left" },
  { value: "right", label: "Bottom-right" },
];

type Section = "mochi" | "voice" | "weather" | "learning" | "system";
const SECTIONS: { id: Section; icon: ReactNode; label: string; title: string; pose: { pose?: Pose; away?: boolean } }[] = [
  { id: "mochi", icon: <EarsIcon perked />, label: "Mochi", title: "Mochi", pose: { away: true } },
  { id: "voice", icon: <Icon name="speaker" />, label: "Voice", title: "Voice", pose: { pose: "voice" } },
  { id: "weather", icon: <Icon name="cloud" />, label: "Weather", title: "Weather", pose: { pose: "weather" } },
  { id: "learning", icon: <Icon name="letters" />, label: "Learning", title: "Learning", pose: { pose: "study" } },
  { id: "system", icon: <Icon name="cog" />, label: "System", title: "System", pose: { pose: "box" } },
];

/** A named group of settings on one piece of fondant. */
function Group({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="group">
      {title && <h2>{title}</h2>}
      <div className="group-box">{children}</div>
    </section>
  );
}

/** A setting with a few choices: its name, the choices, and what the chosen one does. */
function Choice<T extends string>({ label, items, value, onChange, hint, sub }: { label: string; items: { value: T; label: string; hint?: string }[]; value: T; onChange: (v: T) => void; hint?: string; sub?: boolean }) {
  const note = items.find((i) => i.value === value)?.hint ?? hint;
  return (
    <div className={sub ? "choice-row sub" : "choice-row"}>
      <span className="pc-row-label">{label}</span>
      <Tabs label={label} seed={label} items={items} value={value} onChange={onChange} />
      {note && <span className="pc-note">{note}</span>}
    </div>
  );
}

/** The long explanation, folded away until you want it. */
function HowItWorks({ title = "How this works", children }: { title?: string; children: ReactNode }) {
  return (
    <details className="how">
      <summary>{title}</summary>
      <p>{children}</p>
    </details>
  );
}

/** The settings window: one section at a time, picked from the sidebar. */
export default function SettingsView() {
  const [section, setSection] = useState<Section>("mochi");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [voice, setVoice] = useState<VoiceStatus>({ listen: false, speak: false });
  const [playing, setPlaying] = useState(false);
  const platform = usePlatform();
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
    const name = lang === "zh" ? "中文" : "English";
    return (
      <div className="voice-row">
        <span className="pc-row-label">{name}</span>
        <Select
          label={`${name} voice`}
          seed={`voice-${lang}`}
          value={lang === "zh" ? settings!.voice_zh : settings!.voice_en}
          options={list.map((v) => ({ value: v.id, label: v.name }))}
          onChange={(id) => pickVoice(lang, id)}
        />
        <Button small seed={`play-${lang}`} onClick={() => (playing ? speaker.current?.stop() : preview(lang, settings!))}>
          {playing ? "Stop" : "Play"}
        </Button>
      </div>
    );
  }

  const current = SECTIONS.find((x) => x.id === section)!;
  return (
    <div className="settings-app">
      <nav className="side" aria-label="Settings sections">
        {SECTIONS.map((x) => (
          <button key={x.id} className={x.id === section ? "on" : ""} aria-current={x.id === section ? "page" : undefined} title={x.title} onClick={() => setSection(x.id)}>
            <span className="side-icon">{x.icon}</span>
            <span className="side-label">{x.label}</span>
          </button>
        ))}
      </nav>
      <main className="mem settings" key={section}>
        <header className="pane-head">
          <h1>{current.title}</h1>
          <MochiPortrait size={62} talking={playing} {...current.pose} />
        </header>
        {error && <p className="error">{error}</p>}

        {section === "mochi" && (
          <>
            <Group>
              {/* Mochi changes size once you let go: its windows change with it. */}
              <Slider label="Size" min={0.7} max={1.5} step={0.05} value={settings.size} format={(v) => (Math.abs(v - 1) < 0.01 ? "normal" : `${Math.round(v * 100)}%`)} onChange={(size) => setSettings({ ...settings, size })} onDone={(size) => save({ size })} />
              <Choice label="Energy" items={PLAYFUL} value={settings.playful} onChange={(playful) => save({ playful })} />
              <Choice label="Flavour" items={FLAVOURS} value={settings.flavour} onChange={(flavour) => save({ flavour })} />
            </Group>
            <Group title="On your desktop">
              <ToggleRow label="Garden" note="What Mochi plants grows along the bottom of the screen" on={settings.garden} onChange={(garden) => save({ garden })} />
              {settings.garden && (
                <>
                  <Choice
                    sub
                    label="Garden corner"
                    items={GARDEN_SIDES}
                    value={settings.garden_side}
                    onChange={(garden_side) => save({ garden_side })}
                    hint="Which bottom corner Mochi's cottage and plants sit in"
                  />
                  <ToggleRow
                    sub
                    label="Compact mode"
                    note="Up to 3 plants, hides the desktop cottage, visitors, and seasonal effects"
                    on={settings.garden_compact}
                    onChange={(garden_compact) => save({ garden_compact })}
                  />
                </>
              )}
              <ToggleRow
                sub
                label="Cottage"
                note={settings.garden_compact ? "Hidden on the desktop in compact mode (still in the journal)" : "Mochi's home at the garden's corner"}
                on={settings.garden && !settings.garden_compact && settings.cottage}
                disabled={!settings.garden || settings.garden_compact}
                onChange={(cottage) => save({ cottage })}
              />
              <ToggleRow label="Show trips" note="Walk along with Mochi instead of leaving a signpost. Uses a little more CPU" on={settings.adventure_mode} onChange={(adventure_mode) => save({ adventure_mode })} />
              {platform.fullscreen && (
                <ToggleRow label="Hide for games and videos" note="Mochi steps aside while something fills the screen" on={settings.hide_fullscreen} onChange={(hide_fullscreen) => save({ hide_fullscreen })} />
              )}
              <ToggleRow label="Visit other screens" note="Mochi strolls between your screens. Off, it stays on the one you put it on" on={settings.roam} onChange={(roam) => save({ roam })} />
              <ToggleRow label="Tips" note="Once a day at most, something you haven't tried yet" on={settings.tips} onChange={(tips) => save({ tips })} />
            </Group>
          </>
        )}

        {section === "voice" && (
          <>
            <Group>
              <Choice label="Language" items={LANGUAGES} value={settings.language} onChange={(language) => save({ language })} />
              {!voice.speak ? (
                <div className="need-row">
                  <span className="pc-note">Mochi's voice isn't downloaded yet.</span>
                  <Button small tone="cherry" seed="get-voice" onClick={() => invoke("open_setup")}>Get it</Button>
                </div>
              ) : (
                <>
                  {settings.language !== "en" && voicePicker("zh")}
                  {settings.language !== "zh" && voicePicker("en")}
                  <Slider label="Cuteness" min={1} max={1.6} step={0.05} value={settings.pitch} format={(v) => (v <= 1.02 ? "natural" : `+${Math.round((v - 1) * 100)}%`)} onChange={(pitch) => setSettings({ ...settings, pitch })} onDone={(pitch) => save({ pitch })} />
                  <Slider label="Speed" min={0.7} max={1.4} step={0.05} value={settings.speed} format={(v) => `${v.toFixed(2)}×`} onChange={(speed) => setSettings({ ...settings, speed })} onDone={(speed) => save({ speed })} />
                </>
              )}
            </Group>
            <WakeSection settings={settings} save={save} canListen={voice.listen} />
          </>
        )}

        {section === "weather" && <WeatherSection settings={settings} save={save} />}
        {section === "learning" && <LearningSection settings={settings} save={save} />}
        {section === "system" && (
          <>
            <StartupSection settings={settings} save={save} />
            <StorageSection />
          </>
        )}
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
  const { shortcut, selection } = usePlatform();
  return (
    <>
      {status && !status.ready && (
        <div className="need-row boxed">
          <span className="pc-note">Quizzes and look-ups need the dictionary.</span>
          <Button small tone="cherry" seed="get-dict" onClick={() => invoke("open_learn", { word: null })}>Get it</Button>
        </div>
      )}
      <Group title="Pop quizzes">
        <Choice
          label="Ask me a word"
          value={settings.quiz_pops}
          onChange={(quiz_pops) => save({ quiz_pops })}
          items={[
            { value: "off", label: "Never", hint: "Only when you practise." },
            { value: "sometimes", label: "Now and then", hint: "About every hour and a half, never while you type or focus." },
            { value: "often", label: "Often", hint: "About every half hour, never while you type or focus." },
          ]}
        />
        <div className="voice-row">
          <span className="pc-row-label">New words</span>
          <Select label="New words from" seed="level" value={settings.word_level} onChange={(word_level) => save({ word_level })} options={[{ value: "", label: "Everyday words" }, ...(status?.levels ?? []).map(([value, label]) => ({ value, label }))]} />
        </div>
      </Group>
      <Group title="Looking up a word">
        <Choice
          label="Meanings"
          value={settings.meanings}
          onChange={(meanings) => save({ meanings })}
          items={[
            { value: "both", label: "Both", hint: "Chinese meanings, then English definitions." },
            { value: "zh", label: "中文", hint: "Chinese meanings, with English examples." },
            { value: "en", label: "English", hint: "English definitions, and Chinese only when there are none." },
          ]}
        />
        {canSpeak && (
          <div className="voice-row">
            <span className="pc-row-label">Read by</span>
            <Select label="Voice for words" seed="wordvoice" value={settings.word_voice} onChange={pickVoice} options={[{ value: -1, label: "Mochi's English voice" }, ...EN_VOICES.map((v) => ({ value: v.id, label: v.name }))]} />
            <Button small seed="play-word" onClick={() => (playing ? speaker.current?.stop() : sample(settings))}>{playing ? "Stop" : "Play"}</Button>
          </div>
        )}
      </Group>
      {selection && (
        <Group title="Selected text">
          <ToggleRow label={`${shortcut} helps with selected text`} note="Checks English you wrote, translates what you read, explains one word" on={settings.check_shortcut} onChange={(check_shortcut) => save({ check_shortcut })} />
          {settings.check_shortcut && !shortcutOk && <p className="warning">Another app is using {shortcut}, so it won't reach Mochi. “Fix a text” in Mochi's menu still works.</p>}
          <HowItWorks title="What Mochi reads">
            Only the text you selected, only when you press the shortcut, and never password boxes. It's handled by Mochi's
            own AI on this computer.
          </HowItWorks>
        </Group>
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
        ? "Paused from Mochi's menu."
        : wake.waiting_for.length > 0
          ? `Waiting while ${wake.waiting_for.join(", ")} ${wake.waiting_for.length === 1 ? "uses" : "use"} the microphone.`
          : wake.listening
          ? "Listening for “Hi Mochi”."
          : "Not listening right now (Mochi is talking or listening, or a fullscreen app is up).";

  const { os } = usePlatform();
  return (
    <Group title="Hi Mochi">
      <ToggleRow label="Wake Mochi by saying “Hi Mochi”" note={status ?? "Keeps the microphone on, and listens for that phrase only"} on={settings.wake_word} disabled={!canListen || !wake?.ready} onChange={(wake_word) => save({ wake_word })} />
      {canListen && wake && !wake.ready && (
        <div className="need-row">
          <span className="pc-note">Needs a small extra download (33 MB).</span>
          <Button small tone="cherry" seed="get-wake" onClick={download} disabled={progress !== null}>
            {progress !== null ? `${Math.round(progress * 100)}%` : "Download"}
          </Button>
        </div>
      )}
      {problem && <p className="error">{problem}</p>}
      {bluetooth && (
        <p className="warning">
          Your microphone is a Bluetooth headset ({bluetooth}). While “Hi Mochi” listens, music and videos will sound like a
          phone call. Use a built-in or wired microphone instead, or keep this off.
        </p>
      )}
      {settings.wake_word && (
        <Slider label="Sensitivity" min={1} max={5} step={1} value={settings.wake_sensitivity} format={(v) => SENSITIVITY[v]} onChange={(wake_sensitivity) => save({ wake_sensitivity })} />
      )}
      <HowItWorks>
        Say “Hi Mochi”, “Hey Mochi” or “你好 Mochi” and the chat opens, listening. A tiny model on your computer does this:
        nothing is recorded, saved or sent. {OS_NAME[os].replace(/^y/, "Y")} shows its microphone light while it's on. It
        steps aside while another app uses the microphone, while Mochi talks and while a fullscreen app is up. If Mochi misses
        you, raise the sensitivity; if it wakes by mistake, lower it.
      </HowItWorks>
    </Group>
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

  const { os } = usePlatform();
  const news = !update
    ? ""
    : update.error
      ? update.error
      : update.available
        ? `Mochi ${update.available} is ready. It closes for a moment to install; your things stay.`
        : checked
          ? `Mochi ${update.current} is the newest. Checked ${checked}.`
          : `This is Mochi ${update.current}.`;
  return (
    <Group title="Starting and updating">
      <ToggleRow label="Start with the computer" note={autostart === null ? "Only in the installed app" : `Mochi is here when ${OS_NAME[os]} starts`} on={!!autostart} disabled={autostart === null} onChange={toggle} />
      <ToggleRow label="Tell me about new versions" note="Asks GitHub once a day. Nothing about you is sent" on={settings.update_check} onChange={(update_check) => save({ update_check })} />
      {update && (
        <div className="need-row">
          <span className={update.error ? "pc-note error" : "pc-note"}>{news}</span>
          {update.available ? (
            <Button small tone="cherry" seed="update" disabled={update.installing} onClick={() => invoke("update_install")}>{update.installing ? "Updating…" : "Update"}</Button>
          ) : (
            <Button small seed="check-update" disabled={checking || update.installing} onClick={checkNow}>{checking ? "Checking…" : "Check now"}</Button>
          )}
        </div>
      )}
    </Group>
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
  const { os } = usePlatform();
  useEffect(() => {
    if (!note) return;
    const t = setTimeout(() => setNote(null), 5000);
    return () => clearTimeout(t);
  }, [note]);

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
    <section className="group">
      <h2>Storage</h2>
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
                  A smarter model is ready ({formatBytes(p.upgrade_bytes)}). The current one keeps working until it's in, then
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
            <span className="meta">{formatBytes(status.data_bytes)} · chats, memories, to-dos, journal, gear and garden</span>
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
        <button onClick={() => act("storage_open_folder")}>Show in {FILES_NAME[os]}</button>
        <button disabled={busy} onClick={backup}>
          Back up…
        </button>
        <button disabled={busy} onClick={() => setConfirm("restore")}>
          Restore…
        </button>
      </div>
      {confirm === "restore" && (
        <p className="storage-confirm wide">
          Restoring replaces Mochi's memories, your to-do list, its journal, gear and garden with the backup, then restarts Mochi. (The current
          data is kept beside it as mochi.db.before-restore.){" "}
          <button className="danger" disabled={busy} onClick={() => act("storage_restore")}>
            Choose a backup…
          </button>
          <button onClick={() => setConfirm(null)}>Cancel</button>
        </p>
      )}
      <Toast text={note} />
      {error && <p className="error">{error}</p>}
      <p className="hint">A backup is one file with everything Mochi knows and has. The AI files download again on their own.</p>
    </section>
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

  const wearing = status?.outfit ? OUTFITS[status.outfit] : "nothing special";
  return (
    <>
      <Group>
        <ToggleRow label="Dress for the weather" note="Asks open-meteo.com about once an hour, sending only your city" on={settings.weather} onChange={(weather) => save({ weather })} />
        {settings.weather && (
          <form
            className="city-row"
            onSubmit={(e) => {
              e.preventDefault();
              search();
            }}
          >
            <input value={query} aria-label="Your city" placeholder="Your city, e.g. Sudbury, Ontario" onChange={(e) => setQuery(e.target.value)} />
            <Button type="submit" seed="find" disabled={searching || !query.trim()}>{searching ? "Finding…" : "Find"}</Button>
          </form>
        )}
        {settings.weather && found && (found.length === 0 ? <p className="hint">No city by that name. Try adding the region or country.</p> : (
          <div className="places">
            {found.map((p) => (
              <button key={`${p.lat},${p.lon}`} onClick={() => pick(p)}>{p.name}</button>
            ))}
          </div>
        ))}
        {error && <p className="error">{error}</p>}
        {settings.weather && settings.place && !found && (
          <p className="weather-now">
            <strong>{settings.place.name}</strong>
            {status?.summary && <span>{status.summary}</span>}
            <span className="pc-note">{status?.error ?? `Mochi is wearing ${wearing}.`}</span>
          </p>
        )}
      </Group>
      <Group title="Try an outfit">
        <div className="preview-row">
          {PREVIEWS.map((p) => (
            <Button key={p.outfit} small seed={p.outfit} onClick={(e) => { celebrate(e.currentTarget, 8); invoke("weather_preview", { outfit: p.outfit }); }}>
              {p.label}
            </Button>
          ))}
        </div>
      </Group>
    </>
  );
}
