// The find bar's matches as decorations (migration plan §5.6). Like the spelling marks they
// live in plugin state, follow the text while it is edited and are never part of the document.
import { Extension } from "@tiptap/core";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";

export interface FindState {
  ranges: { from: number; to: number }[];
  current: number;
}

export const findKey = new PluginKey<FindState>("find");

export const findPlugin = () =>
  new Plugin<FindState>({
    key: findKey,
    state: {
      init: () => ({ ranges: [], current: 0 }),
      apply(tr, value) {
        const set = tr.getMeta(findKey) as FindState | undefined;
        if (set) return set;
        if (!tr.docChanged || value.ranges.length === 0) return value;
        const ranges = value.ranges
          .map((r) => ({ from: tr.mapping.map(r.from, 1), to: tr.mapping.map(r.to, -1) }))
          .filter((r) => r.to > r.from);
        return { ranges, current: Math.min(value.current, Math.max(0, ranges.length - 1)) };
      },
    },
    props: {
      decorations(state) {
        const found = findKey.getState(state);
        if (!found || found.ranges.length === 0) return null;
        return DecorationSet.create(
          state.doc,
          found.ranges.map((r, i) => Decoration.inline(r.from, r.to, { class: i === found.current ? "pm-find pm-find-current" : "pm-find" })),
        );
      },
    },
  });

export const Find = Extension.create({
  name: "find",
  addProseMirrorPlugins: () => [findPlugin()],
});
