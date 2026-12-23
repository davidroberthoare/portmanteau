import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { api } from "../api";
import type { EbookPreview as Book } from "../api";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import { BASE_CSS, GAP, PAD, scopedCss, sections, THEMES, type Theme } from "./ebookDom";
import css from "./ebook.module.css";

const SIZES = [0.7, 0.85, 1, 1.2, 1.45];

/**
 * A pretend e-reader showing the EPUB's own pages, as screens to turn or one long scroll.
 * `refresh` is anything that changes when the book may have (the format's settings).
 */
export function EbookPreview({ refresh }: { refresh: unknown }) {
  const say = useUi((s) => s.say);
  const [book, setBook] = useState<Book | null>(null);
  const [failed, setFailed] = useState(false);
  const [scroll, setScroll] = useState(false);
  const [theme, setTheme] = useState<Theme>("light");
  const [size, setSize] = useState(1);
  const [box, setBox] = useState({ width: 0, height: 0 });
  const [page, setPage] = useState(0);
  const [total, setTotal] = useState(1);
  const [current, setCurrent] = useState("");
  const host = useRef<HTMLDivElement>(null);
  /** The part being read, kept across a change of size, mode or text. */
  const reading = useRef({ file: "", into: 0 });

  useEffect(() => {
    let live = true;
    void api.exportEbook().then(
      (b) => { if (live) { setBook(b); setFailed(false); } },
      (e: Error) => { if (live) { setFailed(true); say(e.message, true); } },
    );
    return () => { live = false; };
  }, [refresh, say]);

  const ready = book !== null;
  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const measure = () => setBox({ width: el.clientWidth, height: el.clientHeight });
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  }, [ready]);

  const scale = SIZES[size]!;
  const width = Math.floor((box.width - 2 * PAD) / scale);
  const parts = () => {
    const root = host.current?.shadowRoot;
    return { clip: root?.querySelector<HTMLElement>(".clip"), book: root?.querySelector<HTMLElement>(".book") };
  };

  /** Where each file starts: a screen number, or a scroll position. */
  const starts = useCallback(() => {
    const { clip, book: el } = parts();
    if (!clip || !el) return [];
    const origin = (scroll ? clip : el).getBoundingClientRect();
    return [...el.querySelectorAll<HTMLElement>("section")].map((s) => {
      const rect = s.getClientRects()[0] ?? s.getBoundingClientRect();
      const at = scroll ? rect.top - origin.top + clip.scrollTop : Math.floor((rect.left - origin.left) / scale / (width + GAP) + 0.01);
      return { file: s.dataset.file ?? "", at: Math.max(0, at) };
    });
  }, [scroll, scale, width]);

  const note = useCallback((position: number) => {
    const list = starts();
    // Scroll positions can be a fraction of a pixel off; screen numbers are exact.
    const here = [...list].reverse().find((s) => s.at <= position + (scroll ? 1 : 0)) ?? list[0];
    if (!here) return;
    reading.current = { file: here.file, into: position - here.at };
    setCurrent(here.file);
  }, [starts, scroll]);

  const goPage = useCallback((n: number, count: number) => {
    const next = Math.min(Math.max(n, 0), count - 1);
    const { book: el } = parts();
    if (el) el.style.transform = `scale(${scale}) translateX(${-next * (width + GAP)}px)`;
    setPage(next);
    note(next);
  }, [scale, width, note]);

  // Draw the book, then return to the part that was being read.
  useLayoutEffect(() => {
    const el = host.current;
    if (!el || !book || box.width === 0) return;
    const root = el.shadowRoot ?? el.attachShadow({ mode: "open" });
    const { paper, ink } = THEMES[theme];
    const style = document.createElement("style");
    style.textContent = `${BASE_CSS}${scopedCss(book.css)}
.clip { background: ${paper}; } .leaf { color: ${ink}; } .imprint, .contact { color: inherit; opacity: .7; } mark { color: #111; }`;
    const screen = document.createElement("div");
    screen.style.cssText = `background:${paper};width:100%;height:100%;display:flow-root`;
    const clip = document.createElement("div");
    clip.className = scroll ? "clip scroll" : "clip paged";
    const inner = document.createElement("div");
    inner.className = "book";
    inner.append(...sections(book));
    clip.append(inner);
    screen.append(clip);
    root.replaceChildren(style, screen);
    const height = Math.floor((box.height - 2 * PAD) / scale);
    if (scroll) {
      clip.style.height = `${box.height}px`;
      inner.style.setProperty("zoom", String(scale));
    } else {
      clip.style.width = `${width * scale}px`;
      clip.style.height = `${height * scale}px`;
      inner.style.cssText = `width:${width}px;height:${height}px;column-width:${width}px;--page-height:${height}px;transform:scale(${scale})`;
    }

    let live = true;
    const kept = { ...reading.current };
    const place = () => {
      if (!live) return;
      const start = starts().find((s) => s.file === kept.file)?.at ?? 0;
      if (scroll) {
        clip.scrollTop = start + kept.into;
        note(clip.scrollTop);
      } else {
        const count = Math.max(1, Math.round((inner.scrollWidth + GAP) / (width + GAP)));
        setTotal(count);
        goPage(start + kept.into, count);
      }
    };
    place();
    // Pictures and fonts change where the screens break once they arrive.
    void Promise.allSettled([document.fonts.ready, ...[...inner.querySelectorAll("img")].map((i) => i.decode())]).then(place);
    const onScroll = () => note(clip.scrollTop);
    if (scroll) clip.addEventListener("scroll", onScroll);
    return () => { live = false; clip.removeEventListener("scroll", onScroll); };
  }, [book, scroll, theme, box.width, box.height, scale, width, starts, note, goPage]);

  const goFile = (file: string, target?: Element | null) => {
    const { clip, book: el } = parts();
    if (!clip || !el) return;
    const start = starts().find((s) => s.file === file);
    if (scroll) {
      const top = target ? target.getBoundingClientRect().top - clip.getBoundingClientRect().top + clip.scrollTop : start?.at;
      if (top !== undefined) clip.scrollTop = top;
      return note(clip.scrollTop);
    }
    const rect = target?.getClientRects()[0];
    const at = rect ? Math.floor((rect.left - el.getBoundingClientRect().left) / scale / (width + GAP) + 0.01) : start?.at;
    if (at !== undefined) goPage(at, total);
  };

  // Links inside the book turn to their place; web links go nowhere from a preview.
  const clicked = (e: React.MouseEvent) => {
    const path = e.nativeEvent.composedPath() as Element[];
    const link = path.find((n) => n instanceof Element && n.tagName === "A");
    if (link) {
      e.preventDefault();
      const [file = "", id] = (link.getAttribute("href") ?? "").split("#");
      const target = id ? host.current?.shadowRoot?.getElementById(id) : null;
      if (target) goFile(target.closest("section")?.dataset.file ?? "", target);
      else if (file.endsWith(".xhtml")) goFile(file);
      return;
    }
    if (scroll) return;
    const rect = host.current!.getBoundingClientRect();
    goPage(page + (e.clientX - rect.left < rect.width / 3 ? -1 : 1), total);
  };

  const keys = (e: KeyboardEvent) => {
    if (scroll) return;
    const step = e.key === "ArrowRight" || e.key === "PageDown" ? 1 : e.key === "ArrowLeft" || e.key === "PageUp" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    goPage(page + step, total);
  };

  if (!book) return <p className={css.note}>{failed ? tr("The e-book preview could not be made.") : tr("Loading…")}</p>;

  const contents = [
    ...(book.cover ? [{ file: "cover.xhtml", title: tr("Cover") }] : []),
    ...book.pages.map((p) => ({ file: p.file, title: p.file === "titlepage.xhtml" ? tr("Title page") : p.title || tr("Untitled") })),
  ];
  return (
    <div className={css.reader}>
      <div className={css.bar}>
        <button type="button" aria-pressed={!scroll} onClick={() => setScroll(false)}>{tr("Pages")}</button>
        <button type="button" aria-pressed={scroll} onClick={() => setScroll(true)}>{tr("Scroll")}</button>
        <button type="button" aria-label={tr("Smaller text")} disabled={size === 0} onClick={() => setSize(size - 1)}>A−</button>
        <button type="button" aria-label={tr("Larger text")} disabled={size === SIZES.length - 1} onClick={() => setSize(size + 1)}>A+</button>
        <select aria-label={tr("Screen colour")} value={theme} onChange={(e) => setTheme(e.target.value as Theme)}>
          <option value="light">{tr("Light")}</option>
          <option value="sepia">{tr("Sepia")}</option>
          <option value="dark">{tr("Dark")}</option>
        </select>
        <select aria-label={tr("Go to")} value={current} onChange={(e) => goFile(e.target.value)}>
          {contents.map((p) => <option key={p.file} value={p.file}>{p.title}</option>)}
        </select>
      </div>
      <div className={css.device}>
        <div ref={host} className={css.screen} tabIndex={0} role="document" aria-label={tr("E-reader preview")} onClick={clicked} onKeyDown={keys} />
      </div>
      {!scroll && (
        <div className={css.bar}>
          <button type="button" aria-label={tr("Previous page")} disabled={page === 0} onClick={() => goPage(page - 1, total)}>‹</button>
          <span>{trf("Screen {n} of {total}", { n: page + 1, total })}</span>
          <button type="button" aria-label={tr("Next page")} disabled={page >= total - 1} onClick={() => goPage(page + 1, total)}>›</button>
        </div>
      )}
      <p className={css.note}>{tr("This preview is approximate. E-readers may use their own fonts, sizes and styles, and break pages in different places.")}</p>
    </div>
  );
}
