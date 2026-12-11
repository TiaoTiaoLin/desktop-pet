import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Season = "spring" | "summer" | "autumn" | "winter";
export type Holiday = "new_year" | "spring_festival" | "halloween" | "christmas";
/** Today, from the real calendar (season::Today). */
export type Today = { season: Season; holiday: Holiday | null; snail: boolean; visitor: Visitor | null };
/** A critter friend visiting the garden for the day. */
export type Visitor = { id: string; name: string; icon: string };

/** The season, any holiday, and whether Shelby or a friend is visiting; kept up to date. */
export function useToday(): Today | null {
  const [today, setToday] = useState<Today | null>(null);
  useEffect(() => {
    invoke<Today>("season_today").then(setToday);
    const off = listen<Today>("season", (e) => setToday(e.payload));
    return () => {
      off.then((f) => f());
    };
  }, []);
  return today;
}
