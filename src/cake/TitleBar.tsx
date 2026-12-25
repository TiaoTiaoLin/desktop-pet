import { useEffect, useMemo, useState, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import MochiPortrait from "../MochiPortrait";
import { frostEdge, inked } from "./ink";
import "./titlebar.css";

/**
 * Which window frame this system gets (lib.rs, `app_window`):
 * - Windows: no system frame; this bar draws the title and its own buttons.
 * - macOS: the bar sits under the transparent system title bar, and macOS
 *   keeps its own traffic lights on the left.
 * - Linux: the system frame, and no bar (a frameless window there can't
 *   always be resized).
 */
const OS = /Mac/.test(navigator.userAgent) ? "mac" : /Windows/.test(navigator.userAgent) ? "win" : "linux";

/** Wraps an ordinary window (the journal, settings, …) in Mochi's own title bar. */
export default function TitleBar({ children }: { children: ReactNode }) {
  if (OS === "linux") return children;
  return (
    <div className={`window-frame ${OS}`}>
      <Bar />
      <div className="window-body">{children}</div>
    </div>
  );
}

const BAR_H = 40;

function Bar() {
  const win = getCurrentWindow();
  const [title, setTitle] = useState(document.title);
  const [maximized, setMaximized] = useState(false);
  const [width, setWidth] = useState(window.innerWidth);
  useEffect(() => {
    win.title().then(setTitle).catch(() => {});
    const check = () => win.isMaximized().then(setMaximized).catch(() => {});
    check();
    const resized = win.onResized(check);
    const fit = () => setWidth(window.innerWidth);
    window.addEventListener("resize", fit);
    return () => {
      resized.then((off) => off());
      window.removeEventListener("resize", fit);
    };
  }, [win]);

  // A band of frosting along the top, piped like the rest of Pastel Cake,
  // with a few drips. Redrawn only when the window's width changes.
  const frosting = useMemo(() => {
    const w = Math.max(200, Math.round(width));
    const edge = frostEdge(-6, w + 6, BAR_H - 6, 7, 1.6, w > 420 ? 3 : 2, 7);
    const fill = `M-6 -6 L${w + 6} -6 ` + edge.slice().reverse().map(([x, y]) => `L${x.toFixed(1)} ${y.toFixed(1)}`).join(" ") + " Z";
    return { w, fill, ink: inked(edge, { width: 2.3, seed: 19, jitter: 0.6 }).ink };
  }, [width]);

  return (
    <header className="titlebar" data-tauri-drag-region>
      <svg className="frosting" width={frosting.w} height={BAR_H + 10} viewBox={`0 0 ${frosting.w} ${BAR_H + 10}`} aria-hidden>
        <path d={frosting.fill} className="frosting-fill" />
        <path d={frosting.ink} className="frosting-ink" fillRule="evenodd" />
      </svg>
      <span className="titlebar-mochi">
        <MochiPortrait size={24} />
      </span>
      <span className="titlebar-title">{title}</span>
      {OS === "win" && (
        <span className="titlebar-buttons">
          <button title="Minimise" aria-label="Minimise" onClick={() => win.minimize()}>
            <svg viewBox="0 0 12 12" aria-hidden>
              <path d="M2.5 6.5 H 9.5" />
            </svg>
          </button>
          <button title={maximized ? "Restore" : "Maximise"} aria-label={maximized ? "Restore" : "Maximise"} onClick={() => win.toggleMaximize()}>
            <svg viewBox="0 0 12 12" aria-hidden>
              {maximized ? (
                <>
                  <rect x="2.5" y="4.5" width="5.5" height="5" rx="1.4" />
                  <path d="M4.5 4.5 V 3.6 A 1.1 1.1 0 0 1 5.6 2.5 H 8.4 A 1.1 1.1 0 0 1 9.5 3.6 V 6.4 A 1.1 1.1 0 0 1 8.4 7.5 H 8" />
                </>
              ) : (
                <rect x="2.6" y="2.6" width="6.8" height="6.8" rx="1.8" />
              )}
            </svg>
          </button>
          <button className="close" title="Close" aria-label="Close" onClick={() => win.close()}>
            <svg viewBox="0 0 12 12" aria-hidden>
              <path d="M3.3 3.3 L 8.7 8.7 M 8.7 3.3 L 3.3 8.7" />
            </svg>
          </button>
        </span>
      )}
    </header>
  );
}
