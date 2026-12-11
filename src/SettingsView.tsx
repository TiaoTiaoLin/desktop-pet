import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Outfit } from "./Pet";
import { Speaker, type VoiceStatus } from "./voice";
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
};
type Place = { name: string; lat: number; lon: number };
type WeatherStatus = { outfit: Outfit | null; summary: string | null; fetched_at: number | null; error: string | null };

const OUTFITS: Record<Outfit, string> = {
  rain: "☔ a rain hat",
  snow: "❄️ a snow hat and scarf",
  cold: "🧣 a beanie and scarf",
  hot: "😎 sunglasses",
  sunny: "nothing special (it's sunny ☀️)",
};
const PREVIEWS: { outfit: Outfit; label: string }[] = [
  { outfit: "rain", label: "☔ Rain" },
  { outfit: "snow", label: "❄️ Snow" },
  { outfit: "cold", label: "🧣 Cold" },
  { outfit: "hot", label: "😎 Hot" },
  { outfit: "sunny", label: "☀️ Sunny" },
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

/** The settings window: Mochi's language and voice. */
export default function SettingsView() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [voice, setVoice] = useState<VoiceStatus>({ listen: false, speak: false });
  const [playing, setPlaying] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const speaker = useRef<Speaker | null>(null);
  speaker.current ??= new Speaker(setPlaying);

  useEffect(() => {
    invoke<Settings>("settings_get").then(setSettings).catch((e) => setError(String(e)));
    invoke<VoiceStatus>("voice_status").then(setVoice);
    return () => speaker.current?.stop();
  }, []);

  if (!settings) return <main className="mem">{error ?? "Loading…"}</main>;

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
          ◀
        </button>
        <select value={current} onChange={(e) => pickVoice(lang, Number(e.target.value))}>
          {list.map((v) => (
            <option key={v.id} value={v.id}>
              {v.name}
            </option>
          ))}
        </select>
        <button onClick={() => step(1)} aria-label="Next voice">
          ▶
        </button>
        <button className="play" onClick={() => (playing ? speaker.current?.stop() : preview(lang, settings!))}>
          {playing ? "⏹" : "🔊 Play"}
        </button>
      </div>
    );
  }

  const languages: { value: Language; label: string; hint: string }[] = [
    { value: "auto", label: "Auto", hint: "Follow whichever language you use" },
    { value: "zh", label: "中文", hint: "只听中文，也只说中文" },
    { value: "en", label: "English", hint: "Listen for English only, and reply in English" },
  ];

  return (
    <main className="mem settings">
      <h1>Mochi settings</h1>
      {error && <p className="error">{error}</p>}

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
          <p className="hint">Mochi speaks out loud when you talk to it with 🎤. Press 🔊 Play to hear a change.</p>
        </>
      )}

      <WeatherSection settings={settings} save={save} />

      <h2>Adventures</h2>
      <label className={settings.adventure_mode ? "choice wide on" : "choice wide"}>
        <input type="checkbox" checked={settings.adventure_mode} onChange={(e) => save({ adventure_mode: e.target.checked })} />
        <span className="choice-label">Adventure mode</span>
        <span className="meta">uses more CPU</span>
      </label>
      <p className="hint">
        Richer adventures: instead of leaving a signpost, Mochi walks its trips right on your taskbar while the place
        goes by around it, with more to come. Off, Mochi still explores and finds just as much, out of sight.
      </p>

      <StartupSection />
    </main>
  );
}

/** Starting with Windows, and the AI files download. */
function StartupSection() {
  const [autostart, setAutostart] = useState<boolean | null>(null);
  useEffect(() => {
    invoke<boolean | null>("autostart_get").then(setAutostart);
  }, []);

  async function toggle(on: boolean) {
    try {
      setAutostart(await invoke<boolean>("autostart_set", { on }));
    } catch {
      setAutostart(null);
    }
  }

  return (
    <>
      <h2>Starting up</h2>
      <label className={autostart ? "choice wide on" : "choice wide"}>
        <input type="checkbox" checked={!!autostart} disabled={autostart === null} onChange={(e) => toggle(e.target.checked)} />
        <span className="choice-label">Start Mochi when Windows starts</span>
        {autostart === null && <span className="meta">only in the installed app</span>}
      </label>
      <p className="hint">
        <button className="link-btn" onClick={() => invoke("open_setup")}>
          AI files…
        </button>{" "}
        Download or check the chat and voice files.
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
      <h2>Weather</h2>
      <label className={settings.weather ? "choice wide on" : "choice wide"}>
        <input type="checkbox" checked={settings.weather} onChange={(e) => save({ weather: e.target.checked })} />
        <span className="choice-label">Dress for the weather</span>
        <span className="meta">uses the internet</span>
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
              <div>📍 {settings.place.name}</div>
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
