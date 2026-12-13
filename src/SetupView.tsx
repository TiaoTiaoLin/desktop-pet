import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./Memories.css";
import "./Settings.css";
import type { Settings } from "./SettingsView";
import AiFolderRow from "./AiFolder";

type Part = "chat" | "voice" | "dict";
type Status = {
  chat_ready: boolean;
  /** Chat works on an older model; a newer one can be downloaded. */
  chat_upgrade: boolean;
  voice_ready: boolean;
  chat_bytes: number;
  voice_bytes: number;
  dict_ready: boolean;
  dict_bytes: number;
  busy: boolean;
  folder: string;
};
type Progress =
  | { kind: "downloading" | "preparing"; file: string; done: number; total: number }
  | { kind: "finished" }
  | { kind: "cancelled" }
  | { kind: "failed"; message: string };

const gb = (bytes: number) => (bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.round(bytes / 1e6)} MB`);

/** First-run setup: download the AI files, and choose to start with Windows. */
export default function SetupView() {
  const [status, setStatus] = useState<Status | null>(null);
  const [want, setWant] = useState<Record<Part, boolean>>({ chat: true, voice: true, dict: false });
  const [progress, setProgress] = useState<Progress | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);

  const refresh = () => invoke<Status>("setup_status").then(setStatus);
  useEffect(() => {
    refresh();
    invoke<Settings>("settings_get").then(setSettings);
    invoke<Progress | null>("setup_progress").then((p) => p && setProgress(p));
    const off = listen<Progress>("setup-progress", (e) => {
      setProgress(e.payload);
      if (e.payload.kind !== "downloading" && e.payload.kind !== "preparing") refresh();
    });
    return () => {
      off.then((f) => f());
    };
  }, []);

  async function setUpdates(on: boolean) {
    if (!settings) return;
    setSettings(await invoke<Settings>("settings_set", { settings: { ...settings, update_check: on } }));
  }

  if (!status) return <main className="mem settings">Loading…</main>;

  const busy = status.busy || progress?.kind === "downloading" || progress?.kind === "preparing";
  // Ready, unless it's Chat on an older model.
  const ready = (p: Part) => status[`${p}_ready`] && !(p === "chat" && status.chat_upgrade);
  const missing = (["chat", "voice", "dict"] as Part[]).filter((p) => !ready(p));
  const chosen = missing.filter((p) => want[p]);
  const bytes = chosen.reduce((sum, p) => sum + status[`${p}_bytes`], 0);

  const parts: { part: Part; label: string; hint: string }[] = [
    {
      part: "chat",
      label: "Chat and seeing your screen",
      hint: "The AI model and the program that runs it. Best with a graphics card (NVIDIA, AMD or Intel). Mochi picks the right version for yours.",
    },
    { part: "voice", label: "Listening and speaking", hint: "Speech recognition and Mochi's voice. Runs on any PC." },
    {
      part: "dict",
      label: "English dictionary",
      hint: "For Learn English: looking up words, your word book and quizzes. Optional.",
    },
  ];

  return (
    <main className="mem settings setup">
      <h1>Set up Mochi</h1>
      <p>
        Mochi's AI runs entirely on this computer, so it needs a one-time download of its AI files. Mochi works as a
        desktop pet without them, so you can skip this and come back from the tray menu (Download AI files…).
      </p>

      <h2>AI files</h2>
      <div className="choices">
        {parts.map(({ part, label, hint }) => {
          const done = ready(part);
          const upgrade = part === "chat" && status.chat_upgrade;
          return (
            <label key={part} className={done || want[part] ? "choice wide on" : "choice wide"}>
              <input
                type="checkbox"
                checked={done || want[part]}
                disabled={done || busy}
                onChange={(e) => setWant({ ...want, [part]: e.target.checked })}
              />
              <span className="choice-label">{label}</span>
              <span className="meta">
                {done ? "✓ installed" : upgrade ? `Upgrade · ${gb(status.chat_bytes)}` : gb(status[`${part}_bytes`])}
              </span>
              <span className="meta setup-hint">
                {upgrade
                  ? "A smarter model, better at Learn English and reading your screen. The current one keeps working until the new one is in, then it's removed."
                  : hint}
              </span>
            </label>
          );
        })}
      </div>
      {missing.length > 0 && <AiFolderRow need={bytes} disabled={busy} onMoved={refresh} />}

      {settings && (
        <>
          <h2>Updates</h2>
          <div className="choices">
            <label className={settings.update_check ? "choice wide on" : "choice wide"}>
              <input type="checkbox" checked={settings.update_check} onChange={(e) => setUpdates(e.target.checked)} />
              <span className="choice-label">Tell me when a new Mochi is out</span>
              <span className="meta setup-hint">
                Once a day Mochi asks GitHub for one small file to see whether there's a newer version. Nothing about you
                is sent, and nothing installs until you press Update. You can change this in Settings → Startup.
              </span>
            </label>
          </div>
        </>
      )}

      {missing.length === 0 ? (
        <p className="setup-done">✓ Everything is installed. Mochi is ready to chat and talk.</p>
      ) : (
        <>
          {progress && <ProgressLine progress={progress} />}
          <div className="setup-actions">
            {busy ? (
              <button onClick={() => invoke("setup_cancel")}>Pause</button>
            ) : (
              <button className="primary" disabled={chosen.length === 0} onClick={() => invoke("setup_start", { parts: chosen })}>
                {progress?.kind === "cancelled" || progress?.kind === "failed" ? "Resume" : "Download"}{" "}
                {chosen.length > 0 && gb(bytes)}
              </button>
            )}
            <button onClick={() => getCurrentWindow().close()}>{busy ? "Hide (keeps downloading)" : "Skip for now"}</button>
          </div>
          <p className="hint">
            Files come from github.com (llama.cpp, sherpa-onnx, ECDICT and Open English WordNet) and huggingface.co (the
            Qwen model), and each is checked against a known checksum. Nothing about you is sent.
          </p>
        </>
      )}
    </main>
  );
}

function ProgressLine({ progress }: { progress: Progress }) {
  switch (progress.kind) {
    case "downloading":
    case "preparing": {
      const pct = progress.total ? (progress.done / progress.total) * 100 : 0;
      return (
        <div className="setup-progress">
          <div className="bar-track">
            <div className="bar-fill" style={{ width: `${pct}%` }} />
          </div>
          <div className="meta">
            {progress.kind === "preparing" ? "Checking and unpacking" : "Downloading"} {progress.file} ·{" "}
            {gb(progress.done)} of {gb(progress.total)}
          </div>
        </div>
      );
    }
    case "finished":
      return <p className="setup-done">✓ Done! Everything you picked is installed.</p>;
    case "cancelled":
      return <p className="hint">Paused. Press Resume to carry on where it stopped.</p>;
    case "failed":
      return <p className="error">{progress.message}</p>;
  }
}
