// What this device remembers about links. Kept here and not in the project, so keys never
// travel inside a project file or a copy of it.
import type { Server } from "./relay";

/** A link this writer made. */
export interface Sent {
  project: string;
  reader: string;
  canEdit: boolean;
  server: string;
  id: string;
  key: string;
  /** Proves to the server that this device made the link. */
  token: string;
  /** Seconds since 1970. */
  expires: number;
  /** The newest reply already opened. */
  seen: number;
  /** What was shared, so a newer version can be sent the same way. */
  what: { documents: string[]; whole: boolean; message: string; own_comments?: boolean; attachments?: boolean };
}

/** A link someone sent to this writer. */
export interface Received {
  server: string;
  id: string;
  key: string;
  /** The project in this browser that it opened as ("" on the desktop). */
  browser: string;
  /** Which version of the copy this is. */
  version: number;
}

const read = <T>(name: string, empty: T): T => {
  try {
    return (JSON.parse(localStorage.getItem(name) ?? "null") as T | null) ?? empty;
  } catch {
    return empty;
  }
};
const write = (name: string, value: unknown) => {
  try {
    localStorage.setItem(name, JSON.stringify(value));
  } catch { /* no storage: nothing is remembered */ }
};

export const server = () => read<Server | null>("pm.share.server", null);
export const setServer = (value: Server | null) => write("pm.share.server", value);

export const sentLinks = (project: string) => read<Sent[]>("pm.share.sent", []).filter((s) => s.project === project && s.expires * 1000 > Date.now());
export const addSent = (link: Sent) => write("pm.share.sent", [...read<Sent[]>("pm.share.sent", []).filter((s) => s.id !== link.id), link]);
export const removeSent = (id: string) => write("pm.share.sent", read<Sent[]>("pm.share.sent", []).filter((s) => s.id !== id));
export const markSeen = (id: string, seen: number) => write("pm.share.sent", read<Sent[]>("pm.share.sent", []).map((s) => (s.id === id ? { ...s, seen: Math.max(seen, s.seen) } : s)));

/** By the review id inside the copy. */
export const received = (review: string) => read<Record<string, Received>>("pm.share.received", {})[review] ?? null;
export const allReceived = () => read<Record<string, Received>>("pm.share.received", {});
export const addReceived = (review: string, link: Received) => write("pm.share.received", { ...allReceived(), [review]: link });
