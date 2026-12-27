import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Fondant } from "./cake/Fondant";
import { Icon } from "./Icons";
import { usePlatform, useReportPointer } from "./platform";
import "./PlayHud.css";

type HudState = {
  score: number;
  best: number;
  new_best: boolean;
  combo: number;
  stage: number;
  frenzy?: boolean;
  frenzy_left?: number;
};

const INITIAL: HudState = { score: 0, best: 0, new_best: false, combo: 0, stage: 1, frenzy: false, frenzy_left: 0 };

/** Floating score and streak pill shown at the top of the screen during Catch me!. */
export default function PlayHudView() {
  const [hud, setHud] = useState<HudState>(INITIAL);
  // On Wayland this window covers the screen, to see the clicks that miss.
  const { pointer: covers } = usePlatform();
  useReportPointer(covers);

  useEffect(() => {
    const off = listen<HudState>("play-hud", (e) => setHud(e.payload));
    off.then(() => invoke("pet_ready"));
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") invoke("play_stop");
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      off.then((f) => f());
    };
  }, []);

  return (
    <div
      className="hud-window"
      onContextMenu={(e) => {
        e.preventDefault();
        if (covers) invoke("play_stop");
      }}
    >
      <div className="hud-stage">
        <Fondant className={`hud-pill${hud.frenzy ? " frenzy" : ""}`} bodyClass="hud-body" fill="var(--card)" depth={4} radius={16} line={2.2} seed="play-hud" role="status" aria-label="Boing score">
          <span className="hud-group">
            <Icon name="catch" className="hud-icon" />
            <strong key={hud.score} className="hud-score">
              {hud.score}
            </strong>
          </span>

          {hud.combo >= 2 && (
            <span key={hud.combo} className={`hud-combo${hud.combo >= 4 ? " hot" : ""}`}>
              ×{hud.combo}
            </span>
          )}

          <span className="hud-meta">
            {hud.frenzy ? (
              <span key={hud.frenzy_left ?? 3} className="hud-frenzy" title="3 misses to stop frenzy">
                FRENZY!
                <span className="hud-pips" aria-label={`${hud.frenzy_left ?? 3} tries left`}>
                  {[0, 1, 2].map((i) => (
                    <i key={i} className={i < (hud.frenzy_left ?? 3) ? "on" : ""} />
                  ))}
                </span>
              </span>
            ) : hud.new_best ? (
              <span className="hud-new-best">New best!</span>
            ) : hud.best > 0 ? (
              <span className="hud-best" title={`Best score: ${hud.best}`}>
                Best {hud.best}
              </span>
            ) : (
              <span className="hud-hint">Hold to squish!</span>
            )}
          </span>

          <button
            className="hud-stop"
            title="Stop (Esc or right-click Mochi)"
            aria-label="Stop Boing"
            onClick={() => invoke("play_stop")}
          >
            <svg viewBox="0 0 14 14" width="12" height="12" aria-hidden>
              <path d="M3 3l8 8M11 3l-8 8" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" />
            </svg>
          </button>
        </Fondant>
      </div>
    </div>
  );
}
