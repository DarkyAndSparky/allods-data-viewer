//! Commands the web UI can call. All text returned to the UI is either data from the game files
//! or an error code; the UI owns every user-facing sentence (and its translations).

use adv_core::browse::FileKind;
use adv_core::preview::{AudioStream, Options, Preview};
use adv_session::{Item, Session, SessionError};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, State};

/// The sessions the window looks at: one per pane. Pane `"b"` is the second client; anything else is pane A.
#[derive(Default)]
pub struct AppState {
    sessions: Mutex<HashMap<&'static str, Arc<Session>>>,
    /// Set when the user cancels a long Tools operation (unpack, verify).
    pub tool_cancel: Arc<AtomicBool>,
    /// Set when the user pauses a long Tools operation.
    pub tool_paused: Arc<AtomicBool>,
    /// Allows only one operation to own the shared pause/cancel controls at a time.
    tool_running: Arc<AtomicBool>,
}

#[derive(Debug)]
struct ToolRunGuard(Arc<AtomicBool>);

impl Drop for ToolRunGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn begin_tool(state: &AppState) -> Result<ToolRunGuard, AppError> {
    state
        .tool_running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .map_err(|_| AppError {
            code: "busy",
            detail: "another Tools operation is already running".to_owned(),
        })?;
    state.tool_cancel.store(false, Ordering::SeqCst);
    state.tool_paused.store(false, Ordering::SeqCst);
    Ok(ToolRunGuard(Arc::clone(&state.tool_running)))
}

impl AppState {
    fn check_output_path(&self, output: &std::path::Path) -> Result<(), AppError> {
        let sessions = self.sessions.lock().map_err(|_| AppError {
            code: "failed",
            detail: "session lock poisoned".to_owned(),
        })?;
        for session in sessions.values() {
            session.check_output_path(output).map_err(AppError::from)?;
        }
        Ok(())
    }
}

/// An error for the UI: a stable code to translate plus the technical English detail.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct AppError {
    /// One of `bad_path`, `not_found`, `wrong_kind`, `failed`, `busy`, `no_session`.
    pub code: &'static str,
    /// Technical message from the core, shown in a details line.
    pub detail: String,
}

impl From<SessionError> for AppError {
    fn from(e: SessionError) -> Self {
        let code = match &e {
            SessionError::BadPath(_) => "bad_path",
            SessionError::NotFound(_) => "not_found",
            SessionError::WrongKind(_) => "wrong_kind",
            SessionError::Failed(_) => "failed",
        };
        Self {
            code,
            detail: e.to_string(),
        }
    }
}

/// The session a command works on. `"a"` (or none) is the main window; `"b"` is a spare one;
/// `"c"` and `"d"` are the left and right client of the "Two clients" tab, which has its own
/// sessions and does not depend on what the main window shows.
fn pane(side: Option<&str>) -> &'static str {
    match side {
        Some("b") => "b",
        Some("c") => "c",
        Some("d") => "d",
        _ => "a",
    }
}

impl AppState {
    fn session(&self, side: Option<&str>) -> Result<Arc<Session>, AppError> {
        self.sessions
            .lock()
            .ok()
            .and_then(|g| g.get(pane(side)).cloned())
            .ok_or(AppError {
                code: "no_session",
                detail: "no folder is open".into(),
            })
    }
}

/// A directory row for the UI.
#[derive(Debug, Serialize, PartialEq)]
pub struct ItemDto {
    name: String,
    is_dir: bool,
    is_pak: bool,
    size: Option<u64>,
    files: Option<usize>,
    kind: &'static str,
}

impl From<Item> for ItemDto {
    fn from(i: Item) -> Self {
        Self {
            name: i.name,
            is_dir: i.is_dir,
            is_pak: i.is_pak,
            size: i.size,
            files: i.files,
            kind: i.kind.name(),
        }
    }
}

/// A sound stream for the UI.
#[derive(Debug, Serialize, PartialEq)]
pub struct StreamDto {
    name: String,
    frequency: Option<u32>,
    channels: u32,
    seconds: Option<f64>,
}

impl From<&AudioStream> for StreamDto {
    fn from(s: &AudioStream) -> Self {
        Self {
            name: s.name.clone(),
            frequency: s.frequency,
            channels: s.channels,
            seconds: s.seconds,
        }
    }
}

/// What the video player needs to size and convert the frames of `video_frames`.
#[derive(Debug, Serialize, PartialEq)]
pub struct VideoInfoDto {
    pub width: u32,
    pub height: u32,
    pub chroma_shift_x: u32,
    pub chroma_shift_y: u32,
    pub fps: f64,
    pub frames: u64,
    /// Size of one frame in bytes (the three planes one after another).
    pub frame_bytes: usize,
}

/// The heuristic overview of the start of a resource (computed by `adv_core::hexlab`).
#[derive(Debug, Serialize, PartialEq)]
pub struct HexAnalysisDto {
    /// Bytes analysed.
    pub sample_bytes: usize,
    /// Size of the whole resource.
    pub total_size: u64,
    /// Header signature name.
    pub signature: String,
    /// Shannon entropy in bits per byte.
    pub entropy: f64,
    /// Share of printable bytes, percent.
    pub printable_percent: f64,
    /// Share of zero bytes, percent.
    pub zero_percent: f64,
    /// Bytes per class: zero, whitespace, printable, control, high.
    pub classes: [u64; 5],
    /// Entropy of each 1 KiB block.
    pub blocks: Vec<f64>,
    /// Printable strings.
    pub strings: Vec<HexStringDto>,
    /// Known signatures found after the first byte.
    pub markers: Vec<HexMarkerDto>,
    /// The first 64 bytes as 32-bit words.
    pub header_words: Vec<HexWordDto>,
    /// The most frequent byte values: (value, count).
    pub common: Vec<(u8, u64)>,
    /// What the viewer's own parsers found in the resource.
    pub notes: Vec<String>,
    /// Named byte ranges of a known container format.
    pub structure: Vec<HexRangeDto>,
}

/// A named byte range of the resource.
#[derive(Debug, Serialize, PartialEq)]
pub struct HexRangeDto {
    pub offset: u64,
    pub len: u64,
    pub label: String,
}

/// A printable string of an analysis.
#[derive(Debug, Serialize, PartialEq)]
pub struct HexStringDto {
    /// Offset in the resource.
    pub offset: usize,
    /// ASCII, UTF-16LE or UTF-16BE.
    pub encoding: String,
    /// The text.
    pub text: String,
}

/// A signature found inside a sample.
#[derive(Debug, Serialize, PartialEq)]
pub struct HexMarkerDto {
    /// Offset in the resource.
    pub offset: usize,
    /// Signature name.
    pub name: String,
}

/// One 32-bit header word.
#[derive(Debug, Serialize, PartialEq)]
pub struct HexWordDto {
    /// Offset in the resource.
    pub offset: usize,
    /// The bytes as `AA BB CC DD`.
    pub hex: String,
    /// Little-endian value.
    pub u32_le: u32,
    /// Big-endian value.
    pub u32_be: u32,
    /// The bytes as text.
    pub ascii: String,
}

impl From<adv_core::hexlab::Analysis> for HexAnalysisDto {
    fn from(a: adv_core::hexlab::Analysis) -> Self {
        Self {
            sample_bytes: a.sample_bytes,
            total_size: a.total_size,
            signature: a.signature,
            entropy: a.entropy,
            printable_percent: a.printable_percent,
            zero_percent: a.zero_percent,
            classes: [
                a.classes.null,
                a.classes.whitespace,
                a.classes.printable,
                a.classes.control,
                a.classes.high,
            ],
            blocks: a.blocks,
            strings: a
                .strings
                .into_iter()
                .map(|f| HexStringDto {
                    offset: f.offset,
                    encoding: f.encoding.to_string(),
                    text: f.text,
                })
                .collect(),
            markers: a
                .markers
                .into_iter()
                .map(|m| HexMarkerDto {
                    offset: m.offset,
                    name: m.name.to_string(),
                })
                .collect(),
            header_words: a
                .header_words
                .into_iter()
                .map(|w| HexWordDto {
                    offset: w.offset,
                    hex: w.hex,
                    u32_le: w.u32_le,
                    u32_be: w.u32_be,
                    ascii: w.ascii,
                })
                .collect(),
            common: a.common,
            notes: a.notes,
            structure: a
                .structure
                .into_iter()
                .map(|m| HexRangeDto {
                    offset: m.offset,
                    len: m.len,
                    label: m.label,
                })
                .collect(),
        }
    }
}

/// Checksums of a resource or of a window of it (computed by `adv_core::hexlab::Digests`).
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct HexSumsDto {
    /// Number of bytes hashed.
    pub bytes: u64,
    /// CRC-32 as 8 upper-case hex digits.
    pub crc32: String,
    /// Adler-32 as 8 upper-case hex digits.
    pub adler32: String,
    /// MD5, lower-case hex.
    pub md5: String,
    /// SHA-256, lower-case hex.
    pub sha256: String,
}

