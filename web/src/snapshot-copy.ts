/** Puts a PNG on the clipboard; `false` when the browser or the window refuses. */
export async function copyPng(png: Uint8Array): Promise<boolean> {
  try {
    if (png.length === 0 || typeof ClipboardItem === "undefined") return false;
    await navigator.clipboard.write([new ClipboardItem({ "image/png": new Blob([png as BlobPart], { type: "image/png" }) })]);
    return true;
  } catch {
    return false;
  }
}
