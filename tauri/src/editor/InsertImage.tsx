import { Selection } from "@tiptap/pm/state";
import type { Editor } from "@tiptap/react";
import { useState } from "react";
import { api, type ImageObject, type StyleSheet } from "../api";
import { pickImage } from "../api/dialogs";
import { tr } from "../i18n";
import { Dialog } from "../shell/Dialog";
import { useUi } from "../state/ui";
import css from "./editor.module.css";
import { PICTURE_WIDTHS } from "./ObjectBar";


/** Puts a stored picture at the caret, on a paragraph of its own when `own`. */
export function placeImage(editor: Editor, sheet: StyleSheet, image: ImageObject, own: boolean) {
  const node = { type: "image", attrs: { assetId: image.asset_id, altText: image.alt_text, caption: image.caption, width: image.width ?? null, height: image.height ?? null, align: image.align ?? "center", wrap: image.wrap ?? false, padding: image.padding ?? 10 } };
  const chain = editor.chain().focus();
  if (own) {
    // The picture gets a paragraph of its own: split around the caret, then step into the middle one.
    if (editor.state.selection.$from.parent.content.size > 0) {
      chain.splitBlock().splitBlock().command(({ tr: t }) => {
        t.setSelection(Selection.near(t.doc.resolve(t.selection.from - 2)));
        return true;
      });
    }
    if (sheet.styles.some((st) => st.id === "image")) chain.updateAttributes("paragraph", { styleId: "image" });
  }
  chain.insertContent(node).run();
}

/** A picture on the clipboard (a screenshot, a copied image) becomes a stored picture at the caret. */
export async function pastePicture(editor: Editor, sheet: StyleSheet, file: File) {
  const bytes = new Uint8Array(await file.arrayBuffer());
  let text = "";
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  const extension = file.type === "image/jpeg" ? "jpg" : "png";
  const { image } = await api.imageAdd({ data: btoa(text), extension, standalone: true, width: 324 });
  placeImage(editor, sheet, image, true);
}

/** Insert › Image: copies the file into the project, then places it at the caret. */
export function InsertImage({ editor, sheet, onClose }: { editor: Editor; sheet: StyleSheet; onClose: () => void }) {
  const say = useUi((s) => s.say);
  const [path, setPath] = useState("");
  const [alt, setAlt] = useState("");
  const [caption, setCaption] = useState("");
  const [own, setOwn] = useState(true);
  const [width, setWidth] = useState(324);
  const [error, setError] = useState("");
  const browse = async () => {
    const picked = await pickImage(tr("Choose a picture"), tr("Pictures"));
    if (picked) setPath(picked);
  };
  const insert = async () => {
    if (!path.trim()) return setError(tr("Choose a picture file."));
    try {
      const { image } = await api.imageAdd({ path, standalone: own, width, alt_text: alt, caption });
      placeImage(editor, sheet, image, own);
      onClose();
    } catch (e) {
      setError((e as Error).message);
      say((e as Error).message, true);
    }
  };
  return (
    <Dialog title={tr("Insert image")} onClose={onClose}>
      <form onSubmit={(e) => { e.preventDefault(); void insert(); }} className={css.linkForm} style={{ flexDirection: "column" }}>
        <div className={css.linkForm}>
          <input value={path} onChange={(e) => setPath(e.target.value)} placeholder="/path/to/image.png" aria-label={tr("Image file")} />
          <button type="button" onClick={() => void browse()}>{tr("Browse…")}</button>
        </div>
        <input value={alt} onChange={(e) => setAlt(e.target.value)} placeholder={tr("Describe the image")} aria-label={tr("Alt text")} />
        <input value={caption} onChange={(e) => setCaption(e.target.value)} placeholder={tr("Caption")} aria-label={tr("Caption")} />
        <label><input type="checkbox" checked={own} onChange={(e) => setOwn(e.target.checked)} /> {tr("Place on its own paragraph")}</label>
        <select value={width} disabled={!own} onChange={(e) => setWidth(Number(e.target.value))} aria-label={tr("Size on the page")}>
          {PICTURE_WIDTHS.map(([name, w]) => <option key={w} value={w}>{tr(name)}</option>)}
        </select>
        {error && <p role="alert">{error}</p>}
        <button type="submit">{tr("Insert image")}</button>
      </form>
    </Dialog>
  );
}
