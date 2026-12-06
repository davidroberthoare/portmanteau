// The only module that knows about Tauri (tauri-migration.md §5.11).
import { invoke } from "@tauri-apps/api/core";

export interface ApiResponse<T = unknown> {
  ok: boolean;
  command: string;
  message: string;
  data: T;
}

/** The one door to the Rust core. Views never call `invoke` themselves. */
export function execute<T = unknown>(command: string, payload: object = {}): Promise<ApiResponse<T>> {
  return invoke<ApiResponse<T>>("execute", { command, payload });
}

export const api = {
  projectInfo: () => execute<Record<string, unknown>>("project.info"),
};
