import { create } from "zustand";

/** The parts of the built-in guide to sharing. */
export type HelpTopic = "start" | "send" | "reader" | "back" | "rounds" | "links" | "word" | "server" | "privacy";

/** Which part of the guide is showing, if it is open. */
export const useHelp = create<{ topic: HelpTopic | null; show: (topic: HelpTopic) => void; hide: () => void }>((set) => ({
  topic: null,
  show: (topic) => set({ topic }),
  hide: () => set({ topic: null }),
}));
