// A link someone sent, opened in the browser version: fetched, decrypted and opened as a
// project of its own.
import { api } from "../api";
import { transport } from "../api/transport";
import { tr } from "../i18n";
import { useUi } from "../state/ui";
import { registerUpload } from "../web/files";
import { decrypt, fetchShare, parseShare } from "./relay";
import { addReceived, allReceived } from "./store";

export async function openLink(): Promise<void> {
  const share = parseShare(location.hash);
  if (!share) return;
  const say = useUi.getState().say;
  // The server is wherever this page came from: a link cannot send anyone elsewhere.
  const server = location.origin + location.pathname.replace(/index\.html$/, "");
  // Out of the address bar, so a reload does not open it again.
  history.replaceState(null, "", location.pathname + location.search);
  try {
    const have = Object.values(allReceived()).find((r) => r.id === share.id);
    const projects = (await transport().projects?.list()) ?? [];
    if (have && projects.some((p) => p.id === have.browser)) {
      // Opened before: go back to it, with whatever was written there.
      await api.projectOpen({ path: `browser:${have.browser}` });
      return;
    }
    say(tr("Opening the link…"));
    const bytes = await decrypt(share.key, "share", await fetchShare(server, share.id));
    const path = registerUpload(new File([bytes as BlobPart], "shared.portmanteau.zip"));
    await api.projectOpenZip({ path, folder: "" });
    const info = await api.projectInfo();
    const browser = (await transport().projects?.list())?.find((p) => p.current)?.id ?? "";
    if (info.review) addReceived(info.review.id, { server, ...share, browser });
    say("");
  } catch (e) {
    say((e as Error).message, true);
  }
}
