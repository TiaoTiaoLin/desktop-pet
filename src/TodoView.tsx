import { useCallback, useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Icon } from "./Icons";
import { Button, celebrate, Select, Toast } from "./cake/ui";
import type { FocusSession } from "./FocusTimer";
import type { Settings } from "./SettingsView";
import "./Memories.css";
import "./Todo.css";

/** Times are unix seconds, as Rust keeps them. */
type Todo = { id: number; text: string; due_at: number | null; done_at: number | null };
type Todos = { open: Todo[]; done: Todo[] };

const MAX_TEXT = 200;
/** How many days ahead the day picker offers. */
const DAYS_AHEAD = 120;

const unix = (d: Date) => Math.floor(d.getTime() / 1000);

/** Midnight at the start of a day, `add` days on. */
function dayStart(unixTime: number, add = 0) {
  const d = new Date(unixTime * 1000);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + add);
}

/** The day `add` days from `now`, at a clock time. */
function on(now: number, add: number, hour: number, minute = 0) {
  const d = dayStart(now, add);
  d.setHours(hour, minute);
  return unix(d);
}

function dayName(day: Date, now: number) {
  if (day.getTime() === dayStart(now).getTime()) return "Today";
  if (day.getTime() === dayStart(now, 1).getTime()) return "Tomorrow";
  if (day.getTime() === dayStart(now, -1).getTime()) return "Yesterday";
  const thisYear = day.getFullYear() === new Date(now * 1000).getFullYear();
  return day.toLocaleDateString("en", { weekday: "short", month: "short", day: "numeric", year: thisYear ? undefined : "numeric" });
}

const clock = (t: number | Date) => (t instanceof Date ? t : new Date(t * 1000)).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });

/** When to be reminded: a few quick picks, then any day and time. */
function WhenPicker({ value, onChange, now }: { value: number | null; onChange: (v: number | null) => void; now: number }) {
  const hour = new Date(now * 1000).getHours();
  const quick: [string, number][] = [
    ["In an hour", Math.ceil((now + 3600) / 300) * 300],
    ...(hour < 18 ? ([["This evening", on(now, 0, 19)]] as [string, number][]) : []),
    ["Tomorrow", on(now, 1, 9)],
    ["In a week", on(now, 7, 9)],
  ];

  const days = Array.from({ length: DAYS_AHEAD }, (_, i) => dayStart(now, i));
  const minutes = Array.from({ length: 96 }, (_, i) => i * 15);
  const at = value === null ? null : new Date(value * 1000);
  const day = value === null ? 0 : dayStart(value).getTime();
  const minute = at ? at.getHours() * 60 + at.getMinutes() : 0;
  // A time from the chat may be off the grid ("in 20 minutes"), or long past.
  if (at && !days.some((d) => d.getTime() === day)) days.push(new Date(day));
  if (at && !minutes.includes(minute)) minutes.push(minute);
  days.sort((a, b) => a.getTime() - b.getTime());
  minutes.sort((a, b) => a - b);
  const pick = (d: number, m: number) => {
    const t = new Date(d);
    t.setHours(Math.floor(m / 60), m % 60);
    onChange(unix(t));
  };

  return (
    <div className="todo-when">
      <div className="todo-quick" role="group" aria-label="Quick times">
        {quick.map(([label, t]) => (
          <button key={label} type="button" aria-pressed={value === t} onClick={() => onChange(t)}>
            {label}
          </button>
        ))}
        {value !== null && (
          <button type="button" onClick={() => onChange(null)}>
            No time
          </button>
        )}
      </div>
      {value !== null && (
        <div className="todo-pickers">
          <Select seed="day" label="Day" value={day} onChange={(d) => pick(d, minute)} options={days.map((d) => ({ value: d.getTime(), label: dayName(d, now) }))} />
          <Select
            seed="time"
            label="Time"
            value={minute}
            onChange={(m) => pick(day, m)}
            options={minutes.map((m) => ({ value: m, label: clock(new Date(2026, 0, 1, Math.floor(m / 60), m % 60)) }))}
          />
        </div>
      )}
    </div>
  );
}

