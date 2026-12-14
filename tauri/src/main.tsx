import React from "react";
import { createRoot } from "react-dom/client";
import { App } from "./app/App";
import "./theme/fonts.css";
import "./theme/tokens.css";

createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);

// The browser's own right-click menu (Reload, Inspect…) has no place in the app; text fields keep theirs.
document.addEventListener("contextmenu", (e) => {
  if (!(e.target as HTMLElement).closest("input, textarea, [contenteditable=true]")) e.preventDefault();
});
