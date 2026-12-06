import type { AppInfo, ProjectInfo, ProjectKind } from "../api";
import { tr } from "../i18n";

/** Everything the actions need from outside, so they can be tested without a window. */
export interface Deps {
  info: () => ProjectInfo | null;
  app: () => AppInfo | null;
  projectNew: (a: { title: string; kind: ProjectKind }) => Promise<unknown>;
  projectOpen: (a: { path: string }) => Promise<unknown>;
  projectSave: (a?: { path?: string }) => Promise<unknown>;
  pickFolder: (title: string) => Promise<string | null>;
  pickSavePath: (title: string, start: string) => Promise<string | null>;
  confirm: (message: string, yes: string, no: string, title: string) => Promise<boolean>;
  /** Shows a short message in the status bar; `error` colours it. */
  say: (message: string, error?: boolean) => void;
  refresh: () => void;
}

export function projectActions(d: Deps) {
  /** True when it is safe to replace the open project. */
  async function mayReplace(): Promise<boolean> {
    if (!d.info()?.dirty) return true;
    return d.confirm(tr("The project has unsaved changes. Discard them?"), tr("Discard"), tr("Cancel"), tr("Unsaved changes"));
  }
  async function attempt(work: () => Promise<unknown>, done: string) {
    try {
      await work();
      d.say(done);
      d.refresh();
    } catch (e) {
      d.say((e as Error).message, true);
    }
  }
  return {
    async newProject(title: string, kind: ProjectKind) {
      if (!(await mayReplace())) return;
      await attempt(() => d.projectNew({ title: title.trim() || tr("Untitled"), kind }), tr("Project created"));
    },
    async openFolder() {
      if (!(await mayReplace())) return;
      const path = await d.pickFolder(tr("Open a project folder"));
      if (path) await attempt(() => d.projectOpen({ path }), tr("Project opened"));
    },
    async openPath(path: string) {
      if (!(await mayReplace())) return;
      await attempt(() => d.projectOpen({ path }), tr("Project opened"));
    },
    async saveAs() {
      const start = d.app()?.save_draft ?? "";
      const path = await d.pickSavePath(tr("Save the project"), start);
      if (path) await attempt(() => d.projectSave({ path }), tr("Project saved"));
    },
    async save() {
      if (d.info()?.path) await attempt(() => d.projectSave(), tr("Project saved"));
      else await this.saveAs();
    },
  };
}
