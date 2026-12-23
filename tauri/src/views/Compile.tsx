import { useCallback, useEffect, useState } from "react";
import { api, onProjectChanged, PAPER_SIZES } from "../api";
import type { PageLayout, CompilePreview, CompileSettings, DocumentRow, ExportFormat } from "../api";
import { filesAvailable, pickImage, pickProjectFolder } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import { runCompile, saidCompiled } from "../shell/compiled";
import { CompileAdvanced } from "./CompileAdvanced";
import { CompileStyles } from "./CompileStyles";
import { EbookPreview } from "../preview/EbookPreview";
import { PageView } from "../preview/PagePreview";
import pv from "../preview/preview.module.css";
import css from "./views.module.css";

/** Formats are known by their labels (`export.formats`). */
const WORD = "Word (.docx)";
const LINK_FORMATS = ["PDF", "EPUB", "HTML", "Markdown", WORD];
const PAGED = ["PDF", WORD];
const STYLED = ["PDF", "EPUB", "HTML", WORD];

/** The documents inside the Front matter folder: where the contents list can be placed. */
function frontMatter(rows: DocumentRow[]): DocumentRow[] {
  const folder = rows.find((r) => r.parent === null && /front/i.test(r.title) && r.kind === "Folder");
  return folder ? rows.filter((r) => r.parent === folder.id && r.kind !== "Folder") : [];
}

const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

/** What to compile: the key `export` takes, the saved setting's name, and the label. */
const SCOPES: [string, string, () => string][] = [
  ["everything", "Everything", () => tr("Everything")],
  ["contents", "Contents", () => tr("All contents")],
  ["scripts", "Scripts", () => tr("Scripts only")],
  ["prose", "Prose", () => tr("Prose only")],
  ["front", "FrontMatter", () => tr("Front matter")],
  ["back", "BackMatter", () => tr("Back matter")],
  ["research", "Research", () => tr("Research")],
];

