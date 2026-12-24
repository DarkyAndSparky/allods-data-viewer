/** Byte-wise comparison of the first bounded resource windows captured by Compare. */

import type { Key } from "./i18n";
import { formatHexByte, formatOffset } from "./previews/hex";

export interface BinarySide {
  bytes: number[];
  size: number;
}

export interface ByteDifference {
  offset: number;
  left: number | null;
  right: number | null;
}

export function calculateByteDiff(left: BinarySide, right: BinarySide): ByteDifference[] {
  const count = Math.max(left.bytes.length, right.bytes.length);
  const differences: ByteDifference[] = [];
  for (let offset = 0; offset < count; offset++) {
    const a = left.bytes[offset] ?? null;
    const b = right.bytes[offset] ?? null;
    if (a !== b) differences.push({ offset, left: a, right: b });
  }
  return differences;
}

function node<K extends keyof HTMLElementTagNameMap>(tag: K, className?: string, text?: string): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (text !== undefined) element.textContent = text;
  return element;
}

/** Render a read-only byte diff. The caller supplies the labels and captured byte windows. */
export function renderHexDiffPanel(
  container: HTMLElement,
  left: BinarySide,
  right: BinarySide,
  tr: (key: Key, values?: Record<string, string | number>) => string,
): void {
  const differences = calculateByteDiff(left, right);
  const root = node("section", "adv-hex-diff");
  const compared = Math.max(left.bytes.length, right.bytes.length);
  const summary = node(
    "p",
    "adv-hex-diff-summary",
    `${tr("hexDiffCompared", { count: compared })} · ${tr("hexDiffCount", { count: differences.length })}`,
  );
  const sizes = node(
    "p",
    "adv-hex-diff-sizes",
    `${tr("hexDiffLeft")}: ${left.size.toLocaleString()} B · ${tr("hexDiffRight")}: ${right.size.toLocaleString()} B`,
  );
  const list = node("pre", "adv-hex-diff-list");
  if (differences.length === 0) {
    list.textContent = tr("hexDiffNone");
  } else {
    const shown = differences.slice(0, 256);
    list.textContent = shown
      .map((diff) => {
        const a = diff.left === null ? "--" : formatHexByte(diff.left);
        const b = diff.right === null ? "--" : formatHexByte(diff.right);
        return `0x${formatOffset(diff.offset)}: ${a} → ${b}`;
      })
      .join("\n");
    if (differences.length > shown.length) {
      list.textContent += `\n${tr("hexDiffMore", { count: differences.length - shown.length })}`;
    }
  }
  if (left.size > left.bytes.length || right.size > right.bytes.length) {
    root.append(node("p", "adv-hex-diff-note", tr("hexDiffLimited")));
  }
  root.append(summary, sizes, list);
  container.replaceChildren(root);
}
