export const ZOOM_MIN = 10;
export const ZOOM_MAX = 800;

/** The zoom (percent of the natural size) after one wheel notch; `0` (fit) counts as 100. */
export function nextZoom(current: number, deltaY: number): number {
  const from = current === 0 ? 100 : current;
  const next = Math.round(deltaY < 0 ? from * 1.2 : from / 1.2);
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, next));
}

/**
 * Ctrl + wheel zooms content around the pointer; a plain wheel remains ordinary scrolling.
 * The setter may be asynchronous (PDF.js needs to render a new canvas before it can be measured).
 */
export function wireCtrlWheelZoom(
  wrap: HTMLElement,
  target: () => HTMLElement | null,
  get: () => number,
  set: (zoom: number) => void | Promise<void>,
): void {
  wrap.addEventListener("wheel", (e: WheelEvent) => {
    if (!e.ctrlKey) return;
    e.preventDefault();
    const before = target()?.getBoundingClientRect() ?? wrap.getBoundingClientRect();
    const fx = before.width > 0 ? Math.min(1, Math.max(0, (e.clientX - before.left) / before.width)) : 0.5;
    const fy = before.height > 0 ? Math.min(1, Math.max(0, (e.clientY - before.top) / before.height)) : 0.5;
    void Promise.resolve(set(nextZoom(get(), e.deltaY))).then(() => {
      const adjust = (): void => {
        const after = target()?.getBoundingClientRect();
        if (!after) return;
        wrap.scrollLeft += after.left + fx * after.width - e.clientX;
        wrap.scrollTop += after.top + fy * after.height - e.clientY;
      };
      if (typeof requestAnimationFrame === "function") requestAnimationFrame(adjust);
      else adjust();
    });
  }, { passive: false });
}

/**
 * Ctrl + wheel zooms the picture around the pointer (the plain wheel scrolls) and a drag moves it.
 * `set` applies a new zoom; it must resize the image synchronously.
 */
export function wirePanZoom(wrap: HTMLElement, img: HTMLElement, get: () => number, set: (zoom: number) => void): void {
  wireCtrlWheelZoom(wrap, () => img, get, set);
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
