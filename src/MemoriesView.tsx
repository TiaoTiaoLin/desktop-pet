import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./Memories.css";

type Fact = { id: number; text: string; created_at: number };
type Reminder = { id: number; text: string; due_at: number };
type Memories = { facts: Fact[]; reminders: Reminder[]; messages: number };

function formatDate(unix: number, withTime = false) {
  const d = new Date(unix * 1000);
  return withTime
    ? d.toLocaleString(undefined, { weekday: "short", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" })
    : d.toLocaleDateString(undefined, { month: "short", day: "numeric", year: "numeric" });
}

/** The "What Mochi remembers" window: see, add and delete what Mochi keeps. */
export default function MemoriesView() {
  const [data, setData] = useState<Memories | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState("");

  const reload = useCallback(() => {
    invoke<Memories>("memories_list").then(setData).catch((e) => setError(String(e)));
  }, []);

  useEffect(() => {
    reload();
    const off = listen("memories-changed", reload);
    return () => {
      off.then((f) => f());
    };
  }, [reload]);

  async function run(cmd: string, args: Record<string, unknown>) {
    try {
      await invoke(cmd, args);
      reload();
    } catch (e) {
      setError(String(e));
    }
  }

  async function addFact(e: React.FormEvent) {
    e.preventDefault();
    if (!draft.trim()) return;
    await run("fact_add", { text: draft.trim() });
    setDraft("");
  }

  function forgetEverything() {
    if (window.confirm("Forget all remembered facts and the whole conversation? Reminders are kept.")) {
      run("forget_everything", {});
    }
  }

  if (!data) return <main className="mem">{error ?? "Loading…"}</main>;

  return (
    <main className="mem">
      <header>
        <h1>What Mochi remembers</h1>
        <p className="hint">
          Everything here stays on this computer. Mochi learns facts only from what you type, never from your screen.
        </p>
      </header>

      {error && <p className="error">{error}</p>}

      <section>
        <h2>About you</h2>
        {data.facts.length === 0 ? (
          <p className="empty">Nothing yet. Mochi picks things up as you chat, or you can add something below.</p>
        ) : (
          <ul>
            {[...data.facts].reverse().map((f) => (
              <li key={f.id}>
                <span className="text">{f.text}</span>
                <span className="meta">{formatDate(f.created_at)}</span>
                <button onClick={() => run("fact_delete", { id: f.id })} aria-label="Forget this" title="Forget this">
                  ×
                </button>
              </li>
            ))}
          </ul>
        )}
        <form onSubmit={addFact} className="add">
          <input value={draft} onChange={(e) => setDraft(e.target.value)} placeholder="Tell Mochi something to remember" maxLength={200} />
          <button type="submit" disabled={!draft.trim()}>
            Add
          </button>
        </form>
      </section>

      <section>
        <h2>Upcoming reminders</h2>
        {data.reminders.length === 0 ? (
          <p className="empty">None. Ask Mochi, e.g. "remind me in 20 minutes to stretch".</p>
        ) : (
          <ul>
            {data.reminders.map((r) => (
              <li key={r.id}>
                <span className="text">{r.text}</span>
                <span className="meta">{formatDate(r.due_at, true)}</span>
                <button onClick={() => run("reminder_cancel", { id: r.id })} aria-label="Cancel reminder" title="Cancel">
                  ×
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>

      <footer>
        <span className="meta">{data.messages} chat messages saved</span>
        <button className="danger" onClick={forgetEverything}>
          Forget everything
        </button>
      </footer>
    </main>
  );
}
