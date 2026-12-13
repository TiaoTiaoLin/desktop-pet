import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Icon, type IconName } from "./Icons";
import MochiPortrait from "./MochiPortrait";
import {
  Speaker,
  listenOnce,
  newId,
  stopListening,
  type VoiceStatus,
} from "./voice";
import type { Settings } from "./SettingsView";
import "./Memories.css";
import "./Learn.css";

type Sense = {
  pos: string;
  gloss: string;
  examples: string[];
  synonyms: string[];
};
type Entry = {
  word: string;
  phonetic: string;
  ipa: [string, string][];
  zh: string[];
  en: string[];
  tags: string[];
  collins: number;
  oxford: boolean;
  forms: { label: string; word: string }[];
  base: string | null;
  senses: Sense[];
  antonyms: string[];
};
type Saved = {
  word: string;
  added_at: number;
  source: string;
  due_at: number;
  reps: number;
  lapses: number;
  interval_days: number;
  learned: boolean;
};
type ChunkView = { chunk: string; zh: string; sentence: string };
type WordView = { entry: Entry; saved: Saved | null; chunks: ChunkView[] };
type BookRow = Saved & { zh: string };
type Suggestion = { word: string; zh: string };
type Kind =
  | "meaning"
  | "word"
  | "definition"
  | "synonym"
  | "blank"
  | "chunk"
  | "spell"
  | "listen"
  | "expand"
  | "polish";
/** A Write & Polish task: a short email or text message to write. */
type PolishTask = {
  form: "email" | "text";
  scene: string;
  task: string;
  words: string[];
};
type Mistake = { wrong: string; right: string; why: string };
type Feedback = { mistakes: Mistake[]; rewrite: string };
/** A speaking drill: a short sentence, then two longer versions of it. */
type Drill = {
  scene: string;
  core: string;
  detail: string;
  middle: string;
  connector: string;
  hint: string;
  full: string;
  zh: string;
};
type Question = {
  word: string;
  kind: Kind;
  prompt: string;
  detail: string | null;
  options: string[];
  answer: number;
  explain: string;
  /** Typed kinds and chunks: what to type, what's read aloud, a hint, the Chinese, and where it happens. */
  answer_text?: string;
  audio?: string;
  hint?: string;
  translation?: string;
  scene?: string;
  /** Sentence expansion: the drill's steps. */
  expand?: Drill;
  /** Write & Polish: the writing task. */
  polish?: PolishTask;
  /** Asked again at the end of the round, after a miss. */
  retry?: boolean;
};
type WordsStatus = {
  ready: boolean;
  busy: boolean;
  download_bytes: number;
  writer: boolean;
  voice: boolean;
  saved: number;
  due: number;
  levels: [string, string][];
};
type Progress =
  | {
      kind: "downloading" | "preparing";
      file: string;
      done: number;
      total: number;
    }
  | { kind: "finished" }
  | { kind: "cancelled" }
  | { kind: "failed"; message: string };

type Tab = "lookup" | "words" | "practice";
const TABS: { id: Tab; icon: IconName; label: string }[] = [
  { id: "lookup", icon: "search", label: "Look up" },
  { id: "words", icon: "bookmark", label: "My words" },
  { id: "practice", icon: "pencil", label: "Practice" },
];

const RECENT_KEY = "learn-recent";

/**
 * Learn English: look words up in the offline dictionary, keep the ones you
 * want in your word book, and practise them. Each tab is its own little
 * section, so more ways to learn can join later.
 */
export default function LearnView() {
  const params = new URLSearchParams(window.location.search);
  const [tab, setTab] = useState<Tab>("lookup");
  const [status, setStatus] = useState<WordsStatus | null>(null);
  const [wanted, setWanted] = useState<string | null>(params.get("word"));
  /** Looked a word up in the middle of practice: the round waits behind the Look up tab. */
  const [fromPractice, setFromPractice] = useState(false);
  const body = useRef<HTMLElement>(null);
  const practiceScroll = useRef(0);
  // A ref, as the event listeners set up once keep the first go().
  const shown = useRef(tab);
  shown.current = tab;
  const go = (next: Tab) => {
    if (shown.current === "practice" && next !== "practice")
      practiceScroll.current = body.current?.scrollTop ?? 0;
    setTab(next);
    setFromPractice(false);
  };
  // Back to the round where it was left, not the top of the page.
  useLayoutEffect(() => {
    if (tab === "practice" && body.current)
      body.current.scrollTop = practiceScroll.current;
  }, [tab]);

  // Download progress lives here, not in the download panel, so it survives
  // switching tabs while the dictionary downloads.
  const [progress, setProgress] = useState<Progress | null>(null);
  /** Pressed Download, and no word back from the download yet. */
  const [starting, setStarting] = useState(false);

  const refresh = () => invoke<WordsStatus>("words_status").then(setStatus);
  useEffect(() => {
    refresh();
    invoke<Progress | null>("setup_progress").then(
      (p) => p && setProgress((now) => now ?? p),
    );
    const offs = [
      listen("words-changed", refresh),
      listen<Progress>("setup-progress", (e) => {
        setStarting(false);
        setProgress(e.payload);
        if (e.payload.kind !== "downloading" && e.payload.kind !== "preparing")
          refresh();
      }),
      listen<string>("learn-word", (e) => {
        go("lookup");
        setWanted(e.payload);
      }),
    ];
    return () => offs.forEach((off) => off.then((f) => f()));
  }, []);

  const lookUp = (word: string) => {
    go("lookup");
    setWanted(word);
  };
  const lookUpFromPractice = (word: string) => {
    lookUp(word);
    setFromPractice(true);
  };

  return (
    <div className="learn">
      <header className="learn-head">
        <MochiPortrait size={44} pose="study" />
        <div className="learn-title">
          <h1>Learn English</h1>
          <span className="meta">
            {status
              ? `${status.saved} saved word${status.saved === 1 ? "" : "s"}`
              : ""}
            {status && status.due > 0 ? ` · ${status.due} to review` : ""}
          </span>
        </div>
      </header>
      <nav className="learn-tabs" role="tablist">
        {TABS.map((t) => (
          <button
            key={t.id}
            role="tab"
            aria-selected={t.id === tab}
            className={t.id === tab ? "on" : ""}
            onClick={() => go(t.id)}
          >
            <Icon name={t.icon} /> {t.label}
            {t.id === "practice" && status && status.due > 0 && (
              <span className="badge">{status.due}</span>
            )}
          </button>
        ))}
      </nav>
      <main className="mem learn-body" ref={body}>
        {status && !status.ready && tab !== "words" ? (
          <DictDownload
            status={status}
            progress={progress}
            starting={starting}
            onStart={() => {
              setStarting(true);
              setProgress(null);
              invoke("setup_start", { parts: ["dict"] }).catch((e) => {
                setStarting(false);
                setProgress({ kind: "failed", message: String(e) });
              });
            }}
          />
        ) : (
          <>
            {tab === "lookup" && fromPractice && (
              <button
                className="back-to-practice"
                onClick={() => go("practice")}
              >
                ← Back to practice
              </button>
            )}
            {tab === "lookup" && (
              <LookUp wanted={wanted} onLooked={() => setWanted(null)} />
            )}
            {tab === "words" && (
              <MyWords onOpen={lookUp} onPractice={() => go("practice")} />
            )}
            {/* Kept mounted while hidden, so a round survives a trip to Look up or My words. */}
            {status && (
              <div hidden={tab !== "practice"}>
                <Practice status={status} onOpen={lookUpFromPractice} />
              </div>
            )}
          </>
        )}
      </main>
    </div>
  );
}

