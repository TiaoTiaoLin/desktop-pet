import React from "react";
import ReactDOM from "react-dom/client";

// One bundle, five windows: the pet itself, its toy, its garden, "What Mochi
// remembers" and settings. Each view is loaded on its own so the pet's transparent styles
// never reach the other windows.
const view = new URLSearchParams(window.location.search).get("view");
const load =
  view === "memories"
    ? import("./MemoriesView")
    : view === "settings"
      ? import("./SettingsView")
      : view === "toy"
        ? import("./ToyView")
        : view === "garden"
          ? import("./GardenView")
          : import("./App");

load.then(({ default: Root }) => {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <Root />
    </React.StrictMode>,
  );
});