/// A bounded raw byte window for the Hex Viewer.
#[derive(Debug, Serialize, PartialEq)]
pub struct BinaryWindowDto {
    /// Absolute offset of the first returned byte.
    pub offset: u64,
    /// Total decoded resource size.
    pub total_size: u64,
    /// Bytes in this bounded response.
    pub bytes: Vec<u8>,
}

/// One bounded page from a binary byte-pattern search.
#[derive(Debug, Serialize, PartialEq)]
pub struct BinarySearchDto {
    pub matches: Vec<u64>,
    pub next_offset: u64,
    pub scanned_bytes: u64,
    pub complete: bool,
    pub total_size: u64,
}

/// A preview for the UI. Picture and sound bytes come from separate binary commands.
#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PreviewDto {
    /// Text.
    Text { text: String, truncated: bool },
    /// A picture; fetch the PNG with `get_image`.
    Image {
        width: u32,
        height: u32,
        format: String,
        guessed: bool,
        candidates: Vec<(u32, u32)>,
        index: usize,
        labels: Vec<String>,
    },
    /// A 3D model; fetch the buffers with `get_mesh`.
    Model {
        vertices: usize,
        triangles: usize,
        stride: usize,
    },
    /// A skeletal animation clip (header only).
    Animation {
        fps: u16,
        frames: u16,
        seconds: f64,
        bones: u32,
    },
    /// A Theora video (header only).
    Video {
        width: u32,
        height: u32,
        fps: f64,
        seconds: Option<f64>,
        frames: Option<u64>,
    },
    /// A sound bank; fetch a stream with `get_audio`.
    Audio { streams: Vec<StreamDto> },
    /// A `.bev` FMOD Designer project.
    Bev {
        version: u32,
        project: String,
        languages: Vec<String>,
        chunks: Vec<(String, u32)>,
        names: Vec<String>,
        paths: Vec<String>,
        banks: Vec<String>,
        categories: Vec<String>,
        waves: Vec<String>,
        events: Vec<String>,
        sounds: Vec<String>,
    },
    /// An SVG picture, already sanitised by the core; `source` is the original text.
    Svg {
        svg: String,
        source: String,
        removed: usize,
        removed_names: Vec<String>,
    },
    /// A `.loc` localization file; read its items with `loc_page`.
    Loc { count: usize, keys: bool },
    /// Raw bytes.
    Binary { len: usize, hex: String },
}

impl From<Preview> for PreviewDto {
    fn from(p: Preview) -> Self {
        match p {
            Preview::Text { text, truncated } => Self::Text { text, truncated },
            Preview::Bev {
                version,
                project,
                languages,
                chunks,
                names,
                paths,
                banks,
                categories,
                waves,
                events,
                sounds,
            } => Self::Bev {
                version,
                project,
                languages,
                chunks,
                names,
                paths,
                banks,
                categories,
                waves,
                events,
                sounds,
            },
            Preview::Svg {
                svg,
                source,
                removed,
                removed_names,
            } => Self::Svg {
                svg,
                source,
                removed,
                removed_names,
            },
            Preview::Loc { count, keys } => Self::Loc { count, keys },
            Preview::Image {
                width,
                height,
                format,
                guessed,
                candidates,
                index,
                labels,
                ..
            } => Self::Image {
                width,
                height,
                format,
                guessed,
                candidates,
                index,
                labels,
            },
            Preview::Model {
                vertices,
                triangles,
                stride,
            } => Self::Model {
                vertices,
                triangles,
                stride,
            },
            Preview::Animation {
                fps,
                frames,
                seconds,
                bones,
            } => Self::Animation {
                fps,
                frames,
                seconds,
                bones,
            },
            Preview::Video {
                width,
                height,
                fps,
                seconds,
                frames,
            } => Self::Video {
                width,
                height,
                fps,
                seconds,
                frames,
            },
            Preview::Audio { streams } => Self::Audio {
                streams: streams.iter().map(StreamDto::from).collect(),
            },
            Preview::Binary { len, hex } => Self::Binary { len, hex },
        }
    }
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError {
            code: "failed",
            detail: e.to_string(),
        })?
}

/// Opens a data folder or one `.pak`; returns the folder shown as the root.
#[tauri::command]
async fn open_path(
    state: State<'_, AppState>,
    path: String,
    side: Option<String>,
) -> Result<String, AppError> {
    let session =
        blocking(move || Session::open(&PathBuf::from(path)).map_err(AppError::from)).await?;
    let root = session.root().display().to_string();
    if let Ok(mut guard) = state.sessions.lock() {
        guard.insert(pane(side.as_deref()), Arc::new(session));
    }
    Ok(root)
}

/// How one name of a folder compares between the two clients.
#[derive(Debug, Serialize)]
pub struct MarkDto {
    name: String,
    /// The items behind the name: one, or the parts `Name.pak`, `Name_1.pak`... of an archive.
    parts: Vec<String>,
    /// `same`, `differs`, `only_a` or `only_b`.
    status: &'static str,
    added: usize,
    removed: usize,
    changed: usize,
    same: usize,
    files_a: usize,
    files_b: usize,
}

/// Compares a folder of two opened clients (`left` and `right` are session names; default A and B).
#[tauri::command]
async fn compare_dir(
    state: State<'_, AppState>,
    path: String,
    left: Option<String>,
    right: Option<String>,
) -> Result<Vec<MarkDto>, AppError> {
    let (a, b) = (
        state.session(left.as_deref().or(Some("a")))?,
        state.session(right.as_deref().or(Some("b")))?,
    );
    blocking(move || {
        adv_session::compare::compare_dir(&a, &b, &path)
            .map(|v| {
                v.into_iter()
                    .map(|m| MarkDto {
                        name: m.name,
                        parts: m.parts,
                        status: match m.status {
                            adv_session::compare::Status::Same => "same",
                            adv_session::compare::Status::Differs => "differs",
                            adv_session::compare::Status::OnlyA => "only_a",
                            adv_session::compare::Status::OnlyB => "only_b",
                        },
                        added: m.added,
                        removed: m.removed,
                        changed: m.changed,
                        same: m.same,
                        files_a: m.files_a,
                        files_b: m.files_b,
                    })
                    .collect()
            })
            .map_err(AppError::from)
    })
    .await
}

/// One differing file of the whole-client comparison.
#[derive(Debug, Serialize)]
pub struct PathDiffDto {
    path: String,
    /// `added`, `removed` or `changed`.
    kind: &'static str,
}

/// Every differing file below a folder, and whether the list was cut.
#[derive(Debug, Serialize)]
pub struct TreeDto {
    entries: Vec<PathDiffDto>,
    truncated: bool,
}

/// The most differing files sent to the window at once.
const TREE_LIMIT: usize = 1_000_000;
/// The most files whose bytes one content check reads; the window asks again for the next ones.
const CONTENT_LIMIT: usize = 2000;

/// Lists the files that differ between client A and client B below a folder.
#[tauri::command]
async fn compare_tree(
    state: State<'_, AppState>,
    path: String,
    left: Option<String>,
    right: Option<String>,
) -> Result<TreeDto, AppError> {
    let (a, b) = (
        state.session(left.as_deref().or(Some("a")))?,
        state.session(right.as_deref().or(Some("b")))?,
    );
    blocking(move || {
        adv_session::compare::diff_paths(&a, &b, &path, TREE_LIMIT)
            .map(|(v, truncated)| TreeDto {
                entries: v
                    .into_iter()
                    .map(|d| PathDiffDto {
                        path: d.path,
                        kind: d.kind,
                    })
                    .collect(),
                truncated,
            })
            .map_err(AppError::from)
    })
    .await
}

/// Compares the packs of a folder on two clients by the SHA-256 of the whole file (the size first).
/// A call hashes a bounded amount; `remaining` says how many packs are left for the next call.
#[tauri::command]
async fn compare_sums(
    state: State<'_, AppState>,
    path: String,
    offset: Option<usize>,
    left: Option<String>,
    right: Option<String>,
) -> Result<ContentDto, AppError> {
    let (a, b) = (
        state.session(left.as_deref().or(Some("a")))?,
        state.session(right.as_deref().or(Some("b")))?,
    );
    blocking(move || {
        adv_session::compare::sums_diff(
            &a,
            &b,
            &path,
            offset.unwrap_or(0),
            adv_session::compare::SUMS_BUDGET_BYTES,
        )
        .map(|c| ContentDto {
            checked: c.checked,
            different: c.different,
            identical: c.identical,
            skipped: 0,
            remaining: c.remaining,
        })
        .map_err(AppError::from)
    })
    .await
}