const mb = (bytes: number) => `${Math.round(bytes / 1e6)} MB`;

/** The dictionary isn't installed yet: offer to fetch it, and show how it's going. */
function DictDownload({
  status,
  progress,
  starting,
  onStart,
}: {
  status: WordsStatus;
  progress: Progress | null;
  starting: boolean;
  onStart: () => void;
}) {
  const active =
    progress?.kind === "downloading" || progress?.kind === "preparing";
  const running = starting || active || (status.busy && progress === null);
  let line = "Starting the download…";
  let pct = 0;
  if (progress && active) {
    pct = progress.total ? (progress.done / progress.total) * 100 : 0;
    line =
      progress.kind === "preparing"
        ? `Building ${progress.file}…`
        : progress.done === 0
          ? `Connecting to github.com for ${progress.file}…`
          : `Downloading ${progress.file} · ${mb(progress.done)} of ${mb(progress.total)}`;
  } else if (status.busy && !starting) {
    line =
      "Another download is running. The dictionary follows once it's done.";
  }
  return (
    <div className="learn-empty">
      <h2>Mochi's dictionary</h2>
      <p>
        Looking words up and quizzes use an offline English–Chinese dictionary,
        so nothing you look up leaves this computer. It's a one-time download of{" "}
        {mb(status.download_bytes)}: ECDICT and Open English WordNet.
      </p>
      {running ? (
        <>
          <div className="setup-progress" role="status" aria-live="polite">
            <div
              className={
                pct === 0 && progress?.kind !== "preparing"
                  ? "bar-track waiting"
                  : "bar-track"
              }
            >
              <div
                className="bar-fill"
                style={{
                  width: `${progress?.kind === "preparing" ? 100 : pct}%`,
                }}
              />
            </div>
            <div className="meta">{line}</div>
          </div>
          <button onClick={() => invoke("setup_cancel")}>Pause</button>
          <p className="hint">
            You can close this window: the download carries on, and the
            dictionary is ready next time you open it.
          </p>
        </>
      ) : (
        <>
          {progress?.kind === "failed" && (
            <p className="error">{progress.message}</p>
          )}
          {progress?.kind === "cancelled" && (
            <p className="meta">Paused. Resume carries on where it stopped.</p>
          )}
          <button className="primary" onClick={onStart}>
            {progress?.kind === "failed" || progress?.kind === "cancelled"
              ? "Resume"
              : "Download the dictionary"}{" "}
            ({mb(status.download_bytes)})
          </button>
        </>
      )}
    </div>
  );
}

/** Reads English words aloud in the voice picked in Settings → Learning, if voice is installed. */
function useSpeaker() {
  const [canSpeak, setCanSpeak] = useState(false);
  const speaker = useRef<Speaker | null>(null);
  speaker.current ??= new Speaker(() => {});
  useEffect(() => {
    invoke<VoiceStatus>("voice_status").then((v) => setCanSpeak(v.speak));
    return () => speaker.current?.stop();
  }, []);
  const say = async (text: string, slow = false) => {
    // Read the settings each time, so a voice just picked in Settings applies at once.
    const s = await invoke<Settings>("settings_get");
    const voice = s.word_voice >= 0 ? s.word_voice : s.voice_en;
    // A natural pitch and normal speed (or a little slower), whatever Mochi's own voice is set to.
    speaker.current
      ?.say(text, {
        ...s,
        language: "en",
        pitch: 1,
        speed: slow ? 0.75 : 1,
        voice_en: voice,
      })
      .catch(() => {});
  };
  return canSpeak ? say : null;
}

function recent(): string[] {
  try {
    return JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");
  } catch {
    return [];
  }
}

function LookUp({
  wanted,
  onLooked,
}: {
  wanted: string | null;
  onLooked: () => void;
}) {
  const [query, setQuery] = useState("");
  const [suggestions, setSuggestions] = useState<Suggestion[]>([]);
  const [highlight, setHighlight] = useState(-1);
  const [view, setView] = useState<WordView | null>(null);
  const [missing, setMissing] = useState<string | null>(null);
  const [history, setHistory] = useState<string[]>(recent);
  const [meanings, setMeanings] = useState<Settings["meanings"]>("both");
  const say = useSpeaker();

  useEffect(() => {
    invoke<Settings>("settings_get").then((s) => setMeanings(s.meanings));
    const off = listen<Settings>("settings-changed", (e) =>
      setMeanings(e.payload.meanings),
    );
    return () => {
      off.then((f) => f());
    };
  }, []);
  const input = useRef<HTMLInputElement>(null);
  /** Text put in the box by opening a word (not typed), which needs no suggestions. */
  const filled = useRef<string | null>(null);

  async function open(word: string) {
    const w = word.trim();
    if (!w) return;
    filled.current = w;
    setQuery(w);
    setSuggestions([]);
    setHighlight(-1);
    const found = await invoke<WordView | null>("words_lookup", { word: w });
    setView(found);
    setMissing(found ? null : w);
    if (found) {
      const next = [
        found.entry.word,
        ...recent().filter(
          (x) => x.toLowerCase() !== found.entry.word.toLowerCase(),
        ),
      ].slice(0, 12);
      localStorage.setItem(RECENT_KEY, JSON.stringify(next));
      setHistory(next);
    }
    document.querySelector(".learn-body")?.scrollTo({ top: 0 });
  }

  useEffect(() => {
    if (wanted) {
      open(wanted);
      onLooked();
    } else input.current?.focus();
  }, [wanted]);

  // Saved or removed elsewhere (a quiz, the word list): refresh the card.
  const shown = useRef<string | null>(null);
  shown.current = view?.entry.word ?? null;
  useEffect(() => {
    const off = listen("words-changed", () => {
      if (shown.current)
        invoke<WordView | null>("words_lookup", { word: shown.current }).then(
          (f) => f && setView(f),
        );
    });
    return () => {
      off.then((f) => f());
    };
  }, []);

  useEffect(() => {
    const q = query.trim();
    if (!q || q === filled.current) {
      setSuggestions([]);
      return;
    }
    const timer = setTimeout(
      () =>
        invoke<Suggestion[]>("words_suggest", { prefix: q }).then(
          setSuggestions,
        ),
      120,
    );
    return () => clearTimeout(timer);
  }, [query]);

  function onKey(e: KeyboardEvent<HTMLInputElement>) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setHighlight((h) => Math.min(h + 1, suggestions.length - 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setHighlight((h) => Math.max(h - 1, -1));
    } else if (e.key === "Enter") {
      open(highlight >= 0 ? suggestions[highlight].word : query);
    } else if (e.key === "Escape") {
      setSuggestions([]);
    }
  }

  return (
    <>
      <div className="search">
        <Icon name="search" />
        <input
          ref={input}
          value={query}
          placeholder="Type an English word…"
          spellCheck={false}
          onChange={(e) => {
            filled.current = null;
            setQuery(e.target.value);
            setHighlight(-1);
          }}
          onKeyDown={onKey}
          onBlur={() => setSuggestions([])}
        />
        {suggestions.length > 0 && (
          <ul className="suggestions" role="listbox">
            {suggestions.map((s, i) => (
              <li
                key={s.word}
                role="option"
                aria-selected={i === highlight}
                className={i === highlight ? "on" : ""}
                onPointerDown={(e) => {
                  e.preventDefault();
                  open(s.word);
                }}
              >
                <b>{s.word}</b>
                <span className="meta">{s.zh}</span>
              </li>
            ))}
          </ul>
        )}
      </div>

      {missing && (
        <p className="hint">
          Mochi couldn't find “{missing}”. Check the spelling, or try its base
          form.
        </p>
      )}
      {view ? (
        <EntryCard view={view} meanings={meanings} say={say} onOpen={open} />
      ) : (
        !missing &&
        history.length > 0 && (
          <>
            <h2>Recently looked up</h2>
            <div className="chips">
              {history.map((w) => (
                <button key={w} className="chip" onClick={() => open(w)}>
                  {w}
                </button>
              ))}
            </div>
          </>
        )
      )}
    </>
  );
}

