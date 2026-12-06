// The only module that knows about Tauri (tauri-migration.md §5.11).
// Types in ./types are generated from Rust (`UPDATE_TS_BINDINGS=1 cargo test
// -p portmanteau-api --features ts --test ts_bindings`); never edit them.
import { invoke } from "@tauri-apps/api/core";
import { useProject } from "../state/project";
import type { Document } from "./types/Document";
import type { DocumentRow } from "./types/DocumentRow";
import type { ElementStyles } from "./types/ElementStyles";
import type { RichDocument } from "./types/RichDocument";

/** What every command answers; `data` is typed per command by the wrappers below. */
export interface Reply<T> {
  /** The project's revision after this command; an editor remembers the one its own save produced. */
  revision: number;
  ok: boolean;
  command: string;
  message: string;
  data: T;
}

/** The one door to the Rust core. Views never call `invoke` themselves. */
export function execute<T = unknown>(command: string, payload: object = {}): Promise<Reply<T>> {
  return invoke<Reply<T>>("execute", { command, payload });
}

/** A failed reply becomes an exception, so views handle one path. */
async function ok<T>(pending: Promise<Reply<T>>): Promise<T> {
  const reply = await pending;
  if (!reply.ok) throw new Error(reply.message);
  useProject.getState().sawOwn(reply.revision);
  return reply.data;
}

/** The fields of `project.info` the shell uses. */
export interface ProjectInfo {
  title: string;
  subtitle: string;
  author: string;
  genre: string;
  logline: string;
  words: number;
  today_words: number;
  dirty: boolean;
  path: string | null;
}

export const api = {
  projectInfo: () => ok(execute<ProjectInfo>("project.info")),
  documentList: () => ok(execute<DocumentRow[]>("document.list")),
  documentGet: (args: { id: string }) => ok(execute<Document>("document.get", args)),
  /** `content` is a whole RichDocument (§5.4); the other fields are as in the command catalogue. */
  documentUpdate: (args: { id: string; title?: string; text?: string; content?: RichDocument }) =>
    ok(execute<Document>("document.update", args)),
  stats: () => ok(execute<{ words: number; pages: number }>("stats")),
  styleGet: () => ok(execute<ElementStyles>("style.get")),
};

export { onProjectChanged } from "./events";
export type { ProjectChanged } from "./events";
export type { Document, DocumentRow, ElementStyles, RichDocument };
