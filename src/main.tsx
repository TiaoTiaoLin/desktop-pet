import React from "react";
import ReactDOM from "react-dom/client";

// One bundle, three windows: the pet itself, "What Mochi remembers" and
// settings. Each view is loaded on its own so the pet's transparent styles
// never reach the other windows.
const view = new URLSearchParams(window.location.search).get("view");
const load =
  view === "memories" ? import("./MemoriesView") : view === "settings" ? import("./SettingsView") : import("./App");

load.then(({ default: Root }) => {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <Root />
    </React.StrictMode>,
  );
});
