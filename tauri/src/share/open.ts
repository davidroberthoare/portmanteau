// A link someone sent, opened in the browser version: fetched, decrypted and opened as a
// project of its own.
import { api } from "../api";
import { transport } from "../api/transport";
import { tr } from "../i18n";
import { useUi } from "../state/ui";
import { fetchCopy, rememberOpened } from "./exchange";
import { parseShare } from "./relay";
import { allReceived } from "./store";

export async function openLink(): Promise<void> {
  const share = parseShare(location.hash);
  if (!share) return;
  const say = useUi.getState().say;
  // The server is wherever this page came from: a link cannot send anyone elsewhere.
  const server = location.origin + location.pathname.replace(/index\.html$/, "");
  // Out of the address bar, so a reload does not open it again.
  history.replaceState(null, "", location.pathname + location.search);
  try {
    // Opened before: go back to the newest of those, with whatever was written there.
    const projects = (await transport().projects?.list()) ?? [];
    const have = Object.values(allReceived())
      .filter((r) => r.id === share.id && projects.some((p) => p.id === r.browser))
      .sort((x, y) => y.version - x.version)[0];
    if (have) {
      await api.projectOpen({ path: `browser:${have.browser}` });
      window.dispatchEvent(new Event("pm-link-opened")); // look again for a newer version
      return;
    }
    say(tr("Opening the link…"));
    const link = { server, ...share };
    const copy = await fetchCopy(link);
    await api.projectOpenData({ data: copy.data, folder: "" });
    await rememberOpened(link, copy.version);
    say("");
  } catch (e) {
    say((e as Error).message, true);
  }
}
