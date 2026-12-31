import { closeButton } from "./notice";
import { captureView, restoreView } from "./relang";
import { historyList } from "./search-history";
import { logError } from "./errlog";
import { insideApp, makeApi, trackBusy, toAppError, type Api, type Census, type GameVersion, type Invoke, type Kind } from "./api";
import { tauriDialogs, type Dialogs } from "./dialogs";
import { h } from "./dom";
import { detectLang, t, type Key, type Lang } from "./i18n";
import { JobQueue, ModelSnapshot } from "./thumbs";
import type { Player } from "./player";
import type { ModelViewer } from "./viewer";
import type { Show, SortBy } from "./view";
import { save, saved } from "./state";
import { clientsPane } from "./clients";
import { buildTopbar, tabFromSaved, showPane, type TabId, headerFab, makeDock, syncPanels, makeSplitter, restoreWindow, wireFullscreenKeys } from "./layout";
import { loadCensus, renderStats, runSearch, learnKinds } from "./search";
import { loadRoot, onTreeKey } from "./tree";
import { applyZoom, rememberPath, reopenLast, wireShortcuts } from "./shortcuts";
import { onViewKey, revoke, showFolder } from "./folder";
import { selectPreview } from "./previews";
import { disposePreviewResources } from "./previews/lifecycle";
import { playStream } from "./previews/audio";
import { toolsPane } from "./tools";
import type { Ui } from "./ctx";
import { errorKey } from "./paths";

type Tab = TabId;

/** The whole window. `invoke` is injected so the UI can be tested without the desktop app. */
export class App implements Ui {
  lang: Lang;
  api: Api | null;
  rootLabel = "";
  selected = "";
  folderView: string | null = null;
  folderHistory: string[] = [];
  folderPos = -1;
  folderMode: "list" | "thumbs" = saved("folderMode") === "thumbs" ? "thumbs" : "list";
  urls: string[] = [];
  player: Player | null = null;
  viewer: ModelViewer | null = null;
  private busyTimer: number | null = null;
  tree = h("div", { class: "tree", attrs: { role: "tree" } });
  results = h("div", { class: "results", attrs: { hidden: "" } });
  searchTimer = 0;
  sessionGen = 0;
  searchSeq = 0;
  previewSeq = 0;
  show: Show = "all";
  sort: SortBy = "name";
  query = "";
  inTexts = false;
  scopeOnly = false;
  hideJunk = saved("hideJunk") === "1";
  private scope = "";
  private scopeBox: HTMLInputElement | null = null;
  private scopeText: HTMLElement | null = null;
  kinds = new Map<string, Kind>();
  census: Census | null = null;
  gameVer: GameVersion | null = null;
  kindView: string | null = null;
  stats = h("footer", { class: "statusbar" });
  view = h("section", { class: "view" });
  error = h("div", { class: "error", attrs: { role: "alert", hidden: "" } });
  notice = h("div", { class: "notice", attrs: { role: "status", hidden: "" } });
  /** The tab shown in the main area; the viewer is the default. */
  private tab: Tab = tabFromSaved(saved("adv.tab"));
  private toolsBox: HTMLElement | null = null;
  thumbQueue = new JobQueue(2);
  snapshot: ModelSnapshot | null = null;
  thumbObserver: IntersectionObserver | null = null;
  dock = h("div", { class: "dock", attrs: { hidden: "" } });
  dockAudio = h("audio", { attrs: { controls: "" } }) as HTMLAudioElement;
  dockTitle = h("span", { class: "dock-title" });
  dockSpinner = h("span", { class: "spinner small", attrs: { role: "status", hidden: "" } });

  constructor(
    readonly host: HTMLElement,
    invoke: Invoke | null,
    languages: readonly string[],
    private base = "/",
    readonly dialogs: Dialogs | null = null,
  ) {
    const stored = saved("lang");
    this.lang = stored === "ru" || stored === "en" ? stored : detectLang(languages);
    this.api = invoke ? makeApi(trackBusy(invoke, (n) => this.setBusy(n))) : null;
  }

  /** Shows the activity bar when calls stay pending for more than a short moment. */
  private setBusy(pending: number): void {
    if (pending > 0) {
      if (this.busyTimer === null) {
        this.busyTimer = window.setTimeout(() => document.body.classList.add("busy"), 300);
      }
      return;
    }
    if (this.busyTimer !== null) window.clearTimeout(this.busyTimer);
    this.busyTimer = null;
    document.body.classList.remove("busy");
  }

