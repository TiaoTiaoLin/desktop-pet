import React from "react";
import ReactDOM from "react-dom/client";

// One bundle, two windows: the pet itself, and "What Mochi remembers".
// Each view is loaded on its own so the pet's transparent styles never reach
// the memories window.
const view = new URLSearchParams(window.location.search).get("view");
const load = view === "memories" ? import("./MemoriesView") : import("./App");

load.then(({ default: Root }) => {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <Root />
    </React.StrictMode>,
  );
});
