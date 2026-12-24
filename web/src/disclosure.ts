// Every "details" heading is a button; it says on hover what a click does (open or close it).

/** Sets the tooltip of a summary from the state of its details. */
function label(summary: HTMLElement, tr: (key: "disclosureOpen" | "disclosureClose") => string): void {
  const open = summary.parentElement instanceof HTMLDetailsElement && summary.parentElement.open;
  summary.title = tr(open ? "disclosureClose" : "disclosureOpen");
}

/** Keeps the tooltips of all current and future summaries right; returns the function that stops it. */
export function installDisclosure(tr: (key: "disclosureOpen" | "disclosureClose") => string, root: Document = document): () => void {
  const over = (e: Event): void => {
    const s = e.target instanceof Element ? e.target.closest("summary") : null;
    if (s instanceof HTMLElement && !s.classList.contains("btn")) label(s, tr);
  };
  const toggled = (e: Event): void => {
    const d = e.target;
    if (d instanceof HTMLDetailsElement && d.firstElementChild instanceof HTMLElement && d.firstElementChild.tagName === "SUMMARY") label(d.firstElementChild, tr);
  };
  root.addEventListener("pointerover", over, true);
  root.addEventListener("focusin", over, true);
  root.addEventListener("toggle", toggled, true);
  return () => {
    root.removeEventListener("pointerover", over, true);
    root.removeEventListener("focusin", over, true);
    root.removeEventListener("toggle", toggled, true);
  };
}
