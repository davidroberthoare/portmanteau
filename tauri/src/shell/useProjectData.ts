import { useCallback, useEffect, useState } from "react";
import { api, onProjectChanged } from "../api";
import { useUi } from "../state/ui";
import type { AppInfo, DocumentRow, ProjectInfo } from "../api";

export interface ProjectData {
  info: ProjectInfo | null;
  rows: DocumentRow[];
  pages: number | null;
  app: AppInfo | null;
  error: string | null;
  refresh: () => void;
}

/** Loads what the shell shows and reloads whenever the project changes (§5.3). */
export function useProjectData(): ProjectData {
  const [data, setData] = useState<Omit<ProjectData, "refresh">>({ info: null, rows: [], pages: null, app: null, error: null });
  const load = useCallback(() => {
    Promise.all([api.projectInfo(), api.documentList(), api.stats(), api.appInfo()]).then(
      ([info, rows, stats, app]) => {
        setData({ info, rows, pages: stats.pages, app, error: null });
        if (app.notice) useUi.getState().say(app.notice, true);
      },
      (e: Error) => setData((d) => ({ ...d, error: e.message })),
    );
  }, []);
  useEffect(() => {
    load();
    const stop = onProjectChanged(load);
    return () => {
      void stop.then((f) => f());
    };
  }, [load]);
  return { ...data, refresh: load };
}
