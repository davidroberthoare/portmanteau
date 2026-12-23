import { expect, test, vi } from "vitest";
import type { ProjectInfo } from "../api";
import { firstPage, projectActions, type Deps } from "./projectActions";

function setup(over: { dirty?: boolean; path?: string | null; answer?: boolean; picked?: string | null; fail?: boolean } = {}) {
  const calls: string[] = [];
  const say = vi.fn();
  const deps: Deps = {
    info: () => ({ dirty: over.dirty ?? false, path: over.path ?? null }) as ProjectInfo,
    app: () => ({ recent: [], save_draft: "/home/x/Portmanteau/book.portmanteau/", welcome: false, notice: null, version: "0", options: { view: null, doc: null, theme: null, shots: true } }),
    projectNew: async (a) => void calls.push(`new ${a.title} ${a.kind} ${a.starter_pages?.length ?? 0}`),
    projectOpen: async (a) => {
      if (over.fail) throw new Error("not a project");
      calls.push(`open ${a.path}`);
    },
    projectSave: async (a) => void calls.push(`save ${a?.path ?? "here"}`),
    pickFolder: async () => over.picked ?? null,
    pickSavePath: async () => over.picked ?? null,
    confirm: async () => over.answer ?? false,
    say,
    refresh: () => calls.push("refresh"),
    projectPack: async (a) => void calls.push(`pack ${a.path}`),
    projectOpenZip: async (a) => void calls.push(`unzip ${a.path} -> ${a.folder}`),
    pickZip: async () => "/in/book.zip",
  };
  return { actions: projectActions(deps), calls, say };
}

test("a new project is created with a title and kind", async () => {
  const { actions, calls } = setup();
  await actions.newProject("  My Book ", "Novel");
  expect(calls).toEqual(["new My Book Novel 4", "refresh"]);
});

test("unsaved changes are protected until the writer agrees", async () => {
  const no = setup({ dirty: true, answer: false, picked: "/p" });
  await no.actions.openFolder();
  expect(no.calls).toEqual([]);
  const yes = setup({ dirty: true, answer: true, picked: "/p" });
  await yes.actions.openFolder();
  expect(yes.calls).toEqual(["open /p", "refresh"]);
});

test("cancelling the folder picker does nothing", async () => {
  const { actions, calls } = setup({ picked: null });
  await actions.openFolder();
  expect(calls).toEqual([]);
});

test("save goes to the project folder, or asks where when there is none", async () => {
  const saved = setup({ path: "/p" });
  await saved.actions.save();
  expect(saved.calls).toEqual(["save here", "refresh"]);
  const fresh = setup({ path: null, picked: "/new.portmanteau" });
  await fresh.actions.save();
  expect(fresh.calls).toEqual(["save /new.portmanteau", "refresh"]);
});

test("a failure is shown as an error and nothing refreshes", async () => {
  const { actions, calls, say } = setup({ fail: true });
  await actions.openPath("/bad");
  expect(calls).toEqual([]);
  expect(say).toHaveBeenCalledWith("not a project", true);
});

test("a project can be exported to a zip and opened from one", async () => {
  const out = setup({ picked: "/out/book.zip" });
  await out.actions.packZip();
  expect(out.calls).toEqual(["pack /out/book.zip", "refresh"]);
  const into = setup({ picked: "/new/folder" });
  await into.actions.openZip();
  expect(into.calls).toEqual(["unzip /in/book.zip -> /new/folder", "refresh"]);
  const cancelled = setup({ picked: null });
  await cancelled.actions.openZip();
  expect(cancelled.calls).toEqual([]);
});

test("scripts start with a first page, books with a blank one", () => {
  expect(firstPage("Television")?.paragraphs.map((p) => p.style)).toEqual(["transition", "scene-heading", "action"]);
  expect(firstPage("Theatre")?.paragraphs.map((p) => p.style)).toEqual(["act", "scene", "stage-direction"]);
  expect(firstPage("Novel")).toBeUndefined();
  expect(firstPage("Mixed")).toBeUndefined();
});

test("only books get starter pages", async () => {
  const { actions, calls } = setup();
  await actions.newProject("Play", "Theatre");
  expect(calls[0]).toBe("new Play Theatre 0");
});