function EntryCard({
  view,
  meanings,
  say,
  onOpen,
}: {
  view: WordView;
  meanings: Settings["meanings"];
  say: ((text: string, slow?: boolean) => void) | null;
  onOpen: (word: string) => void;
}) {
  const { entry: e, saved } = view;
  const english = e.senses.length > 0 || e.en.length > 0;
  // A word with no English definition still shows its Chinese, whatever the setting.
  const showZh = e.zh.length > 0 && (meanings !== "en" || !english);
  const showGloss = meanings !== "zh" || e.zh.length === 0;
  // Chinese only: keep each sense's examples and synonyms, without its definition.
  const senses = showGloss
    ? e.senses
    : e.senses.filter((s) => s.examples.length > 0 || s.synonyms.length > 0);
  const ipa =
    e.ipa.find(([v]) => v === "US") ??
    e.ipa.find(([v]) => v === "GB") ??
    e.ipa[0];
  const toggle = () =>
    invoke(saved ? "words_remove" : "words_save", { word: e.word });
  // Senses come grouped by part of speech; show each heading once.
  let lastPos = "";
  return (
    <article className="entry">
      <div className="entry-head">
        <div>
          <h2 className="entry-word">{e.word}</h2>
          <div className="entry-sound">
            {e.phonetic && <span>/{e.phonetic}/</span>}
            {ipa && (
              <span className="meta">
                {ipa[0] && `${ipa[0]} `}/{ipa[1]}/
              </span>
            )}
            {say && (
              <button
                className="icon-btn"
                title="Say it"
                aria-label="Say it"
                onClick={() => say(e.word)}
              >
                <Icon name="speaker" />
              </button>
            )}
            <YouGlish word={e.word} />
          </div>
        </div>
        <button className={saved ? "save on" : "save"} onClick={toggle}>
          <Icon name="bookmark" /> {saved ? "Saved" : "Save"}
        </button>
      </div>

      {(e.tags.length > 0 || e.collins > 0 || e.oxford) && (
        <div className="tags">
          {e.collins > 0 && (
            <span className="tag stars">{"★".repeat(e.collins)}</span>
          )}
          {e.oxford && <span className="tag">Oxford 3000</span>}
          {e.tags.map((t) => (
            <span key={t} className="tag">
              {t}
            </span>
          ))}
        </div>
      )}

      {e.base && (
        <p className="base">
          A form of{" "}
          <button className="word-link" onClick={() => onOpen(e.base!)}>
            {e.base}
          </button>
        </p>
      )}

      {showZh && (
        <ul className="zh">
          {e.zh.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      )}

      {senses.length > 0 && (
        <section className={showZh ? "senses" : "senses first"}>
          {senses.map((s, i) => {
            const heading = s.pos !== lastPos ? s.pos : null;
            lastPos = s.pos;
            return (
              <div key={i} className="sense">
                {heading && <h3>{heading}</h3>}
                {showGloss && <p className="gloss">{s.gloss}</p>}
                {s.examples.map((x) => (
                  <p key={x} className="example">
                    {x}
                  </p>
                ))}
                {s.synonyms.length > 0 && (
                  <div className="chips small">
                    <span className="meta">same as</span>
                    {s.synonyms.map((w) => (
                      <button
                        key={w}
                        className="chip"
                        onClick={() => onOpen(w)}
                      >
                        {w}
                      </button>
                    ))}
                  </div>
                )}
              </div>
            );
          })}
        </section>
      )}
      {showGloss && e.en.length > 0 && (
        <ul className="en">
          {e.en.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      )}

      {e.antonyms.length > 0 && (
        <div className="chips small">
          <span className="meta">opposite</span>
          {e.antonyms.map((w) => (
            <button key={w} className="chip" onClick={() => onOpen(w)}>
              {w}
            </button>
          ))}
        </div>
      )}

      {e.forms.length > 0 && (
        <p className="forms">
          {e.forms.map((f, i) => (
            <span key={f.label + f.word}>
              {i > 0 && " · "}
              <span className="meta">{f.label}</span> {f.word}
            </span>
          ))}
        </p>
      )}

      {view.chunks.length > 0 && (
        <section className="chunks">
          <h3>Chunks</h3>
          {view.chunks.map((c) => (
            <div key={c.chunk} className="chunk">
              <p>
                <strong>{c.chunk}</strong>
                {c.zh && <span className="meta"> · {c.zh}</span>}
              </p>
              {c.sentence && <p className="example">{c.sentence}</p>}
            </div>
          ))}
        </section>
      )}
    </article>
  );
}

/** When a saved word comes up next, in words. */
function due(s: Saved): string {
  if (s.learned) return "learned";
  const secs = s.due_at - Date.now() / 1000;
  if (s.reps === 0 && s.lapses === 0) return "new";
  if (secs <= 0) return "to review";
  const days = Math.round(secs / 86400);
  if (days < 1) return "later today";
  return days === 1 ? "tomorrow" : `in ${days} days`;
}

function MyWords({
  onOpen,
  onPractice,
}: {
  onOpen: (word: string) => void;
  onPractice: () => void;
}) {
  const [rows, setRows] = useState<BookRow[] | null>(null);
  const load = () => invoke<BookRow[]>("words_book").then(setRows);
  useEffect(() => {
    load();
    const off = listen("words-changed", load);
    return () => {
      off.then((f) => f());
    };
  }, []);
  if (!rows) return <p className="meta">Loading…</p>;
  if (rows.length === 0)
    return (
      <div className="learn-empty">
        <h2>No saved words yet</h2>
        <p>
          Press <b>Save</b> on a word you look up, or tell Mochi in chat: “save
          the word serendipity”. Saved words come back in your reviews, a little
          further apart each time you get them right.
        </p>
      </div>
    );
  const toReview = rows.filter((r) => r.due_at <= Date.now() / 1000).length;
  return (
    <>
      <div className="words-head">
        <span className="meta">
          {rows.length} word{rows.length === 1 ? "" : "s"} ·{" "}
          {rows.filter((r) => r.learned).length} learned
        </span>
        {toReview > 0 && (
          <button className="primary" onClick={onPractice}>
            Review {toReview} now
          </button>
        )}
      </div>
      <ul className="words">
        {rows.map((r) => (
          <li key={r.word}>
            <button className="word-link" onClick={() => onOpen(r.word)}>
              {r.word}
            </button>
            <span className="text meta">{r.zh}</span>
            <span className={`when ${due(r).replace(" ", "-")}`}>{due(r)}</span>
            <YouGlish word={r.word} />
            <button
              title="Remove from my words"
              aria-label={`Remove ${r.word}`}
              onClick={() => invoke("words_remove", { word: r.word })}
            >
              ×
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}

/** Real videos of Canadian speakers saying the word, in your browser. */
function YouGlish({ word }: { word: string }) {
  return (
    <button
      className="youglish"
      title="Hear it in real videos of Canadian English speakers on YouGlish. Opens your web browser."
      aria-label={`Hear “${word}” on YouGlish, in your web browser`}
      onClick={() => invoke("words_youglish", { word }).catch(() => {})}
    >
      YouGlish ↗
    </button>
  );
}

const KIND_LABELS: Record<Kind, string> = {
  meaning: "English → 中文",
  word: "中文 → English",
  definition: "English definition → word",
  synonym: "Synonyms",
  blank: "Fill in the blank",
  chunk: "Word chunks",
  listen: "Dictation",
  spell: "Spelling",
  expand: "Sentence expansion",
  polish: "Write & Polish",
};

/** The question types for your words, by skill. */
const WORD_GROUPS: { title: string; kinds: Kind[] }[] = [
  { title: "Vocabulary", kinds: ["meaning", "word", "definition", "synonym"] },
  { title: "In a sentence", kinds: ["blank", "chunk"] },
  { title: "Listening & spelling", kinds: ["listen", "spell"] },
];
const ALL_KINDS = WORD_GROUPS.flatMap((g) => g.kinds);

/** Kinds that need Mochi's voice. */
const NEEDS_VOICE: Kind[] = ["listen"];

/** Real-life practice, apart from your words. */
type Skill = "speak" | "write";
type SceneCount = {
  scene: string;
  speak: number;
  speak_new: number;
  write: number;
  write_new: number;
};
type RealStatus = {
  scenes: SceneCount[];
  speak_week: number;
  write_week: number;
};
const ROUND_SIZE: Record<Skill, number> = { speak: 5, write: 3 };
const SCENE_KEY = "learn-scene";

/** The scenes in the picker, grouped; any others go last. */
const SCENE_GROUPS: { title: string; scenes: string[] }[] = [
  { title: "Campus", scenes: ["Office hours", "Group project"] },
  {
    title: "Everyday life",
    scenes: [
      "Coffee shop",
      "Grocery checkout",
      "Bank",
      "Renting",
      "Walk-in clinic",
      "Transit",
      "Winter weather",
      "Phone calls & appointments",
    ],
  },
  {
    title: "Work & errands",
    scenes: [
      "Tech interviews",
      "Workplace",
      "Store",
      "Customer service",
      "Government office",
    ],
  },
  { title: "Chatting", scenes: ["Friends", "Group chat", "Marketplace"] },
];

/**
 * The kinds you turned off are kept, rather than the ones on, so kinds added
 * later start on. (An older list of the ones on still counts.)
 */
const KINDS_OFF_KEY = "learn-kinds-off";
const OLD_KINDS_KEY = "learn-kinds";
const OLD_KINDS: Kind[] = [
  "meaning",
  "word",
  "definition",
  "synonym",
  "blank",
  "spell",
  "listen",
];

function savedKinds(): Kind[] {
  try {
    const off = JSON.parse(localStorage.getItem(KINDS_OFF_KEY) ?? "null");
    if (Array.isArray(off)) return ALL_KINDS.filter((k) => !off.includes(k));
    const on = JSON.parse(localStorage.getItem(OLD_KINDS_KEY) ?? "null");
    if (Array.isArray(on) && on.length > 0)
      return ALL_KINDS.filter((k) => on.includes(k) || !OLD_KINDS.includes(k));
  } catch {
    /* fall through */
  }
  return ALL_KINDS;
}

/** A word as typed or written, for comparing: lower case, without punctuation or apostrophes ("I'm" = "Im"). */
function norm(word: string) {
  const w = word.toLowerCase().replace(/[^a-z0-9]/g, "");
  return NUMBERS[w] ?? w;
}

/** Numbers you might type as digits for a number read aloud: "2" = "two". */
const NUMBERS: Record<string, string> = Object.fromEntries(
  "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty"
    .split(" ")
    .map((w, i) => [String(i), w])
    .concat(
      [30, 40, 50, 60, 70, 80, 90].map((n, i) => [
        String(n),
        "thirty forty fifty sixty seventy eighty ninety".split(" ")[i],
      ]),
    )
    .concat([["100", "hundred"]]),
);

type Mark = { word: string; ok: boolean };

/**
 * Lines up what you typed with the sentence, word by word (a longest common
 * subsequence), ignoring case and punctuation: which words you got, missed,
 * or typed differently.
 */
function compare(
  expected: string,
  typed: string,
): { want: Mark[]; got: Mark[]; score: number } {
  // A hyphen counts as a space: "double-double" = "double double".
  const want = expected.split(/[\s-]+/).filter((w) => norm(w));
  const got = typed.split(/[\s-]+/).filter((w) => norm(w));
  const a = want.map(norm);
  const b = got.map(norm);
  const dp = Array.from({ length: a.length + 1 }, () =>
    new Array<number>(b.length + 1).fill(0),
  );
  for (let i = a.length - 1; i >= 0; i--)
    for (let j = b.length - 1; j >= 0; j--)
      dp[i][j] =
        a[i] === b[j]
          ? dp[i + 1][j + 1] + 1
          : Math.max(dp[i + 1][j], dp[i][j + 1]);
  const okA = new Array<boolean>(a.length).fill(false);
  const okB = new Array<boolean>(b.length).fill(false);
  for (let i = 0, j = 0; i < a.length && j < b.length;) {
    if (a[i] === b[j]) {
      okA[i] = okB[j] = true;
      i++;
      j++;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) i++;
    else j++;
  }
  return {
    want: want.map((word, i) => ({ word, ok: okA[i] })),
    got: got.map((word, i) => ({ word, ok: okB[i] })),
    score: a.length ? dp[0][0] / a.length : 0,
  };
}

/** While a round gets ready: what's happening, and that leaving is fine. */
function Waiting({ note, onCancel }: { note: string; onCancel: () => void }) {
  const [secs, setSecs] = useState(0);
  useEffect(() => {
    const t = setInterval(() => setSecs((s) => s + 1), 1000);
    return () => clearInterval(t);
  }, []);
  return (
    <div className="learn-waiting" role="status">
      <MochiPortrait size={70} pose="study" />
      <p className="waiting-note">{note}</p>
      {secs >= 3 && (
        <p className="meta">
          {secs} seconds so far. Writing new sentences can take a little while.
        </p>
      )}
      <p className="meta">
        You can close this window or do something else. Anything Mochi writes is
        kept, so next time is quicker.
      </p>
      <button onClick={onCancel}>Back</button>
    </div>
  );
}

function Practice({
  status,
  onOpen,
}: {
  status: WordsStatus;
  onOpen: (word: string) => void;
}) {
  const [level, setLevel] = useState<string | null>(null);
  const [kinds, setKinds] = useState<Kind[]>(savedKinds);
  const [round, setRound] = useState<Question[] | null>(null);
  const [at, setAt] = useState(0);
  /** The answer: the option picked, or whether the typed answer was right. */
  const [picked, setPicked] = useState<number | null>(null);
  const [typedRight, setTypedRight] = useState<boolean | null>(null);
  const [score, setScore] = useState(0);
  const [loading, setLoading] = useState(false);
  /** Which round this is: your words, or a real-life skill. */
  const [mode, setMode] = useState<"words" | Skill>("words");
  const [editing, setEditing] = useState(false);
  const [real, setReal] = useState<RealStatus | null>(null);
  const [scene, setScene] = useState(
    () => localStorage.getItem(SCENE_KEY) ?? "",
  );
  const [loadingNote, setLoadingNote] = useState("");
  const [loadError, setLoadError] = useState<string | null>(null);
  const ticket = useRef(0);
  const say = useSpeaker();

  const loadReal = () => invoke<RealStatus>("words_real_status").then(setReal);
  useEffect(() => {
    invoke<Settings>("settings_get").then((s) => setLevel(s.word_level));
    loadReal();
  }, []);

  // Dictation needs Mochi's voice.
  const usable = kinds.filter((k) => !NEEDS_VOICE.includes(k) || status.voice);
  // A short summary; the full list is under Edit (and in the tooltip).
  const offered = ALL_KINDS.filter((k) => !NEEDS_VOICE.includes(k) || status.voice).length;
  const kindsSummary =
    usable.length === 0
      ? "none"
      : usable.length === offered
        ? `all ${offered}`
        : usable.length <= 2
          ? usable.map((k) => KIND_LABELS[k]).join(" · ")
          : `${usable.length} of ${offered}`;
  const writing = usable.some(
    (k) => k === "spell" || k === "listen" || k === "chunk",
  );

  // The counts for the chosen scene, or all scenes.
  const here = real?.scenes.filter((c) => !scene || c.scene === scene) ?? [];
  const sum = (f: (c: SceneCount) => number) =>
    here.reduce((n, c) => n + f(c), 0);
  const speak = { total: sum((c) => c.speak), fresh: sum((c) => c.speak_new) };
  const write = { total: sum((c) => c.write), fresh: sum((c) => c.write_new) };

  function pickScene(next: string) {
    setScene(next);
    localStorage.setItem(SCENE_KEY, next);
  }

  function begin(qs: Question[], next: "words" | Skill) {
    setRound(qs);
    setMode(next);
    setAt(0);
    setPicked(null);
    setTypedRight(null);
    setScore(0);
  }

  /**
   * Gets a round ready. The local AI may write sentences first, which can take
   * a while; stepping away is fine, as Rust keeps whatever it writes for next
   * time. A cancelled or replaced wait just drops its round.
   */
  async function load(
    note: string,
    next: "words" | Skill,
    get: () => Promise<Question[]>,
  ) {
    const mine = ++ticket.current;
    setLoadingNote(note);
    setLoadError(null);
    setLoading(true);
    try {
      const qs = await get();
      if (ticket.current === mine) begin(qs, next);
    } catch (e) {
      if (ticket.current === mine) setLoadError(String(e));
    } finally {
      if (ticket.current === mine) setLoading(false);
    }
  }

  function cancelLoad() {
    ticket.current++;
    setLoading(false);
  }

  function startReal(skill: Skill) {
    // New drills are written in the background, so this one is quick.
    load("Getting ready…", skill, () =>
      invoke<Question[]>("words_real_round", {
        skill,
        scene: scene || null,
        count: ROUND_SIZE[skill],
      }),
    );
  }

  function finish() {
    setRound(null);
    loadReal();
  }

  function toggle(kind: Kind) {
    const next = kinds.includes(kind)
      ? kinds.filter((k) => k !== kind)
      : [...kinds, kind];
    setKinds(next);
    localStorage.setItem(
      KINDS_OFF_KEY,
      JSON.stringify(ALL_KINDS.filter((k) => !next.includes(k))),
    );
    localStorage.removeItem(OLD_KINDS_KEY);
  }

  function start(review: boolean) {
    load(
      writing && status.writer
        ? "Getting sentences ready… Mochi may write a few new ones first."
        : "Getting ready…",
      "words",
      () =>
        invoke<Question[]>("words_round", {
          level: review ? null : (level ?? ""),
          count: 10,
          kinds: usable,
        }),
    );
  }

  /** Asks a missed question again, with its options in a new order. */
  function again(q: Question): Question {
    const order = q.options.map((_, i) => i).sort(() => Math.random() - 0.5);
    return {
      ...q,
      options: order.map((i) => q.options[i]),
      answer: order.indexOf(q.answer),
      retry: true,
    };
  }

  function answered(q: Question, right: boolean) {
    // The score counts first tries; a missed word comes back at the end of the round.
    if (right && !q.retry) setScore((s) => s + 1);
    if (q.word) {
      // The kind tells Rust how much the answer counts; a missed word is saved.
      invoke("words_answer", { word: q.word, right, kind: q.kind });
      if (!right && !q.retry) setRound((r) => r && [...r, again(q)]);
    } else if (q.expand) {
      invoke("words_real_done", {
        skill: "speak",
        key: q.expand.full,
        ok: right,
      });
    } else if (q.polish) {
      invoke("words_real_done", {
        skill: "write",
        key: q.polish.task,
        ok: right,
      });
    }
  }

  if (round && round.length === 0) {
    return (
      <div className="learn-empty">
        <p>
          {mode === "words"
            ? "Mochi couldn't make questions just now. Try another word list, or more question types."
            : "Nothing to practise here just now. Try another scene, or any scene."}
        </p>
        <button onClick={finish}>Back</button>
      </div>
    );
  }

  if (round && at >= round.length) {
    const firsts = round.filter((q) => !q.retry).length;
    return (
      <div className="learn-empty done">
        <MochiPortrait size={70} pose={score === firsts ? "cheer" : "plain"} />
        <h2>
          {score} of {firsts}{" "}
          {mode === "speak"
            ? "said smoothly"
            : mode === "write"
              ? "with nothing to fix"
              : "right"}
          !
        </h2>
        <p>
          {score === firsts
            ? "Perfect! Mochi is doing a little hop."
            : mode === "speak"
              ? "Long sentences get smoother every time you say them."
              : mode === "write"
                ? "Every fix is one you won't need next time."
                : score >= firsts / 2
                  ? "Nicely done."
                  : "Every miss is a word you'll know better next time."}
        </p>
        <div className="row">
          {mode !== "words" && (
            <button disabled={loading} onClick={() => startReal(mode)}>
              Another round
            </button>
          )}
          <button className="primary" onClick={finish}>
            Done
          </button>
        </div>
      </div>
    );
  }

  if (round) {
    const q = round[at];
    const typed = q.answer_text !== undefined;
    const speaking = q.kind === "expand";
    const polishing = q.kind === "polish";
    // Typed, spoken and written answers report right or wrong themselves.
    const self = typed || speaking || polishing;
    const right = self ? typedRight === true : picked === q.answer;
    const done = self ? typedRight !== null : picked !== null;
    return (
      <div className="quiz">
        <div className="quiz-progress">
          <span className="meta">
            {at + 1} / {round.length}
          </span>
          <div className="bar-track">
            <div
              className="bar-fill"
              style={{ width: `${(at / round.length) * 100}%` }}
            />
          </div>
          <button className="quit" onClick={finish}>
            Stop
          </button>
        </div>
        {q.retry && <span className="tag again">Once more</span>}
        {polishing ? (
          <PolishQuestion
            key={at}
            q={q}
            say={say}
            onChecked={(ok) => {
              setTypedRight(ok);
              answered(q, ok);
            }}
          />
        ) : speaking ? (
          <ExpandQuestion
            key={at}
            q={q}
            say={say}
            onRated={(ok) => {
              setTypedRight(ok);
              answered(q, ok);
            }}
          />
        ) : typed ? (
          <TypedQuestion
            key={at}
            q={q}
            say={say}
            onChecked={(ok) => {
              setTypedRight(ok);
              answered(q, ok);
            }}
          />
        ) : (
          <>
            {q.scene && <span className="tag scene">{q.scene}</span>}
            <p className="prompt">{q.prompt}</p>
            {q.detail && <p className="detail">{q.detail}</p>}
            <div className="options">
              {q.options.map((o, i) => (
                <button
                  key={i}
                  className={
                    picked === null
                      ? ""
                      : i === q.answer
                        ? "right"
                        : i === picked
                          ? "wrong"
                          : "dim"
                  }
                  onClick={() => {
                    if (picked !== null) return;
                    setPicked(i);
                    answered(q, i === q.answer);
                  }}
                  disabled={picked !== null}
                >
                  {o}
                </button>
              ))}
            </div>
          </>
        )}
        {done && (
          <div className={right ? "verdict right" : "verdict wrong"}>
            {polishing && (
              <p className="verdict-line">
                {right
                  ? "Nicely written!"
                  : "Good practice: the fixes are above."}
              </p>
            )}
            {speaking && (
              <p className="verdict-line">
                {right
                  ? "Nicely said!"
                  : "That's how it gets smooth: one more go next time."}
              </p>
            )}
            {!self && (
              <p className="verdict-line">
                {right ? "Yes!" : `Not quite: it's “${q.options[q.answer]}”.`}
              </p>
            )}
            {q.explain && <p className="meta">{q.explain}</p>}
            {q.word && !right && (
              <p className="meta saved-note">
                <Icon name="bookmark" />{" "}
                {q.retry
                  ? "It's in My words, and comes back soon."
                  : "Saved in My words. It comes back once more at the end of this round."}
              </p>
            )}
            {!self && q.audio && (
              <>
                <p className="sentence">{q.audio}</p>
                {q.translation && <p className="meta">{q.translation}</p>}
                {say && (
                  <div className="row play-row">
                    <button onClick={() => say(q.audio!)}>
                      <Icon name="speaker" /> Play
                    </button>
                    <button onClick={() => say(q.audio!, true)}>Slower</button>
                  </div>
                )}
              </>
            )}
            <div className="row">
              {q.word && (
                <button className="word-link" onClick={() => onOpen(q.word)}>
                  Look up “{q.word}”
                </button>
              )}

              <button
                className="primary"
                autoFocus
                onClick={() => {
                  setAt(at + 1);
                  setPicked(null);
                  setTypedRight(null);
                }}
              >
                {at + 1 < round.length ? "Next" : "See how I did"}
              </button>
            </div>
          </div>
        )}
      </div>
    );
  }

  if (loading) return <Waiting note={loadingNote} onCancel={cancelLoad} />;

  const known = new Set(SCENE_GROUPS.flatMap((g) => g.scenes));
  const others = real?.scenes.filter((c) => !known.has(c.scene)) ?? [];
  return (
    <>
      <section className="practice-card">
        <h2>My words</h2>
        <p className="meta">
          {status.due > 0
            ? `${status.due} saved word${status.due === 1 ? " is" : "s are"} ready for review.`
            : status.saved > 0
              ? "Nothing to review right now. Your words come back when it's time."
              : "Save words as you look them up, and they'll come back here for review."}
        </p>
        <div className="row">
          <button
            className="primary"
            disabled={status.due === 0 || loading || usable.length === 0}
            onClick={() => start(true)}
          >
            Review {status.due > 0 ? Math.min(status.due, 10) : ""} word
            {status.due === 1 ? "" : "s"}
          </button>
        </div>
        <div className="row words-actions">
          <span className="meta">New words from</span>
          <select
            value={level ?? ""}
            onChange={(e) => setLevel(e.target.value)}
            aria-label="Word list"
          >
            <option value="">Everyday words</option>
            {status.levels.map(([tag, name]) => (
              <option key={tag} value={tag}>
                {name}
              </option>
            ))}
          </select>
          <button
            disabled={loading || usable.length === 0}
            onClick={() => start(false)}
          >
            Learn new
          </button>
        </div>
        <p
          className="kinds-summary"
          title={usable.map((k) => KIND_LABELS[k]).join(" · ") || undefined}
        >
          <span className="meta">Question types: </span>
          {kindsSummary} ·{" "}
          <button
            className="word-link"
            onClick={() => setEditing(!editing)}
            aria-expanded={editing}
          >
            {editing ? "Done" : "Edit"}
          </button>
        </p>
        {editing && (
          <div className="kinds-edit">
            {WORD_GROUPS.map((g) => (
              <div key={g.title} className="skill">
                <h3>{g.title}</h3>
                <div className="chips kinds">
                  {g.kinds.map((k) => {
                    const off = NEEDS_VOICE.includes(k) && !status.voice;
                    const on = kinds.includes(k) && !off;
                    return (
                      <button
                        key={k}
                        className={on ? "chip on" : "chip"}
                        aria-pressed={on}
                        disabled={off}
                        title={off ? "Needs the Voice part" : undefined}
                        onClick={() => toggle(k)}
                      >
                        {KIND_LABELS[k]}
                      </button>
                    );
                  })}
                </div>
              </div>
            ))}
          </div>
        )}
        {usable.length === 0 && (
          <p className="error">Pick at least one question type.</p>
        )}
      </section>

      {loadError && (
        <p className="error">
          Mochi couldn't get that round ready: {loadError}
        </p>
      )}

      <section className="real">
        <div className="real-head">
          <h2>Real-life English</h2>
          <select
            value={scene}
            onChange={(e) => pickScene(e.target.value)}
            aria-label="Scene"
          >
            <option value="">Any scene</option>
            {SCENE_GROUPS.map((g) => (
              <optgroup key={g.title} label={g.title}>
                {g.scenes
                  .filter((sc) => real?.scenes.some((c) => c.scene === sc))
                  .map((sc) => (
                    <option key={sc} value={sc}>
                      {sc}
                    </option>
                  ))}
              </optgroup>
            ))}
            {others.length > 0 && (
              <optgroup label="More">
                {others.map((c) => (
                  <option key={c.scene} value={c.scene}>
                    {c.scene}
                  </option>
                ))}
              </optgroup>
            )}
          </select>
        </div>
        <p className="meta real-intro">
          {scene
            ? `Only “${scene}” for now: handy right before you need it.`
            : "Campus, work, errands and everyday chats in Canada. Pick a scene to practise just that one."}
        </p>
        <div className="real-cards">
          <div className="real-card">
            <div className="real-card-head">
              <Icon name="mic" />
              <h3>Speak</h3>
            </div>
            <p className="real-title">Sentence expansion</p>
            <p className="meta">
              Build a short sentence into a long one, out loud, with the
              connectors people really use.
            </p>
            <p
              className={
                status.voice && speak.total > 0
                  ? "real-count"
                  : "real-count off"
              }
            >
              {!status.voice
                ? "Needs the Voice part"
                : speak.total === 0
                  ? "Writing only in this scene"
                  : `${speak.fresh} new${real && real.speak_week > 0 ? ` · ${real.speak_week} this week` : ""}`}
            </p>
            <button
              className="primary"
              disabled={!status.voice || speak.total === 0 || loading}
              onClick={() => startReal("speak")}
            >
              Start · {ROUND_SIZE.speak} drills
            </button>
          </div>
          <div className="real-card">
            <div className="real-card-head">
              <Icon name="pencil" />
              <h3>Write</h3>
            </div>
            <p className="real-title">Write &amp; Polish</p>
            <p className="meta">
              A short email or text message, with fixes and a natural version
              from Mochi's AI.
            </p>
            <p
              className={
                status.writer && write.total > 0
                  ? "real-count"
                  : "real-count off"
              }
            >
              {!status.writer
                ? "Needs the Chat part"
                : write.total === 0
                  ? "Speaking only in this scene"
                  : `${write.fresh} new${real && real.write_week > 0 ? ` · ${real.write_week} this week` : ""}`}
            </p>
            <button
              className="primary"
              disabled={!status.writer || write.total === 0 || loading}
              onClick={() => startReal("write")}
            >
              Start · {ROUND_SIZE.write} tasks
            </button>
          </div>
        </div>
      </section>
    </>
  );
}

/** Spelling or listening: type the word, or the whole sentence, you hear. */
function TypedQuestion({
  q,
  say,
  onChecked,
}: {
  q: Question;
  say: ((text: string, slow?: boolean) => void) | null;
  onChecked: (right: boolean) => void;
}) {
  const [text, setText] = useState("");
  const [result, setResult] = useState<{
    right: boolean;
    want: Mark[];
    got: Mark[];
    score: number;
  } | null>(null);
  const input = useRef<HTMLInputElement & HTMLTextAreaElement>(null);
  const listen = q.kind === "listen";

  // A sentence wraps and the box grows with it, so the whole line stays in view.
  useLayoutEffect(() => {
    const el = input.current;
    if (!listen || !el) return;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight + 3}px`;
  }, [text, listen]);

  useEffect(() => {
    input.current?.focus();
    // Listening starts with the sentence; spelling waits for Play.
    if (listen && q.audio) say?.(q.audio);
  }, []);

  function check() {
    if (result || !text.trim()) return;
    const answer = q.answer_text ?? "";
    if (listen) {
      const c = compare(answer, text);
      const r = { right: c.score >= 0.9, ...c };
      setResult(r);
      onChecked(r.right);
    } else {
      const right = norm(text.trim()) === norm(answer);
      setResult({ right, want: [], got: [], score: right ? 1 : 0 });
      onChecked(right);
    }
  }

  return (
    <div className="typed">
      {q.scene && <span className="tag scene">{q.scene}</span>}
      <p className="prompt">{q.prompt}</p>
      {!listen && q.detail && <p className="detail">{q.detail}</p>}
      {!listen && q.hint && <p className="meta">Meaning: {q.hint}</p>}
      {q.audio && say && (
        <div className="row play-row">
          <button onClick={() => say(q.audio!)}>
            <Icon name="speaker" /> {listen ? "Play again" : "Play"}
          </button>
          <button onClick={() => say(q.audio!, true)}>Slower</button>
        </div>
      )}
      <div className="row answer-row">
        {listen ? (
          <textarea
            ref={input}
            className="answer"
            rows={1}
            value={text}
            disabled={!!result}
            placeholder="Type the sentence…"
            spellCheck={false}
            autoComplete="off"
            // One sentence, so no line breaks: Enter checks it.
            onChange={(e) => setText(e.target.value.replace(/\s*\n\s*/g, " "))}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                check();
              }
            }}
          />
        ) : (
          <input
            ref={input}
            className="answer"
            value={text}
            disabled={!!result}
            placeholder="Type the word…"
            spellCheck={false}
            autoComplete="off"
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && check()}
          />
        )}
        {!result && (
          <button className="primary" disabled={!text.trim()} onClick={check}>
            Check
          </button>
        )}
      </div>
      {result && (
        <div className="typed-result">
          {listen ? (
            <>
              <p className={result.right ? "good" : "bad"}>
                {result.right ? "Yes!" : "Nearly."}{" "}
                {Math.round(result.score * 100)}% of the words.
              </p>
              <p className="marked">
                {result.want.map((m, i) => (
                  <span key={i} className={m.ok ? "ok" : "missed"}>
                    {m.word}{" "}
                  </span>
                ))}
              </p>
              {result.got.some((m) => !m.ok) && (
                <p className="marked yours">
                  <span className="meta">You wrote: </span>
                  {result.got.map((m, i) => (
                    <span key={i} className={m.ok ? "" : "extra"}>
                      {m.word}{" "}
                    </span>
                  ))}
                </p>
              )}
            </>
          ) : (
            <p className={result.right ? "good" : "bad"}>
              {result.right ? (
                "Yes! Spelled right."
              ) : (
                <>
                  It's spelled <b>{q.answer_text}</b>, not <s>{text.trim()}</s>.
                </>
              )}
            </p>
          )}
          {!listen && q.audio && <p className="sentence">{q.audio}</p>}
          {q.translation && <p className="meta">{q.translation}</p>}
        </div>
      )}
    </div>
  );
}

type Attempt = { said: string; want: Mark[]; score: number };

/**
 * Sentence expansion: Mochi says a short sentence; then, for a detail and
 * then a connector, you say the longer sentence out loud before hearing
 * Mochi's. With the Voice part's listening, Mochi also hears what you said
 * and marks the words you got.
 */
function ExpandQuestion({
  q,
  say,
  onRated,
}: {
  q: Question;
  say: ((text: string, slow?: boolean) => void) | null;
  onRated: (smooth: boolean) => void;
}) {
  const d = q.expand!;
  const steps = [
    { cue: null, text: d.core },
    { cue: d.detail, text: d.middle },
    { cue: `${d.connector} / ${d.hint}`, text: d.full },
  ];
  /** The step you're on, and how many steps' sentences are shown (the first is shown at once). */
  const [step, setStep] = useState(0);
  const [shown, setShown] = useState(1);
  const [attempts, setAttempts] = useState<Record<number, Attempt>>({});
  const [mic, setMic] = useState<"idle" | "listening" | "transcribing">("idle");
  const [canListen, setCanListen] = useState(false);
  const [rated, setRated] = useState(false);
  const listening = useRef(0);

  useEffect(() => {
    invoke<VoiceStatus>("voice_status").then((v) => setCanListen(v.listen));
    say?.(d.core);
    return () => {
      if (listening.current) stopListening(listening.current, true);
    };
  }, []);

  async function record(i: number) {
    if (listening.current) {
      // Pressed again: that's the end of what you're saying.
      stopListening(listening.current, false);
      return;
    }
    const id = newId();
    listening.current = id;
    setMic("listening");
    try {
      const said = await listenOnce(
        id,
        (e) => e.kind === "transcribing" && setMic("transcribing"),
        "en",
      );
      if (said.trim())
        setAttempts((a) => ({
          ...a,
          [i]: { said, ...compare(steps[i].text, said) },
        }));
    } catch {
      /* no microphone: saying it out loud still counts */
    } finally {
      if (listening.current === id) listening.current = 0;
      setMic("idle");
    }
  }

  function reveal(i: number) {
    setShown(i + 1);
    say?.(steps[i].text);
  }

  const last = steps.length - 1;
  return (
    <div className="expand">
      <span className="tag scene">Scene: {d.scene}</span>
      <p className="prompt">{q.prompt}</p>
      <div className="expand-steps">
        {steps.slice(0, step + 1).map((s, i) => {
          const open = i < shown;
          const current = i === step;
          const a = attempts[i];
          return (
            <div
              key={i}
              className={current ? "expand-step current" : "expand-step"}
            >
              {s.cue ? (
                <p className="cue">+ {s.cue}</p>
              ) : (
                <p className="cue first">Say it after Mochi</p>
              )}
              {open ? (
                <>
                  <p className="sentence">{s.text}</p>
                  {i === last && d.zh && <p className="meta">{d.zh}</p>}
                </>
              ) : (
                <p className="meta">
                  Say the longer sentence out loud, then hear Mochi's.
                </p>
              )}
              {a && (
                <p className="marked">
                  {open ? (
                    <>
                      <span className="meta">
                        You said {Math.round(a.score * 100)}% of it:{" "}
                      </span>
                      {a.want.map((m, j) => (
                        <span key={j} className={m.ok ? "ok" : "missed"}>
                          {m.word}{" "}
                        </span>
                      ))}
                    </>
                  ) : (
                    <>
                      <span className="meta">You said: </span>“{a.said}”
                    </>
                  )}
                </p>
              )}
              {current && (
                <div className="row play-row">
                  {canListen && (
                    <button
                      className={mic === "idle" ? "" : "on"}
                      disabled={mic === "transcribing"}
                      onClick={() => record(i)}
                    >
                      <Icon name="mic" />{" "}
                      {mic === "listening"
                        ? "Done"
                        : mic === "transcribing"
                          ? "Listening back…"
                          : a
                            ? "Say it again"
                            : "Say it"}
                    </button>
                  )}
                  {open ? (
                    say && (
                      <>
                        <button onClick={() => say(s.text)}>
                          <Icon name="speaker" /> Play
                        </button>
                        <button onClick={() => say(s.text, true)}>
                          Slower
                        </button>
                      </>
                    )
                  ) : (
                    <button className="primary" onClick={() => reveal(i)}>
                      <Icon name="speaker" /> Hear it
                    </button>
                  )}
                </div>
              )}
            </div>
          );
        })}
      </div>
      {step < last && shown > step && (
        <button className="primary next-step" onClick={() => setStep(step + 1)}>
          {step === 0 ? "Add a detail" : "Join on more"}
        </button>
      )}
      {step === last && shown > last && !rated && (
        <div className="expand-rate">
          <p>How did the long one go?</p>
          <div className="row">
            <button
              className="primary"
              onClick={() => {
                setRated(true);
                onRated(true);
              }}
            >
              I said it smoothly
            </button>
            <button
              onClick={() => {
                setRated(true);
                onRated(false);
              }}
            >
              Not yet
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

/** The text with the mistakes marked, in order, skipping any that overlap. */
function marked(text: string, mistakes: Mistake[]) {
  const lower = text.toLowerCase();
  const spans = mistakes
    .map((m) => ({
      at: lower.indexOf(m.wrong.toLowerCase()),
      len: m.wrong.length,
    }))
    .filter((s) => s.at >= 0)
    .sort((a, b) => a.at - b.at);
  const out: React.ReactNode[] = [];
  let pos = 0;
  for (const s of spans) {
    if (s.at < pos) continue;
    out.push(text.slice(pos, s.at));
    out.push(
      <span key={s.at} className="missed">
        {text.slice(s.at, s.at + s.len)}
      </span>,
    );
    pos = s.at + s.len;
  }
  out.push(text.slice(pos));
  return out;
}

/**
 * Write & Polish: write a sentence or two for a real-life email or text; the
 * local AI marks real mistakes and shows one natural way to say it.
 */
function PolishQuestion({
  q,
  say,
  onChecked,
}: {
  q: Question;
  say: ((text: string, slow?: boolean) => void) | null;
  onChecked: (right: boolean) => void;
}) {
  const t = q.polish!;
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [feedback, setFeedback] = useState<Feedback | null>(null);
  const [error, setError] = useState<string | null>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  const email = t.form === "email";
  const enough = text.trim().split(/\s+/).length >= 2;

  useEffect(() => box.current?.focus(), []);

  async function check() {
    if (busy || feedback || !enough) return;
    setBusy(true);
    setError(null);
    try {
      const f = await invoke<Feedback>("words_polish", { task: t, text });
      setFeedback(f);
      onChecked(f.mistakes.length === 0);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  const used = (w: string) =>
    text
      .toLowerCase()
      .replace(/\u2019/g, "'")
      .includes(w.toLowerCase());
  const n = feedback?.mistakes.length ?? 0;
  return (
    <div className="polish">
      <span className="tag scene">
        {email ? "Email" : "Text message"} · {t.scene}
      </span>
      <p className="prompt">{t.task}</p>
      <div className="chips small use-words">
        <span className="meta">Try to use</span>
        {t.words.map((w) => (
          <span
            key={w}
            className={
              feedback ? (used(w) ? "chip used" : "chip unused") : "chip"
            }
            title={feedback && !used(w) ? "Not in your text" : undefined}
          >
            {w}
          </span>
        ))}
      </div>
      <textarea
        ref={box}
        className="answer"
        rows={3}
        maxLength={500}
        value={text}
        disabled={busy || !!feedback}
        placeholder={
          email
            ? "Write one or two sentences of the email…"
            : "Write the message…"
        }
        spellCheck={false}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) =>
          e.key === "Enter" && (e.ctrlKey || e.metaKey) && check()
        }
      />
      {!feedback && (
        <div className="row">
          <button
            className="primary"
            disabled={busy || !enough}
            onClick={check}
          >
            {busy ? "Mochi is reading it…" : "Check"}
          </button>
          <span className="meta">Ctrl+Enter</span>
        </div>
      )}
      {error && <p className="error">{error}</p>}
      {feedback && (
        <div className="typed-result polish-result">
          <p className={n === 0 ? "good" : "bad"}>
            {n === 0
              ? "No mistakes Mochi could find. Nice!"
              : `${n} thing${n === 1 ? "" : "s"} to fix:`}
          </p>
          {n > 0 && (
            <>
              <p className="marked">{marked(text, feedback.mistakes)}</p>
              <div className="fixes">
                {feedback.mistakes.map((m, i) => (
                  <p key={i}>
                    <s>{m.wrong}</s> → <b>{m.right || "(take it out)"}</b>
                    {m.why && <span className="meta"> · {m.why}</span>}
                  </p>
                ))}
              </div>
            </>
          )}
          <p className="meta rewrite-label">A natural way to say it:</p>
          <p className="sentence">{feedback.rewrite}</p>
          {say && (
            <div className="row play-row">
              <button onClick={() => say(feedback.rewrite)}>
                <Icon name="speaker" /> Play
              </button>
              <button onClick={() => say(feedback.rewrite, true)}>
                Slower
              </button>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