/// The result of reading the files that differ by checksum.
#[derive(Debug, Serialize)]
pub struct ContentDto {
    checked: usize,
    different: Vec<String>,
    identical: Vec<String>,
    skipped: usize,
    remaining: usize,
}

/// Reads the files below a folder that differ by size or checksum and compares their bytes.
#[tauri::command]
async fn compare_content(
    state: State<'_, AppState>,
    path: String,
    offset: Option<usize>,
    left: Option<String>,
    right: Option<String>,
) -> Result<ContentDto, AppError> {
    let (a, b) = (
        state.session(left.as_deref().or(Some("a")))?,
        state.session(right.as_deref().or(Some("b")))?,
    );
    blocking(move || {
        adv_session::compare::content_diff(&a, &b, &path, offset.unwrap_or(0), CONTENT_LIMIT)
            .map(|c| ContentDto {
                checked: c.checked,
                different: c.different,
                identical: c.identical,
                skipped: c.skipped,
                remaining: c.remaining,
            })
            .map_err(AppError::from)
    })
    .await
}

/// Lists a directory of the open session.
#[tauri::command]
async fn list_dir(
    state: State<'_, AppState>,
    path: String,
    side: Option<String>,
) -> Result<Vec<ItemDto>, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        s.list(&path)
            .map(|v| v.into_iter().map(ItemDto::from).collect())
            .map_err(AppError::from)
    })
    .await
}

/// Real kinds of the given files (a `.bin` can be a texture or a model).
#[tauri::command]
async fn file_kinds(
    state: State<'_, AppState>,
    paths: Vec<String>,
    side: Option<String>,
) -> Result<Vec<(String, &'static str)>, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        Ok(s.kinds(&paths)
            .into_iter()
            .map(|(p, k)| (p, k.name()))
            .collect())
    })
    .await
}

/// Totals for the open data: file, archive and byte counts, and per kind.
#[derive(Debug, Serialize, PartialEq)]
pub struct CensusDto {
    files: u64,
    paks: u64,
    bytes: u64,
    kinds: Vec<KindCount>,
}

/// One match of a search inside texts.
#[derive(Debug, Serialize, PartialEq)]
pub struct TextHitDto {
    path: String,
    /// Item number inside a `.loc` file.
    id: Option<u32>,
    snippet: String,
}

/// One `.loc` item.
#[derive(Debug, Serialize, PartialEq)]
pub struct LocItemDto {
    id: u32,
    key: Option<String>,
    text: String,
}

/// A page of `.loc` items.
#[derive(Debug, Serialize, PartialEq)]
pub struct LocPageDto {
    total: usize,
    matched: usize,
    offset: usize,
    items: Vec<LocItemDto>,
}

/// One level of a `.loc` file seen as folders.
#[derive(Debug, Serialize, PartialEq)]
pub struct LocFolderDto {
    folders: Vec<(String, usize)>,
    here: usize,
    items: Vec<LocItemDto>,
}

/// Files of one kind and their total size.
#[derive(Debug, Serialize, PartialEq)]
pub struct KindCount {
    kind: &'static str,
    count: u64,
    bytes: u64,
}

/// Game version read from `Profiles/game.version`, if the folder has it.
#[derive(Debug, Serialize, PartialEq)]
pub struct GameVersionDto {
    head: String,
    version: String,
    /// Source-control revision from a `.rev` file, empty when there is none.
    revision: String,
    /// Date of that revision (`YYYY-MM-DD`), empty when there is none.
    date: String,
}

/// The version of the opened game data, or nothing for raw data without that file.
#[tauri::command]
async fn game_version(
    state: State<'_, AppState>,
    side: Option<String>,
) -> Result<Option<GameVersionDto>, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        let v = s.game_version();
        let b = s.build_info().unwrap_or_default();
        if v.is_none() && b.version.is_empty() {
            return Ok(None);
        }
        // A game server has no `game.version`: its `Version.txt` is the source, marked by the head.
        let server_head = if v.is_none() && b.server {
            "Server"
        } else {
            ""
        };
        let (head, version) =
            v.map_or((server_head.to_owned(), b.version), |v| (v.head, v.version));
        Ok(Some(GameVersionDto {
            head,
            version,
            revision: b.revision,
            date: b.date,
        }))
    })
    .await
}

/// Counts everything in the open data (by file name, so a plain `.bin` counts as "other").
#[tauri::command]
async fn census(state: State<'_, AppState>, side: Option<String>) -> Result<CensusDto, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        let c = s.census().map_err(AppError::from)?;
        Ok(CensusDto {
            files: c.files,
            paks: c.paks,
            bytes: c.bytes,
            kinds: c
                .kinds
                .into_iter()
                .map(|(k, count, bytes)| KindCount {
                    kind: k.name(),
                    count,
                    bytes,
                })
                .collect(),
        })
    })
    .await
}

/// Completions for the path box (folders and `.pak` files); needs no open session.
#[tauri::command]
async fn complete_path(prefix: String) -> Result<Vec<String>, AppError> {
    blocking(move || Ok(adv_session::complete_path(&prefix))).await
}

/// Entry names of an archive file on disk that start with `prefix` (Tab in the console).
#[tauri::command]
async fn complete_entry(archive: String, prefix: String) -> Result<Vec<String>, AppError> {
    blocking(move || {
        Ok(adv_session::complete_entry(
            std::path::Path::new(&archive),
            &prefix,
        ))
    })
    .await
}

/// Lists files of one kind anywhere in the open data (at most 1000).
/// Most files one kind list returns (the page shows them in pages).
const KIND_LIST_LIMIT: usize = 200_000;

#[tauri::command]
async fn find_kind(
    state: State<'_, AppState>,
    kind: String,
    side: Option<String>,
) -> Result<Vec<String>, AppError> {
    let s = state.session(side.as_deref())?;
    let kind = FileKind::from_name(&kind).ok_or(AppError {
        code: "failed",
        detail: format!("unknown kind {kind}"),
    })?;
    blocking(move || s.find_kind(kind, KIND_LIST_LIMIT).map_err(AppError::from)).await
}

/// Finds files by part of the name (at most 300 hits).
#[tauri::command]
async fn search(
    state: State<'_, AppState>,
    query: String,
    scope: Option<String>,
    limit: Option<usize>,
    side: Option<String>,
) -> Result<Vec<String>, AppError> {
    let s = state.session(side.as_deref())?;
    let scope = scope.unwrap_or_default();
    let limit = limit.unwrap_or(300).clamp(1, 20_000);
    blocking(move || s.search_in(&scope, &query, limit).map_err(AppError::from)).await
}

/// Finds files by part of their text, including `.loc` keys and texts (300 hits unless `limit` asks for more, at most 20 000).
#[tauri::command]
async fn search_text(
    state: State<'_, AppState>,
    query: String,
    scope: Option<String>,
    limit: Option<usize>,
    side: Option<String>,
) -> Result<Vec<TextHitDto>, AppError> {
    let s = state.session(side.as_deref())?;
    let scope = scope.unwrap_or_default();
    let limit = limit.unwrap_or(300).clamp(1, 20_000);
    blocking(move || {
        s.search_text_in(&scope, &query, limit)
            .map(|v| {
                v.into_iter()
                    .map(|h| TextHitDto {
                        path: h.path,
                        id: h.id,
                        snippet: h.snippet,
                    })
                    .collect()
            })
            .map_err(AppError::from)
    })
    .await
}

/// One page of the items of a `.loc` file, optionally filtered by a query.
#[tauri::command]
async fn loc_page(
    state: State<'_, AppState>,
    path: String,
    query: String,
    offset: usize,
    limit: usize,
    side: Option<String>,
) -> Result<LocPageDto, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        s.loc_page(&path, &query, offset, limit)
            .map(|p| LocPageDto {
                total: p.total,
                matched: p.matched,
                offset: p.offset,
                items: p
                    .items
                    .into_iter()
                    .map(|i| LocItemDto {
                        id: i.id,
                        key: i.key,
                        text: i.text,
                    })
                    .collect(),
            })
            .map_err(AppError::from)
    })
    .await
}

/// One folder level of a `.loc` file whose keys are paths.
#[tauri::command]
async fn loc_folder(
    state: State<'_, AppState>,
    path: String,
    prefix: String,
    query: String,
    limit: usize,
    side: Option<String>,
) -> Result<LocFolderDto, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        s.loc_folder(&path, &prefix, &query, limit)
            .map(|f| LocFolderDto {
                folders: f.folders,
                here: f.here,
                items: f
                    .items
                    .into_iter()
                    .map(|i| LocItemDto {
                        id: i.id,
                        key: i.key,
                        text: i.text,
                    })
                    .collect(),
            })
            .map_err(AppError::from)
    })
    .await
}

/// Describes a file for the preview pane.
#[tauri::command]
async fn preview(
    state: State<'_, AppState>,
    path: String,
    texture_index: Option<usize>,
    side: Option<String>,
) -> Result<PreviewDto, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        s.preview(&path, Options { texture_index })
            .map(PreviewDto::from)
            .map_err(AppError::from)
    })
    .await
}

