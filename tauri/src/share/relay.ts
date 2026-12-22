// Sharing by link: the file is encrypted here, a relay holds it (relay/relay.php), and the
// key travels only in the link's "#" part, which browsers never send to a server.
// This is the one place in the app that talks to a server of the writer's choosing, and it
// does nothing until an address has been entered.

import { tr } from "../i18n";

export interface Server {
  /** The folder holding relay.php and the web app, ending in "/". */
  url: string;
  /** Lets this writer put files on it; readers never need it. */
  key: string;
}

/** A tidy server address, or null if it is not one to send anything to. */
export function serverAddress(text: string): string | null {
  let url: URL;
  try {
    url = new URL(/^[a-z]+:\/\//i.test(text.trim()) ? text.trim() : `https://${text.trim()}`);
  } catch {
    return null;
  }
  const local = url.hostname === "localhost" || url.hostname === "127.0.0.1" || url.hostname === "[::1]";
  if (url.protocol !== "https:" && !(local && url.protocol === "http:")) return null;
  const path = url.pathname.replace(/(index\.html|relay\.php)$/, "").replace(/\/*$/, "/");
  return url.origin + path;
}

const toText = (bytes: Uint8Array) => btoa(String.fromCharCode(...bytes)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
const fromText = (text: string) => Uint8Array.from(atob(text.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));

export const newKey = () => toText(crypto.getRandomValues(new Uint8Array(32)));

const aes = (key: string, use: KeyUsage) => crypto.subtle.importKey("raw", fromText(key), "AES-GCM", false, [use]);

export type Kind = "share" | "reply" | "note-owner" | "note-guest";

/** `what` ties the result to its place, so a file cannot be passed off as a reply. */
export async function encrypt(key: string, what: Kind, bytes: Uint8Array): Promise<Uint8Array> {
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const sealed = await crypto.subtle.encrypt({ name: "AES-GCM", iv, additionalData: new TextEncoder().encode(what) }, await aes(key, "encrypt"), bytes as BufferSource);
  const out = new Uint8Array(12 + sealed.byteLength);
  out.set(iv);
  out.set(new Uint8Array(sealed), 12);
  return out;
}

export async function decrypt(key: string, what: Kind, bytes: Uint8Array): Promise<Uint8Array> {
  try {
    const plain = await crypto.subtle.decrypt({ name: "AES-GCM", iv: bytes.slice(0, 12), additionalData: new TextEncoder().encode(what) }, await aes(key, "decrypt"), bytes.slice(12));
    return new Uint8Array(plain);
  } catch {
    throw new Error(tr("That file is damaged, or the link is not complete"));
  }
}

export const shareLink = (server: string, id: string, key: string) => `${server}index.html#share=${id}.${key}`;

/** A whole link as someone pasted it: where its server is, and what it names. */
export function parseLink(text: string): { server: string; id: string; key: string } | null {
  const at = text.indexOf("#share=");
  if (at < 0) return null;
  const share = parseShare(text.slice(at).trim());
  const server = serverAddress(text.slice(0, at));
  return share && server ? { server, ...share } : null;
}

/** The share named by a page address's "#" part. */
export function parseShare(hash: string): { id: string; key: string } | null {
  const match = /^#share=([a-f0-9]{32})\.([A-Za-z0-9_-]{43})$/.exec(hash);
  return match ? { id: match[1], key: match[2] } : null;
}

async function ask(server: string, query: string, init: RequestInit = {}): Promise<Response> {
  let reply: Response;
  try {
    reply = await fetch(`${server}relay.php?${query}`, { ...init, credentials: "omit", referrerPolicy: "no-referrer" });
  } catch {
    throw new Error(tr("The sharing server could not be reached"));
  }
  if (reply.ok) return reply;
  throw refused(reply.status);
}

function refused(status: number): Error {
  if (status === 403) return new Error(tr("The sharing server did not accept the key"));
  if (status === 404) return new Error(tr("That link has expired or sharing was stopped"));
  if (status === 413) return new Error(tr("The file is too large for the sharing server"));
  if (status === 507) return new Error(tr("The sharing server is full"));
  return new Error(tr("The sharing server had a problem"));
}

/** Told how much of an upload has left, from 0 to 1. */
export type Progress = (fraction: number) => void;

/** A POST that reports how far it has got, which `fetch` cannot. */
function upload(server: string, query: string, bytes: Uint8Array, headers: Record<string, string>, onProgress?: Progress): Promise<unknown> {
  if (!onProgress || typeof XMLHttpRequest === "undefined") return ask(server, query, send(bytes, headers)).then((r) => r.json());
  return new Promise((resolve, reject) => {
    const request = new XMLHttpRequest();
    request.open("POST", `${server}relay.php?${query}`);
    for (const [name, value] of Object.entries({ "Content-Type": "application/octet-stream", ...headers })) request.setRequestHeader(name, value);
    request.upload.onprogress = (e) => { if (e.lengthComputable) onProgress(e.loaded / e.total); };
    request.onerror = () => reject(new Error(tr("The sharing server could not be reached")));
    request.onload = () => {
      if (request.status < 200 || request.status >= 300) return reject(refused(request.status));
      try {
        resolve(JSON.parse(request.responseText));
      } catch {
        reject(new Error(tr("The sharing server had a problem")));
      }
    };
    request.send(bytes as XMLHttpRequestBodyInit);
  });
}

const send = (bytes: Uint8Array, headers: Record<string, string> = {}): RequestInit => ({
  method: "POST",
  headers: { "Content-Type": "application/octet-stream", ...headers },
  body: bytes as BodyInit,
});

const bytesOf = async (reply: Response) => new Uint8Array(await reply.arrayBuffer());

/** Whether the address is a relay, and whether it accepts the key. */
export async function ping(server: Server): Promise<void> {
  const reply = await ask(server.url, "a=ping", { headers: { "X-Share-Key": server.key } });
  const data = (await reply.json().catch(() => null)) as { ok?: boolean; key?: boolean } | null;
  if (!data?.ok) throw new Error(tr("That address is not a sharing server"));
  if (!data.key) throw new Error(tr("The sharing server did not accept the key"));
}

export async function create(server: Server, days: number, sealed: Uint8Array, onProgress?: Progress): Promise<{ id: string; token: string; expires: number }> {
  return (await upload(server.url, `a=create&days=${days}`, sealed, { "X-Share-Key": server.key }, onProgress)) as { id: string; token: string; expires: number };
}

export const fetchShare = async (server: string, id: string) => bytesOf(await ask(server, `a=get&id=${id}`));

export async function reply(server: string, id: string, sealed: Uint8Array): Promise<void> {
  await ask(server, `a=reply&id=${id}`, send(sealed));
}

export async function replies(server: string, id: string, token: string): Promise<{ n: number; time: number; size: number }[]> {
  const data = await (await ask(server, `a=replies&id=${id}`, { headers: { "X-Owner-Token": token } })).json();
  return data.replies;
}

export const fetchReply = async (server: string, id: string, token: string, n: number) =>
  bytesOf(await ask(server, `a=reply-get&id=${id}&n=${n}`, { headers: { "X-Owner-Token": token } }));

export async function stop(server: string, id: string, token: string): Promise<void> {
  await ask(server, `a=delete&id=${id}`, { method: "POST", headers: { "X-Owner-Token": token } });
}

/** Which version of the copy the link now holds. */
export const version = async (server: string, id: string) => ((await (await ask(server, `a=info&id=${id}`)).json()) as { version: number }).version;

/** Puts a newer copy behind the same link. */
export const update = async (server: string, id: string, token: string, sealed: Uint8Array, onProgress?: Progress) =>
  ((await upload(server, `a=update&id=${id}`, sealed, { "X-Owner-Token": token }, onProgress)) as { version: number }).version;

export async function putNote(server: string, id: string, who: "owner" | "guest", sealed: Uint8Array, token = ""): Promise<void> {
  await ask(server, `a=note&who=${who}&id=${id}`, send(sealed, token ? { "X-Owner-Token": token } : {}));
}

export async function getNote(server: string, id: string, who: "owner" | "guest"): Promise<Uint8Array | null> {
  const reply = await ask(server, `a=note&who=${who}&id=${id}`);
  return reply.status === 204 ? null : bytesOf(reply);
}
