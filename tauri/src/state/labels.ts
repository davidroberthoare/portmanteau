import { create } from "zustand";

export const DEFAULT_LABELS = ["Opening", "Development", "Reveal", "Script", "Stage"];

/** The open project's label list (the Shell keeps it current); every label picker reads it from here. */
export const useLabels = create<{ labels: string[]; set: (labels: string[]) => void }>((set) => ({ labels: DEFAULT_LABELS, set: (labels) => set({ labels }) }));
