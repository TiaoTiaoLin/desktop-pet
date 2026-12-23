import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./Memories.css";
import "./Settings.css";
import type { Settings } from "./SettingsView";
import AiFolderRow from "./AiFolder";
import { Meter, ToggleRow } from "./cake/ui";
import { usePlatform } from "./platform";
import MochiPortrait from "./MochiPortrait";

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

/** First-run setup: download the AI files. */
export default function SetupView() {
  const [status, setStatus] = useState<Status | null>(null);
  const [want, setWant] = useState<Record<Part, boolean>>({ chat: true, voice: true, dict: false });
  const [progress, setProgress] = useState<Progress | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);

  const { os } = usePlatform();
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
      hint: "The AI model and the program that runs it. Best with a graphics card; Mochi picks the right version for yours.",
    },
    { part: "voice", label: "Listening and speaking", hint: "Speech recognition and Mochi's voice. Runs on any computer." },
    {
      part: "dict",
      label: "English dictionary",
      hint: "For Learn English: looking up words, your word book and quizzes. Optional.",
    },
  ];

  return (
    <main className="mem settings setup">
      <header className="pane-head">
        <h1>Set up Mochi</h1>
        <MochiPortrait size={62} pose="box" />
      </header>

      <div className="parts">
        {parts.map(({ part, label, hint }) => {
          const done = ready(part);
          const upgrade = part === "chat" && status.chat_upgrade;
          const size = done ? "Installed" : upgrade ? `Upgrade, ${gb(status.chat_bytes)}` : gb(status[`${part}_bytes`]);
          return (
            <ToggleRow
              key={part}
              label={<>{label} <span className="meta">{size}</span></>}
              note={upgrade ? "A smarter model. The current one keeps working until the new one is in, then it's removed." : hint}
              on={done || want[part]}
              disabled={done || busy}
              onChange={(on) => setWant({ ...want, [part]: on })}
            />
          );
        })}
        {settings && (
          <ToggleRow
            label="Tell me when a new Mochi is out"
            note="Asks GitHub once a day. Nothing about you is sent, and nothing installs until you say so."
            on={settings.update_check}
            onChange={setUpdates}
          />
        )}
      </div>
      {missing.length > 0 && <AiFolderRow need={bytes} disabled={busy} onMoved={refresh} />}

      {missing.length === 0 ? (
        <p className="setup-done">✓ Everything is installed. Mochi is ready to chat and talk.</p>
      ) : (
        <>
          <p className="hint">
            Mochi's AI runs only on this computer, so it downloads once. You can skip it: Mochi is a fine pet without it, and
            this stays in the {os === "macos" ? "menu bar" : "tray"} menu.
          </p>
          <p className="hint">
            Files come from github.com (llama.cpp, sherpa-onnx, ECDICT and Open English WordNet) and huggingface.co (the
            Qwen model), and each is checked against a known checksum. Nothing about you is sent.
          </p>
          <div className="setup-foot">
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
          </div>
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
          <Meter seed="download" label="Download" value={pct / 100} />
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