/** Compile: choose a format, set it up, see what goes in, and write the file through `export.run`. */
export function Compile({ rows }: { rows: DocumentRow[] }) {
  const say = useUi((s) => s.say);
  const [formats, setFormats] = useState<ExportFormat[]>([]);
  const format = useUi((u) => u.compileFormat);
  const setFormat = useUi((u) => u.setCompileFormat);
  const [s, setS] = useState<CompileSettings | null>(null);
  const [preview, setPreview] = useState<CompilePreview | null>(null);
  const [result, setResult] = useState<string[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [layout, setLayout] = useState<PageLayout | null>(null);
  const [projectCover, setProjectCover] = useState("");
  const [projectPath, setProjectPath] = useState<string | null>(null);
  const [shown, setShown] = useState(6);
  const fail = (e: Error) => say(e.message, true);

  useEffect(() => void api.exportFormats().then(setFormats, fail), []); // eslint-disable-line react-hooks/exhaustive-deps
  const load = useCallback(() => {
    void api.exportSettings(format).then(setS, fail);
    void api.projectInfo().then((p) => { setProjectCover(p.cover_image); setProjectPath(p.path); }, () => {});
    void api.exportPreview(format).then(setPreview, () => setPreview(null));
    if (PAGED.includes(format)) void api.exportLayout({ format: "PDF", from: 0, count: 80 }).then(setLayout, () => setLayout(null));
    else setLayout(null);
  }, [format]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    load();
    const stop = onProjectChanged(load);
    return () => void stop.then((f) => f());
  }, [load]);

  const set = (patch: Record<string, unknown>) => void api.exportUpdate(format, patch).then(load, fail);
  /** This format's own picture; `clear` goes back to the project cover. */
  const chooseCover = async (clear: boolean) => {
    const path = clear ? "" : await pickImage(tr("Choose a cover picture"), tr("Pictures"));
    if (path !== null) void api.setCover({ path, format }).then(load, fail);
  };
  const reset = () => void api.exportReset(format).then(load, fail);
  const front = frontMatter(rows);
  const browse = async () => {
    const dir = await pickProjectFolder(tr("Where should the file go?"));
    if (dir) set({ output_path: dir });
  };
  const compile = () => {
    if (!s) return;
    setBusy(true);
    setResult(null);
    void runCompile(format, s.output_path).then(
      (r) => { if (r) { setResult(r.files.length ? r.files : [r.path]); saidCompiled(r); } },
      fail,
    ).finally(() => setBusy(false));
  };

  const check = (key: keyof CompileSettings, label: string) => (
    <label className={css.check} key={key}>
      <input type="checkbox" checked={Boolean(s?.[key])} onChange={(e) => set({ [key]: e.target.checked })} />
      {label}
    </label>
  );
  // One binder item is a choice only agents make; show it truthfully when it is set.
  const part = s && typeof s.scope !== "string" ? s.scope.Subtree : null;
  const scopeKey = part ?? SCOPES.find(([, saved]) => saved === s?.scope)?.[0] ?? "everything";
  const paged = PAGED.includes(format);
  const kinds = preview?.kinds ?? [];
  const script = kinds.some((k) => k !== "prose");

  return (
    <section className={`${css.page} ${css.fill}`} style={{ maxWidth: 1400 }}>
      <div className={css.head}>
        <h1>{tr("Compile")}</h1>
        <p>{tr("Turn the manuscript into a file. Each format keeps its own settings.")}</p>
      </div>
      {s && (
        <div className={css.sideBySide}>
        <div className={css.optionsColumn}>
          <div className={css.cards} style={{ ["--card" as string]: "120px" }} role="radiogroup" aria-label={tr("Format")}>
            {formats.map((f) => (
              <button key={f.id} type="button" role="radio" aria-checked={f.id === format} className={css.card} data-selected={f.id === format} onClick={() => { setFormat(f.id); setResult(null); }} style={{ textAlign: "left", cursor: "pointer", borderColor: f.id === format ? "var(--accent)" : undefined }}>
                <strong>{f.id}</strong>
                <span className={css.metaLine}>.{f.extension}</span>
                <span style={{ fontSize: "var(--text-small)" }}>{f.description}</span>
              </button>
            ))}
          </div>

          <h2 className={css.group}>{tr("Destination")}</h2>
          <div className={css.card} style={{ gap: 10 }}>
            <div className={css.formRow}>
              <span>{tr("Folder")}</span>
              <input defaultValue={s.output_path} key={s.output_path} placeholder={projectPath ? `${projectPath}/exports` : tr("You will be asked where to put it")} onBlur={(e) => e.target.value !== s.output_path && set({ output_path: e.target.value })} aria-label={tr("Folder")} />
              <button type="button" onClick={() => void browse()}>{tr("Browse…")}</button>
            </div>
            <div className={css.tools} style={{ marginLeft: 0 }}>
              <button type="button" className={css.primary} disabled={busy} onClick={compile}>{busy ? tr("Compiling…") : trf("Compile {format}", { format })}</button>
            </div>
            {result && (
              <div role="status">
                <strong>{tr("Written:")}</strong>
                <ul style={{ margin: "4px 0 0", paddingLeft: 18 }}>{result.map((f) => <li key={f} style={{ wordBreak: "break-all" }}>{f}</li>)}</ul>
              </div>
            )}
          </div>
          <h2 className={css.group}>{tr("What to compile")}</h2>
          <div className={css.card} style={{ gap: 10 }}>
            <label className={css.formRow}>
              <span>{tr("Include")}</span>
              <select aria-label={tr("Include")} value={scopeKey} onChange={(e) => set({ scope: e.target.value, compile_type: "auto" })}>
                {SCOPES.map(([k, , l]) => <option key={k} value={k}>{l()}</option>)}
                {part && <option value={part}>{rows.find((r) => r.id === part)?.title || tr("Untitled")}</option>}
              </select>
            </label>
            <p className={css.muted} style={{ margin: 0, fontSize: "var(--text-small)" }}>{scopeKey === "research" ? tr("Every research note is included.") : tr("Documents with “Include in compile” switched off are left out. Research is compiled only when you choose it.")}</p>
            {kinds.length > 1 && <p className={css.muted} style={{ margin: 0, fontSize: "var(--text-small)" }}>{tr("Prose and scripts are laid out differently, so each kind gets its own file. The preview shows the first.")}</p>}
            {script && check("each_separately", tr("Write each script as its own file"))}
          </div>

          <h2 className={css.group}>{tr("Title page and table of contents")}</h2>
          <div className={css.card} style={{ gap: 6 }}>
            {check("include_title_page", tr("Title page"))}
            {check("include_toc", tr("Table of contents"))}
            {s.include_toc && (
              <>
                <label className={css.formRow}>
                  <span>{tr("Heading")}</span>
                  <input defaultValue={s.toc_title} key={s.toc_title} placeholder={tr("Contents")} onBlur={(e) => e.target.value !== s.toc_title && set({ toc_title: e.target.value })} />
                </label>
                <label className={css.formRow}>
                  <span>{tr("Entries")}</span>
                  <select value={s.toc_entries} onChange={(e) => set({ toc_entries: e.target.value })}>
                    <option value="headings">{tr("Headings")}</option>
                    <option value="titles">{tr("Titles")}</option>
                    <option value="numbered">{tr("Numbered")}</option>
                  </select>
                </label>
                <label className={css.formRow}>
                  <span>{tr("Placed")}</span>
                  <select value={s.toc_after ?? ""} aria-label={tr("Contents placed")} onChange={(e) => set({ toc_after: e.target.value })}>
                    <option value="">{tr("Right after the title page")}</option>
                    {front.map((r) => <option key={r.id} value={r.id}>{trf("After {title}", { title: r.title || tr("Untitled") })}</option>)}
                  </select>
                </label>
              </>
            )}
            {format === "EPUB" && (
              <>
                {filesAvailable() && check("include_cover", tr("Cover picture"))}
                {filesAvailable() && s.include_cover && (
                  <div className={css.tools} style={{ marginLeft: 0 }}>
                    <span className={css.muted}>
                      {s.cover_image
                        ? trf("This format uses {file}", { file: fileName(s.cover_image) })
                        : projectCover
                          ? trf("Using the project cover, {file}", { file: fileName(projectCover) })
                          : tr("No cover yet. Add one on the Project page, or pick one for this format.")}
                    </span>
                    {s.cover_image && <button type="button" onClick={() => void chooseCover(true)}>{tr("Use the project cover")}</button>}
                    <button type="button" onClick={() => void chooseCover(false)}>{tr("Choose another…")}</button>
                  </div>
                )}
              </>
            )}
            {check("include_chapter_numbers", tr("Chapter numbers"))}
            {check("include_scene_numbers", tr("Scene numbers"))}
            {check("include_synopsis", tr("Synopses"))}
            {check("include_notes", tr("Author’s notes"))}
            {format === WORD && check("include_comments", tr("Comments, for an editor to answer in Word"))}
            {LINK_FORMATS.includes(format) && check("include_hyperlinks", tr("Keep links as links"))}
            {format === "PDF" && (
              <label className={css.formRow}>
                <span>{tr("Notes print")}</span>
                <select value={s.notes_at} onChange={(e) => set({ notes_at: e.target.value })}>
                  <option value="end">{tr("At the end of each chapter")}</option>
                  <option value="foot">{tr("At the foot of the page")}</option>
                </select>
              </label>
            )}
          </div>

          {STYLED.includes(format) && <CompileStyles s={s} set={set} />}

          {paged && (
            <>
              <h2 className={css.group}>{tr("Page")}</h2>
              <div className={css.card} style={{ gap: 10 }}>
                <label className={css.formRow}>
                  <span>{tr("Paper")}</span>
                  <select value={s.paper} onChange={(e) => set({ paper: e.target.value })}>
                    {PAPER_SIZES.map(([k, l]) => <option key={k} value={k}>{l}</option>)}
                    {!PAPER_SIZES.some(([k]) => k === s.paper) && <option value={s.paper}>{tr("Custom size")}</option>}
                  </select>
                </label>
                <label className={css.formRow}>
                  <span>{tr("Font")}</span>
                  <input defaultValue={s.font} key={s.font} onBlur={(e) => e.target.value !== s.font && set({ font: e.target.value })} />
                </label>
                <label className={css.formRow}>
                  <span>{tr("Size")}</span>
                  <input type="number" min={4} max={72} step={0.5} defaultValue={s.font_size} key={s.font_size} onBlur={(e) => Number(e.target.value) !== s.font_size && set({ font_size: Number(e.target.value) })} />
                </label>
                <label className={css.formRow}>
                  <span>{tr("Line spacing")}</span>
                  <input type="number" min={0.5} max={3} step={0.05} defaultValue={s.line_spacing} key={s.line_spacing} onBlur={(e) => Number(e.target.value) !== s.line_spacing && set({ line_spacing: Number(e.target.value) })} />
                </label>
                {check("mirror_margins", tr("Book margins (inside and outside)"))}
                {check("chapters_start_right", tr("Chapters open on right-hand pages"))}
              </div>
              <CompileAdvanced s={s} set={set} />
            </>
          )}

          <div className={css.tools} style={{ marginLeft: 0 }}>
            <button type="button" onClick={reset}>{tr("Reset this format to base style")}</button>
            <span className={css.muted}>{tr("Seeds from the project-wide element styles.")}</span>
          </div>

        </div>
        <aside className={css.previewColumn} aria-label={tr("Preview")}>
          <h2 className={css.group} style={{ marginTop: 0 }}>{tr("Preview")}</h2>
          {format === "EPUB" ? (
            <EbookPreview refresh={s} />
          ) : layout ? (
            <>
              <div className={pv.grid}>
                {layout.pages.slice(0, shown).map((p) => (
                  <div key={p.index} className={pv.cell}>
                    <PageView layout={layout} page={p} />
                    <span>{trf("Page {n}", { n: p.index + 1 })}</span>
                  </div>
                ))}
              </div>
              {shown < layout.pages.length && (
                <div className={css.tools} style={{ marginLeft: 0 }}>
                  <button type="button" onClick={() => setShown(shown + 6)}>{trf("Show more pages ({n} of {total})", { n: shown, total: layout.total_pages })}</button>
                </div>
              )}
            </>
          ) : (
            <div className={css.previewPlaceholder}>
              {PAGED.includes(format) ? tr("Loading…") : trf("{format} files have no page preview.", { format })}
            </div>
          )}
        </aside>
        </div>
      )}
    </section>
  );
}
