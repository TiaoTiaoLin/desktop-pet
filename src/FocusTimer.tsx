import { useEffect, useState } from "react";
import { Icon } from "./Icons";

export type FocusSession = {
  phase: "focus" | "break";
  /** Unix time in seconds. */
  ends_at: number;
  focus_minutes: number;
};

/** A small countdown Mochi holds during a focus session or break. */
export default function FocusTimer({ session }: { session: FocusSession }) {
  const [now, setNow] = useState(() => Date.now() / 1000);
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now() / 1000), 1000);
    return () => clearInterval(id);
  }, []);

  const left = Math.max(0, Math.round(session.ends_at - now));
  const mm = String(Math.floor(left / 60)).padStart(2, "0");
  const ss = String(left % 60).padStart(2, "0");
  return (
    <div className={`focus-timer ${session.phase}`} title={session.phase === "focus" ? "Focus time" : "Break"}>
      <Icon name={session.phase === "focus" ? "tomato" : "cup"} /> {mm}:{ss}
    </div>
  );
}
