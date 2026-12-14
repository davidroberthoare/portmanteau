// The web transport: the page's side of the worker. Same job as Tauri's `invoke`.
import type { ProjectChanged, Transport } from "../api/transport";
import { tr } from "../i18n";
import type { Request, Response } from "./protocol";
import { download, isUpload, toBase64, uploadBytes, uploadName, uploadText } from "./files";
import { languageImport, themeImport, themeSave, userFiles } from "./userFiles";

const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
const waiting = new Map<number, { resolve: (v: unknown) => void; reject: (e: Error) => void }>();
let next = 0;

worker.onmessage = (event: MessageEvent<Response>) => {
  const { id, result, error, downloads } = event.data;
  for (const file of downloads ?? []) download(file.name, file.bytes);
  const entry = waiting.get(id);
  waiting.delete(id);
  if (!entry) return;
  if (error !== undefined) entry.reject(new Error(error));
  else entry.resolve(result);
};

function rpc<T>(method: string, args: Record<string, unknown> = {}): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const id = ++next;
    waiting.set(id, { resolve: resolve as (v: unknown) => void, reject });
    worker.postMessage({ id, method, args } satisfies Request);
  });
}

const handlers = new Set<(change: ProjectChanged) => void>();
let seen = -1;
const emit = (change: ProjectChanged) => handlers.forEach((h) => h(change));

const notYet = (command: string) => ({
  ok: false, command, revision: seen < 0 ? 0 : seen, data: null,
  message: tr("Pictures and attached files are not available in the browser version yet"),
});

/** What the page does before a command goes to the core: a picked file is read here, since the core has no disk. */
async function execute(command: string, payload: Record<string, unknown>): Promise<unknown> {
  const path = payload.path;
  if ((command === "project.open_zip" || command === "project.open") && isUpload(path)) {
    return changed(command, await rpc("open_zip", { bytes: await uploadBytes(path) }));
  }
  if ((command === "document.import" || command === "document.import_preview") && isUpload(path)) {
    const { path: _drop, ...rest } = payload;
    const bytes = await uploadBytes(path);
    return changed(command, await rpc("execute", { command, payload: { ...rest, data: toBase64(bytes), name: uploadName(path) } }));
  }
  if (["image.add", "research.attach", "project.set_cover"].includes(command) && (isUpload(path) || (command === "image.add" && !payload.data))) {
    if (command === "project.set_cover" && path === "") return changed(command, await rpc("execute", { command, payload }));
    return notYet(command);
  }
  if (command === "image.add" || command === "research.attach") return notYet(command);
  return changed(command, await rpc("execute", { command, payload }));
}

/** Tells the views about a change, as the desktop bridge does: when the project's revision moved. */
function changed(command: string, reply: unknown): unknown {
  const revision = (reply as { revision?: number }).revision;
  if (typeof revision === "number") {
    if (seen >= 0 && revision !== seen) emit({ revision, command });
    seen = revision;
  }
  return reply;
}

function urlOptions() {
  const q = new URLSearchParams(location.search);
  return { view: q.get("view"), doc: q.get("doc"), theme: q.get("theme"), shots: q.has("shots") };
}

async function call(name: string, args: Record<string, unknown> = {}): Promise<unknown> {
  switch (name) {
    case "execute": return execute(args.command as string, (args.payload ?? {}) as Record<string, unknown>);
    case "app_info": {
      const info = (await rpc<{ options: unknown }>("app_info", { options: urlOptions() }));
      return info;
    }
    case "settings_update": return rpc("settings_update", args);
    case "welcome_localize": {
      const r = await rpc<{ changed: boolean; revision: number }>("welcome_localize", args);
      if (r.changed) { seen = r.revision; emit({ revision: r.revision, command: "welcome.localize" }); }
      return null;
    }
    case "themes_user": return userFiles("themes").list();
    case "languages_user": return userFiles("languages").list();
    case "theme_save": return themeSave(args.id as string | null, args.name as string, args.colors as Record<string, string>);
    case "theme_delete": userFiles("themes").remove(args.id as string); return null;
    case "theme_import": return themeImport(await uploadText(args.path as string));
    case "theme_export":
      download(uploadFileName(args.path as string, "theme.json"), JSON.stringify({ name: args.name, colors: args.colors }, null, 2), "application/json");
      return null;
    case "language_import": return languageImport(await uploadText(args.path as string));
    case "language_export": download(uploadFileName(args.path as string, "language.json"), args.text as string, "application/json"); return null;
    default: return rpc(name, args);
  }
}

const uploadFileName = (path: string, fallback: string) => path.split(/[\\/]/).filter(Boolean).pop() || fallback;

export const webTransport: Transport = {
  call: (name, args) => call(name, args) as Promise<never>,
  onProjectChanged: async (handler) => {
    handlers.add(handler);
    return () => void handlers.delete(handler);
  },
};
