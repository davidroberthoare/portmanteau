import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import type { ImportPreview } from "../api";
import { pickFile } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import css from "./Shell.module.css";
import imp from "./import.module.css";

const FORMATS: [string, () => string][] = [
  ["", () => tr("Automatic")],
  ["fountain", () => tr("Fountain")],
  ["fdx", () => tr("Final Draft (FDX)")],
  ["docx", () => tr("Word (DOCX)")],
  ["text", () => tr("Plain text")],
];
const TARGETS = ["auto", "skip", "title", "heading:1", "heading:2", "heading:3", "style:body"];
const targetLabel = (t: string) =>
  t === "auto" ? tr("Automatic") : t === "skip" ? tr("Leave out") : t === "title" ? tr("Title") : t === "style:body" ? tr("Body text") : t.startsWith("heading:") ? trf("Heading {n}", { n: t.slice(8) }) : t.startsWith("new:") ? trf("New style “{name}”", { name: t.slice(4) }) : t;

/** Import with a review step: read the file, show what would be added, let the writer adjust, then add it. */
export function ImportDialog() {
  const open = useUi((s) => s.importOpen);
  const setOpen = useUi((s) => s.setImportOpen);
  const say = useUi((s) => s.say);
  const ref = useRef<HTMLDialogElement>(null);
  const [path, setPath] = useState("");
  const [format, setFormat] = useState("");
  const [split, setSplit] = useState(true);
  const [styleMap, setStyleMap] = useState<Record<string, string>>({});
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [error, setError] = useState("");
  const [include, setInclude] = useState<boolean[]>([]);
  const [titles, setTitles] = useState<string[]>([]);
  const [characters, setCharacters] = useState(false);
  const [details, setDetails] = useState(true);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }, [open]);
  useEffect(() => {
    if (!open || !path) return;
    let alive = true;
    void api.importPreview({ path, format, split, style_map: styleMap }).then(
      (p) => {
        if (!alive) return;
        setPreview(p);
        setError("");
        setInclude(p.documents.map(() => true));
        setTitles(p.documents.map((d) => d.title));
      },
      (e: Error) => { if (alive) { setPreview(null); setError(e.message); } },
    );
    return () => { alive = false; };
  }, [open, path, format, split, styleMap]);

  const close = () => { setOpen(false); setPath(""); setPreview(null); setError(""); setStyleMap({}); };
  const choose = async () => {
    const p = await pickFile(tr("Choose a file to import"));
    if (p) { setStyleMap({}); setPath(p); }
  };
  const count = include.filter(Boolean).length;
  const run = () => {
    if (!preview) return;
    setBusy(true);
    void api.importRun({ path, format, split, style_map: styleMap, documents: include.map((inc, i) => ({ include: inc, title: titles[i] ?? "" })), add_characters: characters, fill_details: details }).then(
      (r) => { say(r.message); close(); },
      (e: Error) => say(e.message, true),
    ).finally(() => setBusy(false));
  };
  return (
    <dialog ref={ref} className={`${css.dialog} ${imp.window}`} onClose={() => setOpen(false)} aria-label={tr("Import")}>
      <h2 style={{ margin: 0 }}>{tr("Import")}</h2>
      <div className={imp.body}>
        <div className={css.row2}>
          <input defaultValue={path} key={path} placeholder={tr("Type a path or press Browse")} aria-label={tr("File")} onBlur={(e) => e.target.value !== path && setPath(e.target.value.trim())} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
          <button type="button" onClick={() => void choose()}>{tr("Browse…")}</button>
        </div>
        <label className={css.field}>
          <span>{tr("How to read it")}</span>
          <select value={format} onChange={(e) => setFormat(e.target.value)}>
            {FORMATS.map(([k, l]) => <option key={k} value={k}>{l()}</option>)}
          </select>
        </label>
        <label className={css.check}><input type="checkbox" checked={split} onChange={(e) => setSplit(e.target.checked)} />{tr("Split into chapters where the file has headings")}</label>
        {error && <p className={css.messageError} role="alert">{error}</p>}
        {preview && (
          <>
            <p className={css.muted}>{trf("{format}: {n} documents found", { format: preview.format, n: preview.documents.length })}</p>
            {preview.warnings.length > 0 && <ul className={imp.warn}>{preview.warnings.map((w) => <li key={w}>{w}</li>)}</ul>}
            <h3>{tr("Documents to add")}</h3>
            <ul className={imp.docs}>
              {preview.documents.map((d, i) => (
                <li key={d.index}>
                  <input type="checkbox" checked={include[i] ?? true} aria-label={trf("Add “{title}”", { title: d.title })} onChange={(e) => setInclude(include.map((v, j) => (j === i ? e.target.checked : v)))} />
                  <input value={titles[i] ?? ""} aria-label={tr("Title")} onChange={(e) => setTitles(titles.map((v, j) => (j === i ? e.target.value : v)))} />
                  <span className={css.muted}>{trf("{n} words", { n: d.words })}</span>
                </li>
              ))}
            </ul>
            {preview.styles.length > 0 && (
              <>
                <h3>{tr("Paragraph styles in the file")}</h3>
                <table className={imp.styles}>
                  <tbody>
                    {preview.styles.map((s) => {
                      const current = styleMap[s.name] ?? s.target;
                      const options = TARGETS.includes(current) ? TARGETS : [...TARGETS, current];
                      return (
                        <tr key={s.name}>
                          <th scope="row">{s.name}</th>
                          <td className={css.muted}>{trf("{n} paragraphs", { n: s.count })}</td>
                          <td>
                            <select value={current} aria-label={trf("What “{name}” becomes", { name: s.name })} onChange={(e) => setStyleMap({ ...styleMap, [s.name]: e.target.value })}>
                              {options.map((t) => <option key={t} value={t}>{targetLabel(t)}</option>)}
                            </select>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </>
            )}
            <label className={css.check}><input type="checkbox" checked={details} onChange={(e) => setDetails(e.target.checked)} />{tr("Fill in empty project details (title, author, contact) from the file")}</label>
            <label className={css.check}><input type="checkbox" checked={characters} onChange={(e) => setCharacters(e.target.checked)} />{tr("Add the characters it names to the Database")}</label>
          </>
        )}
      </div>
      <div className={css.buttons}>
        <button type="button" onClick={close}>{tr("Cancel")}</button>
        <button type="button" className={css.primary} disabled={!preview || count === 0 || busy} onClick={run}>{trf("Add {n} documents", { n: count })}</button>
      </div>
    </dialog>
  );
}
