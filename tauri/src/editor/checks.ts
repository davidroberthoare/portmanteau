// Spelling and grammar marks as ProseMirror decorations (migration plan §5.6). The marks are
// never part of the document: they live in plugin state, follow the text as it is edited and
// are replaced paragraph by paragraph when a new check answers.
import { Extension } from "@tiptap/core";
import type { Node as PmNode } from "@tiptap/pm/model";
import { Plugin, PluginKey, type Transaction } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import { byteRangeToPm } from "./positions";

export type CheckKind = "spelling" | "grammar";

export interface Issue {
  kind: CheckKind;
  from: number;
  to: number;
  /** The text the mark sits on. */
  word: string;
  /** Grammar: what is wrong. */
  message?: string;
  /** Grammar: replacement texts. */
  fixes?: string[];
}

/** What the checker answers for one paragraph: byte offsets within its plain text. */
export interface RawIssue {
  paragraph: number;
  start: number;
  end: number;
  word: string;
  message?: string;
  fixes?: string[];
}

export const checksKey = new PluginKey<Issue[]>("checks");

type Meta = { replace: { kind: CheckKind; paragraphs: number[] | "all"; issues: Issue[] } } | { drop: Issue };

/** Turns the checker's byte ranges into positions in `doc`. */
export function toIssues(doc: PmNode, kind: CheckKind, raw: RawIssue[]): Issue[] {
  return raw.map((r) => ({ kind, ...byteRangeToPm(doc, r.paragraph, r.start, r.end), word: r.word, message: r.message, fixes: r.fixes })).filter((i) => i.to > i.from);
}

/** The paragraph numbers a transaction touched, in the document after it. */
export function touchedParagraphs(tr: Transaction): number[] {
  const found = new Set<number>();
  for (const map of tr.mapping.maps) {
    map.forEach((_a, _b, start, end) => {
      tr.doc.forEach((node, offset, i) => {
        if (offset <= end && offset + node.nodeSize >= start) found.add(i);
      });
    });
  }
  return [...found].sort((a, b) => a - b);
}

function paragraphRange(doc: PmNode, index: number): [number, number] {
  let from = 0;
  for (let i = 0; i < index && i < doc.childCount; i++) from += doc.child(i).nodeSize;
  return [from, from + (doc.maybeChild(index)?.nodeSize ?? 0)];
}

export const Checks = Extension.create({
  name: "checks",
  addProseMirrorPlugins() {
    return [
      new Plugin<Issue[]>({
        key: checksKey,
        state: {
          init: () => [],
          apply(tr, issues) {
            let next = tr.docChanged ? issues.map((i) => ({ ...i, from: tr.mapping.map(i.from, 1), to: tr.mapping.map(i.to, -1) })).filter((i) => i.to > i.from) : issues;
            const meta = tr.getMeta(checksKey) as Meta | undefined;
            if (meta && "replace" in meta) {
              const { kind, paragraphs, issues: fresh } = meta.replace;
              const ranges = paragraphs === "all" ? null : paragraphs.map((p) => paragraphRange(tr.doc, p));
              next = next.filter((i) => i.kind !== kind || (ranges !== null && !ranges.some(([a, b]) => i.from >= a && i.to <= b)));
              next = [...next, ...fresh];
            } else if (meta && "drop" in meta) {
              const d = meta.drop;
              next = next.filter((i) => !(i.kind === d.kind && i.from === d.from && i.to === d.to));
            }
            return next;
          },
        },
        props: {
          decorations: (state) =>
            DecorationSet.create(
              state.doc,
              (checksKey.getState(state) ?? []).map((i) => Decoration.inline(i.from, i.to, { class: i.kind === "spelling" ? "pm-spell" : "pm-grammar" })),
            ),
        },
      }),
    ];
  },
});

/** The mark under a position, grammar before spelling. */
export function issueAt(issues: Issue[], pos: number): Issue | undefined {
  const here = issues.filter((i) => pos >= i.from && pos <= i.to);
  return here.find((i) => i.kind === "grammar") ?? here[0];
}