  /** Builds the window. */
  mount(): void {
    const theme = saved("theme");
    if (theme === "light" || theme === "dark" || theme === "contrast") document.documentElement.dataset.theme = theme;
    else delete document.documentElement.dataset.theme;
    this.render();
  }

  tr(key: Key): string {
    return t(this.lang, key);
  }

  /** Forgets the opened folder or file and returns to the empty screen. */
  clearOpened(): void {
    window.clearTimeout(this.searchTimer);
    this.sessionGen++;
    this.searchSeq++;
    this.previewSeq++;
    disposePreviewResources(this.view);
    this.stopAudio();
    this.closeViewer();
    this.rootLabel = "";
    this.selected = "";
    this.scope = "";
    this.updateScope();
    this.query = "";
    this.census = null;
    this.gameVer = null;
    this.kindView = null;
    this.kinds.clear();
    save("path", "");
    this.clearError();
    this.render();
  }

  /** Remembers the folder the search can be limited to and refreshes the checkbox. */
  setScope(path: string): void {
    this.scope = path;
    this.updateScope();
    if (this.scopeOnly && this.query !== "") void runSearch(this, this.query);
  }

  updateScope(): void {
    if (!this.scopeBox || !this.scopeText) return;
    this.scopeBox.disabled = !this.api || this.scope === "";
    this.scopeText.textContent =
      this.scope === "" ? this.tr("searchScope") : t(this.lang, "searchScopeNamed", { name: this.scope });
    this.scopeText.title = this.scope;
  }

  /** The folder to search in, or nothing for the whole data. */
  searchScope(): string | undefined {
    return this.scopeOnly && this.scope !== "" ? this.scope : undefined;
  }

  /** Clears the selected file: no highlight, no preview, back to the hint. */
  deselect(): void {
    this.previewSeq++;
    disposePreviewResources(this.view);
    this.stopAudio();
    this.closeViewer();
    this.selected = "";
    for (const list of [this.tree, this.results]) list.querySelector(".node.selected")?.classList.remove("selected");
    this.showHint("selectFile");
  }

  /** Opens a path (used by the Open button and by drag and drop). */
  async open(path: string): Promise<void> {
    if (!this.api || path.trim() === "") return;
    this.clearError();
    const gen = ++this.sessionGen;
    // Everything that belongs to the previous root stops here, before the new one is read.
    window.clearTimeout(this.searchTimer);
    this.searchSeq++;
    this.previewSeq++;
    disposePreviewResources(this.view);
    this.stopAudio();
    this.closeViewer();
    this.dockAudio.pause();
    this.dock.setAttribute("hidden", "");
    revoke(this);
    this.folderView = null;
    this.census = null;
    this.gameVer = null;
    this.kindView = null;
    this.kinds.clear();
    try {
      const label = await this.api.openPath(path.trim());
      if (gen !== this.sessionGen) return;
      this.rootLabel = label;
      save("path", path.trim());
      rememberPath(path.trim());
      this.selected = "";
      this.scope = "";
      this.updateScope();
      this.showHint("selectFile");
      await loadRoot(this);
      if (gen !== this.sessionGen) return;
      void loadCensus(this);
    } catch (e) {
      if (gen === this.sessionGen) this.showError(toAppError(e));
    }
  }

  showHint(key: Key): void {
    this.view.replaceChildren(
      h("div", { class: "view-body centered" }, h("p", { class: "muted", text: this.tr(key) })),
    );
  }

  showHintText(title: string, hint: string): void {
    this.view.replaceChildren(
      h("div", { class: "view-body centered" }, h("h2", { text: title }), h("p", { class: "muted", text: hint })),
    );
  }

  clearError(): void {
    this.error.hidden = true;
    this.error.replaceChildren();
    this.notice.hidden = true;
  }

  showError(e: ReturnType<typeof toAppError>): void {
    logError(e);
    const details = h("details", {}, h("summary", { text: this.tr("errDetails") }), h("code", { text: e.detail }));
    this.error.replaceChildren(h("strong", { text: this.tr(errorKey(e.code)) }), details, closeButton(this.error, this.tr("close")));
    this.error.hidden = false;
  }

  blobUrl(data: ArrayBuffer, type: string): string {
    const u = URL.createObjectURL(new Blob([data], { type }));
    this.urls.push(u);
    return u;
  }

  revoke(): void {
    revoke(this);
  }

  stopAudio(): void {
    this.player?.dispose();
    this.player = null;
  }

  closeViewer(): void {
    this.viewer?.dispose();
    this.viewer = null;
  }

  async select(path: string, textureIndex?: number, focusId?: number): Promise<void> {
    await selectPreview(this, path, textureIndex, focusId);
  }

