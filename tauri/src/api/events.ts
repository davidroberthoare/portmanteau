import { transport, type ProjectChanged } from "./transport";

export type { ProjectChanged };

/**
 * Call `handler` whenever the project changes, whoever changed it: this window,
 * an MCP edit, search-and-replace, a restore. Returns a function that stops listening.
 */
export function onProjectChanged(handler: (change: ProjectChanged) => void): Promise<() => void> {
  return transport().onProjectChanged(handler);
}
