import type { Editor } from "@tiptap/react";

/** The page editor in the Write view, so menus outside it (Edit › Undo) can reach it. */
let main: Editor | null = null;
export const setMainEditor = (e: Editor | null) => { main = e; };
export const mainEditor = () => (main && !main.isDestroyed ? main : null);