/// Parsed Office document content. The WebView only presents this Rust-produced model.
#[derive(Debug, Serialize, PartialEq)]
pub struct OfficePreviewDto {
    pub format: String,
    pub format_name: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub sections: usize,
    pub resources: usize,
    pub markdown: String,
    pub text: String,
}

/// Reads and parses Microsoft Office files in Rust, using the active virtual-file session.
#[tauri::command]
async fn office_preview(
    state: State<'_, AppState>,
    path: String,
    side: Option<String>,
) -> Result<OfficePreviewDto, AppError> {
    let session = state.session(side.as_deref())?;
    blocking(move || {
        let bytes = session
            .read_bounded(&path, adv_core::office::MAX_OFFICE_INPUT_BYTES as u64)
            .map_err(AppError::from)?;
        let parsed = adv_core::office::parse(&bytes).map_err(|error| AppError {
            code: "failed",
            detail: error.to_string(),
        })?;
        Ok(OfficePreviewDto {
            format: parsed.format,
            format_name: parsed.format_name,
            title: parsed.title,
            author: parsed.author,
            sections: parsed.sections,
            resources: parsed.resources,
            markdown: parsed.markdown,
            text: parsed.text,
        })
    })
    .await
}

/// Reads a standalone audio/video resource for the native WebView media element.
/// The response is binary IPC (not JSON byte arrays); large files are capped to protect memory.
#[tauri::command]
async fn get_media(
    state: State<'_, AppState>,
    path: String,
    side: Option<String>,
) -> Result<Response, AppError> {
    // Keep headroom for large standalone video resources (the previous 256 MiB cap rejected
    // valid files slightly larger than that). A bounded read still protects the WebView IPC.
    const MAX_MEDIA_BYTES: usize = 512 * 1024 * 1024;
    let s = state.session(side.as_deref())?;
    let bytes = blocking(move || {
        s.read_bounded(&path, MAX_MEDIA_BYTES as u64)
            .map_err(AppError::from)
    })
    .await?;
    Ok(Response::new(bytes))
}

#[tauri::command]
async fn read_binary_window(
    state: State<'_, AppState>,
    path: String,
    offset: u64,
    length: Option<u32>,
    side: Option<String>,
) -> Result<BinaryWindowDto, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        let window = s
            .read_window(&path, offset, length.unwrap_or(4096) as usize)
            .map_err(AppError::from)?;
        Ok(BinaryWindowDto {
            offset: window.offset,
            total_size: window.total_size,
            bytes: window.bytes,
        })
    })
    .await
}

/// One field of a data template laid over a resource.
#[derive(Debug, Serialize, PartialEq)]
pub struct HexFieldDto {
    pub path: String,
    pub offset: u64,
    pub len: u64,
    pub type_name: String,
    pub value: String,
}

/// A data template laid over the start of a resource.
#[derive(Debug, Serialize, PartialEq)]
pub struct HexTemplateDto {
    pub name: String,
    pub fields: Vec<HexFieldDto>,
    pub truncated: bool,
    pub inflated: bool,
    pub error: Option<String>,
}

/// A built-in data template.
#[derive(Debug, Serialize, PartialEq)]
pub struct HexTemplateInfoDto {
    pub name: String,
    pub text: String,
}

/// The built-in data templates for formats described in `docs/formats`.
#[tauri::command]
fn hex_templates() -> Vec<HexTemplateInfoDto> {
    adv_session::hextemplate::BUILTIN
        .iter()
        .map(|(name, text)| HexTemplateInfoDto {
            name: (*name).to_owned(),
            text: (*text).to_owned(),
        })
        .collect()
}

/// A built-in template that fits a resource.
#[derive(Debug, Serialize, PartialEq)]
pub struct HexSuggestionDto {
    pub name: String,
    pub title: String,
    pub why: String,
}

/// The built-in templates whose rules fit a resource, best first.
#[tauri::command]
async fn hex_template_suggest(
    state: State<'_, AppState>,
    path: String,
    side: Option<String>,
) -> Result<Vec<HexSuggestionDto>, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        Ok(s.hex_template_suggest(&path)
            .map_err(AppError::from)?
            .into_iter()
            .map(|x| HexSuggestionDto {
                name: x.name,
                title: x.title,
                why: x.why,
            })
            .collect())
    })
    .await
}

/// Lays a JSON data template over the first bytes of a resource (see `adv_session::hextemplate`).
#[tauri::command]
async fn hex_template(
    state: State<'_, AppState>,
    path: String,
    template: String,
    side: Option<String>,
) -> Result<HexTemplateDto, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        let l = s.hex_template(&path, &template).map_err(AppError::from)?;
        Ok(HexTemplateDto {
            name: l.name,
            fields: l
                .fields
                .into_iter()
                .map(|f| HexFieldDto {
                    path: f.path,
                    offset: f.offset,
                    len: f.len,
                    type_name: f.type_name,
                    value: f.value,
                })
                .collect(),
            truncated: l.truncated,
            inflated: l.inflated,
            error: l.error,
        })
    })
    .await
}

/// Checksums of a resource, or of `length` bytes from `offset`; a loose file is streamed.
#[tauri::command]
async fn hex_sums(
    state: State<'_, AppState>,
    path: String,
    offset: Option<u64>,
    length: Option<u64>,
    side: Option<String>,
) -> Result<HexSumsDto, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        let d = s
            .hex_sums(&path, offset.unwrap_or(0), length)
            .map_err(AppError::from)?;
        Ok(HexSumsDto {
            bytes: d.len,
            crc32: format!("{:08X}", d.crc32),
            adler32: format!("{:08X}", d.adler32),
            md5: d.md5,
            sha256: d.sha256,
        })
    })
    .await
}

/// The heuristic overview of the start of a resource; the analysis is `adv_core::hexlab::analyze`.
#[tauri::command]
async fn hex_analysis(
    state: State<'_, AppState>,
    path: String,
    side: Option<String>,
) -> Result<HexAnalysisDto, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        s.analyze_binary(&path)
            .map(HexAnalysisDto::from)
            .map_err(AppError::from)
    })
    .await
}

/// Searches a binary resource by an exact/masked byte pattern. A zero mask byte is a wildcard.
#[tauri::command]
async fn search_binary(
    state: State<'_, AppState>,
    path: String,
    pattern: Vec<u8>,
    mask: Vec<u8>,
    offset: u64,
    limit: Option<usize>,
    side: Option<String>,
) -> Result<BinarySearchDto, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        let result = s
            .search_binary(&path, &pattern, &mask, offset, limit.unwrap_or(100))
            .map_err(AppError::from)?;
        Ok(BinarySearchDto {
            matches: result.matches,
            next_offset: result.next_offset,
            scanned_bytes: result.scanned_bytes,
            complete: result.complete,
            total_size: result.total_size,
        })
    })
    .await
}

/// What a saved copy holds.
#[derive(Debug, Serialize, PartialEq)]
pub struct SavedCopyDto {
    pub bytes: u64,
    pub edits: usize,
}

/// Writes a copy of a resource with byte replacements (`[offset, bytes]`) to `dest`, chosen in the
/// save dialog. The original is never written; an edit never changes the size. The destination
/// must be an absolute path; the dialog has already asked about replacing a file.
#[tauri::command]
async fn hex_save_copy(
    state: State<'_, AppState>,
    path: String,
    edits: Vec<(u64, Vec<u8>)>,
    dest: String,
    side: Option<String>,
) -> Result<SavedCopyDto, AppError> {
    let s = state.session(side.as_deref())?;
    let output = PathBuf::from(&dest);
    state.check_output_path(&output)?;
    blocking(move || {
        let target = PathBuf::from(&dest);
        if !target.is_absolute() {
            return Err(AppError {
                code: "bad_path",
                detail: format!("{dest}: the destination must be an absolute path"),
            });
        }
        s.check_output_path(&target).map_err(AppError::from)?;
        let edits: Vec<adv_session::hexedit::Edit> = edits
            .into_iter()
            .map(|(offset, bytes)| adv_session::hexedit::Edit { offset, bytes })
            .collect();
        let saved = s
            .save_copy(&path, &target, &edits, true)
            .map_err(AppError::from)?;
        Ok(SavedCopyDto {
            bytes: saved.bytes,
            edits: saved.edits,
        })
    })
    .await
}

/// One change of a copy sent by the HEX editor: `replace` and `insert` carry `bytes`, `delete` a `length`.
#[derive(Debug, serde::Deserialize, PartialEq)]
pub struct HexOpDto {
    pub kind: String,
    pub offset: u64,
    #[serde(default)]
    pub bytes: Vec<u8>,
    #[serde(default)]
    pub length: u64,
}

