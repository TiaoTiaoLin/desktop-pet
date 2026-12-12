import { Channel, invoke } from "@tauri-apps/api/core";
import type { Settings } from "./SettingsView";

export type VoiceStatus = { listen: boolean; speak: boolean };

export type ListenEvent =
  | { kind: "level"; level: number }
  | { kind: "speaking" }
  | { kind: "transcribing" };

let counter = 0;
/**
 * A new id for a listen or a spoken reply. Ids only grow (they start from the
 * clock, so they also grow across windows), which lets Rust tell a late "stop"
 * for an old one from the current one.
 */
export function newId() {
  counter = (counter + 1) % 1000;
  return Date.now() * 1000 + counter;
}

/**
 * Listens until you pause; resolves with what you said ("" if nothing).
 * `language` overrides the chat language ("en" for speaking practice).
 */
export function listenOnce(id: number, onEvent: (e: ListenEvent) => void, language?: "en" | "zh"): Promise<string> {
  const events = new Channel<ListenEvent>();
  events.onmessage = onEvent;
  return invoke<string>("voice_listen", { id, language: language ?? null, onEvent: events });
}

/** Ends listen `id` early: `cancel` throws the recording away. */
export function stopListening(id: number, cancel: boolean) {
  return invoke("voice_stop", { id, cancel });
}

/**
 * Plays Mochi's voice. Rust sends one WAV per sentence as soon as it is ready;
 * they are queued and played back to back.
 */
export class Speaker {
  private queue: string[] = [];
  private audio: HTMLAudioElement | null = null;
  private generating = false;
  /** The id of the reply being spoken (0 if none). */
  private current = 0;

  private onChange: (speaking: boolean) => void;

  constructor(onChange: (speaking: boolean) => void) {
    // "Hi Mochi" stops listening while Mochi talks, so it never wakes itself.
    let last = false;
    this.onChange = (speaking) => {
      if (speaking !== last) invoke("wake_speaking", { speaking });
      last = speaking;
      onChange(speaking);
    };
  }

  /** Speaks `text`; `settings` previews a voice that isn't saved yet. */
  async say(text: string, settings?: Settings) {
    this.stop();
    const id = newId();
    this.current = id;
    const chunks = new Channel<string>();
    chunks.onmessage = (url) => {
      if (id !== this.current) return;
      this.queue.push(url);
      if (!this.audio) this.playNext();
    };
    this.generating = true;
    this.onChange(true);
    try {
      await invoke("voice_speak", { id, text, settings: settings ?? null, onAudio: chunks });
    } finally {
      if (id === this.current) {
        this.generating = false;
        if (!this.audio && this.queue.length === 0) this.onChange(false);
      }
    }
  }

  stop() {
    if (this.current) invoke("voice_hush", { id: this.current });
    this.current = 0;
    this.queue = [];
    this.generating = false;
    if (this.audio) {
      this.audio.pause();
      this.audio = null;
    }
    this.onChange(false);
  }

  private playNext() {
    const url = this.queue.shift();
    if (!url) {
      this.audio = null;
      if (!this.generating) this.onChange(false);
      return;
    }
    const audio = new Audio(url);
    this.audio = audio;
    const next = () => {
      if (this.audio === audio) this.playNext();
    };
    audio.onended = next;
    audio.onerror = next;
    audio.play().catch(next);
  }
}
