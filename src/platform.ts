import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

/** What this computer can do, from Rust (desktop.rs), so the words and buttons match it. */
export type Platform = {
  os: "windows" | "macos" | "linux";
  /** "Ctrl+Alt+M", or its name on a Mac. */
  shortcut: string;
  /** Mochi can look at the screen, and read words under its feet. */
  look: boolean;
  pick_words: boolean;
  /** The shortcut for selected text works. */
  selection: boolean;
  /** Mochi can tell when a game or video fills the screen. */
  fullscreen: boolean;
  /** This desktop keeps the pointer to itself (Wayland), so the page passes on what it sees. */
  pointer: boolean;
};

const DEFAULT: Platform = { os: "windows", shortcut: "Ctrl+Alt+M", look: true, pick_words: true, selection: true, fullscreen: true, pointer: false };

export function usePlatform(): Platform {
  const [platform, setPlatform] = useState(DEFAULT);
  useEffect(() => {
    invoke<Platform>("platform_info").then((p) => p && setPlatform(p)).catch(() => {});
  }, []);
  return platform;
}

/** Tells the pet loop where the pointer is over this window, on desktops that won't. */
export function useReportPointer(on: boolean) {
  useEffect(() => {
    if (!on) return;
    let next: [number, number] | null = null;
    let down = false;
    let frame = 0;
    const send = () => {
      frame = 0;
      invoke("pointer_at", { at: next, down });
    };
    const seen = (e: PointerEvent) => {
      next = [e.clientX, e.clientY];
      down = (e.buttons & 1) !== 0;
      // A press or release goes at once: the pet asks about it straight away.
      if (e.type === "pointermove") frame ||= requestAnimationFrame(send);
      else send();
    };
    const left = (e: PointerEvent) => {
      if (e.buttons & 1) return; // still holding Mochi: it follows
      next = null;
      down = false;
      send();
    };
    window.addEventListener("pointermove", seen, true);
    window.addEventListener("pointerdown", seen, true);
    window.addEventListener("pointerup", seen, true);
    document.documentElement.addEventListener("pointerleave", left);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("pointermove", seen, true);
      window.removeEventListener("pointerdown", seen, true);
      window.removeEventListener("pointerup", seen, true);
      document.documentElement.removeEventListener("pointerleave", left);
    };
  }, [on]);
}

/** What people call this computer's system and file manager. */
export const OS_NAME = { windows: "Windows", macos: "your Mac", linux: "your computer" };
export const FILES_NAME = { windows: "File Explorer", macos: "Finder", linux: "your file manager" };
