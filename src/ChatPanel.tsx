import { useEffect, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type BrainStatus =
  | { state: "off" | "starting" | "ready" }
  | { state: "error"; message: string };

type ChatEvent =
  | { kind: "delta"; text: string }
  | { kind: "done" }
  | { kind: "error"; message: string };

type Scope = "window" | "screen";
type LookInfo = { title: string; thumbnail: string; text_chars: number };

export default function ChatPanel({ lookFirst = false, onClose }: { lookFirst?: boolean; onClose: () => void }) {
  const [input, setInput] = useState("");
  const [asked, setAsked] = useState("");
  const [askedLook, setAskedLook] = useState<string | null>(null);
  const [reply, setReply] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState<BrainStatus>({ state: "off" });
  const [look, setLook] = useState<LookInfo | null>(null);
  const [scope, setScope] = useState<Scope>("window");
  const [looking, setLooking] = useState(false);
  const [copied, setCopied] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const bubbleRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    invoke<BrainStatus>("brain_status").then(setStatus);
    const unlisten = listen<BrainStatus>("brain-status", (e) => setStatus(e.payload));
    inputRef.current?.focus();
    // Opened from the bar's 👁: look at the window you were using right away.
    if (lookFirst) takeLook("window");
    return () => {
      unlisten.then((off) => off());
      invoke("discard_look");
    };
  }, []);

  useEffect(() => {
    bubbleRef.current?.scrollTo({ top: bubbleRef.current.scrollHeight });
  }, [reply, error]);

  async function takeLook(which: Scope) {
    setScope(which);
    setLooking(true);
    setError(null);
    try {
      setLook(await invoke<LookInfo>("look", { scope: which }));
    } catch (e) {
      setError(String(e));
    } finally {
      setLooking(false);
      inputRef.current?.focus();
    }
  }

  function dropLook() {
    setLook(null);
    invoke("discard_look");
    inputRef.current?.focus();
  }

  async function send() {
    const text = input.trim();
    if (!text || busy) return;
    const attach = look !== null;
    setInput("");
    setAsked(text);
    setAskedLook(attach ? look.title : null);
    setLook(null);
    setReply("");
    setError(null);
    setCopied(false);
    setBusy(true);

    const events = new Channel<ChatEvent>();
    events.onmessage = (ev) => {
      if (ev.kind === "delta") setReply((r) => r + ev.text);
      else if (ev.kind === "error") setError(ev.message);
    };
    try {
      await invoke("chat_send", { text, attachLook: attach, onEvent: events });
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
      inputRef.current?.focus();
    }
  }

  async function copyReply() {
    await navigator.clipboard.writeText(reply.trim());
    setCopied(true);
  }

  const shown = reply.trim();
  let placeholder = "Mmm? I'm listening… (Esc to close)";
  if (status.state === "starting") placeholder = "Waking up my brain… (first load takes a few seconds)";
  if (busy && !shown) placeholder = askedLook ? "Looking closely…" : "…";

  return (
    <div
      className="chat"
      onKeyDown={(e) => e.key === "Escape" && onClose()}
      onPointerDown={(e) => e.stopPropagation()}
    >
      <button className="chat-close" onClick={onClose} aria-label="Close chat">
        ×
      </button>
      <div ref={bubbleRef} className="speech">
        {asked && (
          <div className="asked">
            {askedLook && <span className="asked-look">👁 {askedLook} · </span>}
            {asked}
          </div>
        )}
        {error ? (
          <div className="chat-error">{error}</div>
        ) : (
          <div className={shown ? "reply" : "reply placeholder"}>{shown || placeholder}</div>
        )}
        {shown && !busy && (
          <button className="copy" onClick={copyReply}>
            {copied ? "Copied ✓" : "Copy"}
          </button>
        )}
      </div>

      {look && (
        <div className="look-chip">
          <img src={look.thumbnail} alt="What Mochi will see" />
          <div className="look-meta">
            <div className="look-title" title={look.title}>
              Mochi will see: {look.title}
            </div>
            <div className="look-scope">
              <button className={scope === "window" ? "on" : ""} onClick={() => takeLook("window")}>
                Window
              </button>
              <button className={scope === "screen" ? "on" : ""} onClick={() => takeLook("screen")}>
                Screen
              </button>
              <span className="look-chars">{look.text_chars} chars of text</span>
            </div>
          </div>
          <button className="look-drop" onClick={dropLook} aria-label="Don't send the screenshot">
            ×
          </button>
        </div>
      )}

      <form
        className="chat-input"
        onSubmit={(e) => {
          e.preventDefault();
          send();
        }}
      >
        <button
          type="button"
          className={look ? "look-btn on" : "look-btn"}
          onClick={() => takeLook(scope)}
          disabled={busy || looking}
          title="Let Mochi look at the window you were using"
          aria-label="Look at my screen"
        >
          {looking ? "…" : "👁"}
        </button>
        <input
          ref={inputRef}
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder={
            busy ? "Mochi is thinking…" : look ? "Ask about it, e.g. 翻译 / summarize" : "Say something to Mochi"
          }
          disabled={busy}
          maxLength={500}
        />
      </form>
    </div>
  );
}
