import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Sent by the bridge after any command that changed the project (§5.3). */
export interface ProjectChanged {
  revision: number;
  command: string;
}

/**
 * Call `handler` whenever the project changes, whoever changed it: this window,
 * an MCP edit, search-and-replace, a restore. Returns a function that stops listening.
 */
export async function onProjectChanged(handler: (change: ProjectChanged) => void): Promise<UnlistenFn> {
  return listen<ProjectChanged>("project-changed", (event) => handler(event.payload));
}
