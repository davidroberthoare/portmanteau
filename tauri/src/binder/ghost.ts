/**
 * Gives a drag the picture of the dragged element at its true size. On a high-density screen the
 * webview draws the default picture at device pixels, so a card looks several times too big.
 */
export function dragGhost(e: { dataTransfer: DataTransfer; currentTarget: Element; clientX: number; clientY: number }) {
  const scale = window.devicePixelRatio || 1;
  const el = e.currentTarget as HTMLElement;
  const box = el.getBoundingClientRect();
  const clone = el.cloneNode(true) as HTMLElement;
  clone.style.cssText = `position:fixed;left:-10000px;top:0;width:${box.width}px;height:${box.height}px;margin:0;pointer-events:none;opacity:0.9;transform-origin:0 0;transform:scale(${1 / scale});`;
  document.body.appendChild(clone);
  e.dataTransfer.setDragImage(clone, (e.clientX - box.left) / scale, (e.clientY - box.top) / scale);
  setTimeout(() => clone.remove(), 0);
}