  async showFolder(path: string): Promise<void> {
    await showFolder(this, path);
  }

  async runSearch(query: string): Promise<void> {
    await runSearch(this, query);
  }

  renderStats(): void {
    renderStats(this);
  }

  async loadCensus(): Promise<void> {
    await loadCensus(this);
  }

  async loadRoot(): Promise<void> {
    await loadRoot(this);
  }

  async learnKinds(paths: string[]): Promise<void> {
    await learnKinds(this, paths);
  }

  async play(path: string, index: number, name: string): Promise<void> {
    await playStream(this, path, index, name);
  }

  /** Switches the main area between the viewer and the tools scaffold. */
  private setTab(tab: Tab): void {
    if (this.tab === tab) return;
    this.tab = tab;
    save("adv.tab", tab);
    this.applyTab();
  }

  private applyTab(): void {
    showPane(this.host, this.tab);
    for (const b of this.host.querySelectorAll<HTMLButtonElement>(".tab")) {
      const active = b.dataset.tab === this.tab;
      b.classList.toggle("active", active);
      b.setAttribute("aria-selected", String(active));
    }
  }

  /** Builds the window. */
  private render(): void {
    this.previewSeq++;
    disposePreviewResources(this.view);
    this.stopAudio();
    this.closeViewer();
    this.revoke();
    const { lang } = this;
    document.documentElement.lang = lang;
    document.title = "Allods Data Viewer";
    this.tree = h("div", { class: "tree", attrs: { role: "tree" } });
    this.tree.addEventListener("keydown", (e) => onTreeKey(this, e));
    this.view = h("section", { class: "view" });
    this.view.addEventListener("keydown", (e) => onViewKey(this, e));
    this.error = h("div", { class: "error", attrs: { role: "alert", hidden: "" } });
    this.notice = h("div", { class: "notice", attrs: { role: "status", hidden: "" } });
    this.results = h("div", { class: "results", attrs: { hidden: "" } });
    this.results.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && e.target instanceof HTMLElement && e.target.classList.contains("node")) this.deselect();
    });
    const search = h("input", {
      class: "search",
      attrs: {
        type: "search",
        placeholder: this.tr("searchPlaceholder"),
        "aria-label": this.tr("searchLabel"),
        spellcheck: "false",
        list: historyList(),
      },
    });
    search.disabled = !this.api;
    search.addEventListener("input", () => {
      window.clearTimeout(this.searchTimer);
      this.searchTimer = window.setTimeout(() => void this.runSearch(search.value), 300);
    });
    const option = (value: string, label: Key, current: string) => {
      const o = h("option", { text: this.tr(label), attrs: { value } });
      o.selected = value === current;
      return o;
    };
    const showSel = h("select", { attrs: { "aria-label": this.tr("showLabel") } });
    showSel.append(
      option("all", "showAll", this.show),
      option("text", "showText", this.show),
      option("texture", "showTexture", this.show),
      option("model", "showModel", this.show),
      option("animation", "showAnimation", this.show),
      option("audio", "showAudio", this.show),
      option("video", "showVideo", this.show),
      option("database", "showDatabase", this.show),
    );
    const sortSel = h("select", { attrs: { "aria-label": this.tr("sortLabel") } });
    sortSel.append(
      option("name", "sortName", this.sort),
      option("size", "sortSize", this.sort),
      option("kind", "sortKind", this.sort),
    );
    showSel.disabled = sortSel.disabled = !this.api;
    const reload = () => {
      this.show = showSel.value as Show;
      this.sort = sortSel.value as SortBy;
      if (this.query !== "") void this.runSearch(this.query);
      else if (this.api && this.rootLabel) void this.loadRoot();
    };
    showSel.addEventListener("change", reload);
    sortSel.addEventListener("change", reload);
    const textsBox = h("input", { attrs: { type: "checkbox" } });
    textsBox.disabled = !this.api;
    textsBox.checked = this.inTexts;
    textsBox.addEventListener("change", () => {
      this.inTexts = textsBox.checked;
      if (this.query !== "") void this.runSearch(this.query);
    });
    const textsLabel = h(
      "label",
      { class: "check", attrs: { title: this.tr("searchInTextsTip") } },
      textsBox,
      h("span", { text: this.tr("searchInTexts") }),
    );
    const junkBox = h("input", { attrs: { type: "checkbox" } });
    junkBox.checked = this.hideJunk;
    junkBox.disabled = !this.api;
    junkBox.addEventListener("change", () => {
      this.hideJunk = junkBox.checked;
      save("hideJunk", this.hideJunk ? "1" : "0");
      if (this.query !== "") void this.runSearch(this.query);
      else if (this.api && this.rootLabel) void this.loadRoot();
    });
    const junkLabel = h("label", { class: "check" }, junkBox, h("span", { text: this.tr("hideJunk") }));
    const scopeBox = h("input", { attrs: { type: "checkbox" } });
    const scopeText = h("span", { text: "" });
    scopeBox.checked = this.scopeOnly;
    scopeBox.addEventListener("change", () => {
      this.scopeOnly = scopeBox.checked;
      if (this.query !== "") void this.runSearch(this.query);
    });
    this.scopeBox = scopeBox;
    this.scopeText = scopeText;
    this.updateScope();
    const scopeLabel = h("label", { class: "check" }, scopeBox, scopeText);
    const labelled = (key: Key, sel: HTMLElement) =>
      h("label", { class: "field" }, h("span", { class: "lbl", text: this.tr(key) }), sel);
    const filters = h("div", { class: "filters" }, labelled("showLabel", showSel), labelled("sortLabel", sortSel));
    const dockParts = makeDock(this);
    this.dock = dockParts.dock;
    this.dockAudio = dockParts.audio;
    this.dockTitle = dockParts.title;
    this.dockSpinner = dockParts.spinner;
    this.toolsBox = toolsPane(this);
    const { top, dialog } = buildTopbar(
        {
          host: this.host,
          api: this.api,
          dialogs: this.dialogs,
          lang: this.lang, notice: this.notice,
          base: this.base,
          tr: (key) => this.tr(key),
          open: (path) => this.open(path),
          clearOpened: () => this.clearOpened(),
          relanguage: (lang) => {
            const view = captureView(this);
            this.lang = lang;
            save("lang", this.lang);
            this.stopAudio(); this.closeViewer(); this.render();
            if (this.api && this.rootLabel) void this.loadRoot().then(() => restoreView(this, view));
          },
        },
        this.tab,
        (tab) => this.setTab(tab),
      );
    this.host.replaceChildren(
      top,
      this.error,
      this.notice,
      h(
        "main",
        { class: "split" },
        h(
          "nav",
          { class: "side" },
          h("div", { class: "sidehead" }, search, textsLabel, scopeLabel, junkLabel, filters),
          this.tree,
          this.results,
        ),
        makeSplitter(this),
        this.view,
      ),
      this.toolsBox,
      clientsPane(this),
      this.dock,
      this.stats,
      dialog, headerFab(this.host, (k) => this.tr(k)),
    );
    this.applyTab(); syncPanels(this.host, (k) => this.tr(k));
    this.renderStats();
    if (!this.api) {
      this.showHintText(this.tr("emptyTitle"), this.tr("browserOnly"));
    } else if (this.rootLabel) {
      this.view.replaceChildren(h("p", { class: "muted", text: this.tr("selectFile") }));
    } else {
      this.showHintText(this.tr("emptyTitle"), this.tr("emptyHint"));
      if (this.dialogs) {
        const big = h("button", { class: "btn big", text: this.tr("openFolder"), attrs: { type: "button" } });
        big.addEventListener("click", () => {
          const folderBtn = this.host.querySelector<HTMLButtonElement>('header [data-act="folder"]');
          folderBtn?.click();
        });
        this.view.append(big);
      }
    }
  }
}

/** Starts the app in `host`, using the desktop bridge when the page runs inside the app. */
export async function start(host: HTMLElement, base: string): Promise<App> {
  let invoke: Invoke | null = null;
  if (insideApp()) {
    const core = await import("@tauri-apps/api/core");
    invoke = core.invoke as Invoke;
  }
  let dialogs: Dialogs | null = null;
  if (invoke) {
    try {
      dialogs = await tauriDialogs();
    } catch {
      /* without the plugin the path box still works */
    }
  }
  const app = new App(host, invoke, navigator.languages, base, dialogs);
  app.mount();
  applyZoom();
  wireShortcuts(app);
  if (invoke) {
    void reopenLast(app, (p) => showFolder(app, p));
    restoreWindow();
    wireFullscreenKeys();
    try {
      const { getCurrentWebview } = await import("@tauri-apps/api/webview");
      await getCurrentWebview().onDragDropEvent((event) => {
        if (event.payload.type === "drop") {
          const first = event.payload.paths[0];
          if (first) void app.open(first);
        }
      });
    } catch {
      /* drag and drop is a convenience; the path box still works */
    }
  }
  return app;
}