/// Writes a changed copy (replace, insert, delete) to a new file chosen in the save dialog.
#[tauri::command]
async fn hex_save_ops(
    state: State<'_, AppState>,
    path: String,
    ops: Vec<HexOpDto>,
    dest: String,
    side: Option<String>,
) -> Result<SavedCopyDto, AppError> {
    use adv_session::hexedit::{Edit, Op};
    let s = state.session(side.as_deref())?;
    let output = PathBuf::from(&dest);
    state.check_output_path(&output)?;
    blocking(move || {
        let target = PathBuf::from(&dest);
        if !target.is_absolute() {
            return Err(AppError {
                code: "bad_path",
                detail: format!("{dest}: the destination must be an absolute path"),
            });
        }
        s.check_output_path(&target).map_err(AppError::from)?;
        let ops = ops
            .into_iter()
            .map(|o| match o.kind.as_str() {
                "replace" => Ok(Op::Replace(Edit {
                    offset: o.offset,
                    bytes: o.bytes,
                })),
                "insert" => Ok(Op::Insert(Edit {
                    offset: o.offset,
                    bytes: o.bytes,
                })),
                "delete" => Ok(Op::Delete {
                    offset: o.offset,
                    len: o.length,
                }),
                other => Err(AppError {
                    code: "failed",
                    detail: format!("unknown edit kind `{other}`"),
                }),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let saved = s
            .save_ops(&path, &target, &ops, true)
            .map_err(AppError::from)?;
        Ok(SavedCopyDto {
            bytes: saved.bytes,
            edits: saved.edits,
        })
    })
    .await
}

/// A file found inside a resource by its signature.
#[derive(Debug, Serialize, PartialEq)]
pub struct CarvedDto {
    pub offset: u64,
    pub len: u64,
    pub name: String,
    pub ext: String,
    /// True when the length comes from the format itself.
    pub exact: bool,
}

/// Files embedded in a resource, by signature (`adv hex carve`).
#[tauri::command]
async fn hex_carve(
    state: State<'_, AppState>,
    path: String,
    side: Option<String>,
) -> Result<Vec<CarvedDto>, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        Ok(s.hex_carve(&path, 64 * 1024 * 1024, 200)
            .map_err(AppError::from)?
            .into_iter()
            .map(|c| CarvedDto {
                offset: c.offset as u64,
                len: c.len as u64,
                name: c.name.to_owned(),
                ext: c.ext.to_owned(),
                exact: c.exact,
            })
            .collect())
    })
    .await
}

/// Writes a byte range of a resource to a new file chosen in the save dialog.
#[tauri::command]
async fn hex_save_range(
    state: State<'_, AppState>,
    path: String,
    offset: u64,
    length: u64,
    dest: String,
    side: Option<String>,
) -> Result<u64, AppError> {
    let s = state.session(side.as_deref())?;
    let output = PathBuf::from(&dest);
    state.check_output_path(&output)?;
    blocking(move || {
        let target = PathBuf::from(&dest);
        if !target.is_absolute() {
            return Err(AppError {
                code: "bad_path",
                detail: format!("{dest}: the destination must be an absolute path"),
            });
        }
        s.check_output_path(&target).map_err(AppError::from)?;
        s.save_range(&path, offset, length, &target, true)
            .map_err(AppError::from)
    })
    .await
}

/// One page of the differing byte runs of a resource on two clients.
#[derive(Debug, Serialize, PartialEq)]
pub struct HexDiffDto {
    /// `[offset, length]` of each run.
    pub runs: Vec<(u64, u64)>,
    pub next_offset: u64,
    pub complete: bool,
    pub a_size: u64,
    pub b_size: u64,
}

/// Compares `path` on this pane's client with `other_path` on `other_side` (default `"b"`), byte by
/// byte, in Rust (see `adv_session::compare::hex_diff`).
#[tauri::command]
async fn hex_diff(
    state: State<'_, AppState>,
    path: String,
    other_path: String,
    offset: u64,
    limit: Option<usize>,
    side: Option<String>,
    other_side: Option<String>,
) -> Result<HexDiffDto, AppError> {
    let a = state.session(side.as_deref())?;
    let b = state.session(other_side.as_deref().or(side.as_deref()))?;
    blocking(move || {
        let d = adv_session::compare::hex_diff(
            &a,
            &b,
            &path,
            &other_path,
            offset,
            limit.unwrap_or(2000),
        )
        .map_err(AppError::from)?;
        Ok(HexDiffDto {
            runs: d.runs,
            next_offset: d.next_offset,
            complete: d.complete,
            a_size: d.a_size,
            b_size: d.b_size,
        })
    })
    .await
}

/// One bounded page from a regular-expression search.
#[derive(Debug, Serialize, PartialEq)]
pub struct RegexSearchDto {
    /// `[offset, length]` of each match.
    pub matches: Vec<(u64, u64)>,
    pub next_offset: u64,
    pub complete: bool,
    pub total_size: u64,
}

/// Searches a binary resource with a byte-mode regular expression (see `adv_core::hexsearch`).
#[tauri::command]
async fn search_regex(
    state: State<'_, AppState>,
    path: String,
    pattern: String,
    ignore_case: bool,
    offset: u64,
    limit: Option<usize>,
    side: Option<String>,
) -> Result<RegexSearchDto, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        let r = s
            .search_regex(&path, &pattern, ignore_case, offset, limit.unwrap_or(100))
            .map_err(AppError::from)?;
        Ok(RegexSearchDto {
            matches: r.matches,
            next_offset: r.next_offset,
            complete: r.complete,
            total_size: r.total_size,
        })
    })
    .await
}

/// The PNG of an image preview.
#[tauri::command]
async fn get_image(
    state: State<'_, AppState>,
    path: String,
    texture_index: Option<usize>,
    side: Option<String>,
) -> Result<Response, AppError> {
    let s = state.session(side.as_deref())?;
    let png = blocking(move || match s.preview(&path, Options { texture_index }) {
        Ok(Preview::Image { png, .. }) => Ok(png),
        Ok(_) => Err(AppError {
            code: "wrong_kind",
            detail: format!("{path}: not a picture"),
        }),
        Err(e) => Err(AppError::from(e)),
    })
    .await?;
    Ok(Response::new(png))
}

/// A model packed as described in `adv_core::preview::mesh_bytes`.
#[tauri::command]
async fn get_mesh(
    state: State<'_, AppState>,
    path: String,
    side: Option<String>,
) -> Result<Response, AppError> {
    let s = state.session(side.as_deref())?;
    let bytes = blocking(move || s.mesh(&path).map_err(AppError::from)).await?;
    Ok(Response::new(bytes))
}

/// Animation clips next to a model (virtual paths).
#[tauri::command]
async fn get_clips(
    state: State<'_, AppState>,
    path: String,
    side: Option<String>,
) -> Result<Vec<String>, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || s.clips_of(&path).map_err(AppError::from)).await
}

/// A model with one animation clip as a binary glTF file.
#[tauri::command]
async fn get_animated_glb(
    state: State<'_, AppState>,
    path: String,
    clip: String,
    side: Option<String>,
) -> Result<Response, AppError> {
    let s = state.session(side.as_deref())?;
    let bytes = blocking(move || s.glb_animated(&path, &clip).map_err(AppError::from)).await?;
    Ok(Response::new(bytes))
}

/// A model with the textures of its elements (and optionally one clip) as a binary glTF file.
#[tauri::command]
async fn get_textured_glb(
    state: State<'_, AppState>,
    path: String,
    clip: Option<String>,
    texture: Option<String>,
    side: Option<String>,
) -> Result<Response, AppError> {
    let s = state.session(side.as_deref())?;
    let bytes = blocking(move || {
        s.glb_textured(&path, clip.as_deref(), texture.as_deref())
            .map_err(AppError::from)
    })
    .await?;
    Ok(Response::new(bytes))
}

/// The composite ships (`VesselResource` names) of the opened client.
#[tauri::command]
async fn vessel_list(
    state: State<'_, AppState>,
    side: Option<String>,
) -> Result<Vec<String>, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || s.vessels().map_err(AppError::from)).await
}

/// One ship as the JSON document of `adv vessel <client> <name> --json`.
#[tauri::command]
async fn vessel_json(
    state: State<'_, AppState>,
    name: String,
    side: Option<String>,
) -> Result<String, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        let ship = s.ship(&name).map_err(AppError::from)?;
        Ok(adv_session::vessel::ship_json(&ship))
    })
    .await
}

/// A ship assembled from the chosen equipment items and paint job as a binary glTF file (the
/// same model as `adv vessel <client> <name> --glb`).
#[tauri::command]
async fn vessel_glb(
    state: State<'_, AppState>,
    name: String,
    items: Option<Vec<String>>,
    paint: Option<String>,
    side: Option<String>,
) -> Result<Response, AppError> {
    let s = state.session(side.as_deref())?;
    let bytes = blocking(move || {
        s.ship_assemble(&name, items.as_deref(), paint.as_deref())
            .map(|e| e.glb)
            .map_err(AppError::from)
    })
    .await?;
    Ok(Response::new(bytes))
}

