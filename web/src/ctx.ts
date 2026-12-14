import type { Api, AppError, Census, GameVersion, Kind } from "./api";
import type { Dialogs } from "./dialogs";
import type { Key, Lang } from "./i18n";
import type { Player } from "./player";
import type { JobQueue, ModelSnapshot } from "./thumbs";
import type { ModelViewer } from "./viewer";
import type { Show, SortBy } from "./view";

/**
 * The part of the application state the extracted modules may touch. `App` implements it; the
 * modules stay importable and testable without the whole class.
 */
export interface Ui {
  readonly host: HTMLElement;
  readonly tree: HTMLElement;
  readonly results: HTMLElement;
  readonly view: HTMLElement;
  readonly error: HTMLElement;
  readonly notice: HTMLElement;
  readonly stats: HTMLElement;
  readonly api: Api | null;
  readonly dialogs: Dialogs | null;
  readonly lang: Lang;
  /** The kinds learned so far (a `.bin` may be a texture or a model; `file_kinds` tells). */
  readonly kinds: Map<string, Kind>;
  census: Census | null;
  gameVer: GameVersion | null;
  kindView: string | null;
  hideJunk: boolean;
  show: Show;
  sort: SortBy;
  query: string;
  inTexts: boolean;
  /** True when the search is limited to the folder last clicked in the tree. */
  scopeOnly: boolean;
  /** Label of the opened root, "" when nothing is open. */
  readonly rootLabel: string;
  /** The folder shown in the main view, or null when a file or nothing is shown. */
  folderView: string | null;
  /** Folder view as a list or as tiles with small pictures. */
  folderMode: "list" | "thumbs";
  /** The path of the file shown in the preview. */
  selected: string;
  /** Bumped by every `open()` and `clearOpened()`: older answers are dropped. */
  sessionGen: number;
  /** Bumped by every search; only the newest search may touch the result list. */
  searchSeq: number;
  /** Bumped by every preview; only the newest `select()` may draw. */
  previewSeq: number;
  /** Timer of the pending debounced search; `0` when none. */
  searchTimer: number;
  /** Folders opened in the folder view, with the position of the one shown (back/forward). */
  folderHistory: string[];
  folderPos: number;
  /** Thumbnail bookkeeping of the folder view. */
  readonly thumbQueue: JobQueue;
  snapshot: ModelSnapshot | null;
  thumbObserver: IntersectionObserver | null;
  /** Every blob url created so far; `revoke()` frees them. */
  readonly urls: string[];
  /** The three.js viewer of the preview, or null. */
  viewer: ModelViewer | null;
  /** The in-window video player, or null. */
  player: Player | null;
  /** The sound player pinned to the bottom of the window. */
  readonly dock: HTMLElement;
  readonly dockAudio: HTMLAudioElement;
  readonly dockTitle: HTMLElement;
  readonly dockSpinner: HTMLElement;
  tr(key: Key): string;
  showError(e: AppError): void;
  clearError(): void;
  showHint(key: Key): void;
  /** Refreshes the "limit the search to this folder" checkbox. */
  updateScope(): void;
  /** Remembers the folder the search can be limited to. */
  setScope(path: string): void;
  /** The folder to search in, or nothing for the whole data. */
  searchScope(): string | undefined;
  /** Creates a blob url and remembers it; `revoke()` frees them all. */
  blobUrl(data: ArrayBuffer, type: string): string;
  /** Frees every blob url and the thumbnail bookkeeping. */
  revoke(): void;
  /** Stops the video player and the audio dock. */
  stopAudio(): void;
  /** Disposes the three.js viewer. */
  closeViewer(): void;
  /** Clears the selection: no highlight, no preview, back to the hint. */
  deselect(): void;
  /** Opens a file in the preview. */
  select(path: string, textureIndex?: number, focusId?: number): Promise<void>;
  /** Opens one folder in the main area (Explorer-like). */
  showFolder(path: string): Promise<void>;
  /** Runs (or clears) the search for `query`, debounced by the caller. */
  runSearch(query: string): Promise<void>;
  /** Fills the status bar from the census. */
  renderStats(): void;
  /** Reads the game version and the census in the background. */
  loadCensus(): Promise<void>;
  /** Rebuilds the tree from the root. */
  loadRoot(): Promise<void>;
  /** Learns the real kind of files whose name does not tell it. */
  learnKinds(paths: string[]): Promise<void>;
  /** Plays one stream of a sound bank in the bottom dock. */
  play(path: string, index: number, name: string): Promise<void>;
}
