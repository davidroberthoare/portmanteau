import { tr } from "../i18n";

// Files the writer picks in the page. The core's commands take a path, so a picked file gets a
// made-up one (`upload://3/book.zip`) and the page keeps the File until a command needs its bytes.
const uploads = new Map<string, File>();
let counter = 0;

const SCHEME = "upload://";
export const isUpload = (path: unknown): path is string => typeof path === "string" && path.startsWith(SCHEME);
export const uploadName = (path: string) => path.slice(path.indexOf("/", SCHEME.length) + 1);

/** Keeps a File the page already has (a dropped one) and gives it a path. */
export function registerUpload(file: File): string {
  const path = `${SCHEME}${++counter}/${file.name}`;
  uploads.set(path, file);
  return path;
}

/** Opens the browser's file chooser; resolves null if the writer cancels. */
export function pickUpload(accept: string): Promise<string | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    if (accept) input.accept = accept;
    input.onchange = () => {
      const file = input.files?.[0];
      if (!file) return resolve(null);
      const path = `${SCHEME}${++counter}/${file.name}`;
      uploads.set(path, file);
      resolve(path);
    };
    input.addEventListener("cancel", () => resolve(null));
    input.click();
  });
}

export async function uploadBytes(path: string): Promise<Uint8Array> {
  const file = uploads.get(path);
  if (!file) throw new Error(tr("That file is no longer available; choose it again"));
  return new Uint8Array(await file.arrayBuffer());
}

export async function uploadText(path: string): Promise<string> {
  const file = uploads.get(path);
  if (!file) throw new Error(tr("That file is no longer available; choose it again"));
  return file.text();
}

export function fromBase64(text: string): Uint8Array {
  return Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
}

/** Offers bytes as a download. */
export function download(name: string, bytes: Uint8Array | string, mime = "application/octet-stream"): void {
  const blob = new Blob([bytes as BlobPart], { type: mime });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  document.body.appendChild(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

export function toBase64(bytes: Uint8Array): string {
  let text = "";
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(text);
}
