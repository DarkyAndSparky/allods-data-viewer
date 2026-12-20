export const ZOOM_MIN = 10;
export const ZOOM_MAX = 800;

/** The zoom (percent of the natural size) after one wheel notch; `0` (fit) counts as 100. */
export function nextZoom(current: number, deltaY: number): number {
  const from = current === 0 ? 100 : current;
  const next = Math.round(deltaY < 0 ? from * 1.2 : from / 1.2);
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, next));
}

/**
 * Ctrl + wheel zooms the picture around the pointer (the plain wheel scrolls) and a drag moves it.
 * `set` applies a new zoom; it must resize the image synchronously.
 */
export function wirePanZoom(wrap: HTMLElement, img: HTMLElement, get: () => number, set: (zoom: number) => void): void {
  wrap.addEventListener(
    "wheel",
    (e: WheelEvent) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      const r = img.getBoundingClientRect();
      const fx = r.width > 0 ? Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) : 0.5;
      const fy = r.height > 0 ? Math.min(1, Math.max(0, (e.clientY - r.top) / r.height)) : 0.5;
      set(nextZoom(get(), e.deltaY));
      const n = img.getBoundingClientRect();
      // Keep the point that was under the pointer under it.
      wrap.scrollLeft += n.left + fx * n.width - e.clientX;
      wrap.scrollTop += n.top + fy * n.height - e.clientY;
    },
    { passive: false },
  );
  let from: { x: number; y: number; left: number; top: number } | null = null;
  wrap.addEventListener("pointerdown", (e: PointerEvent) => {
    if (e.button !== 0 || (wrap.scrollWidth <= wrap.clientWidth && wrap.scrollHeight <= wrap.clientHeight)) return;
    from = { x: e.clientX, y: e.clientY, left: wrap.scrollLeft, top: wrap.scrollTop };
    wrap.setPointerCapture?.(e.pointerId);
    wrap.classList.add("panning");
  });
  wrap.addEventListener("pointermove", (e: PointerEvent) => {
    if (!from) return;
    wrap.scrollLeft = from.left - (e.clientX - from.x);
    wrap.scrollTop = from.top - (e.clientY - from.y);
  });
  const stop = (): void => {
    from = null;
    wrap.classList.remove("panning");
  };
  wrap.addEventListener("pointerup", stop);
  wrap.addEventListener("pointercancel", stop);
}
