import { create } from "zustand";

/** The newest project revision this window has seen, from replies and events. */
interface ProjectState {
  revision: number;
  /** Revisions produced by this window's own commands; their events are not news. */
  own: Set<number>;
  sawOwn: (revision: number) => void;
  /** Returns true when an event is a change made by someone else (reload what you show). */
  sawEvent: (revision: number) => boolean;
}

export const useProject = create<ProjectState>((set, get) => ({
  revision: 0,
  own: new Set(),
  sawOwn: (revision) =>
    set((s) => ({ revision: Math.max(s.revision, revision), own: new Set(s.own).add(revision) })),
  sawEvent: (revision) => {
    const foreign = !get().own.has(revision);
    set((s) => {
      const own = new Set(s.own);
      own.delete(revision);
      return { revision: Math.max(s.revision, revision), own };
    });
    return foreign;
  },
}));
