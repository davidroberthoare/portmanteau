import type { LayoutLine, LayoutPage, PageLayout } from "../api";
import css from "./preview.module.css";

const FAMILY = { serif: '"Liberation Serif", serif', sans: '"Liberation Sans", sans-serif', mono: '"Liberation Mono", monospace' } as const;

function Line({ line, onPick }: { line: LayoutLine; onPick?: (doc: string, paragraph: number, offset: number) => void }) {
  const src = line.source;
  return (
    <text
      x={line.x}
      y={line.baseline}
      fontSize={line.size}
      xmlSpace="preserve"
      style={{ whiteSpace: "pre", cursor: src && onPick ? "text" : undefined }}
      onClick={src && onPick ? () => onPick(src.doc, src.paragraph, src.offset) : undefined}
    >
      {line.segments.map((g, i) => (
        <tspan key={i} fontFamily={FAMILY[g.family]} fontWeight={g.bold ? 700 : 400} fontStyle={g.italic ? "italic" : "normal"} stroke={g.highlight ? "#ffeb78" : undefined} strokeWidth={g.highlight ? line.size * 0.95 : undefined} strokeLinejoin="round" paintOrder="stroke" textDecoration={[g.underline && "underline", g.strike && "line-through"].filter(Boolean).join(" ") || undefined}>
          {g.text}
        </tspan>
      ))}
    </text>
  );
}

/** One laid-out page drawn as SVG at the page's own point size; CSS scales it. */
export function PageView({ layout, page, onPick }: { layout: Pick<PageLayout, "width" | "height">; page: LayoutPage; onPick?: (doc: string, paragraph: number, offset: number) => void }) {
  return (
    <svg className={css.page} viewBox={`0 0 ${layout.width} ${layout.height}`} role="img" aria-label={`Page ${page.index + 1}`}>
      <rect width={layout.width} height={layout.height} fill="var(--print-paper, #fff)" />
      {(page.boxes ?? []).map((b, i) => {
        const [x1, y1] = [b.x + b.width, b.y + b.height];
        const sides = [b.top && `M${b.x} ${b.y}H${x1}`, b.right && `M${x1} ${b.y}V${y1}`, b.bottom && `M${b.x} ${y1}H${x1}`, b.left && `M${b.x} ${b.y}V${y1}`];
        return <path key={`b${i}`} d={sides.filter(Boolean).join("")} fill="none" stroke="var(--print-ink, #111)" strokeWidth={b.stroke} />;
      })}
      {page.images.map((im, i) => <image key={i} href={im.src} x={im.x} y={im.y} width={im.width} height={im.height} preserveAspectRatio="none" />)}
      <g fill="var(--print-ink, #111)">{page.items.map((line, i) => <Line key={i} line={line} onPick={onPick} />)}</g>
    </svg>
  );
}
