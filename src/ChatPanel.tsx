import { useEffect, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { Icon } from "./Icons";
import { listen } from "@tauri-apps/api/event";
import { listenOnce, newId, Speaker, stopListening, type VoiceStatus } from "./voice";

type BrainStatus =
  | { state: "off" | "starting" | "ready" }
  | { state: "error"; message: string };

type ChatEvent =
  | { kind: "delta"; text: string }
  | { kind: "done" }
  | { kind: "error"; message: string };

type Scope = "window" | "screen";
type LookInfo = { title: string; thumbnail: string; text_chars: number };
type Listening = "off" | "waiting" | "hearing" | "transcribing";

type Props = {
  /** Opened from the bar's eye: look at the window you were using right away. */
  lookFirst?: boolean;
  /** Opened from the bar's microphone: start listening right away. */
  listenFirst?: boolean;
  /** Counts "Hi Mochi"s heard while the chat is open: each starts listening. */
  wakes?: number;
  onClose: () => void;
};

export default function ChatPanel({ lookFirst = false, listenFirst = false, wakes = 0, onClose }: Props) {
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
  const [voice, setVoice] = useState<VoiceStatus>({ listen: false, speak: false });
  const [listening, setListening] = useState<Listening>("off");
  const [level, setLevel] = useState(0);
  const [heardNothing, setHeardNothing] = useState(false);
  const [speaking, setSpeaking] = useState(false);
  /** The broom was pressed once: press again to forget the chat. */
  const [forgetAsk, setForgetAsk] = useState(false);
  const [forgotten, setForgotten] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const bubbleRef = useRef<HTMLDivElement>(null);
  const speaker = useRef<Speaker | null>(null);
  speaker.current ??= new Speaker(setSpeaking);
  /** The listen in progress (0 if none); results of older ones are ignored. */
  const listenId = useRef(0);
  // Read through a ref: a listen started when the panel opened finishes much
  // later, and must see the voice status loaded since then.
  const canSpeak = useRef(false);
  canSpeak.current = voice.speak;

  useEffect(() => {
    invoke<BrainStatus>("brain_status").then(setStatus);
    invoke<VoiceStatus>("voice_status").then(setVoice);
    const unlisten = listen<BrainStatus>("brain-status", (e) => setStatus(e.payload));
    inputRef.current?.focus();
    if (lookFirst) takeLook("window");
    if (listenFirst) startListening();
    return () => {
      unlisten.then((off) => off());
      invoke("discard_look");
      if (listenId.current) stopListening(listenId.current, true);
      listenId.current = 0;
      speaker.current?.stop();
    };
  }, []);

  // "Hi Mochi" while the chat is already open: listen again.
  const seenWakes = useRef(wakes);
  useEffect(() => {
    if (wakes === seenWakes.current) return;
    seenWakes.current = wakes;
    if (listenId.current === 0) startListening();
  }, [wakes]);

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

  async function startListening() {
    speaker.current?.stop(); // Mochi shouldn't hear itself
    setHeardNothing(false);
    setError(null);
    setListening("waiting");
    setLevel(0);
    const id = newId();
    listenId.current = id;
    const current = () => listenId.current === id;
    try {
      const text = await listenOnce(id, (e) => {
        if (!current()) return;
        if (e.kind === "level") setLevel(e.level);
        else if (e.kind === "speaking") setListening("hearing");
        else setListening("transcribing");
      });
      if (!current()) return; // replaced by a newer listen, or the panel closed
      listenId.current = 0;
      setListening("off");
      if (text) send(text, true);
      else setHeardNothing(true);
    } catch (e) {
      if (!current()) return;
      listenId.current = 0;
      setListening("off");
      setError(String(e));
    }
  }

  function toggleListening() {
    if (listening === "off") startListening();
    else stopListening(listenId.current, false); // done talking: use what was said so far
  }

  async function send(said?: string, spoken = false) {
    const text = (said ?? input).trim();
    if (!text || busy) return;
    setForgotten(false);
    speaker.current?.stop();
    setHeardNothing(false);
    const attach = look !== null;
    setInput("");
    setAsked(text);
    setAskedLook(attach ? look.title : null);
    setLook(null);
    setReply("");
    setError(null);
    setCopied(false);
    setBusy(true);

    let full = "";
    let failed = false;
    const events = new Channel<ChatEvent>();
    events.onmessage = (ev) => {
      if (ev.kind === "delta") {
        full += ev.text;
        setReply((r) => r + ev.text);
      } else if (ev.kind === "error") {
        failed = true;
        setError(ev.message);
      }
    };
    try {
      await invoke("chat_send", { text, attachLook: attach, spoken, onEvent: events });
    } catch (e) {
      failed = true;
      setError(String(e));
    } finally {
      setBusy(false);
      inputRef.current?.focus();
    }
    // You talked out loud, so Mochi answers out loud.
    if (spoken && !failed && canSpeak.current && full.trim()) speaker.current?.say(full).catch((e) => setError(String(e)));
  }

  function toggleSpeaking() {
    if (speaking) speaker.current?.stop();
    else speaker.current?.say(reply).catch((e) => setError(String(e)));
  }

  function onKeyDown(e: React.KeyboardEvent) {
    if (e.key !== "Escape") return;
    if (listening !== "off") stopListening(listenId.current, true);
    else if (speaking) speaker.current?.stop();
    else onClose();
  }

  // Asking "Forget chat?" goes away on its own if you don't confirm.
  useEffect(() => {
    if (!forgetAsk) return;
    const t = setTimeout(() => setForgetAsk(false), 4000);
    return () => clearTimeout(t);
  }, [forgetAsk]);

  async function forgetChat() {
    if (!forgetAsk) return setForgetAsk(true);
    setForgetAsk(false);
    speaker.current?.stop();
    try {
      await invoke("chat_forget");
      setAsked("");
      setAskedLook(null);
      setReply("");
      setError(null);
      setLook(null);
      setForgotten(true);
    } catch (e) {
      setError(String(e));
    }
    inputRef.current?.focus();
  }

  async function copyReply() {
    await navigator.clipboard.writeText(reply.trim());
    setCopied(true);
  }

  const shown = reply.trim();
  let placeholder = "Mmm? I'm listening… (Esc to close)";
  if (forgotten) placeholder = "All clear! A fresh start. What's up?";
  if (status.state === "starting") placeholder = "Waking up my brain… (first load takes a few seconds)";
  if (busy && !shown) placeholder = askedLook ? "Looking closely…" : "…";
  if (heardNothing && !shown) placeholder = "Hmm? I didn't hear anything. Click the microphone and try again?";

  let inputHint = look ? "Ask about it, e.g. 翻译 / summarize" : "Say something to Mochi";
  if (busy) inputHint = "Mochi is thinking…";
  if (listening === "waiting") inputHint = "Listening… go ahead and talk";
  if (listening === "hearing") inputHint = "Listening… pause when you're done";
  if (listening === "transcribing") inputHint = "Got it, one moment…";

  return (
    <div className="chat" onKeyDown={onKeyDown} onPointerDown={(e) => e.stopPropagation()}>
      <button
        className={forgetAsk ? "chat-forget asking" : "chat-forget"}
        onClick={forgetChat}
        disabled={busy}
        title="Forget this chat (what Mochi remembers about you stays)"
        aria-label={forgetAsk ? "Yes, forget this chat" : "Forget this chat"}
      >
        <Icon name="broom" />
        {forgetAsk && <span>Forget chat?</span>}
      </button>
      <button className="chat-close" onClick={onClose} aria-label="Close chat">
        ×
      </button>
      <div ref={bubbleRef} className="speech">
        {asked && (
          <div className="asked">
            {askedLook && <span className="asked-look"><Icon name="eye" /> {askedLook} · </span>}
            {asked}
          </div>
        )}
        {error ? (
          <div className="chat-error">{error}</div>
        ) : (
          <div className={shown ? "reply" : "reply placeholder"}>{shown || placeholder}</div>
        )}
        {shown && !busy && (
          <div className="reply-tools">
            {voice.speak && (
              <button className="copy" onClick={toggleSpeaking} aria-label={speaking ? "Stop talking" : "Read aloud"}>
                {speaking ? "Stop" : <Icon name="speaker" />}
              </button>
            )}
            <button className="copy" onClick={copyReply}>
              {copied ? "Copied ✓" : "Copy"}
            </button>
          </div>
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
          {looking ? "…" : <Icon name="eye" />}
        </button>
        {voice.listen && (
          <button
            type="button"
            className={listening === "off" ? "mic-btn" : "mic-btn on"}
            style={{ "--level": level } as React.CSSProperties}
            onClick={toggleListening}
            disabled={busy || listening === "transcribing"}
            title={listening === "off" ? "Talk to Mochi (pause when you're done)" : "Done talking"}
            aria-label={listening === "off" ? "Talk by voice" : "Done talking"}
          >
            <Icon name="mic" />
          </button>
        )}
        <input
          ref={inputRef}
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder={inputHint}
          disabled={busy || listening !== "off"}
          maxLength={500}
        />
      </form>
    </div>
  );
}
