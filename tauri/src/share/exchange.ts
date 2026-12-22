// What both ends do with a link: fetch the copy behind it, send a newer one, and tell each
// other which chapter they are on.
import { api } from "../api";
import { transport } from "../api/transport";
import { toBase64, fromBase64 } from "../web/files";
import { decrypt, encrypt, fetchShare, getNote, putNote, update, version } from "./relay";
import { addReceived, received, type Sent } from "./store";

export interface Link {
  server: string;
  id: string;
  key: string;
}

/** The copy behind a link, decrypted, with the version it is. */
export async function fetchCopy(link: Link): Promise<{ data: string; version: number }> {
  const at = await version(link.server, link.id);
  return { data: toBase64(await decrypt(link.key, "share", await fetchShare(link.server, link.id))), version: at };
}

/** Remembers that the open project came from this link, so what is sent back goes there. */
export async function rememberOpened(link: Link, at: number) {
  const info = await api.projectInfo();
  // In the browser a project is kept under its own id.
  if (info.review) addReceived(info.review.id, { server: link.server, id: link.id, key: link.key, browser: transport().projects ? info.id : "", version: at });
}

/** Whether the link now holds something newer than the copy with this review id. */
export async function newerThan(review: string): Promise<boolean> {
  const link = received(review);
  return !!link && (await version(link.server, link.id).catch(() => 0)) > link.version;
}

/** Makes a fresh copy of what was shared and puts it behind the same link. */
export async function sendLatest(link: Sent, existing: Set<string>, onProgress?: (fraction: number) => void) {
  const made = await api.reviewShareData({
    reader: link.reader,
    can_edit: link.canEdit,
    whole: link.what.whole,
    message: link.what.message,
    own_comments: link.what.own_comments,
    attachments: link.what.attachments,
    documents: link.what.documents.filter((id) => existing.has(id)),
  });
  await update(link.server, link.id, link.token, await encrypt(link.key, "share", fromBase64(made.data)), onProgress);
}

/** One side of an editing link, for "working on" notes. */
export interface Channel extends Link {
  who: "owner" | "guest";
  token: string;
  /** What this side is called in the other's window. */
  name: string;
  /** Only chapters the other side has are mentioned; null means all of them. */
  shared: string[] | null;
}

export interface Note {
  name: string;
  doc: string;
  /** Seconds since 1970. */
  at: number;
}

export async function leaveNote(channel: Channel, doc: string) {
  if (channel.shared && !channel.shared.includes(doc)) return;
  const note: Note = { name: channel.name, doc, at: Math.floor(Date.now() / 1000) };
  const sealed = await encrypt(channel.key, channel.who === "owner" ? "note-owner" : "note-guest", new TextEncoder().encode(JSON.stringify(note)));
  await putNote(channel.server, channel.id, channel.who, sealed, channel.token);
}

export async function readNote(channel: Channel): Promise<Note | null> {
  const other = channel.who === "owner" ? "guest" : "owner";
  const sealed = await getNote(channel.server, channel.id, other);
  if (!sealed) return null;
  const note = JSON.parse(new TextDecoder().decode(await decrypt(channel.key, `note-${other}`, sealed))) as Partial<Note>;
  if (typeof note.name !== "string" || typeof note.doc !== "string" || typeof note.at !== "number") return null;
  return { name: note.name.slice(0, 80), doc: note.doc, at: note.at };
}
