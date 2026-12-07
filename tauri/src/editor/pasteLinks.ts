/** Splits one line of pasted text into text and web addresses; the addresses become links. */
export type Piece = { text: string; href?: string };

export function linkPieces(text: string): Piece[] {
  const out: Piece[] = [];
  let last = 0;
  for (const m of text.matchAll(/https?:\/\/[^\s<>"']+/gi)) {
    let url = m[0];
    // A full stop or bracket right after an address belongs to the sentence, not to the address.
    const trail = url.match(/[.,;:!?)\]]+$/)?.[0] ?? "";
    url = url.slice(0, url.length - trail.length);
    if (!/^https?:\/\/[^/\s]+\.[^/\s]+/i.test(url) && !/^https?:\/\/localhost/i.test(url)) continue;
    const at = m.index ?? 0;
    if (at > last) out.push({ text: text.slice(last, at) });
    out.push({ text: url, href: url });
    last = at + url.length;
  }
  if (last < text.length) out.push({ text: text.slice(last) });
  return out;
}