/// A part of a model for the assembly panel.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PartDto {
    index: usize,
    name: String,
    texture: Option<String>,
    shown: bool,
}

/// What the panel asks for.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssemblyDto {
    shown: Vec<usize>,
    textures: std::collections::HashMap<usize, String>,
    hires: bool,
    #[serde(default = "default_true")]
    fx: bool,
}

fn default_true() -> bool {
    true
}

/// The parts of a model with their default textures.
#[tauri::command]
async fn get_model_parts(
    state: State<'_, AppState>,
    path: String,
    side: Option<String>,
) -> Result<Vec<PartDto>, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        let parts = s.model_parts(&path).map_err(AppError::from)?;
        Ok(parts
            .into_iter()
            .map(|p| PartDto {
                index: p.index,
                name: p.name,
                texture: p.texture,
                shown: p.shown,
            })
            .collect())
    })
    .await
}

/// A model built from a choice of parts and textures (and optionally one clip) as a glTF file.
#[tauri::command]
async fn get_assembled_glb(
    state: State<'_, AppState>,
    path: String,
    clip: Option<String>,
    assembly: AssemblyDto,
    side: Option<String>,
) -> Result<Response, AppError> {
    let s = state.session(side.as_deref())?;
    let bytes = blocking(move || {
        let choice = adv_session::Assembly {
            shown: assembly.shown,
            textures: assembly.textures,
            hires: assembly.hires,
            fx: assembly.fx,
        };
        s.glb_assembled(&path, clip.as_deref(), &choice)
            .map_err(AppError::from)
    })
    .await?;
    Ok(Response::new(bytes))
}

/// One sound stream ready to play: a WAV file, or an MP3 file for streams that the bank keeps as
/// MP3 frames (the front end tells them apart by the first bytes).
#[tauri::command]
async fn get_audio(
    state: State<'_, AppState>,
    path: String,
    index: usize,
    side: Option<String>,
) -> Result<Response, AppError> {
    let s = state.session(side.as_deref())?;
    let sound = blocking(move || s.audio_play(&path, index).map_err(AppError::from)).await?;
    Ok(Response::new(sound))
}

/// Opens a video for the player.
#[tauri::command]
async fn video_open(
    state: State<'_, AppState>,
    path: String,
    side: Option<String>,
) -> Result<VideoInfoDto, AppError> {
    let s = state.session(side.as_deref())?;
    let m = blocking(move || s.video_open(&path).map_err(AppError::from)).await?;
    Ok(VideoInfoDto {
        width: m.width,
        height: m.height,
        chroma_shift_x: m.chroma_shift_x,
        chroma_shift_y: m.chroma_shift_y,
        fps: f64::from(m.fps_num) / f64::from(m.fps_den.max(1)),
        frames: m.frames,
        frame_bytes: m.frame_bytes(),
    })
}

/// The soundtrack of a video as WAV (empty when it has none).
#[tauri::command]
async fn video_audio(
    state: State<'_, AppState>,
    path: String,
    side: Option<String>,
) -> Result<Response, AppError> {
    let s = state.session(side.as_deref())?;
    let wav = blocking(move || s.video_audio(&path).map_err(AppError::from)).await?;
    Ok(Response::new(wav))
}

/// Up to `count` decoded frames of a video starting at `start`, as planar YCbCr.
#[tauri::command]
async fn video_frames(
    state: State<'_, AppState>,
    path: String,
    start: u64,
    count: usize,
    side: Option<String>,
) -> Result<Response, AppError> {
    let s = state.session(side.as_deref())?;
    let bytes =
        blocking(move || s.video_frames(&path, start, count).map_err(AppError::from)).await?;
    Ok(Response::new(bytes))
}

/// One row of the `doctor` report (see `adv_session::doctor`).
#[derive(Debug, Serialize)]
pub struct DoctorCheck {
    pub check: String,
    pub status: String,
    pub message: String,
}

/// Runs the doctor checks on a folder (the same function `adv doctor` calls).
#[tauri::command]
async fn doctor(path: String, manifest: Option<String>) -> Result<Vec<DoctorCheck>, AppError> {
    blocking(move || {
        let manifest = manifest.filter(|m| !m.trim().is_empty()).map(PathBuf::from);
        let checks = adv_session::doctor::run_with(&PathBuf::from(&path), manifest.as_deref());
        Ok(checks
            .into_iter()
            .map(|c| DoctorCheck {
                check: c.name.to_owned(),
                status: c.status.name().to_owned(),
                message: c.message,
            })
            .collect())
    })
    .await
}

/// One progress tick of a long Tools operation, sent to the UI as `tool-progress`.
#[derive(Debug, Clone, Serialize)]
pub struct ToolProgress {
    pub tool: String,
    pub done: u32,
    pub total: u32,
    pub note: String,
}

fn emit_progress(app: &AppHandle, tool: &str, done: u32, total: u32, note: &str) {
    let _ = app.emit(
        "tool-progress",
        ToolProgress {
            tool: tool.to_owned(),
            done,
            total,
            note: note.to_owned(),
        },
    );
}

/// One finished long Tools operation: the report lines the front end lists.
#[derive(Debug, Serialize)]
pub struct ToolReport {
    pub lines: Vec<String>,
    pub cancelled: bool,
}

/// Unpacks a whole `.pak` with the manifest (the engine of `adv extract-all`).
#[tauri::command]
async fn tool_extract_all(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    output: String,
) -> Result<ToolReport, AppError> {
    // The controls are shared by the UI, so only one tool may own them at a time.
    let run_guard = begin_tool(&state)?;
    let cancel = adv_session::tools::Cancel::from_flags(
        state.tool_cancel.clone(),
        state.tool_paused.clone(),
    );
    blocking(move || {
        let _run_guard = run_guard;
        let mut progress = |done: u32, total: u32, note: &str| {
            emit_progress(&app, "unpack", done, total, note);
        };
        let report = adv_session::tools::extract_all_archive(
            &PathBuf::from(&path),
            &PathBuf::from(&output),
            &mut progress,
            &cancel,
        )
        .map_err(|e| AppError {
            code: "failed",
            detail: e,
        })?;
        let mut lines = report.collisions;
        lines.extend(report.failed);
        lines.extend(report.skipped);
        if report.cancelled {
            lines.push("Cancelled; partial extraction output was removed".to_owned());
        }
        lines.push(format!(
            "Entries: {}, not written: {}",
            report.entries, report.not_written
        ));
        Ok(ToolReport {
            lines,
            cancelled: report.cancelled,
        })
    })
    .await
}

