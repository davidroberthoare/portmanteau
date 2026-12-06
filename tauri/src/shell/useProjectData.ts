import { useCallback, useEffect, useState } from "react";
import { api, onProjectChanged } from "../api";
import type { DocumentRow, ProjectInfo } from "../api";

export interface ProjectData {
  info: ProjectInfo | null;
  rows: DocumentRow[];
  pages: number | null;
  error: string | null;
}

/** Loads what the shell shows and reloads whenever the project changes (§5.3). */
export function useProjectData(): ProjectData {
  const [data, setData] = useState<ProjectData>({ info: null, rows: [], pages: null, error: null });
  const load = useCallback(() => {
    Promise.all([api.projectInfo(), api.documentList(), api.stats()]).then(
      ([info, rows, stats]) => setData({ info, rows, pages: stats.pages, error: null }),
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
  return data;
}
