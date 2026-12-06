import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import { api } from "./index";
import { useProject } from "../state/project";

describe("api bridge", () => {
  beforeEach(() => invoke.mockReset());

  it("sends the command and payload through the one execute door", async () => {
    invoke.mockResolvedValue({ revision: 4, ok: true, command: "document.get", message: "Document", data: { id: "d1" } });
    const doc = await api.documentGet({ id: "d1" });
    expect(invoke).toHaveBeenCalledWith("execute", { command: "document.get", payload: { id: "d1" } });
    expect(doc).toEqual({ id: "d1" });
    expect(useProject.getState().own.has(4)).toBe(true);
  });

  it("turns a failed reply into an error with the command's message", async () => {
    invoke.mockResolvedValue({ revision: 4, ok: false, command: "document.get", message: "Document not found", data: null });
    await expect(api.documentGet({ id: "nope" })).rejects.toThrow("Document not found");
  });
});
