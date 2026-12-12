import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Icon } from "./Icons";
import type { Settings } from "./SettingsView";
import { Speaker, type VoiceStatus } from "./voice";

/** A writing check ("Check this"): the fixes and a natural version. */
export type CheckView = {
  text: string;
  mistakes: { wrong: string; right: string; why: string }[];
  corrected: string;
  rewrite: string;
};

export type Notice = {
  id: string;
  icon: string;
  text: string;
  buttons: { action: string; label: string }[];
  /** "quiz": the "quiz:<n>" buttons are answers, shown as a grid. */
  style?: "quiz";
  check?: CheckView;
};

/** Something Mochi tells you on its own, such as a due reminder. */
export default function NoticeCard({ notice, onAction }: { notice: Notice; onAction: (action: string) => void }) {
  const quiz = notice.style === "quiz";
  const answers = quiz ? notice.buttons.filter((b) => b.action.startsWith("quiz:")) : [];
  const buttons = quiz ? notice.buttons.filter((b) => !b.action.startsWith("quiz:")) : notice.buttons;
  return (
    <div className={quiz ? "notice quiz" : notice.check ? "notice check" : "notice"} role="alert">
      <div className="notice-text">
        <span className="notice-icon">{notice.icon}</span>
        {notice.text}
      </div>
      {notice.check && <CheckBody check={notice.check} />}
      {answers.length > 0 && (
        <div className="notice-answers">
          {answers.map((b) => (
            <button key={b.action} onClick={() => onAction(b.action)}>
              {b.label}
            </button>
          ))}
        </div>
      )}
      <div className="notice-buttons">
        {buttons.map((b, i) => (
          <button key={b.action} className={i === 0 && answers.length === 0 ? "primary" : ""} onClick={() => onAction(b.action)}>
            {b.label}
          </button>
        ))}
        <button className="notice-reply" onClick={() => onAction("reply")} title="Talk to Mochi" aria-label="Talk to Mochi">
          <Icon name="chat" />
        </button>
      </div>
    </div>
  );
}

/** The fixes, a natural way to say it, and buttons to copy or hear it. */
function CheckBody({ check }: { check: CheckView }) {
  const [copied, setCopied] = useState<"fixed" | "natural" | null>(null);
  const [error, setError] = useState("");
  const [canSpeak, setCanSpeak] = useState(false);
  const speaker = useRef<Speaker | null>(null);
  speaker.current ??= new Speaker(() => {});
  useEffect(() => {
    invoke<VoiceStatus>("voice_status").then((v) => setCanSpeak(v.speak)).catch(() => {});
    return () => speaker.current?.stop();
  }, []);

  async function copy(which: "fixed" | "natural") {
    try {
      await invoke("check_copy", { text: which === "fixed" ? check.corrected : check.rewrite });
      setCopied(which);
      setError("");
    } catch (e) {
      setError(String(e));
    }
  }

  async function hear() {
    // Mochi's English voice at a natural pitch, like the words in Learn English.
    const s = await invoke<Settings>("settings_get");
    const voice = s.word_voice >= 0 ? s.word_voice : s.voice_en;
    speaker.current?.say(check.rewrite, { ...s, language: "en", pitch: 1, speed: 1, voice_en: voice }).catch(() => {});
  }

  return (
    <div className="check-body">
      <p className="check-orig" title={check.text}>“{check.text}”</p>
      {check.mistakes.length > 0 && (
        <ul className="check-fixes">
          {check.mistakes.map((m, i) => (
            <li key={i}>
              {m.wrong ? <s>{m.wrong}</s> : <span className="missing">(missing)</span>} → <b>{m.right || "(remove)"}</b>
              {m.why && <span className="why"> · {m.why}</span>}
            </li>
          ))}
        </ul>
      )}
      <div className="check-label">More natural</div>
      <p className="check-rewrite">{check.rewrite}</p>
      <div className="check-tools">
        {check.mistakes.length > 0 && (
          <button onClick={() => copy("fixed")}>{copied === "fixed" ? "Copied ✓" : "Copy fixed"}</button>
        )}
        <button onClick={() => copy("natural")}>{copied === "natural" ? "Copied ✓" : "Copy natural"}</button>
        {canSpeak && (
          <button onClick={hear} aria-label="Read it aloud" title="Read it aloud">
            <Icon name="speaker" />
          </button>
        )}
      </div>
      {error && <p className="check-error">{error}</p>}
    </div>
  );
}