/** Changing an item: its words, its time, or taking it off the list. */
function Editor({ todo, now, onSave, onDelete, onClose }: { todo: Todo; now: number; onSave: (text: string, due: number | null) => void; onDelete: () => void; onClose: () => void }) {
  const [text, setText] = useState(todo.text);
  const [due, setDue] = useState(todo.due_at);
  const past = due !== null && due !== todo.due_at && due <= now;
  const ready = !!text.trim() && !past;
  function submit(e: FormEvent) {
    e.preventDefault();
    if (ready) onSave(text, due);
  }
  return (
    <form className="todo-edit" onSubmit={submit} onKeyDown={(e: KeyboardEvent) => e.key === "Escape" && onClose()}>
      <input value={text} onChange={(e) => setText(e.target.value)} maxLength={MAX_TEXT} aria-label="What to do" autoFocus />
      <WhenPicker value={due} onChange={setDue} now={now} />
      {past && <p className="todo-past">That time has already passed.</p>}
      <div className="todo-edit-buttons">
        <button type="button" className="todo-delete" onClick={onDelete}>
          Delete
        </button>
        <Button small seed="cancel" onClick={onClose}>
          Cancel
        </Button>
        <Button small tone="cherry" seed="save" type="submit" disabled={!ready}>
          Save
        </Button>
      </div>
    </form>
  );
}

