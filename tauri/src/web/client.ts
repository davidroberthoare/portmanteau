// The web transport: the page's side of the worker. Same job as Tauri's `invoke`.
import type { ProjectChanged, Transport } from "../api/transport";
import { tr } from "../i18n";
import type { Request, Response } from "./protocol";
import { download, fromBase64, isUpload, toBase64, uploadBytes, uploadName, uploadText } from "./files";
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

/** Pictures and attachments the page shows, as object URLs made from the core's files. */
const urls = new Map<string, string>();
const mimes: Record<string, string> = { png: "image/png", jpg: "image/jpeg", jpeg: "image/jpeg", gif: "image/gif", webp: "image/webp" };

/** Asks the core for the project's files and makes an address for each one the page does not have yet. */
export async function refreshAssets(): Promise<void> {
  const files = await rpc<{ path: string; bytes: Uint8Array }[]>("assets");
  const now = new Set<string>();
  for (const { path, bytes } of files) {
    now.add(path);
    if (urls.has(path)) continue;
    const ext = path.split(".").pop()?.toLowerCase() ?? "";
    urls.set(path, URL.createObjectURL(new Blob([bytes as BlobPart], { type: mimes[ext] ?? "application/octet-stream" })));
  }
  for (const [path, url] of urls) if (!now.has(path)) { URL.revokeObjectURL(url); urls.delete(path); }
}

/** `images/img-1.png` or `research/<id>/<name>` (segments URL-encoded) to the address of that file. */
export function assetUrl(path: string): string {
  return urls.get(`assets/${path.split("/").map(decodeURIComponent).join("/")}`) ?? "";
}

export const extensionOf = (name: string) => name.split(".").pop()?.toLowerCase() ?? "";

/** The bytes of one project file, for opening an attachment. */
export async function assetBytes(path: string): Promise<Uint8Array | null> {
  const files = await rpc<{ path: string; bytes: Uint8Array }[]>("assets");
  return files.find((f) => f.path === path)?.bytes ?? null;
}

/** What the page does before a command goes to the core: a picked file is read here, since the core has no disk. */
async function execute(command: string, payload: Record<string, unknown>): Promise<unknown> {
  const path = payload.path;
  if (command === "project.open" && typeof path === "string" && path.startsWith("browser:")) {
    const reply = await rpc("project_switch", { id: path.slice("browser:".length) });
    await refreshAssets();
    return changed(command, reply);
  }
  if (command === "project.open_zip" && typeof payload.data === "string") {
    const reply = await rpc("open_zip", { bytes: fromBase64(payload.data) });
    await refreshAssets();
    return changed(command, reply);
  }
  if ((command === "project.open_zip" || command === "project.open") && isUpload(path)) {
    const reply = await rpc("open_zip", { bytes: await uploadBytes(path) });
    await refreshAssets();
    return changed(command, reply);
  }
  if ((command === "document.import" || command === "document.import_preview" || command.startsWith("review.")) && isUpload(path)) {
    const { path: _drop, ...rest } = payload;
    const bytes = await uploadBytes(path);
    return changed(command, await rpc("execute", { command, payload: { ...rest, data: toBase64(bytes), name: uploadName(path) } }));
  }
  if (isUpload(path) && ["image.add", "research.attach", "project.set_cover"].includes(command)) {
    // The core has no disk: send the picked file's bytes with its name.
    const { path: _drop, ...rest } = payload;
    const name = uploadName(path);
    const data = toBase64(await uploadBytes(path));
    const more = command === "research.attach" ? { name } : { extension: extensionOf(name), path: name };
    const reply = await rpc("execute", { command, payload: { ...rest, ...more, data } });
    await refreshAssets();
    return changed(command, reply);
  }
  const reply = await rpc("execute", { command, payload });
  if (["image.add", "research.detach", "research.delete", "project.set_cover", "document.import", "project.restore_checkpoint"].includes(command)) await refreshAssets();
  return changed(command, reply);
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
  assetUrl,
  projects: {
    list: () => rpc("projects_list"),
    remove: async (id) => void (await rpc("project_remove", { id })),
  },
  onProjectChanged: async (handler) => {
    handlers.add(handler);
    return () => void handlers.delete(handler);
  },
};