/// Checks the CRC of every entry of every `.pak` under `path` (the engine of `adv verify`).
#[tauri::command]
async fn tool_verify(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<ToolReport, AppError> {
    // The controls are shared by the UI, so only one tool may own them at a time.
    let run_guard = begin_tool(&state)?;
    let cancel = adv_session::tools::Cancel::from_flags(
        state.tool_cancel.clone(),
        state.tool_paused.clone(),
    );
    blocking(move || {
        let _run_guard = run_guard;
        let mut progress = |done: u32, total: u32, note: &str| {
            emit_progress(&app, "verify", done, total, note);
        };
        let report = adv_session::tools::verify_crc(&PathBuf::from(&path), &mut progress, &cancel)
            .map_err(|e| AppError {
                code: "failed",
                detail: e,
            })?;
        let mut lines = report.problems;
        lines.push(format!("Verified: {}, problems: {}", report.ok, report.bad));
        Ok(ToolReport {
            lines,
            cancelled: report.cancelled,
        })
    })
    .await
}

/// Packs an `extract-all` folder into a new `.pak` (the engine of `adv pack`).
#[tauri::command]
async fn tool_pack(
    app: AppHandle,
    state: State<'_, AppState>,
    folder: String,
    source: String,
    output: String,
) -> Result<ToolReport, AppError> {
    // The controls are shared by the UI, so only one tool may own them at a time.
    let run_guard = begin_tool(&state)?;
    let cancel = adv_session::tools::Cancel::from_flags(
        state.tool_cancel.clone(),
        state.tool_paused.clone(),
    );
    blocking(move || {
        let _run_guard = run_guard;
        let mut progress = |done: u32, total: u32, note: &str| {
            emit_progress(&app, "pack", done, total, note);
        };
        let report = adv_session::tools::pack_from_manifest(
            &PathBuf::from(&source),
            &PathBuf::from(&folder),
            &PathBuf::from(&output),
            false,
            &mut progress,
            &cancel,
        )
        .map_err(|e| AppError {
            code: "failed",
            detail: e,
        })?;
        Ok(ToolReport {
            lines: vec![format!(
                "Entries: {}, changed: {}",
                report.entries, report.changed
            )],
            cancelled: report.cancelled,
        })
    })
    .await
}

/// Runs extract-all, pack and the byte comparison on a copy of the archive
/// (the engine of `adv verify-roundtrip`).
#[tauri::command]
async fn tool_roundtrip(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<ToolReport, AppError> {
    // The controls are shared by the UI, so only one tool may own them at a time.
    let run_guard = begin_tool(&state)?;
    let cancel = adv_session::tools::Cancel::from_flags(
        state.tool_cancel.clone(),
        state.tool_paused.clone(),
    );
    blocking(move || {
        let _run_guard = run_guard;
        let mut progress = |done: u32, total: u32, note: &str| {
            emit_progress(&app, "roundtrip", done, total, note);
        };
        let report = adv_session::tools::verify_roundtrip(
            &PathBuf::from(&path),
            None,
            &mut progress,
            &cancel,
        )
        .map_err(|e| AppError {
            code: "failed",
            detail: e,
        })?;
        Ok(ToolReport {
            lines: report.lines,
            cancelled: report.cancelled,
        })
    })
    .await
}

/// Makes a texture `.bin` from a picture (the engine of `adv tex import`).
#[tauri::command]
async fn tool_tex_import(
    state: State<'_, AppState>,
    image: String,
    like: String,
    dxt: Option<u8>,
    output: String,
) -> Result<ToolReport, AppError> {
    let run_guard = begin_tool(&state)?;
    blocking(move || {
        let _run_guard = run_guard;
        let lines = adv_session::tools::texture_import(
            &PathBuf::from(&image),
            &PathBuf::from(&like),
            dxt,
            &PathBuf::from(&output),
            false,
        )
        .map_err(|e| AppError {
            code: "failed",
            detail: e,
        })?;
        Ok(ToolReport {
            lines,
            cancelled: false,
        })
    })
    .await
}

/// One run of the console: the captured stdout, stderr and the exit code of the `adv`
/// arguments.
#[derive(Debug, Serialize)]
pub struct ConsoleRun {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

/// Runs `adv <args>` in-process through the CLI library and captures the output. The same
/// engine as the binary; nothing is written into game files that the command itself would
/// not write.
#[tauri::command]
async fn cli_console(args: Vec<String>) -> Result<ConsoleRun, AppError> {
    blocking(move || {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = adv_cli::run_args(args, &mut out, &mut err).map_err(|e| AppError {
            code: "failed",
            detail: e,
        })?;
        Ok(ConsoleRun {
            code,
            stdout: String::from_utf8_lossy(&out).into_owned(),
            stderr: String::from_utf8_lossy(&err).into_owned(),
        })
    })
    .await
}

/// Asks the running Tools operation to stop at the next entry boundary.
#[tauri::command]
fn tool_cancel(state: State<'_, AppState>) -> bool {
    state
        .tool_cancel
        .store(true, std::sync::atomic::Ordering::SeqCst);
    true
}

/// Pauses the running Tools operation at the next entry boundary.
#[tauri::command]
fn tool_pause(state: State<'_, AppState>) -> bool {
    state
        .tool_paused
        .store(true, std::sync::atomic::Ordering::SeqCst);
    true
}

/// Resumes a paused Tools operation.
#[tauri::command]
fn tool_resume(state: State<'_, AppState>) -> bool {
    state
        .tool_paused
        .store(false, std::sync::atomic::Ordering::SeqCst);
    true
}

/// Writes a file or its converted form to a place the user chose in the save dialog.
///
/// `format` is `raw` (the file as stored), `png` (a picture), `wav` (one sound stream, chosen
/// by `index`) `obj` or `glb` (a model), `txt`, `html` or `xml` (a text file or `.loc`).
#[tauri::command]
async fn save_as(
    state: State<'_, AppState>,
    path: String,
    format: String,
    dest: String,
    texture_index: Option<usize>,
    index: Option<usize>,
    side: Option<String>,
) -> Result<(), AppError> {
    let s = state.session(side.as_deref())?;
    let target = PathBuf::from(&dest);
    if !target.is_absolute() {
        return Err(AppError {
            code: "bad_path",
            detail: format!("{dest}: the destination must be an absolute path"),
        });
    }
    state.check_output_path(&target)?;
    blocking(move || {
        if format == "avi" {
            // Written to the file piece by piece: an uncompressed video is far too big for memory.
            s.video_avi(&path, &target)?;
            return Ok(());
        }
        let bytes: Vec<u8> = match format.as_str() {
            "raw" => s.read(&path)?,
            "png" => match s.preview(&path, Options { texture_index })? {
                Preview::Image { png, .. } => png,
                _ => {
                    return Err(AppError {
                        code: "wrong_kind",
                        detail: format!("{path}: not a picture"),
                    });
                }
            },
            "wav" => s.audio_wav(&path, index.unwrap_or(0))?,
            "mp3" => s.audio_mp3(&path, index.unwrap_or(0))?,
            "obj" => s.obj(&path)?.into_bytes(),
            "glb" => s.glb(&path)?,
            "txt" | "html" | "xml" | "csv" => s.export_text(&path, &format)?,
            other => {
                return Err(AppError {
                    code: "wrong_kind",
                    detail: format!("unknown export format {other:?}"),
                });
            }
        };
        std::fs::write(&target, bytes).map_err(|e| AppError {
            code: "failed",
            detail: format!("{}: {e}", target.display()),
        })
    })
    .await
}

/// What an export of every stream of a sound bank did.
#[derive(Debug, Serialize, PartialEq)]
pub struct BankExportDto {
    pub folder: String,
    pub written: usize,
    pub failed: Vec<String>,
}

fn absolute_dir(dir: &str) -> Result<PathBuf, AppError> {
    let target = PathBuf::from(dir);
    if target.is_absolute() {
        Ok(target)
    } else {
        Err(AppError {
            code: "bad_path",
            detail: format!("{dir}: the destination must be an absolute path"),
        })
    }
}

/// A file found by [`query_files`].
#[derive(Debug, Serialize, PartialEq)]
pub struct QueryHitDto {
    pub path: String,
    pub kind: String,
    pub size: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub vertices: Option<u32>,
    pub triangles: Option<u32>,
}

/// Files by kind, name pattern, size and texture size (the same search as `adv query`).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn query_files(
    state: State<'_, AppState>,
    under: String,
    kind: Option<String>,
    name: Option<String>,
    min_size: Option<u64>,
    min_width: Option<u32>,
    min_height: Option<u32>,
    min_vertices: Option<u32>,
    max_vertices: Option<u32>,
    limit: usize,
    side: Option<String>,
) -> Result<Vec<QueryHitDto>, AppError> {
    use adv_session::query::{Query, kind_name, parse_kind};
    let s = state.session(side.as_deref())?;
    blocking(move || {
        let kind = match kind.as_deref().filter(|k| !k.is_empty()) {
            Some(k) => Some(parse_kind(k).ok_or_else(|| AppError {
                code: "bad_path",
                detail: format!("unknown kind {k:?}"),
            })?),
            None => None,
        };
        let q = Query {
            kind,
            name: name.filter(|n| !n.is_empty()),
            min_size,
            min_width,
            min_height,
            min_vertices,
            max_vertices,
            ..Query::default()
        };
        Ok(s.query(&under, &q, limit.min(1000))
            .map_err(AppError::from)?
            .into_iter()
            .map(|h| QueryHitDto {
                path: h.path,
                kind: kind_name(h.kind).to_owned(),
                size: h.size,
                width: h.pixels.map(|p| p.0),
                height: h.pixels.map(|p| p.1),
                vertices: h.mesh.map(|m| m.0),
                triangles: h.mesh.map(|m| m.1),
            })
            .collect())
    })
    .await
}

/// One texture a part of a model refers to.
#[derive(Debug, Serialize, PartialEq)]
pub struct DepDto {
    pub part: String,
    pub role: String,
    pub resource: String,
    pub path: Option<String>,
}

/// The textures every part of a model refers to (the same list as `adv deps`).
#[tauri::command]
async fn model_deps(
    state: State<'_, AppState>,
    path: String,
    side: Option<String>,
) -> Result<Vec<DepDto>, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        Ok(s.model_deps(&path)
            .map_err(AppError::from)?
            .into_iter()
            .map(|d| DepDto {
                part: d.part,
                role: d.role.to_owned(),
                resource: d.resource,
                path: d.path,
            })
            .collect())
    })
    .await
}

/// The work folder shared with the command line: its path and where it comes from
/// (`env`, `saved` or `default`).
#[derive(Debug, Serialize, PartialEq)]
pub struct WorkDirDto {
    pub dir: String,
    pub source: String,
}

