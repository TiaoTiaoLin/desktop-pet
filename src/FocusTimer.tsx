import { useEffect, useState } from "react";
import BakingCake from "./cake/BakingCake";

export type FocusSession = {
  phase: "focus" | "break";
  /** Unix time in seconds. */
  ends_at: number;
  focus_minutes: number;
};

/** How far along the focus session is (and so its cake), from 0 to 1. */
export function focusProgress(s: FocusSession, now: number) {
  if (s.phase === "break") return 1;
  return Math.max(0, Math.min(1, 1 - (s.ends_at - now) / (s.focus_minutes * 60)));
}

/** A small countdown on Mochi's belly, and beside it the slice of cake this session is baking. */
export default function FocusTimer({ session }: { session: FocusSession }) {
  const [now, setNow] = useState(() => Date.now() / 1000);
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now() / 1000), 1000);
    return () => clearInterval(id);
  }, []);

  const left = Math.max(0, Math.round(session.ends_at - now));
  const clock = `${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")}`;
  return (
    <>
      <div className={`focus-timer ${session.phase}`} title={session.phase === "focus" ? "Focus time" : "Break"}>
        {clock}
      </div>
      <BakingCake className="focus-cake" progress={focusProgress(session, now)} size={54} />
    </>
  );
}
