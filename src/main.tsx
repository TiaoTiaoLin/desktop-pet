import React from "react";
import ReactDOM from "react-dom/client";
import { useFlavour } from "./cake/flavour";
import TitleBar from "./cake/TitleBar";

// One bundle, ten windows: the pet itself, its toy, its garden, "What Mochi
// remembers", the to-do list, the adventure journal, the trail scenery, learning English,
// settings and first-run setup. Each view is loaded on its own so the pet's transparent styles
// never reach the other windows.
const view = new URLSearchParams(window.location.search).get("view");
const load =
  view === "memories"
    ? import("./MemoriesView")
    : view === "todo"
      ? import("./TodoView")
      : view === "settings"
        ? import("./SettingsView")
        : view === "toy"
          ? import("./ToyView")
          : view === "garden"
            ? import("./GardenView")
            : view === "setup"
              ? import("./SetupView")
              : view === "journal"
                ? import("./JournalView")
                : view === "trail"
                  ? import("./TrailView")
                  : view === "play_hud"
                    ? import("./PlayHudView")
                    : view === "learn"
                      ? import("./LearnView")
                      : import("./App");

/** Keeps the window's colours in the flavour you picked. */
function Flavoured({ children }: { children: React.ReactNode }) {
  useFlavour();
  return children;
}

load.then(({ default: Root }) => {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      {["toy", "garden", "trail"].includes(view ?? "") ? (
        <Root />
      ) : view === "play_hud" ? (
        <Flavoured>
          <Root />
        </Flavoured>
      ) : (
        <Flavoured>
          {view ? (
            <TitleBar>
              <Root />
            </TitleBar>
          ) : (
            <Root />
          )}
        </Flavoured>
      )}
    </React.StrictMode>,
  );
});
