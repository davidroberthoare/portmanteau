// The browser entry: installs the web transport and dialogs, waits for the engine to download and
// start (the first visit fetches it, about 12 MB compressed; the browser keeps it after that), then
// starts the same app as the desktop.
import { useTransport } from "../api";
import { useDialogs } from "../api/dialogs";
import { tr } from "../i18n";
import { refreshAssets, webTransport } from "./client";
import { webDialogs } from "./dialogs";

useTransport(webTransport);
useDialogs(webDialogs);

const root = document.getElementById("root")!;
root.textContent = tr("Loading…");
root.style.cssText = "display:grid;place-items:center;height:100vh;font:16px system-ui,sans-serif;color:#666";

void webTransport.call("app_info").then(refreshAssets).then(async () => {
  root.removeAttribute("style");
  root.textContent = "";
  await import("../main");
  // A link someone sent opens once the app is up; so does one pasted into the same tab.
  const { openLink } = await import("../share/open");
  await openLink();
  window.addEventListener("hashchange", () => void openLink());
});