/** Your to-do list: tick things off, and Mochi reminds you of the ones with a time. */
export default function TodoView() {
  const [data, setData] = useState<Todos | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const [due, setDue] = useState<number | null>(null);
  const [timing, setTiming] = useState(false);
  const [editing, setEditing] = useState<number | null>(null);
  const [showDone, setShowDone] = useState(false);
  const [now, setNow] = useState(() => Math.floor(Date.now() / 1000));
  const [toast, setToast] = useState<string | null>(null);
  const toastTimer = useRef<number>(undefined);

  const reload = useCallback(() => {
    setNow(Math.floor(Date.now() / 1000));
    invoke<Todos>("todos_list").then(setData).catch((e) => setError(String(e)));
  }, []);

  useEffect(() => {
    reload();
    const off = listen("todos-changed", reload);
    // "Overdue" and "Today" move on by themselves.
    const every = setInterval(() => setNow(Math.floor(Date.now() / 1000)), 20_000);
    return () => {
      off.then((f) => f());
      clearInterval(every);
      clearTimeout(toastTimer.current);
    };
  }, [reload]);

  function say(text: string) {
    setToast(text);
    clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 2600);
  }

  /** Rust answers a change with "todos-changed", which reloads the list. */
  async function run(cmd: string, args: Record<string, unknown> = {}) {
    try {
      await invoke(cmd, args);
      setError(null);
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    }
  }

  const past = due !== null && due <= now;
  async function add(e: FormEvent) {
    e.preventDefault();
    if (!draft.trim() || past) return;
    if (!(await run("todo_add", { text: draft, dueAt: due }))) return;
    setDraft("");
    setDue(null);
    setTiming(false);
  }

  function tick(todo: Todo, box: HTMLElement) {
    const done = todo.done_at === null;
    if (done) celebrate(box);
    run("todo_tick", { id: todo.id, done });
  }

  /** Starts a focus session of your usual length, unless one is running. */
  async function focusOn(todo: Todo) {
    if (await invoke<FocusSession | null>("focus_state")) return say("You're already in a focus session.");
    const { focus_minutes } = await invoke<Settings>("settings_get");
    if (await run("focus_start", { minutes: focus_minutes })) say(`${focus_minutes} minutes for “${todo.text.length > 40 ? `${todo.text.slice(0, 40)}…` : todo.text}”`);
  }

  if (!data) return <main className="mem todo">{error ?? "Loading…"}</main>;

  const tomorrow = unix(dayStart(now, 1));
  const groups: [string, Todo[]][] = [
    ["Overdue", data.open.filter((t) => t.due_at !== null && t.due_at <= now)],
    ["Today", data.open.filter((t) => t.due_at !== null && t.due_at > now && t.due_at < tomorrow)],
    ["Coming up", data.open.filter((t) => t.due_at !== null && t.due_at > now && t.due_at >= tomorrow)],
    ["Any time", data.open.filter((t) => t.due_at === null)],
  ];

  const row = (t: Todo, group: string) => {
    if (editing === t.id) {
      return (
        <li key={t.id} className="editing">
          <Editor
            todo={t}
            now={now}
            onSave={async (text, dueAt) => (await run("todo_edit", { id: t.id, text, dueAt })) && setEditing(null)}
            onDelete={async () => (await run("todo_delete", { id: t.id })) && setEditing(null)}
            onClose={() => setEditing(null)}
          />
        </li>
      );
    }
    const done = t.done_at !== null;
    return (
      <li key={t.id} className={done ? "done" : ""}>
        <button className="todo-box" role="checkbox" aria-checked={done} aria-label={t.text} title={done ? "Put it back" : "Done"} onClick={(e) => tick(t, e.currentTarget)}>
          <svg viewBox="0 0 24 24" aria-hidden>
            <path d="M6 12.6 10.3 17 18.4 7.6" />
          </svg>
        </button>
        {done ? (
          <span className="text">{t.text}</span>
        ) : (
          <button className="todo-text" title="Change it" onClick={() => setEditing(t.id)}>
            <span>{t.text}</span>
            {t.due_at !== null && (
              <span className={`meta${group === "Overdue" ? " late" : ""}`}>
                {group === "Today" ? clock(t.due_at) : `${dayName(dayStart(t.due_at), now)}, ${clock(t.due_at)}`}
              </span>
            )}
          </button>
        )}
        {!done && (
          <button className="todo-focus" title="Focus on this" aria-label={`Focus on ${t.text}`} onClick={() => focusOn(t)}>
            <Icon name="tomato" />
          </button>
        )}
      </li>
    );
  };

  return (
    <main className="mem todo">
      <h1>To-do</h1>
      <form onSubmit={add} className="add">
        <input value={draft} onChange={(e) => setDraft(e.target.value)} placeholder="What is there to do?" aria-label="What is there to do?" maxLength={MAX_TEXT} autoFocus />
        <button
          type="button"
          className="todo-clock"
          aria-expanded={timing}
          title={timing ? "No reminder" : "Remind me"}
          aria-label="Remind me"
          onClick={() => {
            setTiming(!timing);
            setDue(null);
          }}
        >
          <Icon name="clock" />
        </button>
        <button type="submit" disabled={!draft.trim() || past}>
          Add
        </button>
      </form>
      {timing && <WhenPicker value={due} onChange={setDue} now={now} />}
      {timing && past && <p className="todo-past">That time has already passed.</p>}
      {error && <p className="error">{error}</p>}

      {data.open.length === 0 && (
        <p className="empty">
          {data.done.length > 0 ? "All done! Time for a nap." : "Nothing here yet. Add something above, or tell Mochi, e.g. “add buy milk to my list” or “remind me on Friday at 3 to call mum”."}
        </p>
      )}
      {groups.map(
        ([name, items]) =>
          items.length > 0 && (
            <section key={name}>
              <h2 className={name === "Overdue" ? "late" : ""}>{name}</h2>
              <ul>{items.map((t) => row(t, name))}</ul>
            </section>
          ),
      )}

      {data.done.length > 0 && (
        <section>
          <div className="todo-done-head">
            <button aria-expanded={showDone} onClick={() => setShowDone(!showDone)}>
              <svg viewBox="0 0 14 14" width="12" height="12" aria-hidden>
                <path d="M5 3l4 4-4 4" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round" />
              </svg>
              Done ({data.done.length})
            </button>
            {showDone && <button onClick={() => run("todos_clear_done")}>Clear</button>}
          </div>
          {showDone && <ul>{data.done.map((t) => row(t, "Done"))}</ul>}
        </section>
      )}
      <Toast text={toast} />
    </main>
  );
}