#[tauri::command]
fn work_dir_get() -> WorkDirDto {
    let (dir, source) = adv_cli::work_dir();
    WorkDirDto {
        dir: dir.display().to_string(),
        source: source.to_owned(),
    }
}

/// Saves the work folder for the app, the console and the command line (empty: forget it).
#[tauri::command]
fn work_dir_set(dir: String) -> Result<(), AppError> {
    adv_cli::set_saved_work_dir(&dir).map_err(|detail| AppError {
        code: "failed",
        detail,
    })
}

/// Copies a file as it is stored into a folder (the work folder); returns the path written.
#[tauri::command]
async fn copy_to_folder(
    state: State<'_, AppState>,
    path: String,
    dir: String,
    side: Option<String>,
) -> Result<String, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        let dir = absolute_dir(&dir)?;
        let out = s.copy_out(&path, &dir).map_err(AppError::from)?;
        Ok(out.display().to_string())
    })
    .await
}

/// Writes a folder with everything below it into a new folder inside `dir`: `mode` is `raw`
/// (files as stored) or `png` (textures as pictures).
#[tauri::command]
async fn export_folder(
    state: State<'_, AppState>,
    path: String,
    dir: String,
    mode: String,
    side: Option<String>,
) -> Result<BankExportDto, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        let dir = absolute_dir(&dir)?;
        let r = s
            .export_folder(&path, &dir, &mode)
            .map_err(AppError::from)?;
        Ok(BankExportDto {
            folder: r.folder.display().to_string(),
            written: r.written,
            failed: r.failed,
        })
    })
    .await
}

/// Writes every stream of a sound bank as `wav` or `mp3` files into a new folder inside `dir`.
#[tauri::command]
async fn export_bank(
    state: State<'_, AppState>,
    path: String,
    dir: String,
    format: String,
    side: Option<String>,
) -> Result<BankExportDto, AppError> {
    let s = state.session(side.as_deref())?;
    blocking(move || {
        let dir = absolute_dir(&dir)?;
        let r = s
            .export_bank(&path, &dir, &format)
            .map_err(AppError::from)?;
        Ok(BankExportDto {
            folder: r.folder.display().to_string(),
            written: r.written,
            failed: r.failed,
        })
    })
    .await
}

/// The largest text report the app writes.
const MAX_REPORT: usize = 256 * 1024 * 1024;

/// Writes a text report (a CSV list of differences) made by the page to a file chosen in the save
/// dialog. Only `.csv` and `.txt` files are written.
#[tauri::command]
async fn save_text(state: State<'_, AppState>, dest: String, text: String) -> Result<(), AppError> {
    let output = PathBuf::from(&dest);
    if !output.is_absolute() {
        return Err(AppError {
            code: "bad_path",
            detail: format!("{dest}: the destination must be an absolute .csv or .txt path"),
        });
    }
    state.check_output_path(&output)?;
    blocking(move || {
        let target = PathBuf::from(&dest);
        let ext = target
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase());
        if !target.is_absolute() || !matches!(ext.as_deref(), Some("csv" | "txt")) {
            return Err(AppError {
                code: "bad_path",
                detail: format!("{dest}: the destination must be an absolute .csv or .txt path"),
            });
        }
        if text.len() > MAX_REPORT {
            return Err(AppError {
                code: "wrong_kind",
                detail: "the report is too big".to_string(),
            });
        }
        std::fs::write(&target, text).map_err(|e| AppError {
            code: "failed",
            detail: format!("{}: {e}", target.display()),
        })
    })
    .await
}

/// The largest screenshot the app writes.
const MAX_SCREENSHOT: usize = 64 * 1024 * 1024;

/// A ship model with its textures is far bigger than a picture.
const MAX_MODEL: usize = 512 * 1024 * 1024;

/// What the page may write through `save_screenshot`: a PNG picture, a binary glTF or an OBJ text,
/// each only under its own extension.
fn check_page_file(target: &std::path::Path, data: &[u8]) -> Result<(), AppError> {
    let ext = target
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase());
    let fits = match ext.as_deref() {
        Some("png") => data.len() <= MAX_SCREENSHOT && data.starts_with(b"\x89PNG\r\n\x1a\n"),
        Some("glb") => data.len() <= MAX_MODEL && data.starts_with(b"glTF"),
        Some("obj") => data.len() <= MAX_MODEL && std::str::from_utf8(data).is_ok(),
        _ => false,
    };
    if fits {
        Ok(())
    } else {
        Err(AppError {
            code: "wrong_kind",
            detail: "only a PNG, GLB or OBJ file of a sensible size, matching its extension, can be saved"
                .to_string(),
        })
    }
}

/// Writes a file made by the page (a PNG screenshot, or a GLB or OBJ of a ship) to a file chosen in
/// the save dialog.
#[tauri::command]
async fn save_screenshot(
    state: State<'_, AppState>,
    dest: String,
    data: Vec<u8>,
) -> Result<(), AppError> {
    let output = PathBuf::from(&dest);
    if !output.is_absolute() {
        return Err(AppError {
            code: "bad_path",
            detail: format!("{dest}: the destination must be an absolute path"),
        });
    }
    state.check_output_path(&output)?;
    blocking(move || {
        let target = PathBuf::from(&dest);
        if !target.is_absolute() {
            return Err(AppError {
                code: "bad_path",
                detail: format!("{dest}: the destination must be an absolute path"),
            });
        }
        check_page_file(&target, &data)?;
        std::fs::write(&target, data).map_err(|e| AppError {
            code: "failed",
            detail: format!("{}: {e}", target.display()),
        })
    })
    .await
}

/// Starts the app.
pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            open_path,
            list_dir,
            compare_dir,
            compare_tree,
            compare_content,
            compare_sums,
            file_kinds,
            search,
            search_text,
            loc_page,
            loc_folder,
            preview,
            get_media,
            office_preview,
            read_binary_window,
            search_binary,
            search_regex,
            hex_diff,
            hex_save_copy,
            hex_save_ops,
            hex_carve,
            hex_save_range,
            hex_analysis,
            hex_sums,
            hex_template,
            hex_templates,
            hex_template_suggest,
            get_image,
            get_mesh,
            get_clips,
            get_animated_glb,
            get_textured_glb,
            get_model_parts,
            get_assembled_glb,
            get_audio,
            video_open,
            video_frames,
            video_audio,
            save_as,
            save_screenshot,
            save_text,
            census,
            find_kind,
            game_version,
            complete_path,
            copy_to_folder,
            export_bank,
            export_folder,
            model_deps,
            vessel_list,
            vessel_json,
            vessel_glb,
            query_files,
            work_dir_get,
            work_dir_set,
            complete_entry,
            doctor,
            tool_extract_all,
            tool_verify,
            tool_pack,
            tool_roundtrip,
            tool_tex_import,
            tool_cancel,
            tool_pause,
            tool_resume,
            cli_console
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("the app failed to start: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_get_stable_codes() {
        let e = AppError::from(SessionError::NotFound("x".into()));
        assert_eq!(e.code, "not_found");
        assert!(e.detail.contains('x'));
        assert_eq!(
            AppError::from(SessionError::BadPath("..".into())).code,
            "bad_path"
        );
        assert_eq!(
            AppError::from(SessionError::WrongKind("d".into())).code,
            "wrong_kind"
        );
        assert_eq!(
            AppError::from(SessionError::Failed("f".into())).code,
            "failed"
        );
        let none = AppState::default().session(None).err().map(|e| e.code);
        assert_eq!(none, Some("no_session"));
    }

    #[test]
    fn page_files_must_match_their_extension() {
        let ok =
            |name: &str, data: &[u8]| check_page_file(std::path::Path::new(name), data).is_ok();
        assert!(ok("a.PNG", b"\x89PNG\r\n\x1a\n"));
        assert!(ok("a.glb", b"glTF\x02\0\0\0"));
        assert!(ok("a.obj", b"v 0 0 0\n"));
        assert!(!ok("a.exe", b"glTF"));
        assert!(!ok("a.png", b"glTF"));
        assert!(!ok("a.glb", b"v 0 0 0"));
    }

    #[test]
    fn tools_reject_concurrent_runs_and_release_the_slot() {
        let state = AppState::default();
        let first = begin_tool(&state).expect("first run");
        assert_eq!(begin_tool(&state).unwrap_err().code, "busy");
        drop(first);
        assert!(begin_tool(&state).is_ok());
    }

    #[test]
    fn preview_json_has_a_kind_tag_and_no_picture_bytes() {
        let dto = PreviewDto::from(Preview::Image {
            width: 4,
            height: 4,
            png: vec![1, 2, 3],
            format: "DXT1".into(),
            guessed: true,
            candidates: vec![(4, 4)],
            index: 0,
            labels: vec!["DXT1".into()],
        });
        let json = format!("{dto:?}");
        assert!(!json.contains("png"));
        assert!(matches!(dto, PreviewDto::Image { width: 4, .. }));
    }
}
