import { create } from "zustand";
import { checkForUpdate, type UpdateInfo, updatesSupported } from "../api/updates";
import { useSettings } from "./settings";

const DAY = 24 * 60 * 60;

interface UpdateState {
  available: UpdateInfo | null;
  checking: boolean;
  dialogOpen: boolean;
  open: (v: boolean) => void;
  /** The writer asked: always checks, and reports the outcome (`error` when GitHub could not be reached). */
  checkNow: () => Promise<"available" | "current" | "error">;
  /** At start-up: once a day at most, only if the writer allows it, and quietly. */
  checkQuietly: () => Promise<void>;
  skip: () => void;
}

async function record(skipped?: string | null) {
  const settings = useSettings.getState().settings;
  if (!settings) return;
  await useSettings.getState().update({
    updates: { ...settings.updates, last_checked: Math.floor(Date.now() / 1000), ...(skipped !== undefined ? { skipped_version: skipped } : {}) },
  });
}

export const useUpdate = create<UpdateState>((set, get) => ({
  available: null,
  checking: false,
  dialogOpen: false,
  open: (dialogOpen) => set({ dialogOpen }),
  checkNow: async () => {
    if (!updatesSupported()) return "current";
    set({ checking: true });
    try {
      const found = await checkForUpdate();
      await record();
      set({ available: found, checking: false });
      return found ? "available" : "current";
    } catch {
      set({ checking: false });
      return "error";
    }
  },
  checkQuietly: async () => {
    const settings = useSettings.getState().settings;
    if (!updatesSupported() || !settings?.updates.auto_check) return;
    const last = settings.updates.last_checked;
    if (last && Date.now() / 1000 - last < DAY) return;
    try {
      const found = await checkForUpdate();
      await record();
      // A version the writer chose to skip stays quiet (the menu still offers it).
      set({ available: found && found.version !== settings.updates.skipped_version ? found : null });
    } catch {
      /* offline or GitHub unreachable: nothing to say */
    }
  },
  skip: () => {
    const found = get().available;
    if (found) void record(found.version);
    set({ available: null, dialogOpen: false });
  },
}));
