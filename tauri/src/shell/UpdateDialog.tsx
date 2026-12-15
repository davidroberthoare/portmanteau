import { useState } from "react";
import { installUpdate } from "../api/updates";
import { tr, trf } from "../i18n";
import { useUpdate } from "../state/update";
import { useUi } from "../state/ui";
import { Dialog } from "./Dialog";

/** A newer version exists: what is in it, and a clear yes before anything is installed. */
export function UpdateDialog() {
  const { available, open, skip } = useUpdate();
  const say = useUi((s) => s.say);
  const [busy, setBusy] = useState<number | null>(null);
  if (!available) return null;
  const install = () => {
    setBusy(0);
    installUpdate(setBusy).catch((e: Error) => { setBusy(null); say(`${tr("The update could not be installed")}: ${e.message}`, true); });
  };
  return (
    <Dialog title={tr("A new version is available")} onClose={() => open(false)}>
      <p>{trf("Portmanteau {version} is ready to install.", { version: available.version })}</p>
      {available.notes && <pre style={{ whiteSpace: "pre-wrap", maxHeight: 240, overflow: "auto", font: "inherit" }}>{available.notes}</pre>}
      {busy !== null && <progress value={busy} max={1} aria-label={tr("Downloading the update")} />}
      <p style={{ opacity: 0.7 }}>{tr("Your projects are not touched. The app restarts when the update is installed.")}</p>
      <div style={{ display: "flex", gap: 8, justifyContent: "flex-end" }}>
        <button type="button" disabled={busy !== null} onClick={skip}>{tr("Skip this version")}</button>
        <button type="button" disabled={busy !== null} onClick={() => open(false)}>{tr("Later")}</button>
        <button type="button" disabled={busy !== null} onClick={install}>{tr("Install and restart")}</button>
      </div>
    </Dialog>
  );
}
