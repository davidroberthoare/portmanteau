import type { AppInfo, ProjectInfo, ProjectKind } from "../api";
import { tr } from "../i18n";

export interface StarterPage { front: boolean; title: string; text: string; include: boolean }

/** The first document of a new script, already laid out. */
export interface FirstPage { title: string; paragraphs: { style: string; text: string }[] }

export function firstPage(kind: ProjectKind): FirstPage | undefined {
  if (kind === "Film" || kind === "Television") {
    return { title: tr("Scene 1"), paragraphs: [
      { style: "transition", text: tr("FADE IN:") },
      { style: "scene-heading", text: tr("INT/EXT. LOCATION") },
      { style: "action", text: tr("Action...") },
    ] };
  }
  if (kind === "Theatre") {
    return { title: tr("Scene 1"), paragraphs: [
      { style: "act", text: tr("Act 1") },
      { style: "scene", text: tr("Scene 1") },
      { style: "stage-direction", text: tr("Lights up.") },
    ] };
  }
  // A novel opens on a blank chapter, which the core makes by itself.
  return undefined;
}

/** The pages a new book starts with in its front and back matter (skeletons to edit). */
export function starterPages(kind: ProjectKind): StarterPage[] {
  if (kind !== "Novel" && kind !== "Mixed") return [];
  return [
    { front: true, title: tr("Copyright"), text: tr("Copyright © [Year] [Author name]\nAll rights reserved. No part of this book may be reproduced in any form without written permission from the copyright holder, except for brief quotations in a review.\n[Publisher name]\n[Publisher address or website]\nFirst edition: [Month Year]\nISBN: [ISBN]\nCover design: [Name]"), include: true },
    { front: true, title: tr("Dedication"), text: tr("For [name]"), include: false },
    { front: false, title: tr("Acknowledgements"), text: tr("With thanks to [names]."), include: false },
    { front: false, title: tr("About the author"), text: tr("[Author name] is [a short biography]."), include: false },
  ];
}

/** Everything the actions need from outside, so they can be tested without a window. */
export interface Deps {
  info: () => ProjectInfo | null;
  app: () => AppInfo | null;
  projectNew: (a: { title: string; kind: ProjectKind; starter_pages?: StarterPage[]; first_page?: FirstPage }) => Promise<unknown>;
  projectOpen: (a: { path: string }) => Promise<unknown>;
  projectSave: (a?: { path?: string }) => Promise<unknown>;
  pickFolder: (title: string) => Promise<string | null>;
  pickSavePath: (title: string, start: string) => Promise<string | null>;
  confirm: (message: string, yes: string, no: string, title: string) => Promise<boolean>;
  /** Shows a short message in the status bar; `error` colours it. */
  say: (message: string, error?: boolean) => void;
  projectPack?: (a: { path: string }) => Promise<unknown>;
  projectOpenZip?: (a: { path: string; folder: string }) => Promise<unknown>;
  projectOpenData?: (a: { data: string; folder: string }) => Promise<unknown>;
  /** The projects kept in the browser; absent on the desktop. */
  projects?: () => unknown;
  pickZip?: (title: string) => Promise<string | null>;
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
      await attempt(() => d.projectNew({ title: title.trim() || tr("Untitled"), kind, starter_pages: starterPages(kind), first_page: firstPage(kind) }), tr("Project created"));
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
    /** File › Export project as zip…: one file with the project and its attachments. */
    async packZip() {
      const info = d.info();
      const start = `${(info?.title || tr("Untitled")).replace(/[\\/:*?"<>|]/g, "-")}.portmanteau.zip`;
      const path = await d.pickSavePath(tr("Export the project as a zip file"), start);
      if (path && d.projectPack) await attempt(() => d.projectPack!({ path }), tr("Project exported"));
    },
    /** File › Open project zip…: unpacks into a new folder, which then opens. */
    async openZip() {
      if (!(await mayReplace()) || !d.pickZip || !d.projectOpenZip) return;
      const zip = await d.pickZip(tr("Open a project zip file"));
      if (!zip) return;
      const folder = await d.pickSavePath(tr("Unpack the project into a new folder"), zip.replace(/\.zip$/i, ""));
      if (folder) await attempt(() => d.projectOpenZip!({ path: zip, folder }), tr("Project opened"));
    },
    /** A copy fetched by link, opened as its own project; false if the writer backed out. */
    async openCopy(data: string): Promise<boolean> {
      if (!(await mayReplace()) || !d.projectOpenData) return false;
      // In the browser each project has its own place; on the desktop the writer chooses a folder.
      const folder = d.projects?.() ? "" : await d.pickSavePath(tr("Unpack the project into a new folder"), "shared.portmanteau");
      if (folder === null) return false;
      try {
        await d.projectOpenData({ data, folder });
      } catch (e) {
        d.say((e as Error).message, true);
        return false;
      }
      d.refresh();
      return true;
    },
    async save() {
      if (d.info()?.path) await attempt(() => d.projectSave(), tr("Project saved"));
      else await this.saveAs();
    },
  };
}
