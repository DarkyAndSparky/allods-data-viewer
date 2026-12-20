import type { Ui } from "./ctx";

let folder = "";

/** Remembers the folder on show so a language switch can come back to it. */
export function rememberFolder(path: string): void {
  folder = path;
}

/** What the window shows, captured before it is rebuilt. */
export interface ViewState {
  file: string;
  folder: string;
  query: string;
}

export function captureView(ui: Pick<Ui, "selected" | "query">): ViewState {
  return { file: ui.selected, folder: folder, query: ui.query };
}

/** After the window is rebuilt in another language: reopens the same search, file or folder. */
export async function restoreView(ui: Pick<Ui, "select" | "showFolder" | "runSearch" | "host">, s: ViewState): Promise<void> {
  if (s.query !== "") {
    const input = ui.host.querySelector<HTMLInputElement>("input.search");
    if (input) input.value = s.query;
    await ui.runSearch(s.query);
  }
  if (s.file !== "") await ui.select(s.file);
  else if (s.folder !== "") await ui.showFolder(s.folder);
}
