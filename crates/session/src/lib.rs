//! A virtual file system over a game data folder.
//!
//! Real directories and `.pak` archives are shown as one tree: a `.pak` file behaves like a
//! directory, so `Packs/Models.pak/creatures/x.bin` is a valid path. Paths use `/` and are
//! relative to the opened root. The desktop app is a thin shell over this crate.

use adv_core::archive::{Archive, Kind};
use adv_core::browse::{FileKind, Node, build_tree, classify};
use adv_core::loc::LocFile;
use adv_core::preview::{self, Options, Preview};
use adv_core::{Layer, Limits};
use adv_core::{db, db32};
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Errors of the session layer; the text is English and technical, the app translates it.
#[derive(Debug)]
pub enum SessionError {
    /// The virtual path is not valid (empty parts, `..`, drive letters).
    BadPath(String),
    /// Nothing exists at the path.
    NotFound(String),
    /// The item is a directory where a file is needed, or the other way round.
    WrongKind(String),
    /// A file could not be read or parsed.
    Failed(String),
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadPath(s) => write!(f, "invalid path: {s}"),
            Self::NotFound(s) => write!(f, "not found: {s}"),
            Self::WrongKind(s) => write!(f, "wrong kind of item: {s}"),
            Self::Failed(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for SessionError {}

/// One row of a directory listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Name without the parent path.
    pub name: String,
    /// True for directories and for `.pak` archives (which can be entered).
    pub is_dir: bool,
    /// True for a `.pak` archive.
    pub is_pak: bool,
    /// File size in bytes (files only).
    pub size: Option<u64>,
    /// Number of files below (directories inside a `.pak` only).
    pub files: Option<usize>,
    /// Guessed kind by name (files only).
    pub kind: FileKind,
}

/// Totals over everything reachable from the root.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Census {
    /// Number of files (archive entries and real files; archives themselves are not counted).
    pub files: u64,
    /// Number of `.pak` archives.
    pub paks: u64,
    /// Total size of the files in bytes.
    pub bytes: u64,
    /// Files and bytes per kind, judged by name only (a plain `.bin` counts as `Other`).
    pub kinds: Vec<(FileKind, u64, u64)>,
    /// Files and bytes per type: the `.(Type).bin` tag of a resource file (lower case, with
    /// `.hi` kept apart) or the extension, sorted by name.
    pub types: Vec<(String, u64, u64)>,
}

/// The type of a file as [`Census::types`] names it.
fn type_tag(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if let Some(at) = lower.rfind(".(") {
        return lower[at..].to_string();
    }
    lower
        .rsplit_once('.')
        .map_or_else(|| "(none)".to_string(), |(_, e)| format!(".{e}"))
}

/// Content of `Profiles/game.version` in the game data folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameVersion {
    /// Four-character tag at offset 4.
    pub head: String,
    /// Version text such as `17.0.4.2.78`.
    pub version: String,
}

/// Parses `game.version`: bytes 4..8 are a tag, bytes 8..12 a little-endian length, then the
/// version text. Returns `None` for anything shorter or not text.
#[must_use]
pub fn parse_game_version(data: &[u8]) -> Option<GameVersion> {
    let plain = (|| {
        let head = std::str::from_utf8(data.get(4..8)?).ok()?;
        let len = usize::try_from(u32::from_le_bytes(data.get(8..12)?.try_into().ok()?)).ok()?;
        let text = std::str::from_utf8(data.get(12..12usize.checked_add(len)?)?).ok()?;
        Some(GameVersion {
            head: head.trim_matches('\0').to_string(),
            version: text.trim_matches('\0').trim().to_string(),
        })
    })();
    if plain.is_some() {
        return plain;
    }
    // `ver3` (client 1.0) has three numbers before the tag.
    let (head, version) = adv_core::gamever::read_version_text(data).ok()?;
    Some(GameVersion { head, version })
}

/// Plain listing of a parsed `game.version`: the version line, then every directory with its
/// files and sizes. No words, so it needs no translation.
fn game_version_text(v: &adv_core::gamever::GameVersion) -> String {
    use std::fmt::Write;
    let mut out = format!("{} ({})\n", v.version, v.tag);
    for dir in &v.dirs {
        let _ = writeln!(out, "\n{}", dir.path);
        for f in &dir.files {
            let _ = writeln!(out, "  {}\t{}", f.name, f.size);
        }
    }
    out
}

/// Plain listing of a parsed `client.version`: the number of files and their total packed size,
/// then one `path<TAB>packed size<TAB>MD5` line per file.
fn client_version_text(v: &adv_core::gamever::ClientVersion) -> String {
    use std::fmt::Write;
    let total: u64 = v.files.iter().map(|f| f.packed_size).sum();
    let mut out = format!("{}\t{total}\n", v.files.len());
    for f in &v.files {
        let md5: String = f.md5.iter().map(|b| format!("{b:02x}")).collect();
        let _ = writeln!(out, "\n{}\t{}\t{md5}", f.path, f.packed_size);
    }
    out
}

/// Completions for a path typed in the path box: the folders and archive files (`.pak`, `.zip`, `.tar`, `.tar.gz`, `.tgz`, `.gz`) in the typed
/// directory whose names start with the typed rest (ASCII case-insensitive). Folders end with
/// the separator the user typed. Needs a separator in the input; at most 50 results, sorted.
#[must_use]
pub fn complete_path(input: &str) -> Vec<String> {
    const MAX: usize = 50;
    let Some(cut) = input.rfind(['/', '\\']) else {
        return Vec::new();
    };
    let (head, rest) = input.split_at(cut + 1);
    let sep = &input[cut..=cut];
    let Ok(entries) = std::fs::read_dir(head) else {
        return Vec::new();
    };
    let rest_lower = rest.to_ascii_lowercase();
    let mut out: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.to_ascii_lowercase().starts_with(&rest_lower) {
                return None;
            }
            let is_dir = e.file_type().ok()?.is_dir();
            if !is_dir && !is_pak(&name) {
                return None;
            }
            Some(if is_dir {
                format!("{head}{name}{sep}")
            } else {
                format!("{head}{name}")
            })
        })
        .collect();
    out.sort_by_key(|p| p.trim_end_matches(['/', '\\']).to_ascii_lowercase());
    out.truncate(MAX);
    out
}

/// Entry names of the archive file `archive` that start with `prefix` (ASCII case-insensitive), for
/// Tab completion of `--entry` and entry arguments. Needs a readable archive; at most 50, sorted.
#[must_use]
pub fn complete_entry(archive: &std::path::Path, prefix: &str) -> Vec<String> {
    const MAX: usize = 50;
    let Ok(file) = std::fs::File::open(archive) else {
        return Vec::new();
    };
    let Ok(pak) = adv_core::PakArchive::open(BufReader::new(file), adv_core::Limits::default())
    else {
        return Vec::new();
    };
    let want = prefix.to_ascii_lowercase();
    let mut out: Vec<String> = pak
        .entries()
        .iter()
        .map(|e| e.path.as_str().to_owned())
        .filter(|n| n.to_ascii_lowercase().starts_with(&want))
        .take(MAX * 40)
        .collect();
    out.sort_by_key(|n| n.to_ascii_lowercase());
    out.truncate(MAX);
    out
}

/// Maximum number of bytes returned by one binary-window request.
pub const MAX_BINARY_WINDOW: usize = 64 * 1024;
/// Maximum number of bytes in a binary search pattern.
pub const MAX_BINARY_PATTERN: usize = 256;
/// Maximum results returned by one binary search page.
pub const MAX_BINARY_SEARCH_HITS: usize = 500;
/// Search reads loose files in bounded chunks (plus a pattern overlap).
pub const BINARY_SEARCH_CHUNK_BYTES: usize = 64 * 1024;
/// Absolute ceiling for candidate starting offsets inspected by one search IPC call.
pub const MAX_BINARY_SEARCH_SCAN_BYTES_PER_REQUEST: u64 = 8 * 1024 * 1024;
/// Comparison-work ceiling; long patterns reduce the candidate-offset budget proportionally.
pub const MAX_BINARY_SEARCH_COMPARISONS_PER_REQUEST: u64 = 32 * 1024 * 1024;

fn binary_search_candidate_budget(pattern_len: usize) -> u64 {
    let comparisons = MAX_BINARY_SEARCH_COMPARISONS_PER_REQUEST
        / u64::try_from(pattern_len.max(1)).unwrap_or(u64::MAX);
    MAX_BINARY_SEARCH_SCAN_BYTES_PER_REQUEST.min(comparisons.max(1))
}
/// Archive formats currently expose decoded entries as `Vec<u8>`; keep this bounded until
/// streaming decoded-entry readers exist for every supported archive kind.
pub const MAX_ARCHIVE_BINARY_SEARCH_BYTES: u64 = 64 * 1024 * 1024;
/// Cache at most one decoded archive resource while its Hex Workbench is being inspected.
pub const MAX_CACHED_BINARY_ENTRY_BYTES: usize = 64 * 1024 * 1024;
/// Unknown resources above this size open in the Hex Workbench instead of being fully parsed.
pub const MAX_AUTOMATIC_UNKNOWN_PREVIEW_BYTES: u64 = 8 * 1024 * 1024;
/// How much of a resource a data template is laid over.
pub const HEX_TEMPLATE_BYTES: usize = 4 * 1024 * 1024;
/// The bounded sample used to classify a large unknown resource before opening it.
const BINARY_PREVIEW_SAMPLE_BYTES: usize = 64 * 1024;

/// A bounded byte range from a loose file or an archive entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryWindow {
    /// Absolute offset of the first returned byte.
    pub offset: u64,
    /// Total decoded size of the resource.
    pub total_size: u64,
    /// Bytes in this window. May be shorter at end-of-file.
    pub bytes: Vec<u8>,
}

/// One page of matches from a regular-expression search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexSearchResult {
    /// `(offset, length)` of each match, in ascending order.
    pub matches: Vec<(u64, u64)>,
    /// First offset not examined; use as the next request's start offset.
    pub next_offset: u64,
    /// True when the end of the resource has been reached.
    pub complete: bool,
    /// Total decoded resource size.
    pub total_size: u64,
}

/// The most bytes one regular-expression page examines.
pub const REGEX_PAGE_BYTES: u64 = 64 * 1024 * 1024;
const REGEX_STEP: usize = 1024 * 1024;
const REGEX_LOOKAHEAD: usize = 4096;

fn regex_pages(
    re: &regex::bytes::Regex,
    total: u64,
    start: u64,
    max_matches: usize,
    read_at: &mut dyn FnMut(u64, usize) -> Result<Vec<u8>, SessionError>,
) -> Result<RegexSearchResult, SessionError> {
    let mut cursor = start.min(total);
    let mut examined = 0u64;
    let mut matches: Vec<(u64, u64)> = Vec::new();
    while cursor < total && examined < REGEX_PAGE_BYTES {
        let want = usize::try_from(total - cursor)
            .unwrap_or(usize::MAX)
            .min(REGEX_STEP + REGEX_LOOKAHEAD);
        let buf = read_at(cursor, want)?;
        if buf.is_empty() {
            return Err(SessionError::Failed(
                "the data changed while it was searched".into(),
            ));
        }
        let last = cursor + buf.len() as u64 >= total;
        let accept = if last { buf.len() } else { REGEX_STEP };
        for (offset, len) in adv_core::hexsearch::find_regex(&buf, re, 0, usize::MAX) {
            if offset >= accept {
                break;
            }
            matches.push((cursor + offset as u64, len as u64));
            if matches.len() >= max_matches {
                let next = cursor + offset as u64 + 1;
                return Ok(RegexSearchResult {
                    matches,
                    next_offset: next,
                    complete: next >= total,
                    total_size: total,
                });
            }
        }
        cursor += accept as u64;
        examined += accept as u64;
    }
    Ok(RegexSearchResult {
        matches,
        next_offset: cursor,
        complete: cursor >= total,
        total_size: total,
    })
}

/// One page of matches from a binary pattern search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinarySearchResult {
    /// Absolute offsets of matches, in ascending order.
    pub matches: Vec<u64>,
    /// First candidate offset not examined; use as the next request's start offset.
    pub next_offset: u64,
    /// Number of candidate starting offsets examined in this page.
    pub scanned_bytes: u64,
    /// True when the end of the resource has been reached.
    pub complete: bool,
    /// Total decoded resource size.
    pub total_size: u64,
}

fn matches_pattern(candidate: &[u8], pattern: &[u8], mask: &[u8]) -> bool {
    candidate.len() >= pattern.len()
        && pattern
            .iter()
            .zip(mask)
            .enumerate()
            .all(|(index, (expected, mask))| candidate[index] & mask == expected & mask)
}

fn search_slice(
    data: &[u8],
    pattern: &[u8],
    mask: &[u8],
    start_offset: u64,
    max_matches: usize,
    max_scan_bytes: u64,
) -> BinarySearchResult {
    let total_size = data.len() as u64;
    let candidate_count = if pattern.len() as u64 > total_size {
        0
    } else {
        total_size - pattern.len() as u64 + 1
    };
    let start = start_offset.min(candidate_count);
    let scan_end = candidate_count.min(start.saturating_add(max_scan_bytes.max(1)));
    let mut matches = Vec::new();
    let mut cursor = start;

    if pattern.is_empty() || pattern.len() != mask.len() || pattern.len() as u64 > total_size {
        return BinarySearchResult {
            matches,
            next_offset: candidate_count,
            scanned_bytes: 0,
            complete: true,
            total_size,
        };
    }

    while cursor < scan_end {
        let candidate_offsets = (scan_end - cursor).min(BINARY_SEARCH_CHUNK_BYTES as u64) as usize;
        let wanted = candidate_offsets.saturating_add(pattern.len().saturating_sub(1));
        let available = (total_size - cursor).min(wanted as u64) as usize;
        let begin = cursor as usize;
        let buffer = &data[begin..begin + available];
        for index in 0..candidate_offsets {
            if matches_pattern(&buffer[index..index + pattern.len()], pattern, mask) {
                let absolute = cursor + index as u64;
                matches.push(absolute);
                if matches.len() >= max_matches {
                    let next_offset = absolute.saturating_add(1);
                    return BinarySearchResult {
                        matches,
                        next_offset,
                        scanned_bytes: next_offset.saturating_sub(start),
                        complete: next_offset >= candidate_count,
                        total_size,
                    };
                }
            }
        }
        cursor = cursor.saturating_add(candidate_offsets as u64);
    }

    BinarySearchResult {
        matches,
        next_offset: scan_end,
        scanned_bytes: scan_end.saturating_sub(start),
        complete: scan_end >= candidate_count,
        total_size,
    }
}

/// Escapes text for XML or HTML and drops characters XML cannot carry (control characters
/// other than tab, line feed and carriage return).
fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if u32::from(c) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

/// The entry of `dir` whose name equals `name` ignoring ASCII case.
fn child_ci(dir: &Path, name: &str) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))
        .map(|e| e.path())
}

/// One level of a `.loc` file seen as folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocFolder {
    /// Sub-folders with the number of items below each, by name.
    pub folders: Vec<(String, usize)>,
    /// Items directly in this folder (all of them, even when `items` is cut).
    pub here: usize,
    /// The items directly in this folder, at most 500.
    pub items: Vec<adv_core::loc::LocItem>,
}

/// A page of `.loc` items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocPage {
    /// Items in the whole file.
    pub total: usize,
    /// Items that match the query (all of them for an empty query).
    pub matched: usize,
    /// Position of the first returned item among the matches.
    pub offset: usize,
    /// The items of this page.
    pub items: Vec<adv_core::loc::LocItem>,
}

/// One hit of a text search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextHit {
    /// Virtual path of the file.
    pub path: String,
    /// Item number inside a `.loc` file, to open the viewer on that item.
    pub id: Option<u32>,
    /// Where the text matched: a `.loc` key or line, shortened to one line.
    pub snippet: String,
}

/// Longest plain text file the text search reads, in bytes (`.loc` files are bounded by the
/// session limits instead).
const MAX_SEARCHED_BYTES: usize = 2 * 1024 * 1024;
/// Most hits one file can give, so a single `.loc` with thousands of matches cannot fill the list.
const MAX_HITS_PER_FILE: usize = 5;

/// Cuts a one-line excerpt of `text` around the first case-insensitive match of `needle`
/// (already lower case); `None` when there is no match.
fn excerpt(text: &str, needle: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let at = lower.find(needle)?;
    // Lowercasing can change byte lengths, so work on the character index of the match.
    let char_at = lower[..at].chars().count();
    let chars: Vec<char> = text.chars().collect();
    let from = char_at.saturating_sub(40);
    let to = (char_at + needle.chars().count() + 80).min(chars.len());
    let one_line: String = chars[from.min(chars.len())..to]
        .iter()
        .map(|c| if c.is_control() { ' ' } else { *c })
        .collect();
    let mut out = String::new();
    if from > 0 {
        out.push('…');
    }
    out.push_str(one_line.trim());
    if to < chars.len() {
        out.push('…');
    }
    Some(out)
}

/// Build information from a `<revision>.rev` text file shipped next to the game data, or from the
/// `Version.txt` of a game server (`Server Version = ...`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BuildInfo {
    /// The version came from a server `Version.txt` (the key was `Server Version`).
    pub server: bool,
    /// `Version = 1.1.02.0`.
    pub version: String,
    /// `Revision: 168362`.
    pub revision: String,
    /// Date part of `Last Changed Date`, such as `2010-06-03`.
    pub date: String,
}

/// Parses a `.rev` file (plain `key: value` lines, non-UTF-8 bytes are tolerated). Returns
/// `None` when no version is found.
#[must_use]
pub fn parse_build_info(data: &[u8]) -> Option<BuildInfo> {
    let text = String::from_utf8_lossy(data.get(..data.len().min(8192))?);
    let mut info = BuildInfo::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once(['=', ':']) else {
            continue;
        };
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "version" | "server version" if info.version.is_empty() => {
                info.server = key.trim().eq_ignore_ascii_case("server version");
                info.version = value.to_string();
            }
            "revision" if info.revision.is_empty() => info.revision = value.to_string(),
            "last changed date" if info.date.is_empty() => {
                info.date = value.split_whitespace().next().unwrap_or("").to_string();
            }
            _ => {}
        }
    }
    (!info.version.is_empty()).then_some(info)
}

struct OpenPak {
    pak: Archive<BufReader<File>>,
    tree: Node,
}

/// Maximum number of archives retained by a session. Active operations keep their own Arc.
const MAX_CACHED_PAKS: usize = 12;

#[derive(Default)]
struct PakCache {
    entries: HashMap<PathBuf, Arc<Mutex<OpenPak>>>,
    lru: VecDeque<PathBuf>,
}

impl PakCache {
    fn get(&mut self, path: &Path) -> Option<Arc<Mutex<OpenPak>>> {
        let open = Arc::clone(self.entries.get(path)?);
        self.lru.retain(|entry| entry != path);
        self.lru.push_back(path.to_path_buf());
        Some(open)
    }

    fn insert(&mut self, path: PathBuf, open: OpenPak) -> Arc<Mutex<OpenPak>> {
        if let Some(existing) = self.get(&path) {
            return existing;
        }
        let open = Arc::new(Mutex::new(open));
        let _ = self.entries.insert(path.clone(), Arc::clone(&open));
        self.lru.retain(|entry| entry != &path);
        self.lru.push_back(path);
        while self.entries.len() > MAX_CACHED_PAKS {
            let Some(oldest) = self.lru.pop_front() else {
                break;
            };
            let _ = self.entries.remove(&oldest);
        }
        open
    }
}

/// Texture width and height by lower-case resource name.
/// Largest texture picture embedded in an exported model.
const MAX_TEXTURE_PNG: usize = 16 * 1024 * 1024;

type TextureSizes = HashMap<String, (u32, u32)>;
/// Texture files of all archives: lower-case path inside the archive to (archive, real path).
type TextureIndex = HashMap<String, Vec<(PathBuf, String)>>;
type ModelBindings = HashMap<String, Vec<adv_core::binding::ElementBinding>>;

/// Texture-binding coverage of one client; see [`Session::bind_coverage`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BindCoverage {
    /// Geometry resources with element bindings in the database.
    pub geometries: usize,
    /// Model elements over all those geometries.
    pub elements: usize,
    /// Elements whose diffuse texture name is absent in the record.
    pub elements_no_diffuse: usize,
    /// Elements whose diffuse texture file exists in the client's archives.
    pub textures_resolved: usize,
    /// Elements whose diffuse texture file was not found (name, up to [`MAX_MISSING`]).
    pub textures_missing: usize,
    /// First few missing texture names (lower-case, as the database spells them).
    pub missing_samples: Vec<String>,
    /// Record layout the database was read with, such as `1.1`.
    pub layout: &'static str,
}

impl BindCoverage {
    /// Elements that carry a diffuse texture name (resolved and missing together).
    #[must_use]
    pub fn elements_with_diffuse(&self) -> usize {
        self.textures_resolved + self.textures_missing
    }
}

/// How many missing names [`BindCoverage`] keeps as samples.
pub const MAX_MISSING: usize = 20;

/// Counts the coverage over the bindings map, asking `probe` whether a texture resource
/// name (lower-case, `.xdb`) exists in the client's archives.
fn coverage_from(map: &ModelBindings, probe: &dyn Fn(&str) -> bool) -> BindCoverage {
    let mut out = BindCoverage::default();
    for elements in map.values() {
        if !elements.is_empty() {
            out.geometries += 1;
        }
        for e in elements {
            out.elements += 1;
            let Some(diffuse) = &e.diffuse else {
                out.elements_no_diffuse += 1;
                continue;
            };
            let stem = diffuse.strip_suffix(".(texture).xdb");
            let want = stem.map(|s| format!("{s}.(texture).bin"));
            if want.as_deref().is_some_and(probe) {
                out.textures_resolved += 1;
            } else {
                out.textures_missing += 1;
                if out.missing_samples.len() < MAX_MISSING {
                    out.missing_samples.push(diffuse.clone());
                }
            }
        }
    }
    out
}

/// One part of a model as the assembly panel lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartInfo {
    /// Position in the model's element list.
    pub index: usize,
    /// Name of the part, such as `hair_3`.
    pub name: String,
    /// Virtual path of the texture the database gives it.
    pub texture: Option<String>,
    /// Whether the default look shows it.
    pub shown: bool,
}

/// A choice of parts and textures for [`Session::glb_assembled`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Assembly {
    /// Indices of the parts to draw.
    pub shown: Vec<usize>,
    /// Texture path chosen by hand for a part, by index.
    pub textures: HashMap<usize, String>,
    /// Use the sharp level of a texture when there is one.
    pub hires: bool,
    /// Overlay the effect textures (`*FX` glow masks from the material params) as the
    /// emissive layer of the export. On by default; the viewer exposes a switch.
    pub fx: bool,
}

/// An opened data folder or single archive.
pub struct Session {
    root: PathBuf,
    /// Set when a single `.pak` was opened: only this archive is shown in the root.
    only: Option<String>,
    limits: Limits,
    paks: Mutex<PakCache>,
    /// A one-entry cache avoids re-decoding a compressed archive resource on every Hex page.
    binary_cache: Mutex<Option<(String, Arc<Vec<u8>>)>>,
    /// The last parsed `.loc` file, so paging through it does not parse it again.
    loc_cache: Mutex<Option<(String, Arc<LocFile>)>>,
    /// The `BaseLoc*.pak` that holds the resource databases, found on first use.
    base_pak: std::sync::OnceLock<Option<PathBuf>>,
    /// Texture records of the resource databases (`pack` and `Maps_<name>`), by lower-case name.
    texdbs: Mutex<HashMap<String, Arc<TextureSizes>>>,
    /// Model elements and their textures from the 7.0 pack, by lower-case `…(Geometry).xdb`.
    bindings: Mutex<Option<Arc<ModelBindings>>>,
    /// Name of the record layout `bindings` was read with.
    binding_layout: Mutex<&'static str>,
    /// The 32-bit resource database with its pointer-fix table (object graph of the Cloud
    /// Pirates family), loaded on first use.
    object_db: std::sync::OnceLock<Option<Arc<crate::vessel::ObjectDb>>>,
    /// Every `(Texture).bin` of every archive of the folder, built on first use. A model's
    /// texture may lie in another archive than the model (client 1.1 keeps the default skins in
    /// `BaseLoc*.pak`).
    tex_index: std::sync::OnceLock<TextureIndex>,
    /// Every entry of every archive of the folder as an `archive/entry` path, by lower-case entry
    /// path; built on first use to find the file of a database resource (`adv vessel --export`).
    entry_index: std::sync::OnceLock<HashMap<String, String>>,
    /// What `Version.pak` says about the client, read on first use.
    version_pak: std::sync::OnceLock<Option<adv_core::clientid::VersionPakInfo>>,
    /// The video the player is reading (virtual path and decoder), so frames come in order.
    video: Mutex<Option<(String, adv_core::video::VideoStream)>>,
}

/// Where a virtual path points.
enum Target {
    /// A real file or directory.
    Fs(PathBuf),
    /// Inside an archive; `inner` is the path in it (empty for the archive itself).
    Pak { file: PathBuf, inner: String },
}

/// Collects the paks that may carry the resource databases (`BaseLoc*.pak`, `Bin.pak`,
/// `System*.pak`; not the HiRes or Mini variants) up to three levels deep.
fn collect_base_paks(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if depth > 3 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        if p.is_dir() {
            collect_base_paks(&p, depth + 1, out);
        } else if (name.starts_with("baseloc")
            || name.starts_with("bin.")
            || name.starts_with("system"))
            && name.ends_with(".pak")
            && !name.contains("hires")
            && !name.contains("mini")
        {
            out.push(p);
        }
    }
}

/// `.pak` archives, plain `.zip` files (mods, add-ons), `.tar`, `.tar.gz`, `.tgz` and `.gz` files
/// are entered like folders.
/// Collects every `.pak` below `dir` (up to three levels deep) except the HiRes variants and the
/// Mini variants that repeat a pak beside them. A Mini pak alone is kept: the 7.0 client of the
/// maintainer holds `Characters.Mini.pak` and `Items.Mini.pak` with no full version.
fn collect_all_paks(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if depth > 3 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut here = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        if p.is_dir() {
            collect_all_paks(&p, depth + 1, out);
        } else if name.ends_with(".pak") && !name.contains("hires") {
            here.push((p, name));
        }
    }
    let names: Vec<String> = here.iter().map(|(_, n)| n.clone()).collect();
    for (p, name) in here {
        let full = name.replace(".mini.pak", ".pak");
        if !name.contains("mini") || (full != name && !names.contains(&full)) {
            out.push(p);
        }
    }
}

fn is_pak(name: &str) -> bool {
    Kind::from_name(name).is_some()
}

fn split(vpath: &str) -> Result<Vec<&str>, SessionError> {
    let mut out = Vec::new();
    for c in vpath.split('/') {
        if c.is_empty() {
            continue;
        }
        if c == ".." || c == "." || c.contains(['\\', ':', '\0']) {
            return Err(SessionError::BadPath(vpath.to_string()));
        }
        out.push(c);
    }
    Ok(out)
}

impl Session {
    /// Opens a data folder, or a single `.pak` file (shown as the only item of the root).
    ///
    /// # Errors
    ///
    /// Fails when the path does not exist or is neither a directory nor a file.
    pub fn open(path: &Path) -> Result<Self, SessionError> {
        let meta = std::fs::metadata(path)
            .map_err(|e| SessionError::Failed(format!("{}: {e}", path.display())))?;
        let (root, only) = if meta.is_dir() {
            (path.to_path_buf(), None)
        } else {
            let parent = path
                .parent()
                .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            (parent, Some(name))
        };
        let session = Self {
            root,
            only,
            limits: Limits::default(),
            paks: Mutex::new(PakCache::default()),
            binary_cache: Mutex::new(None),
            loc_cache: Mutex::new(None),
            video: Mutex::new(None),
            base_pak: std::sync::OnceLock::new(),
            texdbs: Mutex::new(HashMap::new()),
            bindings: Mutex::new(None),
            binding_layout: Mutex::new(""),
            object_db: std::sync::OnceLock::new(),
            tex_index: std::sync::OnceLock::new(),
            entry_index: std::sync::OnceLock::new(),
            version_pak: std::sync::OnceLock::new(),
        };
        if let Some(name) = &session.only {
            if !is_pak(name) {
                return Err(SessionError::WrongKind(format!(
                    "{}: expected a folder or an archive (.pak, .zip, .tar, .tar.gz, .tgz, .gz)",
                    path.display()
                )));
            }
            // Fail early on a damaged archive.
            session.with_pak(path, |_| Ok(()))?;
        }
        Ok(session)
    }

    /// The folder the virtual paths start at.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Refuses to overwrite source files in an opened client.
    ///
    /// New files are allowed. For a directory session, existing files under the opened root
    /// are protected; for a single-archive session, the archive itself is protected.
    /// Symlink destinations are rejected to prevent writes being redirected through a link.
    pub fn check_output_path(&self, output: &Path) -> Result<(), SessionError> {
        if !output.is_absolute() {
            return Err(SessionError::BadPath(format!(
                "{}: output path must be absolute",
                output.display()
            )));
        }
        if std::fs::symlink_metadata(output).is_ok_and(|metadata| metadata.file_type().is_symlink())
        {
            return Err(SessionError::BadPath(format!(
                "{}: writing through a symbolic link is not allowed",
                output.display()
            )));
        }
        let resolved = if output.exists() {
            std::fs::canonicalize(output)
        } else {
            let parent = output.parent().ok_or_else(|| {
                SessionError::BadPath(format!(
                    "{}: output has no parent directory",
                    output.display()
                ))
            })?;
            let name = output.file_name().ok_or_else(|| {
                SessionError::BadPath(format!("{}: output has no file name", output.display()))
            })?;
            std::fs::canonicalize(parent).map(|p| p.join(name))
        }
        .map_err(|error| SessionError::Failed(format!("{}: {error}", output.display())))?;
        let root = std::fs::canonicalize(&self.root)
            .map_err(|error| SessionError::Failed(format!("{}: {error}", self.root.display())))?;

        let protected = if let Some(only) = &self.only {
            let source = std::fs::canonicalize(root.join(only)).map_err(|error| {
                SessionError::Failed(format!("{}: {error}", root.join(only).display()))
            })?;
            resolved == source
        } else {
            output.exists() && resolved.starts_with(&root)
        };
        if protected {
            return Err(SessionError::BadPath(format!(
                "{}: refusing to overwrite an existing file in an opened client; choose another destination",
                output.display()
            )));
        }
        Ok(())
    }

    fn with_pak<T>(
        &self,
        file: &Path,
        f: impl FnOnce(&mut OpenPak) -> Result<T, SessionError>,
    ) -> Result<T, SessionError> {
        // Cache lookup is brief. Opening a cold archive also happens outside the global lock,
        // and each archive has its own lock so unrelated paks can be read concurrently.
        let cached = {
            let mut cache = self
                .paks
                .lock()
                .map_err(|_| SessionError::Failed("archive cache lock poisoned".into()))?;
            cache.get(file)
        };
        let open = if let Some(open) = cached {
            open
        } else {
            let fh = File::open(file)
                .map_err(|e| SessionError::Failed(format!("{}: {e}", file.display())))?;
            let name = file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let pak = Archive::open(BufReader::new(fh), &name, self.limits)
                .map_err(|e| SessionError::Failed(format!("{}: {e}", file.display())))?;
            let tree = build_tree(pak.entries());
            let opened = OpenPak { pak, tree };
            let mut cache = self
                .paks
                .lock()
                .map_err(|_| SessionError::Failed("archive cache lock poisoned".into()))?;
            cache.insert(file.to_path_buf(), opened)
        };
        let mut open = open
            .lock()
            .map_err(|_| SessionError::Failed("archive lock poisoned".into()))?;
        f(&mut open)
    }

    fn read_pak_binary_cached(
        &self,
        file: &Path,
        inner: &str,
        vpath: &str,
        max_size: Option<u64>,
    ) -> Result<Arc<Vec<u8>>, SessionError> {
        let cache_key = format!("{}::{}", file.display(), inner);
        {
            let cache = self
                .binary_cache
                .lock()
                .map_err(|_| SessionError::Failed("binary cache lock poisoned".into()))?;
            if let Some((key, data)) = cache.as_ref()
                && key == &cache_key
            {
                if max_size.is_some_and(|limit| data.len() as u64 > limit) {
                    return Err(SessionError::Failed(format!(
                        "{vpath}: cached decoded entry is {} bytes; this binary operation is limited to {} bytes in memory. Extract the entry to a regular file to inspect larger resources",
                        data.len(),
                        max_size.unwrap_or_default()
                    )));
                }
                return Ok(Arc::clone(data));
            }
        }
        let output_limit = max_size.unwrap_or(
            self.limits
                .max_entry_size
                .max(self.limits.max_inflated_size),
        );
        let data = self.with_pak(file, |open| {
            let entry = open
                .pak
                .entries()
                .iter()
                .find(|entry| entry.path.as_str() == inner)
                .cloned()
                .ok_or_else(|| SessionError::NotFound(vpath.to_string()))?;
            if max_size.is_some_and(|limit| entry.size > limit) {
                return Err(SessionError::Failed(format!(
                    "{vpath}: archive entry is {} bytes; this binary operation is limited to {} bytes in memory. Extract the entry to a regular file to inspect larger resources",
                    entry.size, max_size.unwrap_or_default()
                )));
            }
            let (bytes, _) = open
                .pak
                .read_bounded(&entry, Layer::Decoded, output_limit)
                .map_err(|error| match (error, max_size) {
                    (adv_core::Error::Limit(message), Some(limit)) => {
                        SessionError::Failed(format!(
                            "{vpath}: {message}; Binary Workbench archive limit is {limit} bytes. Extract the entry to a regular file to inspect larger resources"
                        ))
                    }
                    (error, _) => SessionError::Failed(format!("{vpath}: {error}")),
                })?;
            if max_size.is_some_and(|limit| bytes.len() as u64 > limit) {
                return Err(SessionError::Failed(format!(
                    "{vpath}: decoded archive entry is {} bytes; this binary operation is limited to {} bytes in memory. Extract the entry to a regular file to inspect larger resources",
                    bytes.len(), max_size.unwrap_or_default()
                )));
            }
            Ok(bytes)
        })?;
        let data = Arc::new(data);
        if data.len() <= MAX_CACHED_BINARY_ENTRY_BYTES {
            *self
                .binary_cache
                .lock()
                .map_err(|_| SessionError::Failed("binary cache lock poisoned".into()))? =
                Some((cache_key, Arc::clone(&data)));
        }
        Ok(data)
    }

    fn resolve(&self, vpath: &str) -> Result<Target, SessionError> {
        let parts = split(vpath)?;
        if let (Some(only), Some(first)) = (&self.only, parts.first())
            && first != only
        {
            return Err(SessionError::NotFound(vpath.to_string()));
        }
        let mut cur = self.root.clone();
        for (i, part) in parts.iter().enumerate() {
            cur.push(part);
            if is_pak(part) && cur.is_file() {
                return Ok(Target::Pak {
                    file: cur,
                    inner: parts[i + 1..].join("/"),
                });
            }
            if !cur.exists() {
                return Err(SessionError::NotFound(vpath.to_string()));
            }
        }
        Ok(Target::Fs(cur))
    }

    /// Lists a directory (the empty path is the root).
    ///
    /// # Errors
    ///
    /// Fails for an invalid or missing path, or a path that is a file.
    pub fn list(&self, vpath: &str) -> Result<Vec<Item>, SessionError> {
        let mut items = match self.resolve(vpath)? {
            Target::Fs(dir) => {
                if !dir.is_dir() {
                    return Err(SessionError::WrongKind(vpath.to_string()));
                }
                self.list_fs(&dir)?
            }
            Target::Pak { file, inner } => self.with_pak(&file, |open| {
                let node = open
                    .tree
                    .dir(&inner)
                    .ok_or_else(|| SessionError::NotFound(vpath.to_string()))?;
                let entries = open.pak.entries();
                let mut v: Vec<Item> = node
                    .dirs
                    .iter()
                    .map(|(n, c)| Item {
                        name: n.clone(),
                        is_dir: true,
                        is_pak: false,
                        size: None,
                        files: Some(c.total_files()),
                        kind: FileKind::Other,
                    })
                    .collect();
                v.extend(node.files.iter().map(|(n, &i)| Item {
                    name: n.clone(),
                    is_dir: false,
                    is_pak: false,
                    size: entries.get(i).map(|e| e.size),
                    files: None,
                    kind: classify(n, &[]),
                }));
                Ok(v)
            })?,
        };
        items.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(items)
    }

    fn list_fs(&self, dir: &Path) -> Result<Vec<Item>, SessionError> {
        let rd = std::fs::read_dir(dir)
            .map_err(|e| SessionError::Failed(format!("{}: {e}", dir.display())))?;
        let mut out = Vec::new();
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if dir == self.root && self.only.as_ref().is_some_and(|o| *o != name) {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            let pak = meta.is_file() && is_pak(&name);
            out.push(Item {
                is_dir: meta.is_dir() || pak,
                is_pak: pak,
                size: meta.is_file().then_some(meta.len()),
                files: None,
                kind: if meta.is_file() {
                    classify(&name, &[])
                } else {
                    FileKind::Other
                },
                name,
            });
        }
        Ok(out)
    }

    /// Reads a whole file (inflating the extra zlib layer of archive entries).
    ///
    /// # Errors
    ///
    /// Fails for a missing path, a directory, a size over the limit or a damaged archive.
    pub fn read(&self, vpath: &str) -> Result<Vec<u8>, SessionError> {
        match self.resolve(vpath)? {
            Target::Fs(p) => {
                if !p.is_file() {
                    return Err(SessionError::WrongKind(vpath.to_string()));
                }
                let f =
                    File::open(&p).map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
                let cap = self.limits.max_inflated_size;
                let mut buf = Vec::new();
                f.take(cap + 1)
                    .read_to_end(&mut buf)
                    .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
                if buf.len() as u64 > cap {
                    return Err(SessionError::Failed(format!("{vpath}: file is too large")));
                }
                Ok(buf)
            }
            Target::Pak { file, inner } => self.with_pak(&file, |open| {
                let entry = open
                    .pak
                    .entries()
                    .iter()
                    .find(|entry| entry.path.as_str() == inner)
                    .cloned()
                    .ok_or_else(|| SessionError::NotFound(vpath.to_string()))?;
                open.pak
                    .read(&entry, Layer::Decoded)
                    .map(|(bytes, _)| bytes)
                    .map_err(|error| SessionError::Failed(format!("{vpath}: {error}")))
            }),
        }
    }

    /// Reads a file only when its decoded size is within the caller's limit.
    ///
    /// The limit is checked against filesystem metadata or the archive entry before allocating
    /// the decoded buffer. The same virtual-path and archive decoding rules as `read` apply.
    pub fn read_bounded(&self, vpath: &str, max_bytes: u64) -> Result<Vec<u8>, SessionError> {
        let cap = max_bytes
            .min(self.limits.max_inflated_size)
            .min(self.limits.max_entry_size);
        match self.resolve(vpath)? {
            Target::Fs(path) => {
                if !path.is_file() {
                    return Err(SessionError::WrongKind(vpath.to_string()));
                }
                let file =
                    File::open(&path).map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
                if file.metadata().is_ok_and(|m| m.len() > cap) {
                    return Err(SessionError::Failed(format!(
                        "{vpath}: file exceeds the {cap} byte read limit"
                    )));
                }
                let mut bytes = Vec::new();
                file.take(cap.saturating_add(1))
                    .read_to_end(&mut bytes)
                    .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
                if bytes.len() as u64 > cap {
                    return Err(SessionError::Failed(format!(
                        "{vpath}: file exceeds the {cap} byte read limit"
                    )));
                }
                Ok(bytes)
            }
            Target::Pak { file, inner } => self.with_pak(&file, |open| {
                let entry = open
                    .pak
                    .entries()
                    .iter()
                    .find(|entry| entry.path.as_str() == inner)
                    .cloned()
                    .ok_or_else(|| SessionError::NotFound(vpath.to_string()))?;
                if entry.size > cap {
                    return Err(SessionError::Failed(format!(
                        "{vpath}: archive entry is {} bytes; read limit is {cap} bytes",
                        entry.size
                    )));
                }
                open.pak
                    .read_bounded(&entry, Layer::Decoded, cap)
                    .map(|(bytes, _)| bytes)
                    .map_err(|error| SessionError::Failed(format!("{vpath}: {error}")))
            }),
        }
    }

    /// Reads a bounded byte window without loading a loose file in full.
    ///
    /// Archive entries are decoded through the existing archive reader and then sliced; this
    /// preserves the same decoded-byte semantics as [`Session::read`]. The request is capped at
    /// [`MAX_BINARY_WINDOW`] so it is safe to expose through desktop IPC.
    ///
    /// # Errors
    ///
    /// Fails for a missing path, a directory, a damaged archive or an entry over the session
    /// limits. An offset beyond EOF returns an empty window at EOF.
    pub fn read_window(
        &self,
        vpath: &str,
        offset: u64,
        length: usize,
    ) -> Result<BinaryWindow, SessionError> {
        let length = length.min(MAX_BINARY_WINDOW);
        match self.resolve(vpath)? {
            Target::Fs(path) => {
                if !path.is_file() {
                    return Err(SessionError::WrongKind(vpath.to_string()));
                }
                let mut file =
                    File::open(&path).map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
                let total_size = file
                    .metadata()
                    .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?
                    .len();
                let start = offset.min(total_size);
                file.seek(SeekFrom::Start(start))
                    .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
                let wanted = (total_size - start).min(length as u64);
                let mut bytes = Vec::with_capacity(wanted as usize);
                file.take(wanted)
                    .read_to_end(&mut bytes)
                    .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
                Ok(BinaryWindow {
                    offset: start,
                    total_size,
                    bytes,
                })
            }
            Target::Pak { file, inner } => {
                let data = self.read_pak_binary_cached(
                    &file,
                    &inner,
                    vpath,
                    Some(MAX_CACHED_BINARY_ENTRY_BYTES as u64),
                )?;
                let total_size = data.len() as u64;
                let start = offset.min(total_size) as usize;
                let end = start.saturating_add(length).min(data.len());
                Ok(BinaryWindow {
                    offset: start as u64,
                    total_size,
                    bytes: data[start..end].to_vec(),
                })
            }
        }
    }

    /// CRC-32, Adler-32, MD5 and SHA-256 of a resource, or of `length` bytes from `offset` (the rest
    /// of the data when `length` is `None`). A loose file is read in pieces, so a whole pack of any
    /// size can be checked; an archive entry is decoded first (within the cached-entry limit).
    ///
    /// # Errors
    ///
    /// Fails for a missing path, a directory, a damaged archive or a read error.
    pub fn hex_sums(
        &self,
        vpath: &str,
        offset: u64,
        length: Option<u64>,
    ) -> Result<adv_core::hexlab::DigestSet, SessionError> {
        let mut digests = adv_core::hexlab::Digests::new();
        match self.resolve(vpath)? {
            Target::Fs(path) => {
                let fail = |e: std::io::Error| SessionError::Failed(format!("{vpath}: {e}"));
                if !path.is_file() {
                    return Err(SessionError::WrongKind(vpath.to_string()));
                }
                let mut file = File::open(&path).map_err(fail)?;
                let total = file.metadata().map_err(fail)?.len();
                let start = offset.min(total);
                let mut left = length.map_or(total - start, |l| l.min(total - start));
                file.seek(SeekFrom::Start(start)).map_err(fail)?;
                let mut buf = vec![0u8; 1 << 20];
                while left > 0 {
                    let want = usize::try_from(left.min(buf.len() as u64)).unwrap_or(buf.len());
                    let n = file.read(&mut buf[..want]).map_err(fail)?;
                    if n == 0 {
                        break;
                    }
                    digests.update(&buf[..n]);
                    left -= n as u64;
                }
            }
            Target::Pak { file, inner } => {
                let data = self.read_pak_binary_cached(
                    &file,
                    &inner,
                    vpath,
                    Some(MAX_CACHED_BINARY_ENTRY_BYTES as u64),
                )?;
                let start = usize::try_from(offset)
                    .unwrap_or(usize::MAX)
                    .min(data.len());
                let end = length
                    .and_then(|l| usize::try_from(l).ok())
                    .map_or(data.len(), |l| start.saturating_add(l).min(data.len()));
                digests.update(&data[start..end]);
            }
        }
        Ok(digests.finish())
    }

    /// Lays a data template (see [`hextemplate`]) over the first [`HEX_TEMPLATE_BYTES`] of a
    /// resource.
    ///
    /// # Errors
    ///
    /// The same as [`Session::read_window`], and a bad template text.
    pub fn hex_template(
        &self,
        vpath: &str,
        template: &str,
    ) -> Result<hextemplate::Layout, SessionError> {
        let (data, inflated) = self.template_data(vpath)?;
        let mut layout = hextemplate::apply(template, &data).map_err(SessionError::Failed)?;
        layout.inflated = inflated;
        Ok(layout)
    }

    /// The built-in templates whose rules fit a resource (see [`hextemplate::suggest`]), best first.
    ///
    /// # Errors
    ///
    /// The same as [`Session::read_window`].
    pub fn hex_template_suggest(
        &self,
        vpath: &str,
    ) -> Result<Vec<hextemplate::Suggestion>, SessionError> {
        let (data, inflated) = self.template_data(vpath)?;
        let name = vpath.rsplit(['/', '\\']).next().unwrap_or(vpath);
        Ok(hextemplate::suggest(&data, inflated, name))
    }

    /// The bytes a template is laid over: a zlib stream (most game resources) is inflated, and
    /// the flag says so; anything else is its first [`HEX_TEMPLATE_BYTES`].
    fn template_data(&self, vpath: &str) -> Result<(Vec<u8>, bool), SessionError> {
        let w = self.read_window(vpath, 0, HEX_TEMPLATE_BYTES)?;
        let zlib = w.bytes.first() == Some(&0x78) && w.total_size <= 16 * 1024 * 1024;
        if zlib && let Ok(data) = adv_core::geometry::inflate(&self.read(vpath)?, &self.limits) {
            return Ok((data, true));
        }
        Ok((w.bytes, false))
    }

    /// The heuristic overview (signature, entropy, byte classes, strings, markers) of the first
    /// [`BINARY_PREVIEW_SAMPLE_BYTES`] of a resource. The analysis itself lives in
    /// [`adv_core::hexlab::analyze`]; the interface only shows its result.
    ///
    /// # Errors
    ///
    /// The same as [`Session::read_window`].
    pub fn analyze_binary(&self, vpath: &str) -> Result<adv_core::hexlab::Analysis, SessionError> {
        let w = self.read_window(vpath, 0, BINARY_PREVIEW_SAMPLE_BYTES)?;
        let mut analysis = adv_core::hexlab::analyze(&w.bytes, w.total_size);
        analysis.notes = self.structure_notes(vpath, &w);
        self.add_inflated_structure(vpath, &w, &mut analysis);
        Ok(analysis)
    }

    /// A resource stored as zlib (or already inflated) that is an Allods geometry or texture
    /// container: the blocks of the inflated data are listed, marked as such, because their
    /// offsets are not offsets of the stored bytes.
    fn add_inflated_structure(
        &self,
        vpath: &str,
        w: &BinaryWindow,
        analysis: &mut adv_core::hexlab::Analysis,
    ) {
        const MAX_PARSED: u64 = 16 * 1024 * 1024;
        let compressed = w.bytes.first() == Some(&0x78);
        if !analysis
            .structure
            .iter()
            .all(|m| m.label.starts_with("zlib") || m.label.starts_with("Deflate"))
        {
            return;
        }
        if w.total_size > MAX_PARSED {
            return;
        }
        let Ok(raw) = self.read(vpath) else {
            return;
        };
        let Ok(data) = adv_core::geometry::inflate(&raw, &self.limits) else {
            return;
        };
        let inner = adv_core::hexstruct::allods_markers(&data);
        if inner.is_empty() {
            return;
        }
        let prefix = if compressed { "Inflated" } else { "Chunks" };
        analysis.structure.extend(inner.into_iter().map(|mut m| {
            m.label = format!("{prefix}: {}", m.label);
            m
        }));
    }

    /// What the viewer's own parsers make of a resource: its kind and, for models, textures,
    /// animations, sound banks and databases, a few facts read from the parsed structure. A
    /// resource over 16 MiB is judged by its name and first bytes only.
    fn structure_notes(&self, vpath: &str, w: &BinaryWindow) -> Vec<String> {
        const MAX_PARSED: u64 = 16 * 1024 * 1024;
        let name = vpath.rsplit('/').next().unwrap_or(vpath);
        let whole = if w.total_size <= MAX_PARSED {
            self.read(vpath).ok()
        } else {
            None
        };
        let data: &[u8] = whole.as_deref().unwrap_or(&w.bytes);
        let kind = if whole.is_some() {
            preview::sniff(name, data, &self.limits)
        } else {
            classify(name, &w.bytes)
        };
        let mut notes = vec![format!("Viewer kind: {}", kind.name())];
        if whole.is_none() {
            notes.push(
                "Too large to parse here: kind judged by the name and the first bytes".to_string(),
            );
            return notes;
        }
        match kind {
            FileKind::Model => {
                if let Some(g) = adv_core::geometry::inflate(data, &self.limits)
                    .ok()
                    .and_then(|d| adv_core::geometry::parse(&d, None).ok())
                {
                    notes.push(format!(
                        "Allods geometry: {} vertices, {} triangles, vertex stride {} bytes, skeleton block {} bytes",
                        g.vertex_data.len() / g.stride.max(1),
                        g.indices.len() / 3,
                        g.stride,
                        g.tail_block
                    ));
                }
            }
            FileKind::Texture => {
                if data.starts_with(b"DDS ") && data.len() >= 128 {
                    let u32_at = |o: usize| {
                        u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]])
                    };
                    let four = String::from_utf8_lossy(&data[84..88])
                        .trim_end_matches('\0')
                        .to_string();
                    notes.push(format!(
                        "DDS texture: {}x{}, {} mip level(s), format {}",
                        u32_at(16),
                        u32_at(12),
                        u32_at(28).max(1),
                        if four.is_empty() {
                            "uncompressed".to_string()
                        } else {
                            four
                        }
                    ));
                } else if let Ok(levels) =
                    adv_core::texture::read_levels(std::io::Cursor::new(data), &self.limits)
                {
                    notes.push(format!(
                        "Allods texture container: {} mip level(s), {} bytes of level data",
                        levels.len(),
                        levels.iter().map(|l| l.data.len()).sum::<usize>()
                    ));
                }
            }
            FileKind::Animation => {
                if let Some(clip) = adv_core::geometry::inflate(data, &self.limits)
                    .ok()
                    .and_then(|d| adv_core::animation::decode(&d).ok())
                {
                    notes.push(format!(
                        "Allods skeletal animation: {} frames at {} fps, {} tracks",
                        clip.frames,
                        clip.fps,
                        clip.tracks.len()
                    ));
                }
            }
            FileKind::Audio => {
                if let Some(bank) =
                    adv_core::fsb::unwrap_bank(std::io::Cursor::new(data), &self.limits)
                        .ok()
                        .and_then(|raw| adv_core::fsb::parse_bank(&raw, &self.limits).ok())
                {
                    let first = bank.streams.first().map_or(String::new(), |s| {
                        format!(
                            "; first: {} {} Hz, {} channel(s)",
                            if s.name.is_empty() {
                                "(unnamed)"
                            } else {
                                s.name.as_str()
                            },
                            s.frequency
                                .map_or_else(|| "?".to_string(), |f| f.to_string()),
                            s.channels
                        )
                    });
                    notes.push(format!(
                        "FMOD sound bank: {} stream(s), {} version {}, mode {}{first}",
                        bank.streams.len(),
                        if bank.fsb4 { "FSB4" } else { "FSB5" },
                        bank.version,
                        bank.mode
                    ));
                }
            }
            FileKind::Database if adv_core::db::db_signature(data).is_some() => {
                notes.push("Allods resource database (V2 signature)".to_string());
            }
            _ => {}
        }
        notes
    }

    /// Searches decoded bytes without loading a loose filesystem resource into memory.
    /// `mask` uses 0xff for an exact byte and 0x00 for a wildcard byte.
    ///
    /// Loose files are scanned with a bounded 64 KiB reader and pattern overlap. Archive entries
    /// use the current archive abstraction, which decodes one entry into memory; the method
    /// refuses entries larger than `MAX_ARCHIVE_BINARY_SEARCH_BYTES` to avoid unbounded allocation.
    pub fn search_binary(
        &self,
        vpath: &str,
        pattern: &[u8],
        mask: &[u8],
        start_offset: u64,
        max_matches: usize,
    ) -> Result<BinarySearchResult, SessionError> {
        if pattern.is_empty() {
            return Err(SessionError::Failed(
                "binary search pattern is empty".into(),
            ));
        }
        if pattern.len() > MAX_BINARY_PATTERN {
            return Err(SessionError::Failed(format!(
                "binary search pattern exceeds {MAX_BINARY_PATTERN} bytes"
            )));
        }
        if pattern.len() != mask.len() {
            return Err(SessionError::Failed(
                "binary search mask length does not match pattern".into(),
            ));
        }
        let max_matches = max_matches.clamp(1, MAX_BINARY_SEARCH_HITS);
        match self.resolve(vpath)? {
            Target::Fs(path) => {
                if !path.is_file() {
                    return Err(SessionError::WrongKind(vpath.to_string()));
                }
                let mut file =
                    File::open(&path).map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
                let total_size = file
                    .metadata()
                    .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?
                    .len();
                let candidate_count = if pattern.len() as u64 > total_size {
                    0
                } else {
                    total_size - pattern.len() as u64 + 1
                };
                let start = start_offset.min(candidate_count);
                let candidate_budget = binary_search_candidate_budget(pattern.len());
                let scan_end = candidate_count.min(start.saturating_add(candidate_budget));
                let mut cursor = start;
                let mut matches = Vec::new();

                while cursor < scan_end {
                    let candidate_offsets =
                        (scan_end - cursor).min(BINARY_SEARCH_CHUNK_BYTES as u64) as usize;
                    let requested =
                        candidate_offsets.saturating_add(pattern.len().saturating_sub(1));
                    let read_len = (total_size - cursor).min(requested as u64) as usize;
                    file.seek(SeekFrom::Start(cursor))
                        .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
                    let mut buffer = Vec::with_capacity(read_len);
                    (&mut file)
                        .take(read_len as u64)
                        .read_to_end(&mut buffer)
                        .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
                    if buffer.len()
                        < candidate_offsets.saturating_add(pattern.len().saturating_sub(1))
                    {
                        // The file changed while it was being searched; only inspect complete
                        // candidate windows that are still present.
                        let actual_candidates =
                            buffer.len().saturating_sub(pattern.len().saturating_sub(1));
                        if actual_candidates == 0 {
                            return Err(SessionError::Failed(format!(
                                "{vpath}: file changed while binary search was running"
                            )));
                        }
                        for index in 0..actual_candidates {
                            if matches_pattern(&buffer[index..index + pattern.len()], pattern, mask)
                            {
                                matches.push(cursor + index as u64);
                                if matches.len() >= max_matches {
                                    let next_offset = cursor + index as u64 + 1;
                                    return Ok(BinarySearchResult {
                                        matches,
                                        next_offset,
                                        scanned_bytes: next_offset.saturating_sub(start),
                                        complete: false,
                                        total_size,
                                    });
                                }
                            }
                        }
                        let next_offset = cursor + actual_candidates as u64;
                        return Ok(BinarySearchResult {
                            matches,
                            next_offset,
                            scanned_bytes: next_offset.saturating_sub(start),
                            complete: false,
                            total_size,
                        });
                    }
                    for index in 0..candidate_offsets {
                        if matches_pattern(&buffer[index..index + pattern.len()], pattern, mask) {
                            let absolute = cursor + index as u64;
                            matches.push(absolute);
                            if matches.len() >= max_matches {
                                let next_offset = absolute.saturating_add(1);
                                return Ok(BinarySearchResult {
                                    matches,
                                    next_offset,
                                    scanned_bytes: next_offset.saturating_sub(start),
                                    complete: next_offset >= candidate_count,
                                    total_size,
                                });
                            }
                        }
                    }
                    cursor = cursor.saturating_add(candidate_offsets as u64);
                }
                Ok(BinarySearchResult {
                    matches,
                    next_offset: scan_end,
                    scanned_bytes: scan_end.saturating_sub(start),
                    complete: scan_end >= candidate_count,
                    total_size,
                })
            }
            Target::Pak { file, inner } => {
                let data = self.read_pak_binary_cached(
                    &file,
                    &inner,
                    vpath,
                    Some(MAX_ARCHIVE_BINARY_SEARCH_BYTES),
                )?;
                Ok(search_slice(
                    &data,
                    pattern,
                    mask,
                    start_offset,
                    max_matches,
                    binary_search_candidate_budget(pattern.len()),
                ))
            }
        }
    }

    /// Regular-expression search (byte mode, see [`adv_core::hexsearch`]) from `start_offset`.
    /// A page examines at most [`REGEX_PAGE_BYTES`] and returns `next_offset` to continue from.
    /// Data is read in 1 MiB steps with a 4 KiB look-ahead, so a match longer than that is cut at
    /// the end of its step; a loose file is never loaded whole. Archive entries larger than
    /// `MAX_ARCHIVE_BINARY_SEARCH_BYTES` are refused, as in [`Session::search_binary`].
    ///
    /// # Errors
    ///
    /// A bad or too large pattern, a missing path, a directory or a read error.
    pub fn search_regex(
        &self,
        vpath: &str,
        pattern: &str,
        ignore_case: bool,
        start_offset: u64,
        max_matches: usize,
    ) -> Result<RegexSearchResult, SessionError> {
        let re =
            adv_core::hexsearch::compile(pattern, ignore_case).map_err(SessionError::Failed)?;
        let max_matches = max_matches.clamp(1, MAX_BINARY_SEARCH_HITS);
        match self.resolve(vpath)? {
            Target::Fs(path) => {
                if !path.is_file() {
                    return Err(SessionError::WrongKind(vpath.to_string()));
                }
                let fail = |e: std::io::Error| SessionError::Failed(format!("{vpath}: {e}"));
                let mut file = File::open(&path).map_err(fail)?;
                let total = file.metadata().map_err(fail)?.len();
                regex_pages(&re, total, start_offset, max_matches, &mut |at, len| {
                    file.seek(SeekFrom::Start(at)).map_err(fail)?;
                    let mut buf = Vec::with_capacity(len);
                    (&mut file)
                        .take(len as u64)
                        .read_to_end(&mut buf)
                        .map_err(fail)?;
                    Ok(buf)
                })
            }
            Target::Pak { file, inner } => {
                let data = self.read_pak_binary_cached(
                    &file,
                    &inner,
                    vpath,
                    Some(MAX_ARCHIVE_BINARY_SEARCH_BYTES),
                )?;
                regex_pages(
                    &re,
                    data.len() as u64,
                    start_offset,
                    max_matches,
                    &mut |at, len| {
                        let from = usize::try_from(at).unwrap_or(usize::MAX).min(data.len());
                        Ok(data[from..data.len().min(from + len)].to_vec())
                    },
                )
            }
        }
    }

    /// Looks into up to 500 files and tells their real kind (models and textures are both
    /// `.bin`). A file that cannot be read counts as `Other`.
    #[must_use]
    pub fn kinds(&self, paths: &[String]) -> Vec<(String, FileKind)> {
        paths
            .iter()
            .take(500)
            .map(|p| {
                let name = p.rsplit('/').next().unwrap_or(p);
                let kind = self
                    .read(p)
                    .map_or(FileKind::Other, |d| preview::sniff(name, &d, &self.limits));
                (p.clone(), kind)
            })
            .collect()
    }

    /// The game version from the first `game.version` found in the opened folder, one or two
    /// folders above it, one folder below any of them (the client root `Allods Online` inside
    /// the opened folder), or the `Profiles` folder of any of them. When there is none, the
    /// client recognised from `Version.pak` (see [`adv_core::clientid`]). Names are matched
    /// case-insensitively.
    #[must_use]
    pub fn game_version(&self) -> Option<GameVersion> {
        // The opened folder and up to two levels above it (opening `Packs`, `data` or the
        // client root all work), and the folders directly inside each of them (opening the
        // folder that holds the client folder).
        let mut dirs: Vec<PathBuf> = self
            .root
            .ancestors()
            .take(3)
            .map(Path::to_path_buf)
            .collect();
        if let Ok(rd) = std::fs::read_dir(&self.root) {
            let mut inner: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .take(64)
                .collect();
            inner.sort();
            dirs.extend(inner);
        }
        for dir in dirs {
            let profiles = child_ci(&dir, "Profiles");
            for place in profiles.into_iter().chain(std::iter::once(dir)) {
                if let Some(file) = child_ci(&place, "game.version")
                    && let Some(v) = std::fs::read(file)
                        .ok()
                        .and_then(|d| parse_game_version(&d))
                {
                    return Some(v);
                }
            }
        }
        self.version_pak_info().map(|i| GameVersion {
            head: "Version.pak".to_owned(),
            version: adv_core::clientid::describe(i),
        })
    }

    /// What `Version.pak` says about the client: the number of `GameCenterInfo.bin`, the pak and
    /// file counts of `DataPacksInfo.bin`, or the stub of client 7.0. `None` without a
    /// `Version.pak` in the opened folder or below it.
    #[must_use]
    pub fn version_pak_info(&self) -> Option<&adv_core::clientid::VersionPakInfo> {
        self.version_pak
            .get_or_init(|| {
                let mut files = Vec::new();
                match &self.only {
                    Some(name) => files.push(self.root.join(name)),
                    None => collect_all_paks(&self.root, 0, &mut files),
                }
                let file = files.into_iter().find(|f| {
                    f.file_name()
                        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("Version.pak"))
                })?;
                let rel: Vec<String> = file
                    .strip_prefix(&self.root)
                    .unwrap_or(&file)
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect();
                let at = |inner: &str| self.read(&format!("{}/{inner}", rel.join("/"))).ok();
                let game_center = at("Version/GameCenterInfo.bin")
                    .and_then(|d| adv_core::clientid::parse_game_center(&d));
                let counts = at("Version/DataPacksInfo.bin")
                    .and_then(|list| adv_core::packsinfo::parse(&list).ok())
                    .map(|packs| (packs.len(), packs.iter().map(|p| p.files.len()).sum()));
                let cork_stub = game_center.is_none()
                    && counts.is_none()
                    && at("Version/cork").is_some_and(|d| d == adv_core::clientid::CORK);
                let info = adv_core::clientid::VersionPakInfo {
                    game_center,
                    packs: counts.map(|c: (usize, usize)| c.0),
                    files: counts.map(|c| c.1),
                    cork_stub,
                };
                Some(info)
            })
            .as_ref()
    }

    /// Build information from the first `*.rev` file (up to 64 KiB) in the opened folder or its
    /// parent, when readable; failing that the `Version.txt` of a game server (see
    /// [`Session::server_version`]).
    #[must_use]
    pub fn build_info(&self) -> Option<BuildInfo> {
        let dirs = [Some(self.root.as_path()), self.root.parent()];
        for dir in dirs.into_iter().flatten() {
            let Ok(rd) = std::fs::read_dir(dir) else {
                continue;
            };
            for e in rd.flatten() {
                let path = e.path();
                let is_rev = path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("rev"));
                let small = e.metadata().is_ok_and(|m| m.is_file() && m.len() <= 65_536);
                if is_rev
                    && small
                    && let Some(i) = std::fs::read(&path)
                        .ok()
                        .as_deref()
                        .and_then(parse_build_info)
                {
                    return Some(i);
                }
            }
        }
        self.server_version()
    }

    /// The version of a game server: `Version.txt` (up to 64 KiB, with the line `Server Version`)
    /// in the opened folder, in its `server` folder, in the same places one or two folders above
    /// it, or one folder below it (opening the folder that holds the server folder). Names are
    /// matched case-insensitively. A `Version.txt` without that line is not taken for a server's.
    #[must_use]
    pub fn server_version(&self) -> Option<BuildInfo> {
        let mut dirs: Vec<PathBuf> = self
            .root
            .ancestors()
            .take(3)
            .map(Path::to_path_buf)
            .collect();
        if let Ok(rd) = std::fs::read_dir(&self.root) {
            let mut inner: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .take(64)
                .collect();
            inner.sort();
            dirs.extend(inner);
        }
        for dir in dirs {
            for place in child_ci(&dir, "server")
                .into_iter()
                .chain(std::iter::once(dir))
            {
                let Some(file) = child_ci(&place, "Version.txt") else {
                    continue;
                };
                if std::fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= 65_536)
                    && let Some(i) = std::fs::read(&file)
                        .ok()
                        .as_deref()
                        .and_then(parse_build_info)
                    && i.server
                {
                    return Some(i);
                }
            }
        }
        None
    }

    /// Counts the files below the root, by kind. Damaged archives and unreadable folders are
    /// skipped.
    ///
    /// # Errors
    ///
    /// Fails only when the root cannot be read.
    pub fn census(&self) -> Result<Census, SessionError> {
        self.census_skipping(&[])
    }

    /// Like [`Session::census`], leaving out everything below a folder whose name is in `skip`
    /// (case-insensitive), for example `Mods`.
    ///
    /// # Errors
    ///
    /// Fails only when the root cannot be read.
    pub fn census_skipping(&self, skip: &[&str]) -> Result<Census, SessionError> {
        let mut by_type: std::collections::BTreeMap<String, (u64, u64)> = Default::default();
        let mut by_kind: HashMap<&'static str, (FileKind, u64, u64)> = HashMap::new();
        let mut total = Census::default();
        self.walk("", 0, &mut |path, item| {
            let mut parts: Vec<&str> = path.split('/').collect();
            if !item.is_dir {
                parts.pop();
            }
            if parts
                .iter()
                .any(|p| skip.iter().any(|s| s.eq_ignore_ascii_case(p)))
            {
                return true;
            }
            if item.is_pak {
                total.paks += 1;
            }
            if !item.is_dir {
                let size = item.size.unwrap_or(0);
                total.files += 1;
                total.bytes += size;
                let e = by_kind.entry(item.kind.name()).or_insert((item.kind, 0, 0));
                e.1 += 1;
                e.2 += size;
                let t = by_type.entry(type_tag(&item.name)).or_default();
                t.0 += 1;
                t.1 += size;
            }
            true
        })?;
        total.types = by_type.into_iter().map(|(k, v)| (k, v.0, v.1)).collect();
        total.kinds = FileKind::ALL
            .iter()
            .filter_map(|k| by_kind.get(k.name()).copied())
            .collect();
        Ok(total)
    }

    /// Paths of files of one kind (by name), at most `limit`, in tree order.
    ///
    /// # Errors
    ///
    /// Fails only when the root cannot be read.
    pub fn find_kind(&self, kind: FileKind, limit: usize) -> Result<Vec<String>, SessionError> {
        let mut hits = Vec::new();
        if limit == 0 {
            return Ok(hits);
        }
        self.walk("", 0, &mut |path, item| {
            if !item.is_dir && item.kind == kind {
                hits.push(path.to_string());
            }
            hits.len() < limit
        })?;
        Ok(hits)
    }

    /// Visits every item below `vdir`; the visitor returns false to stop the whole walk.
    fn walk(
        &self,
        vdir: &str,
        depth: usize,
        visit: &mut dyn FnMut(&str, &Item) -> bool,
    ) -> Result<bool, SessionError> {
        const MAX_DEPTH: usize = 32;
        if depth > MAX_DEPTH {
            return Ok(true);
        }
        for item in self.list(vdir)? {
            let path = if vdir.is_empty() {
                item.name.clone()
            } else {
                format!("{vdir}/{}", item.name)
            };
            if !visit(&path, &item) {
                return Ok(false);
            }
            if item.is_dir {
                // A damaged archive or an unreadable folder must not stop the walk.
                if let Ok(false) = self.walk(&path, depth + 1, visit) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// Finds files whose name contains `query` (case-insensitive), in real folders and inside
    /// every `.pak`, and returns their virtual paths. Stops after `limit` hits.
    ///
    /// # Errors
    ///
    /// Fails only when the root cannot be read; damaged archives are skipped.
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<String>, SessionError> {
        self.search_in("", query, limit)
    }

    /// Like [`Session::search`], but only below the virtual folder `scope` ("" is everything).
    ///
    /// # Errors
    /// Fails when `scope` cannot be listed.
    pub fn search_in(
        &self,
        scope: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<String>, SessionError> {
        let needle = query.trim().to_lowercase();
        let mut hits = Vec::new();
        if needle.is_empty() || limit == 0 {
            return Ok(hits);
        }
        self.search_dir(scope, &needle, limit, &mut hits, 0)?;
        Ok(hits)
    }

    fn search_dir(
        &self,
        vdir: &str,
        needle: &str,
        limit: usize,
        hits: &mut Vec<String>,
        depth: usize,
    ) -> Result<(), SessionError> {
        const MAX_DEPTH: usize = 32;
        if depth > MAX_DEPTH {
            return Ok(());
        }
        for item in self.list(vdir)? {
            if hits.len() >= limit {
                return Ok(());
            }
            let path = if vdir.is_empty() {
                item.name.clone()
            } else {
                format!("{vdir}/{}", item.name)
            };
            if item.name.to_lowercase().contains(needle) {
                // A folder or a pack matches too; its hit ends with `/` so the page can open it.
                hits.push(if item.is_dir {
                    format!("{path}/")
                } else {
                    path.clone()
                });
            }
            if item.is_dir {
                // A damaged archive or an unreadable folder must not stop the search.
                let _ = self.search_dir(&path, needle, limit, hits, depth + 1);
            }
        }
        Ok(())
    }

    /// Finds files whose text contains `query` (case-insensitive): plain text files, and the keys
    /// and texts inside `.loc` files. Looks into real folders and every `.pak`. Plain text files over
    /// 2 MiB and unreadable files are skipped. Stops after `limit` hits.
    ///
    /// # Errors
    ///
    /// Fails only when the root cannot be read.
    pub fn search_text(&self, query: &str, limit: usize) -> Result<Vec<TextHit>, SessionError> {
        self.search_text_in("", query, limit)
    }

    /// Like [`Session::search_text`], but only below the virtual folder `scope`.
    ///
    /// # Errors
    /// Fails when `scope` cannot be listed.
    pub fn search_text_in(
        &self,
        scope: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<TextHit>, SessionError> {
        let needle = query.trim().to_lowercase();
        let mut hits = Vec::new();
        if needle.is_empty() || limit == 0 {
            return Ok(hits);
        }
        self.walk(scope, 0, &mut |path, item| {
            if item.is_dir {
                return true;
            }
            let is_loc = path.to_ascii_lowercase().ends_with(".loc");
            if !is_loc && item.kind != FileKind::Text {
                return true;
            }
            if !is_loc && item.size.is_some_and(|n| n > MAX_SEARCHED_BYTES as u64) {
                return true;
            }
            let Ok(data) = self.read(path) else {
                return true;
            };
            let mut found: Vec<(Option<u32>, String)> = Vec::new();
            if is_loc {
                if let Ok(loc) = adv_core::loc::read_loc(std::io::Cursor::new(&data), &self.limits)
                {
                    for it in &loc.items {
                        let key = it.key.as_deref().unwrap_or("");
                        if let Some(x) = excerpt(&it.text, &needle) {
                            let line = if key.is_empty() {
                                x
                            } else {
                                format!("{key}: {x}")
                            };
                            found.push((Some(it.id), line));
                        } else if key.to_lowercase().contains(&needle) {
                            found.push((Some(it.id), key.to_string()));
                        }
                        if found.len() >= MAX_HITS_PER_FILE {
                            break;
                        }
                    }
                }
            } else if let Some(x) = excerpt(&adv_core::preview::decode_text(&data), &needle) {
                found.push((None, x));
            }
            for (id, snippet) in found {
                if hits.len() >= limit {
                    break;
                }
                hits.push(TextHit {
                    path: path.to_string(),
                    id,
                    snippet,
                });
            }
            hits.len() < limit
        })?;
        Ok(hits)
    }

    /// Reads a `.loc` file once and keeps the last one in memory.
    fn loc_file(&self, vpath: &str) -> Result<Arc<LocFile>, SessionError> {
        let cached = self.loc_cache.lock().ok().and_then(|g| {
            g.as_ref()
                .filter(|(p, _)| p == vpath)
                .map(|(_, f)| Arc::clone(f))
        });
        if let Some(f) = cached {
            return Ok(f);
        }
        let data = self.read(vpath)?;
        let f = adv_core::loc::read_loc(std::io::Cursor::new(&data), &self.limits)
            .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
        let f = Arc::new(f);
        if let Ok(mut g) = self.loc_cache.lock() {
            *g = Some((vpath.to_string(), Arc::clone(&f)));
        }
        Ok(f)
    }

    /// One level of a `.loc` file seen as folders: the keys are paths separated by `/`. `prefix` is
    /// empty for the root or a folder path ending in `/`. Returns the sub-folders with the number of
    /// items below each, and the items directly in this folder (at most 500). A non-empty `query`
    /// keeps only the items whose text or key contains it (case-insensitive), and the folders that
    /// still hold such items.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or is not a `.loc` file.
    pub fn loc_folder(
        &self,
        vpath: &str,
        prefix: &str,
        query: &str,
        limit: usize,
    ) -> Result<LocFolder, SessionError> {
        let file = self.loc_file(vpath)?;
        let limit = limit.min(500);
        let needle = query.trim().to_lowercase();
        let mut folders: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        let mut items = Vec::new();
        let mut here = 0usize;
        for it in &file.items {
            let Some(rest) = it.key.as_deref().and_then(|k| k.strip_prefix(prefix)) else {
                continue;
            };
            if !needle.is_empty()
                && !it.text.to_lowercase().contains(&needle)
                && !rest.to_lowercase().contains(&needle)
            {
                continue;
            }
            match rest.split_once('/') {
                Some((dir, _)) => *folders.entry(dir.to_string()).or_insert(0) += 1,
                None => {
                    here += 1;
                    if items.len() < limit {
                        items.push(it.clone());
                    }
                }
            }
        }
        Ok(LocFolder {
            folders: folders.into_iter().collect(),
            here,
            items,
        })
    }

    /// One page of the items of a `.loc` file whose text or key contains `query` (an empty
    /// query lists everything). The parsed file is kept for the next call.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or is not a `.loc` file.
    pub fn loc_page(
        &self,
        vpath: &str,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> Result<LocPage, SessionError> {
        let file = self.loc_file(vpath)?;
        let needle = query.trim().to_lowercase();
        let limit = limit.min(500);
        let (matched, items) = if needle.is_empty() {
            let items = file
                .items
                .iter()
                .skip(offset)
                .take(limit)
                .cloned()
                .collect();
            (file.items.len(), items)
        } else {
            let hit = |it: &&adv_core::loc::LocItem| {
                it.text.to_lowercase().contains(&needle)
                    || it
                        .key
                        .as_deref()
                        .is_some_and(|k| k.to_lowercase().contains(&needle))
            };
            let mut matched = 0;
            let mut items = Vec::new();
            for it in file.items.iter().filter(hit) {
                if matched >= offset && items.len() < limit {
                    items.push(it.clone());
                }
                matched += 1;
            }
            (matched, items)
        };
        Ok(LocPage {
            total: file.items.len(),
            matched,
            offset,
            items,
        })
    }

    /// Finds the `BaseLoc*.pak` that carries the resource databases (`Bin/pack.bin` and
    /// `Bin/Maps_*.bin`). Several language variants may exist; Russian is preferred, then
    /// English, then the first by name.
    fn base_pak(&self) -> Option<&Path> {
        self.base_pak
            .get_or_init(|| {
                let mut found = Vec::new();
                collect_base_paks(&self.root, 0, &mut found);
                found.sort_by_key(|p| {
                    let n = p
                        .file_name()
                        .map(|n| n.to_string_lossy().to_ascii_lowercase())
                        .unwrap_or_default();
                    let rank: u8 = if n.contains("rus") {
                        0
                    } else if n.contains("eng") {
                        1
                    } else {
                        2
                    };
                    (rank, n)
                });
                found.into_iter().find(|p| {
                    self.with_pak(p, |o| {
                        Ok(o.pak
                            .entries()
                            .iter()
                            .any(|e| e.path.as_str().eq_ignore_ascii_case("bin/pack.bin")))
                    })
                    .unwrap_or(false)
                })
            })
            .as_deref()
    }

    /// Texture records of one database (`pack` or a map name), loaded once and cached.
    fn texture_db(&self, key: &str, entry: &str) -> Arc<TextureSizes> {
        if let Ok(map) = self.texdbs.lock()
            && let Some(db) = map.get(key)
        {
            return Arc::clone(db);
        }
        let index = self.load_texture_db(entry).unwrap_or_default();
        let index = Arc::new(index);
        if let Ok(mut map) = self.texdbs.lock() {
            map.insert(key.to_owned(), Arc::clone(&index));
        }
        index
    }

    /// A loose copy of a database (`Bin/pack.bin` unpacked next to the data), searched up to
    /// three levels below the opened folder.
    fn loose_db(&self, entry: &str) -> Option<Vec<u8>> {
        fn walk(dir: &Path, depth: u32, tail: &str) -> Option<PathBuf> {
            for e in std::fs::read_dir(dir).ok()?.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if depth < 3
                        && let Some(f) = walk(&p, depth + 1, tail)
                    {
                        return Some(f);
                    }
                } else if p
                    .to_string_lossy()
                    .replace('\\', "/")
                    .to_ascii_lowercase()
                    .ends_with(tail)
                {
                    return Some(p);
                }
            }
            None
        }
        let tail = format!("/{}", entry.to_ascii_lowercase());
        let file = walk(&self.root, 0, &tail)?;
        let meta = std::fs::metadata(&file).ok()?;
        if meta.len() > self.limits.max_entry_size {
            return None;
        }
        std::fs::read(file).ok()
    }

    fn load_texture_db(&self, entry: &str) -> Option<TextureSizes> {
        let raw = match self.base_pak() {
            Some(base) => self
                .with_pak(base, |open| {
                    let e = open
                        .pak
                        .entries()
                        .iter()
                        .find(|e| e.path.as_str().eq_ignore_ascii_case(entry))
                        .cloned()
                        .ok_or_else(|| SessionError::NotFound(entry.to_owned()))?;
                    open.pak
                        .read(&e, Layer::Raw)
                        .map(|(d, _)| d)
                        .map_err(|e| SessionError::Failed(format!("{entry}: {e}")))
                })
                .ok(),
            None => None,
        };
        let raw = match raw {
            Some(r) => r,
            None => self.loose_db(entry)?,
        };
        // Look at the first bytes before inflating hundreds of megabytes.
        let layout = db::probe_layout(&raw);
        if layout == db::Layout::Unsupported {
            return None;
        }
        let data = db::inflate_db(raw.as_slice(), &self.limits).ok()?;
        drop(raw);
        if layout == db::Layout::Bits32 {
            let db = db32::parse(&data, &self.limits).ok()?;
            let family = adv_core::version::identify(&data)
                .map_or(adv_core::version::Family::Other, |i| i.family());
            if entry.eq_ignore_ascii_case("Bin/pack.bin")
                && let Ok(fx) = adv_core::fixes::parse_fixes(&data, db.data.end, &self.limits)
            {
                let (layout, name) =
                    adv_core::binding::detect_layout(family, &db, &data, &fx, &self.limits);
                if let Ok(map) =
                    adv_core::binding::all_geometries_with(&layout, &db, &data, &fx, &self.limits)
                    && let Ok(mut slot) = self.bindings.lock()
                {
                    *slot = Some(Arc::new(map));
                    if let Ok(mut used) = self.binding_layout.lock() {
                        *used = name;
                    }
                }
            }
            return Some(db.texture_sizes(&data));
        }
        let db = db::parse_db(&data, &self.limits).ok()?;
        Some(db.texture_sizes(&data))
    }

    /// Width and height of a texture from the resource database, when one is available.
    fn texture_db_size(&self, vpath: &str) -> Option<(u32, u32)> {
        let Target::Pak { inner, .. } = self.resolve(vpath).ok()? else {
            return None;
        };
        let lower = inner.to_ascii_lowercase();
        let stem = lower
            .strip_suffix(".(texture).bin")?
            .trim_end_matches(".hi");
        let key = format!("{stem}.(texture).xdb");
        let hit = |db: &TextureSizes| db.get(&key).copied().filter(|&(w, h)| w > 0 && h > 0);
        if let Some(size) = hit(&self.texture_db("pack", "Bin/pack.bin")) {
            return Some(size);
        }
        let map = key.strip_prefix("maps/")?.split('/').next()?;
        let entry = format!("Bin/Maps_{map}.bin");
        hit(&self.texture_db(&format!("map:{map}"), &entry))
    }

    /// The sharp-level sibling of a texture, when it exists. Names seen: `X.(Texture).hi.bin` (7.0),
    /// `X.hi.(Texture).bin` and `X.hi.bin`. It is looked for in the same archive and then in the
    /// `<name>.h.pak` beside it, where 7.0 keeps these files.
    fn hi_sibling(&self, vpath: &str) -> Option<Vec<u8>> {
        let stem = vpath.strip_suffix(".bin")?;
        if stem.ends_with(".hi") || stem.ends_with(".hi.(Texture)") {
            return None;
        }
        let mut names = vec![format!("{stem}.hi.bin")];
        if let Some(plain) = stem.strip_suffix(".(Texture)") {
            names.push(format!("{plain}.hi.(Texture).bin"));
        }
        let mut other: Vec<String> = names
            .iter()
            .filter_map(|n| {
                let (pak, inner) = n.split_once(".pak/")?;
                Some(format!("{pak}.h.pak/{inner}"))
            })
            .collect();
        // 4.0+ keeps the sharp textures in `<X>.HiRes.pak` sidecars (e.g. `Creatures.HiRes.pak`)
        for n in &names {
            if let Some((pak, inner)) = n.split_once(".pak/") {
                other.push(format!("{pak}.HiRes.pak/{inner}"));
            }
        }
        names
            .into_iter()
            .chain(other)
            .find_map(|n| self.read(&n).ok())
    }

    /// Builds a preview of a file.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read; a file that cannot be shown in its kind still
    /// yields a hex dump.
    pub fn preview(&self, vpath: &str, opts: Options) -> Result<Preview, SessionError> {
        self.preview_with(vpath, opts, true)
    }

    /// Returns a lightweight binary preview for a large resource whose kind is still unknown.
    ///
    /// This prevents opening an ordinary 20 MiB (or larger) `.bin`/`.dat` file from allocating
    /// the complete loose file merely to discover that it is not one of the known preview types.
    /// The sample is bounded to [`BINARY_PREVIEW_SAMPLE_BYTES`]. Archive readers currently decode
    /// an entry into a `Vec`; `read_window` therefore uses the one-entry cache for entries up to
    /// [`MAX_CACHED_BINARY_ENTRY_BYTES`] so pagination and search do not repeatedly decode them.
    fn large_unknown_binary_preview(&self, vpath: &str) -> Result<Option<Preview>, SessionError> {
        let name = vpath.rsplit('/').next().unwrap_or(vpath);
        if classify(name, &[]) != FileKind::Other {
            return Ok(None);
        }
        // The two `Version.pak` files have their own text preview, whatever their size.
        let lower = name.to_ascii_lowercase();
        if lower == "gamecenterinfo.bin" || lower == "datapacksinfo.bin" {
            return Ok(None);
        }

        let window = match self.resolve(vpath)? {
            Target::Fs(path) => {
                if !path.is_file() {
                    return Ok(None);
                }
                let size = std::fs::metadata(&path)
                    .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?
                    .len();
                if size <= MAX_AUTOMATIC_UNKNOWN_PREVIEW_BYTES {
                    return Ok(None);
                }
                self.read_window(vpath, 0, BINARY_PREVIEW_SAMPLE_BYTES)?
            }
            Target::Pak { file, inner } => {
                let size = self.with_pak(&file, |open| {
                    open.pak
                        .entries()
                        .iter()
                        .find(|entry| entry.path.as_str() == inner)
                        .map(|entry| entry.size)
                        .ok_or_else(|| SessionError::NotFound(vpath.to_string()))
                })?;
                if size > MAX_CACHED_BINARY_ENTRY_BYTES as u64 {
                    return Ok(Some(Preview::Binary {
                        len: usize::try_from(size).unwrap_or(usize::MAX),
                        hex: String::new(),
                    }));
                }
                // Always use the bounded archive read for unknown entries. Some legacy PAKs
                // store an inner zlib stream while reporting the packed size in their directory;
                // checking only Entry::size could miss a much larger decoded payload.
                self.read_window(vpath, 0, BINARY_PREVIEW_SAMPLE_BYTES)?
            }
        };

        // Small resources go through the full preview (texture/model/text parsers, the Version
        // files); only a large unknown resource is answered from the bounded sample.
        if window.total_size <= MAX_AUTOMATIC_UNKNOWN_PREVIEW_BYTES {
            return Ok(None);
        }
        // The name did not identify a type; check only the bounded header for common signatures.
        if classify(name, &window.bytes) != FileKind::Other {
            return Ok(None);
        }

        Ok(Some(Preview::Binary {
            len: usize::try_from(window.total_size).unwrap_or(usize::MAX),
            hex: preview::hex_dump(&window.bytes),
        }))
    }

    /// Like [`Session::preview`]; with `use_hi` false the sharp level file is left out.
    ///
    /// # Errors
    ///
    /// Same as [`Session::preview`].
    pub fn preview_with(
        &self,
        vpath: &str,
        opts: Options,
        use_hi: bool,
    ) -> Result<Preview, SessionError> {
        if let Some(preview) = self.large_unknown_binary_preview(vpath)? {
            return Ok(preview);
        }
        // Known-format resources above the normal read limit are still routed to the Hex Viewer.
        // Do not try to allocate up to the 1 GiB session limit just to decide that they are binary.
        if let Target::Fs(path) = self.resolve(vpath)?
            && path.is_file()
        {
            let size = std::fs::metadata(&path)
                .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?
                .len();
            if size > self.limits.max_inflated_size {
                let window = self.read_window(vpath, 0, adv_core::preview::HEX_BYTES)?;
                return Ok(Preview::Binary {
                    len: usize::try_from(window.total_size).unwrap_or(usize::MAX),
                    hex: adv_core::preview::hex_dump(&window.bytes),
                });
            }
        }
        let data = self.read(vpath)?;
        let hi = if use_hi { self.hi_sibling(vpath) } else { None };
        let name = vpath.rsplit('/').next().unwrap_or(vpath);
        if name.eq_ignore_ascii_case("game.version")
            && let Ok(v) = adv_core::gamever::parse(&data, &self.limits)
        {
            return Ok(Preview::Text {
                text: game_version_text(&v),
                truncated: false,
            });
        }
        if name.eq_ignore_ascii_case("game.version")
            && let Ok((tag, version)) = adv_core::gamever::read_version_text(&data)
        {
            // The header is fine but the manifest is not readable (damaged or a layout not known):
            // show the header, never the raw bytes as text.
            return Ok(Preview::Text {
                text: format!(
                    "{version} ({tag})\nThe file list could not be read: the file is damaged or has an unknown layout.\n"
                ),
                truncated: false,
            });
        }
        if name.eq_ignore_ascii_case("client.version")
            && let Ok(v) = adv_core::gamever::parse_client_version(&data, &self.limits)
        {
            return Ok(Preview::Text {
                text: client_version_text(&v),
                truncated: false,
            });
        }
        let known = if name.to_ascii_lowercase().ends_with(".(texture).bin") {
            self.texture_db_size(vpath)
        } else {
            None
        };
        let show =
            |hi: Option<&[u8]>| preview::preview_sized(name, &data, hi, opts, known, &self.limits);
        let full = show(hi.as_deref());
        // A sharp level that does not fit must not hide the picture the file has by itself.
        if hi.is_some() && !matches!(full, Preview::Image { .. }) {
            let plain = show(None);
            if matches!(plain, Preview::Image { .. }) {
                return Ok(plain);
            }
        }
        Ok(full)
    }

    /// The parts of a model the database knows, with the texture each one has by default.
    ///
    /// # Errors
    ///
    /// Fails when the model has no database record.
    pub fn model_parts(&self, vpath: &str) -> Result<Vec<PartInfo>, SessionError> {
        let (elements, prefix) = self.bindings_of(vpath)?;
        let names: Vec<&str> = elements.iter().map(|e| e.name.as_str()).collect();
        let shown = adv_core::binding::default_look(&names);
        Ok(elements
            .iter()
            .zip(shown)
            .enumerate()
            .map(|(index, (e, shown))| PartInfo {
                index,
                name: e.name.clone(),
                texture: e.diffuse.as_deref().and_then(|name| {
                    let stem = name.strip_suffix(".(texture).xdb")?;
                    Some(self.texture_vpath(&prefix, stem))
                }),
                shown,
            })
            .collect())
    }

    /// A model as a binary glTF file built from a choice of parts and textures.
    ///
    /// # Errors
    ///
    /// Fails when the model or the clip cannot be read or the model has no database record.
    pub fn glb_assembled(
        &self,
        vpath: &str,
        clip: Option<&str>,
        assembly: &Assembly,
    ) -> Result<Vec<u8>, SessionError> {
        let data = self.read(vpath)?;
        let (elements, fx_prefix) = self.bindings_of(vpath)?;
        let parts_info = self.model_parts(vpath)?;
        let mut cache: HashMap<String, Option<Vec<u8>>> = HashMap::new();
        let mut parts = Vec::new();
        for (index, e) in elements.iter().enumerate() {
            if !assembly.shown.contains(&index) {
                continue;
            }
            let path = assembly
                .textures
                .get(&index)
                .cloned()
                .or_else(|| parts_info.get(index).and_then(|p| p.texture.clone()));
            let png = path.and_then(|path| {
                cache
                    .entry(path.clone())
                    .or_insert_with(|| {
                        // The sharp level can be too large for the file (or unreadable): the part
                        // then gets the normal level instead of staying bare.
                        [assembly.hires, false]
                            .into_iter()
                            .take(if assembly.hires { 2 } else { 1 })
                            .find_map(|hires| {
                                match self.preview_with(&path, Options::default(), hires).ok()? {
                                    Preview::Image { png, .. } if png.len() <= MAX_TEXTURE_PNG => {
                                        Some(png)
                                    }
                                    _ => None,
                                }
                            })
                    })
                    .clone()
            });
            let fx_png = if assembly.fx {
                e.params.as_ref().and_then(|p| p.effect_mask.as_deref())
            } else {
                None
            }
            .and_then(|name| {
                let stem = name.strip_suffix(".(texture).xdb")?;
                let path = self.texture_vpath(&fx_prefix, stem);
                cache
                    .entry(path.clone())
                    .or_insert_with(|| match self.preview(&path, Options::default()).ok()? {
                        Preview::Image { png, .. } if png.len() <= MAX_TEXTURE_PNG => Some(png),
                        _ => None,
                    })
                    .clone()
            });
            parts.push(adv_core::geometry::MeshPart {
                index_begin: e.index_begin,
                index_end: e.index_end,
                png,
                fx_png,
            });
        }
        let clip_data = match clip {
            Some(c) => Some((self.read(c)?, c.rsplit('/').next().unwrap_or(c).to_owned())),
            None => None,
        };
        preview::mesh_glb_textured(
            &data,
            &parts,
            clip_data.as_ref().map(|(d, n)| (d.as_slice(), n.as_str())),
            &self.limits,
        )
        .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))
    }

    /// Packs a geometry `.bin` for the 3D viewer (see [`adv_core::preview::mesh_bytes`]).
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or is not a consistent geometry file.
    pub fn mesh(&self, vpath: &str) -> Result<Vec<u8>, SessionError> {
        let data = self.read(vpath)?;
        preview::mesh_bytes(&data, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))
    }

    /// A text file or `.loc` as `txt` (decoded UTF-8; for `.loc` one `key<TAB>text` line per item),
    /// `html` (a small page with the text escaped), `xml` (the text escaped, `.loc` as items) or, for a
    /// `.loc` only, `csv` (`id,key,text`, quoted, with a BOM).
    ///
    /// # Errors
    /// Fails when the file cannot be read, is a `.loc` that does not parse, or `format` is unknown.
    pub fn export_text(&self, vpath: &str, format: &str) -> Result<Vec<u8>, SessionError> {
        use std::fmt::Write;
        let data = self.read(vpath)?;
        let name = vpath.rsplit('/').next().unwrap_or(vpath);
        let items: Option<Vec<(String, u32, String)>> =
            if name.to_ascii_lowercase().ends_with(".loc") {
                let loc = adv_core::loc::read_loc(std::io::Cursor::new(&data), &self.limits)
                    .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
                Some(
                    loc.items
                        .into_iter()
                        .map(|i| (i.key.unwrap_or_default(), i.id, i.text))
                        .collect(),
                )
            } else {
                None
            };
        let plain = || match &items {
            Some(list) => list.iter().fold(String::new(), |mut out, (k, id, t)| {
                let key = if k.is_empty() {
                    id.to_string()
                } else {
                    k.clone()
                };
                let _ = writeln!(out, "{key}\t{}", t.replace(['\r', '\n'], " "));
                out
            }),
            None => preview::decode_text(&data),
        };
        let text = match format {
            "txt" => plain(),
            "html" => format!(
                "<!doctype html>\n<meta charset=\"utf-8\">\n<title>{}</title>\n<pre>{}</pre>\n",
                xml_escape(name),
                xml_escape(&plain())
            ),
            "xml" => {
                let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
                if let Some(list) = &items {
                    let _ = writeln!(out, "<loc name=\"{}\">", xml_escape(name));
                    for (k, id, t) in list {
                        let _ = writeln!(
                            out,
                            "  <item id=\"{id}\" key=\"{}\">{}</item>",
                            xml_escape(k),
                            xml_escape(t)
                        );
                    }
                    out.push_str("</loc>\n");
                } else {
                    let _ = writeln!(
                        out,
                        "<text name=\"{}\">{}</text>",
                        xml_escape(name),
                        xml_escape(&plain())
                    );
                }
                out
            }
            "csv" => {
                let Some(list) = &items else {
                    return Err(SessionError::Failed(format!(
                        "{vpath}: CSV is for localization (.loc) files"
                    )));
                };
                // RFC 4180 quoting; a BOM so that Excel reads the UTF-8 text
                let quote = |t: &str| format!("\"{}\"", t.replace('"', "\"\""));
                let mut out = String::from("\u{feff}id,key,text\r\n");
                for (k, id, t) in list {
                    let _ = write!(out, "{id},{},{}\r\n", quote(k), quote(t));
                }
                out
            }
            other => {
                return Err(SessionError::Failed(format!(
                    "unknown text format {other:?}"
                )));
            }
        };
        Ok(text.into_bytes())
    }

    /// The model as a binary glTF file.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or is not a consistent geometry file.
    pub fn glb(&self, vpath: &str) -> Result<Vec<u8>, SessionError> {
        let data = self.read(vpath)?;
        preview::mesh_glb(&data, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))
    }

    /// The model as a binary glTF file with one animation clip (`clip` is the virtual path of an
    /// `X.<Clip>.(SkeletalAnimation).bin`).
    ///
    /// # Errors
    ///
    /// Fails when a file cannot be read, is not consistent, or the clip does not fit the model.
    pub fn glb_animated(&self, vpath: &str, clip: &str) -> Result<Vec<u8>, SessionError> {
        let data = self.read(vpath)?;
        let clip_data = self.read(clip)?;
        let name = clip.rsplit('/').next().unwrap_or(clip);
        preview::mesh_glb_animated(&data, &clip_data, name, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{clip}: {e}")))
    }

    /// Texture-binding coverage of the client: how many model elements of the resource
    /// database point at a diffuse texture that exists in the client's archives. `None` when
    /// the database has no model bindings (64-bit V2 layouts of 15.0+ are not bound yet).
    ///
    /// The element textures are looked up by the database name (lower-case, `.xdb` to `.bin`)
    /// in the index of every archive of the folder — the same lookup the textured GLB export
    /// uses.
    pub fn bind_coverage(&self) -> Option<BindCoverage> {
        drop(self.texture_db("pack", "Bin/pack.bin"));
        let map = self.bindings.lock().ok()?.clone()?;
        let index = self.texture_index();
        let probe = |name: &str| index.contains_key(name);
        let mut coverage = coverage_from(&map, &probe);
        coverage.layout = self.binding_layout.lock().ok().map_or("", |l| *l);
        Some(coverage)
    }

    /// Element bindings of a model from the resource database (7.0 packs only) and the part of
    /// the model's path before the resource name (where its textures are looked up).
    fn bindings_of(
        &self,
        vpath: &str,
    ) -> Result<(Vec<adv_core::binding::ElementBinding>, String), SessionError> {
        let stem = vpath
            .strip_suffix(".(Geometry).bin")
            .or_else(|| vpath.strip_suffix(".(geometry).bin"))
            .ok_or_else(|| SessionError::NotFound(format!("{vpath}: not a Geometry file")))?;
        drop(self.texture_db("pack", "Bin/pack.bin"));
        let map = self.bindings.lock().ok().and_then(|g| g.clone()).ok_or_else(|| {
            SessionError::NotFound(
                "no resource database with model bindings: open the client folder that holds the resource database (Bin/pack.bin in BaseLoc*.pak or Bin.pak); client 7.0 and client 1.1 are supported"
                    .to_owned(),
            )
        })?;
        // The resource name is the longest tail of the path that the database knows; what comes
        // before it is the folder of the data (a pak, or the unpacked client root).
        let lower = stem.to_ascii_lowercase();
        let mut start = 0;
        loop {
            let key = format!("{}.(geometry).xdb", &lower[start..]);
            if let Some(list) = map.get(&key) {
                return Ok((list.clone(), stem[..start].to_owned()));
            }
            match lower[start..].find('/') {
                Some(n) => start += n + 1,
                None => {
                    return Err(SessionError::NotFound(format!(
                        "{vpath}: the model is not in the resource database"
                    )));
                }
            }
        }
    }

    /// The index of all texture files of the folder (see [`Session::tex_index`]).
    fn texture_index(&self) -> &TextureIndex {
        self.tex_index.get_or_init(|| {
            let mut files = Vec::new();
            match &self.only {
                Some(name) => files.push(self.root.join(name)),
                None => collect_all_paks(&self.root, 0, &mut files),
            }
            files.sort();
            let mut index = TextureIndex::new();
            for file in files {
                let entries: Vec<String> = self
                    .with_pak(&file, |o| {
                        Ok(o.pak
                            .entries()
                            .iter()
                            .map(|e| e.path.as_str().to_owned())
                            .filter(|p| p.to_ascii_lowercase().ends_with(".(texture).bin"))
                            .collect())
                    })
                    .unwrap_or_default();
                for real in entries {
                    index
                        .entry(real.to_ascii_lowercase())
                        .or_default()
                        .push((file.clone(), real));
                }
            }
            index
        })
    }

    /// Virtual path of the texture `stem` (the resource name without `.(texture).xdb`, any case).
    ///
    /// The archive of the model (`prefix` ends with its name) comes first, then the Russian and
    /// English base archives, then the rest by name. Lookups ignore case, as the names in the
    /// database are lower case while the archives keep the original spelling. Without a hit in
    /// any archive the name is tried as a loose file next to the model.
    fn texture_vpath(&self, prefix: &str, stem: &str) -> String {
        self.find_texture(prefix, stem)
            .unwrap_or_else(|| format!("{prefix}{stem}.(Texture).bin"))
    }

    /// The path of a texture file found by name in the archives of the folder (the archive of the
    /// model first, then Russian, English, any), or `None` when no archive has it.
    pub(crate) fn find_texture(&self, prefix: &str, stem: &str) -> Option<String> {
        let want = format!("{stem}.(texture).bin").to_ascii_lowercase();
        let own = prefix
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if let Some(list) = self.texture_index().get(&want) {
            let rank = |file: &Path| {
                let n = file
                    .file_name()
                    .map(|n| n.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                let lang = if n.contains("rus") {
                    1u8
                } else if n.contains("eng") {
                    2
                } else {
                    3
                };
                (u8::from(n != own), lang, n)
            };
            if let Some((file, real)) = list.iter().min_by_key(|(f, _)| rank(f)) {
                let rel = file.strip_prefix(&self.root).unwrap_or(file);
                let rel: Vec<String> = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect();
                return Some(format!("{}/{real}", rel.join("/")));
            }
        }
        None
    }

    /// The model as a binary glTF file with the textures of its elements and, optionally, one
    /// animation clip. Textures are looked up by name in all archives of the folder (the model's
    /// own archive first).
    ///
    /// # Errors
    ///
    /// Fails when the pack has no binding for the model (only 7.0 packs are supported), or a
    /// file cannot be read or is not consistent.
    pub fn glb_textured(
        &self,
        vpath: &str,
        clip: Option<&str>,
        texture: Option<&str>,
    ) -> Result<Vec<u8>, SessionError> {
        let data = self.read(vpath)?;
        let mut cache: HashMap<String, Option<Vec<u8>>> = HashMap::new();
        let mut parts = Vec::new();
        if let Some(tex) = texture {
            // A texture chosen by hand covers every element; the element ranges come from the
            // database when it knows the model, otherwise the whole mesh is one part.
            let png = match self.preview(tex, Options::default())? {
                Preview::Image { png, .. } if png.len() <= MAX_TEXTURE_PNG => png,
                _ => {
                    return Err(SessionError::Failed(format!(
                        "{tex}: not a texture picture"
                    )));
                }
            };
            let ranges: Vec<(u32, u32)> = match self.bindings_of(vpath) {
                Ok((elements, _)) => elements
                    .iter()
                    .map(|e| (e.index_begin, e.index_end))
                    .collect(),
                Err(_) => vec![(0, u32::MAX)],
            };
            for (a, z) in ranges {
                parts.push(adv_core::geometry::MeshPart {
                    index_begin: a,
                    index_end: z,
                    png: Some(png.clone()),
                    fx_png: None,
                });
            }
        } else {
            let (elements, prefix) = self.bindings_of(vpath)?;
            let prefix = prefix.as_str();
            let names: Vec<&str> = elements.iter().map(|e| e.name.as_str()).collect();
            let shown = adv_core::binding::default_look(&names);
            for (e, _) in elements.iter().zip(shown).filter(|(_, shown)| *shown) {
                let png = e.diffuse.as_deref().and_then(|name| {
                    cache
                        .entry(name.to_owned())
                        .or_insert_with(|| {
                            let stem = name.strip_suffix(".(texture).xdb")?;
                            let path = self.texture_vpath(prefix, stem);
                            match self.preview(&path, Options::default()).ok()? {
                                Preview::Image { png, .. } if png.len() <= MAX_TEXTURE_PNG => {
                                    Some(png)
                                }
                                _ => None,
                            }
                        })
                        .clone()
                });
                parts.push(adv_core::geometry::MeshPart {
                    index_begin: e.index_begin,
                    index_end: e.index_end,
                    png,
                    fx_png: None,
                });
            }
        }
        let clip_data = match clip {
            Some(c) => Some((self.read(c)?, c.rsplit('/').next().unwrap_or(c).to_owned())),
            None => None,
        };
        preview::mesh_glb_textured(
            &data,
            &parts,
            clip_data.as_ref().map(|(d, n)| (d.as_slice(), n.as_str())),
            &self.limits,
        )
        .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))
    }

    /// Animation clips that belong to a model: `.(SkeletalAnimation).bin` files in its folder and
    /// in an `Animations` folder next to it, as full virtual paths in name order.
    ///
    /// # Errors
    ///
    /// Fails when the path of the model is invalid.
    pub fn clips_of(&self, vpath: &str) -> Result<Vec<String>, SessionError> {
        let dir = vpath.rsplit_once('/').map_or("", |(d, _)| d);
        let join = |d: &str, n: &str| {
            if d.is_empty() {
                n.to_owned()
            } else {
                format!("{d}/{n}")
            }
        };
        let mut out = Vec::new();
        for d in [dir.to_owned(), join(dir, "Animations")] {
            if let Ok(items) = self.list(&d) {
                for it in items {
                    if !it.is_dir && it.kind == FileKind::Animation {
                        out.push(join(&d, &it.name));
                    }
                }
            }
        }
        out.sort();
        Ok(out)
    }

    /// The model as Wavefront OBJ text.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or is not a consistent geometry file.
    pub fn obj(&self, vpath: &str) -> Result<String, SessionError> {
        let data = self.read(vpath)?;
        let name = vpath.rsplit('/').next().unwrap_or(vpath);
        preview::mesh_obj(&data, name, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))
    }

    /// Opens a video for the player and returns its size, subsampling, rate and frame count.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or is not a Theora video.
    pub fn video_open(&self, vpath: &str) -> Result<adv_core::video::VideoMeta, SessionError> {
        let data = self.read(vpath)?;
        let stream = adv_core::video::VideoStream::open(&data, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
        let meta = stream.meta();
        if let Ok(mut g) = self.video.lock() {
            *g = Some((vpath.to_owned(), stream));
        }
        Ok(meta)
    }

    /// Decodes up to `count` frames (at most 64) starting at frame `start` of a video, as planar
    /// YCbCr one frame after another. Fewer frames come back at the end of the video. Playing
    /// forward is cheap; going back restarts the decoder from the first frame.
    ///
    /// # Errors
    ///
    /// Fails when the video cannot be opened or a frame cannot be decoded.
    pub fn video_frames(
        &self,
        vpath: &str,
        start: u64,
        count: usize,
    ) -> Result<Vec<u8>, SessionError> {
        let fail = |e: adv_core::Error| SessionError::Failed(format!("{vpath}: {e}"));
        let cached = self
            .video
            .lock()
            .map(|g| g.as_ref().is_some_and(|(p, _)| p == vpath))
            .unwrap_or(false);
        if !cached {
            self.video_open(vpath)?;
        }
        let mut guard = self
            .video
            .lock()
            .map_err(|_| SessionError::Failed("video state is unavailable".to_owned()))?;
        let Some((_, stream)) = guard.as_mut() else {
            return Err(SessionError::Failed(format!("{vpath}: video is not open")));
        };
        if start < stream.position() {
            stream.rewind().map_err(fail)?;
        }
        while stream.position() < start {
            if stream.next_frame().map_err(fail)?.is_none() {
                return Ok(Vec::new());
            }
        }
        let mut out = Vec::new();
        for _ in 0..count.min(64) {
            match stream.next_frame().map_err(fail)? {
                Some(f) => out.extend_from_slice(&f.into_bytes()),
                None => break,
            }
        }
        Ok(out)
    }

    /// Writes a video as an uncompressed AVI file (24-bit pictures, 16-bit PCM sound when the
    /// video has any) and gives the number of frames written.
    ///
    /// # Errors
    ///
    /// Fails when the video cannot be decoded, the file cannot be written or the AVI would pass
    /// 4 GiB (AVI cannot hold more; a long video is saved as it is instead).
    pub fn video_avi(&self, vpath: &str, dest: &std::path::Path) -> Result<u64, SessionError> {
        let fail = |e: adv_core::Error| SessionError::Failed(format!("{vpath}: {e}"));
        let data = self.read(vpath)?;
        let mut stream = adv_core::video::VideoStream::open(&data, &self.limits).map_err(fail)?;
        let meta = stream.meta();
        let wav = preview::video_audio_wav(&data, &self.limits).unwrap_or_default();
        let sound = adv_core::avi::parse_wav(&wav).ok();
        // Written next to the target and renamed at the end: a failure leaves no half-written file
        // and does not destroy the one the user chose to replace.
        let io = |e: std::io::Error| SessionError::Failed(format!("{}: {e}", dest.display()));
        let parent = dest.parent().unwrap_or_else(|| Path::new("."));
        let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(io)?;
        let mut avi = adv_core::avi::AviWriter::new(
            std::io::BufWriter::new(temp.as_file_mut()),
            meta,
            sound.map(|(f, _)| f),
        )
        .map_err(fail)?;
        // The sound is cut into one piece per picture, the last piece takes what is left.
        let (block, per_frame) = sound.map_or((1usize, 0usize), |(f, _)| {
            let block = (u32::from(f.channels) * u32::from(f.bits / 8)).max(1) as usize;
            let secs = f64::from(meta.fps_den.max(1)) / f64::from(meta.fps_num.max(1));
            (block, (f64::from(f.rate) * secs) as usize * block)
        });
        let mut given = 0usize;
        let mut frames = 0u64;
        while let Some(frame) = stream.next_frame().map_err(fail)? {
            let pcm = sound.map_or(&[][..], |(_, d)| d);
            let end = (given + per_frame).min(pcm.len());
            let end = given + (end - given) / block * block;
            avi.frame(&frame, &pcm[given..end]).map_err(fail)?;
            given = end;
            frames += 1;
        }
        drop(avi.finish().map_err(fail)?);
        temp.persist(dest).map_err(|e| io(e.error))?;
        Ok(frames)
    }

    /// The soundtrack of a video as WAV (empty when the video has no sound).
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or its sound is damaged.
    pub fn video_audio(&self, vpath: &str) -> Result<Vec<u8>, SessionError> {
        let data = self.read(vpath)?;
        preview::video_audio_wav(&data, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))
    }

    /// Decodes stream `index` of a sound bank to MP3 (highest constant bitrate).
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read, the stream cannot be decoded or MP3 cannot carry it.
    pub fn audio_mp3(&self, vpath: &str, index: usize) -> Result<Vec<u8>, SessionError> {
        let data = self.read(vpath)?;
        preview::audio_mp3(&data, index, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))
    }

    /// Stream `index` of a sound bank ready to play: WAV, or the stream's own MP3 file when the
    /// bank keeps it as MP3 frames (FSB4 music).
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or the stream cannot be decoded.
    pub fn audio_play(&self, vpath: &str, index: usize) -> Result<Vec<u8>, SessionError> {
        let data = self.read(vpath)?;
        preview::audio_play(&data, index, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))
    }

    /// Decodes stream `index` of a sound bank to WAV.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or the stream cannot be decoded.
    pub fn audio_wav(&self, vpath: &str, index: usize) -> Result<Vec<u8>, SessionError> {
        let data = self.read(vpath)?;
        preview::audio_wav(&data, index, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))
    }
}

pub mod compare;
pub mod deps;
pub mod doctor;
pub mod exportall;
pub mod hexedit;
pub mod hextemplate;
pub mod manifest;
pub mod query;
// A ship of Cloud Pirates as files for Blender (`adv vessel --export`).
pub mod ship_export;
pub mod tools;
// Ships of Cloud Pirates (`adv vessel`).
pub mod vessel;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn pak(path: &Path, files: &[(&str, &[u8])]) {
        let mut zw = zip::ZipWriter::new(File::create(path).expect("create"));
        let o = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (n, d) in files {
            zw.start_file(*n, o).expect("start");
            zw.write_all(d).expect("write");
        }
        zw.finish().expect("finish");
    }

    fn data_dir() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir(dir.path().join("Packs")).expect("mkdir");
        pak(
            &dir.path().join("Packs/A.pak"),
            &[
                ("x/hello.txt", b"hi"),
                ("x/y/z.bin", b"\x01\x02"),
                ("top.txt", b"t"),
            ],
        );
        std::fs::write(dir.path().join("loose.txt"), b"loose").expect("write");
        dir
    }

    #[test]
    fn pak_cache_is_lru_bounded_and_reopens_evicted_archives() {
        let dir = tempfile::tempdir().expect("tmp");
        let packs = dir.path().join("Packs");
        std::fs::create_dir(&packs).expect("mkdir");
        for index in 0..(MAX_CACHED_PAKS + 2) {
            pak(
                &packs.join(format!("{index}.pak")),
                &[("inside.txt", b"data")],
            );
        }
        let session = Session::open(dir.path()).expect("open");
        for index in 0..(MAX_CACHED_PAKS + 2) {
            session
                .with_pak(&packs.join(format!("{index}.pak")), |_| Ok(()))
                .expect("open archive");
        }
        assert_eq!(
            session.paks.lock().expect("cache lock").entries.len(),
            MAX_CACHED_PAKS
        );
        session
            .with_pak(&packs.join("0.pak"), |_| Ok(()))
            .expect("reopen evicted archive");
        assert_eq!(
            session.paks.lock().expect("cache lock").entries.len(),
            MAX_CACHED_PAKS
        );
    }

    #[test]
    fn output_path_protection_refuses_single_open_archive() {
        let dir = tempfile::tempdir().expect("tmp");
        let archive = dir.path().join("A.pak");
        pak(&archive, &[("inside.txt", b"data")]);
        let session = Session::open(&archive).expect("open");
        assert!(session.check_output_path(&archive).is_err());
        assert!(
            session
                .check_output_path(&dir.path().join("export.txt"))
                .is_ok()
        );
    }

    #[test]
    fn output_path_protection_refuses_existing_client_files() {
        let dir = data_dir();
        let session = Session::open(dir.path()).expect("open");
        let source = dir.path().join("loose.txt");
        let outside = tempfile::tempdir().expect("outside");
        let output = outside.path().join("export.txt");

        assert!(session.check_output_path(&source).is_err());
        assert!(session.check_output_path(&output).is_ok());

        let new_file_inside = dir.path().join("new-export.txt");
        assert!(session.check_output_path(&new_file_inside).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn output_path_protection_rejects_symlink_destinations() {
        let dir = data_dir();
        let session = Session::open(dir.path()).expect("open");
        let link = dir.path().join("linked-output.txt");
        std::os::unix::fs::symlink(dir.path().join("loose.txt"), &link).expect("symlink");
        assert!(session.check_output_path(&link).is_err());
    }

    #[test]
    fn binary_window_reads_bounded_range_from_loose_file() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(
            dir.path().join("sample.bin"),
            (0u8..=63).collect::<Vec<_>>(),
        )
        .expect("write");
        let session = Session::open(dir.path()).expect("open");

        let window = session.read_window("sample.bin", 7, 5).expect("window");
        assert_eq!(window.offset, 7);
        assert_eq!(window.total_size, 64);
        assert_eq!(window.bytes, vec![7, 8, 9, 10, 11]);

        let end = session.read_window("sample.bin", 100, 16).expect("end");
        assert_eq!(end.offset, 64);
        assert_eq!(end.total_size, 64);
        assert!(end.bytes.is_empty());
    }

    #[test]
    fn binary_analysis_notes_what_the_viewer_parsers_find() {
        let dir = tempfile::tempdir().expect("tmp");
        let mut dds = vec![0u8; 128 + 16];
        dds[..4].copy_from_slice(b"DDS ");
        dds[4..8].copy_from_slice(&124u32.to_le_bytes());
        dds[12..16].copy_from_slice(&4u32.to_le_bytes());
        dds[16..20].copy_from_slice(&8u32.to_le_bytes());
        dds[28..32].copy_from_slice(&3u32.to_le_bytes());
        dds[84..88].copy_from_slice(b"DXT5");
        std::fs::write(dir.path().join("t.dds"), &dds).expect("write");
        std::fs::write(dir.path().join("n.txt"), b"hello text").expect("write");
        let session = Session::open(dir.path()).expect("open");
        let a = session.analyze_binary("t.dds").expect("analysis");
        assert_eq!(a.signature, "DDS texture");
        assert!(
            a.notes.iter().any(|n| n == "Viewer kind: texture"),
            "{:?}",
            a.notes
        );
        assert!(
            a.notes
                .iter()
                .any(|n| n == "DDS texture: 8x4, 3 mip level(s), format DXT5"),
            "{:?}",
            a.notes
        );
        let text = session.analyze_binary("n.txt").expect("analysis");
        assert_eq!(text.signature, "Plain text");
        assert_eq!(text.notes, ["Viewer kind: text"]);
    }

    #[test]
    fn hex_sums_of_a_loose_file_and_a_window() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("a.bin"), b"xxabcxx").expect("write");
        let session = Session::open(dir.path()).expect("open");
        let whole = session.hex_sums("a.bin", 0, None).expect("sums");
        assert_eq!(whole.len, 7);
        let part = session.hex_sums("a.bin", 2, Some(3)).expect("sums");
        assert_eq!(part.len, 3);
        assert_eq!(
            part.sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(part.md5, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            session
                .hex_sums("a.bin", 99, None)
                .expect("past the end")
                .len,
            0
        );
        assert!(session.hex_sums("missing.bin", 0, None).is_err());
    }

    #[test]
    fn binary_analysis_covers_the_start_of_a_loose_file() {
        let dir = tempfile::tempdir().expect("tmp");
        let mut bytes = b"DDS texture header".to_vec();
        bytes.resize(200_000, 0);
        std::fs::write(dir.path().join("t.bin"), &bytes).expect("write");
        let session = Session::open(dir.path()).expect("open");
        let a = session.analyze_binary("t.bin").expect("analysis");
        assert_eq!(a.signature, "DDS texture");
        assert_eq!(a.total_size, 200_000);
        assert_eq!(a.sample_bytes, BINARY_PREVIEW_SAMPLE_BYTES);
    }

    #[test]
    fn binary_window_caps_requested_length() {
        let dir = tempfile::tempdir().expect("tmp");
        let bytes = vec![0x5a; MAX_BINARY_WINDOW + 32];
        std::fs::write(dir.path().join("large.bin"), &bytes).expect("write");
        let session = Session::open(dir.path()).expect("open");

        let window = session
            .read_window("large.bin", 0, MAX_BINARY_WINDOW + 32)
            .expect("window");
        assert_eq!(window.bytes.len(), MAX_BINARY_WINDOW);
        assert_eq!(window.total_size, (MAX_BINARY_WINDOW + 32) as u64);
    }

    #[test]
    fn binary_window_reads_decoded_archive_entry() {
        let dir = data_dir();
        let session = Session::open(dir.path()).expect("open");
        let window = session
            .read_window("Packs/A.pak/x/y/z.bin", 1, 8)
            .expect("window");
        assert_eq!(window.offset, 1);
        assert_eq!(window.total_size, 2);
        assert_eq!(window.bytes, vec![2]);
    }

    #[test]
    fn twenty_mib_archive_entry_is_paged_through_one_bounded_cache() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir(dir.path().join("Packs")).expect("mkdir");
        let payload = vec![0xA5; 20 * 1024 * 1024];
        pak(
            &dir.path().join("Packs/Large.pak"),
            &[("unknown.bin", &payload)],
        );
        let session = Session::open(dir.path()).expect("open");

        let preview = session
            .preview("Packs/Large.pak/unknown.bin", Options::default())
            .expect("bounded binary preview");
        match preview {
            Preview::Binary { len, hex } => {
                assert_eq!(len, payload.len());
                assert!(!hex.is_empty());
            }
            other => panic!("expected a binary preview, got {other:?}"),
        }

        let first = session
            .read_pak_binary_cached(
                &dir.path().join("Packs/Large.pak"),
                "unknown.bin",
                "Packs/Large.pak/unknown.bin",
                Some(MAX_CACHED_BINARY_ENTRY_BYTES as u64),
            )
            .expect("reuse preview cache");
        let second = session
            .read_pak_binary_cached(
                &dir.path().join("Packs/Large.pak"),
                "unknown.bin",
                "Packs/Large.pak/unknown.bin",
                Some(MAX_CACHED_BINARY_ENTRY_BYTES as u64),
            )
            .expect("reuse cached entry");
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(first.len(), payload.len());

        let tail = session
            .read_window(
                "Packs/Large.pak/unknown.bin",
                (payload.len() - 16) as u64,
                16,
            )
            .expect("read final page from cache");
        assert_eq!(tail.bytes, vec![0xA5; 16]);
        assert_eq!(tail.total_size, payload.len() as u64);
    }

    #[test]
    fn binary_archive_window_honors_the_in_memory_entry_limit() {
        let dir = data_dir();
        let session = Session::open(dir.path()).expect("open");
        let archive = dir.path().join("Packs/A.pak");
        let result =
            session.read_pak_binary_cached(&archive, "x/y/z.bin", "Packs/A.pak/x/y/z.bin", Some(1));
        assert!(result.is_err());
    }

    #[test]
    fn binary_search_streams_across_chunk_boundaries_and_paginates() {
        let dir = tempfile::tempdir().expect("tmp");
        let mut data = vec![0x11; BINARY_SEARCH_CHUNK_BYTES * 2 + 64];
        data[BINARY_SEARCH_CHUNK_BYTES - 2..BINARY_SEARCH_CHUNK_BYTES + 2]
            .copy_from_slice(&[0xCA, 0x10, 0xBA, 0xBE]);
        data[BINARY_SEARCH_CHUNK_BYTES + 10..BINARY_SEARCH_CHUNK_BYTES + 14]
            .copy_from_slice(&[0xCA, 0x20, 0xBA, 0xBE]);
        std::fs::write(dir.path().join("large.bin"), &data).expect("write");
        let session = Session::open(dir.path()).expect("open");
        let pattern = [0xCA, 0x00, 0xBA, 0xBE];
        let mask = [0xFF, 0x00, 0xFF, 0xFF];

        let first = session
            .search_binary("large.bin", &pattern, &mask, 0, 1)
            .expect("first page");
        assert_eq!(first.matches, vec![(BINARY_SEARCH_CHUNK_BYTES - 2) as u64]);
        assert!(!first.complete);
        let second = session
            .search_binary("large.bin", &pattern, &mask, first.next_offset, 1)
            .expect("second page");
        assert_eq!(
            second.matches,
            vec![(BINARY_SEARCH_CHUNK_BYTES + 10) as u64]
        );
        // The page stopped at its match limit with the tail of the file still unscanned, so the
        // search cannot claim to be complete yet.
        assert!(!second.complete);
        let third = session
            .search_binary("large.bin", &pattern, &mask, second.next_offset, 1)
            .expect("third page");
        assert!(third.matches.is_empty());
        assert!(third.complete);
    }

    #[test]
    fn binary_search_rejects_empty_or_mismatched_patterns() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("sample.bin"), b"abcabc").expect("write");
        let session = Session::open(dir.path()).expect("open");
        assert!(
            session
                .search_binary("sample.bin", &[], &[], 0, 10)
                .is_err()
        );
        assert!(
            session
                .search_binary("sample.bin", b"a", &[], 0, 10)
                .is_err()
        );
    }

    #[test]
    fn binary_search_scans_large_files_in_bounded_pages_even_without_matches() {
        let dir = tempfile::tempdir().expect("tmp");
        let size = MAX_BINARY_SEARCH_SCAN_BYTES_PER_REQUEST as usize + 64;
        let mut data = vec![0x11; size];
        data[size - 4..].copy_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]);
        std::fs::write(dir.path().join("large.bin"), &data).expect("write");
        let session = Session::open(dir.path()).expect("open");
        let pattern = [0xCA, 0xFE, 0xBA, 0xBE];
        let mask = [0xFF; 4];

        let first = session
            .search_binary("large.bin", &pattern, &mask, 0, 100)
            .expect("first page");
        assert!(first.matches.is_empty());
        assert_eq!(
            first.scanned_bytes,
            MAX_BINARY_SEARCH_SCAN_BYTES_PER_REQUEST
        );
        assert_eq!(first.next_offset, MAX_BINARY_SEARCH_SCAN_BYTES_PER_REQUEST);
        assert!(!first.complete);

        let second = session
            .search_binary("large.bin", &pattern, &mask, first.next_offset, 100)
            .expect("second page");
        assert_eq!(second.matches, vec![(size - 4) as u64]);
        assert!(second.complete);
    }

    #[test]
    fn binary_search_reduces_scan_budget_for_long_patterns() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("long-pattern.bin"), vec![0x11; 200_000]).expect("write");
        let session = Session::open(dir.path()).expect("open");
        let pattern = vec![0x22; 256];
        let mask = vec![0xff; 256];

        let result = session
            .search_binary("long-pattern.bin", &pattern, &mask, 0, 100)
            .expect("bounded search");
        let expected_budget = MAX_BINARY_SEARCH_COMPARISONS_PER_REQUEST / 256;
        assert_eq!(result.scanned_bytes, expected_budget);
        assert_eq!(result.next_offset, expected_budget);
        assert!(!result.complete);
        assert!(result.matches.is_empty());
    }

    #[test]
    fn binary_search_pattern_larger_than_file_returns_no_matches() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("small.bin"), [1, 2, 3]).expect("write");
        let session = Session::open(dir.path()).expect("open");
        let result = session
            .search_binary("small.bin", &[1, 2, 3, 4], &[0xFF; 4], 0, 100)
            .expect("search");
        assert!(result.matches.is_empty());
        assert_eq!(result.next_offset, 0);
        assert_eq!(result.scanned_bytes, 0);
        assert!(result.complete);
    }

    #[test]
    fn binary_search_finds_overlapping_matches() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("sample.bin"), [0xAA, 0xAA, 0xAA]).expect("write");
        let session = Session::open(dir.path()).expect("open");
        let result = session
            .search_binary("sample.bin", &[0xAA, 0xAA], &[0xFF, 0xFF], 0, 10)
            .expect("search");
        assert_eq!(result.matches, vec![0, 1]);
        assert!(result.complete);
    }

    #[test]
    fn large_unknown_loose_binary_skips_full_preview_read() {
        let dir = tempfile::tempdir().expect("tmp");
        let bytes = vec![0xA5; 20 * 1024 * 1024];
        std::fs::write(dir.path().join("unknown.dat"), &bytes).expect("write");
        let session = Session::open(dir.path()).expect("open");

        let preview = session
            .preview("unknown.dat", Options::default())
            .expect("preview");
        match preview {
            Preview::Binary { len, hex } => {
                assert_eq!(len, bytes.len());
                assert!(!hex.is_empty());
                assert!(hex.len() < 4 * 1024);
            }
            other => panic!("expected a bounded binary preview, got {other:?}"),
        }

        // The Hex Workbench can then request any page without receiving the full resource.
        let tail = session
            .read_window("unknown.dat", (20 * 1024 * 1024 - 16) as u64, 16)
            .expect("tail window");
        assert_eq!(tail.bytes, vec![0xA5; 16]);
        assert_eq!(tail.total_size, (20 * 1024 * 1024) as u64);
    }

    #[test]
    fn regex_search_pages_through_a_big_file_and_finds_matches_across_steps() {
        let dir = tempfile::tempdir().expect("tmp");
        let mut data = vec![b'.'; 2_600_000];
        let marks = [5usize, REGEX_STEP - 3, REGEX_STEP + 10, 2_599_990];
        for &m in &marks {
            data[m..m + 6].copy_from_slice(b"ID=042");
        }
        std::fs::write(dir.path().join("big.bin"), &data).expect("write");
        let session = Session::open(dir.path()).expect("open");
        let mut found = Vec::new();
        let mut from = 0;
        loop {
            let r = session
                .search_regex("big.bin", r"ID=\d{3}", false, from, 1)
                .expect("search");
            found.extend(r.matches.iter().map(|m| m.0 as usize));
            if r.complete {
                break;
            }
            from = r.next_offset;
        }
        assert_eq!(found, marks);
        let r = session
            .search_regex("big.bin", "id=", true, 0, 10)
            .expect("search");
        assert_eq!(r.matches.len(), 4);
        assert_eq!(r.matches[0], (5, 3));
        assert!(session.search_regex("big.bin", "(", false, 0, 1).is_err());
    }

    #[test]
    fn a_template_is_laid_over_the_inflated_data_of_a_zlib_resource() {
        use std::io::Write as _;
        let mut raw = Vec::new();
        for (mip, n) in [(1i32, 4u32), (0, 16)] {
            raw.extend(mip.to_le_bytes());
            raw.extend(n.to_le_bytes());
            raw.extend(vec![7u8; n as usize]);
        }
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(&raw).expect("deflate");
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("t.bin"), z.finish().expect("zlib")).expect("write");
        std::fs::write(dir.path().join("plain.bin"), &raw).expect("write");
        let session = Session::open(dir.path()).expect("open");
        let tpl = hextemplate::builtin("texture").expect("texture template");
        let stored = session.hex_template("t.bin", tpl).expect("layout");
        assert!(stored.inflated && stored.error.is_none());
        assert!(
            stored
                .fields
                .iter()
                .any(|f| f.path == "mips[1].pixels" && f.len == 16)
        );
        let plain = session.hex_template("plain.bin", tpl).expect("layout");
        assert!(!plain.inflated);
        assert_eq!(plain.fields.len(), stored.fields.len());
    }

    #[test]
    fn stored_and_inflated_texture_containers_list_their_chunks() {
        use std::io::Write as _;
        let mut raw = Vec::new();
        for (id, n) in [(0u32, 16u32), (1, 4)] {
            raw.extend(id.to_le_bytes());
            raw.extend(n.to_le_bytes());
            raw.extend(vec![7u8; n as usize]);
        }
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(&raw).expect("deflate");
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("stored.bin"), z.finish().expect("zlib")).expect("write");
        std::fs::write(dir.path().join("plain.bin"), &raw).expect("write");
        let session = Session::open(dir.path()).expect("open");
        for (name, prefix) in [("stored.bin", "Inflated"), ("plain.bin", "Chunks")] {
            let a = session.analyze_binary(name).expect("analysis");
            let want = format!("{prefix}: Mip 1 data (4 bytes)");
            assert!(
                a.structure.iter().any(|m| m.label == want),
                "{name}: {:?}",
                a.structure
            );
        }
    }

    #[test]
    fn version_pak_files_keep_their_text_preview_whatever_their_size() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(
            dir.path().join("GameCenterInfo.bin"),
            b"Version = 8.0.01.41\n",
        )
        .expect("write");
        let big = vec![b'x'; (MAX_AUTOMATIC_UNKNOWN_PREVIEW_BYTES + 1) as usize];
        std::fs::write(dir.path().join("DataPacksInfo.bin"), &big).expect("write");
        let session = Session::open(dir.path()).expect("open");
        assert!(matches!(
            session
                .preview("GameCenterInfo.bin", Options::default())
                .expect("preview"),
            Preview::Text { .. }
        ));
        // Too large for the quick unknown-binary answer, but never routed there by name.
        assert!(
            session
                .large_unknown_binary_preview("DataPacksInfo.bin")
                .expect("probe")
                .is_none()
        );
    }

    #[test]
    fn oversized_loose_file_still_opens_as_binary_preview() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("large.bin"), (0u8..=31).collect::<Vec<_>>())
            .expect("write");
        let mut session = Session::open(dir.path()).expect("open");
        session.limits.max_inflated_size = 8;

        let preview = session
            .preview("large.bin", Options::default())
            .expect("preview");
        assert!(matches!(preview, Preview::Binary { len: 32, .. }));
    }

    fn version_bytes(head: &[u8; 4], text: &str) -> Vec<u8> {
        let mut v = vec![0, 0, 0, 0];
        v.extend_from_slice(head);
        v.extend_from_slice(&u32::try_from(text.len()).expect("len").to_le_bytes());
        v.extend_from_slice(text.as_bytes());
        v
    }

    fn stored_zlib(data: &[u8]) -> Vec<u8> {
        let len = u16::try_from(data.len()).expect("small");
        let (mut a, mut b) = (1u32, 0u32);
        for &x in data {
            a = (a + u32::from(x)) % 65521;
            b = (b + a) % 65521;
        }
        let mut z = vec![0x78, 0x01, 0x01];
        z.extend(len.to_le_bytes());
        z.extend((!len).to_le_bytes());
        z.extend_from_slice(data);
        z.extend(((b << 16) | a).to_be_bytes());
        z
    }

    fn lp(s: &str) -> Vec<u8> {
        let mut v = u32::try_from(s.len()).expect("len").to_le_bytes().to_vec();
        v.extend(s.as_bytes());
        v
    }

    #[test]
    fn game_version_file_previews_as_a_listing() {
        let mut m = 1u32.to_le_bytes().to_vec();
        m.extend(20u32.to_le_bytes());
        m.extend(lp("/bin/"));
        m.extend(1u32.to_le_bytes());
        m.extend(lp("a.dll"));
        m.extend(7u32.to_le_bytes());
        m.extend([9u8; 32]);
        m.push(2);
        let z = stored_zlib(&m);
        let mut f = vec![0, 0, 0, 0];
        f.extend(b"ver5");
        f.extend(lp("1.2.3"));
        f.extend(u32::try_from(z.len()).expect("len").to_le_bytes());
        f.extend(z);
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("game.version"), &f).expect("write");
        let s = Session::open(dir.path()).expect("open");
        match s
            .preview("game.version", Options::default())
            .expect("preview")
        {
            Preview::Text { text, .. } => {
                assert!(text.starts_with("1.2.3 (ver5)\n"), "{text}");
                assert!(text.contains("/bin/\n  a.dll\t7"), "{text}");
            }
            _ => panic!("expected text"),
        }
    }

    #[test]
    fn ver4_game_version_file_previews_as_a_listing() {
        let mut m = 1u32.to_le_bytes().to_vec();
        m.extend(20u32.to_le_bytes());
        m.extend(lp("/bin/"));
        m.extend(1u32.to_le_bytes());
        m.extend(lp("a.dll"));
        m.extend(7u32.to_le_bytes());
        m.extend([9u8; 4]);
        m.push(1);
        let z = stored_zlib(&m);
        let mut f = vec![0, 0, 0, 0];
        f.extend(b"ver4");
        f.extend(lp("1.1.02.0"));
        f.extend(u32::try_from(z.len()).expect("len").to_le_bytes());
        f.extend(z);
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("game.version"), &f).expect("write");
        let s = Session::open(dir.path()).expect("open");
        match s
            .preview("game.version", Options::default())
            .expect("preview")
        {
            Preview::Text { text, .. } => {
                assert!(text.starts_with("1.1.02.0 (ver4)\n"), "{text}");
                assert!(text.contains("/bin/\n  a.dll\t7"), "{text}");
            }
            _ => panic!("expected text"),
        }
    }

    #[test]
    fn unreadable_game_version_manifest_shows_the_header_not_raw_bytes() {
        // A valid header, then a manifest that is not a zlib stream.
        let mut f = vec![0, 0, 0, 0];
        f.extend(b"ver4");
        f.extend(lp("1.1.02.0"));
        f.extend(8u32.to_le_bytes());
        f.extend([0xef, 0xbf, 0xbd, 0x11, 0x15, 0x00, 0x00, 0x01]);
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("game.version"), &f).expect("write");
        let s = Session::open(dir.path()).expect("open");
        match s
            .preview("game.version", Options::default())
            .expect("preview")
        {
            Preview::Text { text, truncated } => {
                assert!(text.starts_with("1.1.02.0 (ver4)\n"), "{text}");
                assert!(text.contains("could not be read"), "{text}");
                assert!(!text.contains('\u{fffd}') && !truncated, "{text}");
            }
            _ => panic!("expected text"),
        }
    }

    #[test]
    fn ver3_game_version_file_is_read_and_previews_as_a_listing() {
        let mut rec = lp("/Profiles/");
        rec.extend(1u32.to_le_bytes());
        rec.extend(lp("releaseClient.cfg"));
        rec.extend(81u32.to_le_bytes());
        rec.extend([1, 2, 3, 4, 1]);
        let mut f = 0x1511u32.to_le_bytes().to_vec();
        f.extend(0x952c_20b0u32.to_le_bytes());
        f.extend(5u32.to_le_bytes());
        f.extend(b"ver3");
        f.extend(lp("1.0.02.8"));
        f.extend((u32::try_from(rec.len()).expect("len") + 4).to_le_bytes());
        f.extend(rec);
        assert_eq!(
            parse_game_version(&f),
            Some(GameVersion {
                head: "ver3".to_owned(),
                version: "1.0.02.8".to_owned()
            })
        );
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("game.version"), &f).expect("write");
        let s = Session::open(dir.path()).expect("open");
        assert_eq!(s.game_version().expect("version").version, "1.0.02.8");
        match s
            .preview("game.version", Options::default())
            .expect("preview")
        {
            Preview::Text { text, .. } => {
                assert!(text.starts_with("1.0.02.8 (ver3)\n"), "{text}");
                assert!(
                    text.contains("/Profiles/\n  releaseClient.cfg\t81"),
                    "{text}"
                );
            }
            _ => panic!("expected text"),
        }
    }

    #[test]
    fn client_version_file_previews_as_a_list_of_paks() {
        let mut m = Vec::new();
        for (path, size) in [("data\\Packs\\A.pak", 3u64), ("data\\Packs\\B.pak", 4)] {
            m.push(u8::try_from(path.len()).expect("len"));
            m.extend(path.as_bytes());
            m.extend(size.to_le_bytes());
            m.extend([0x5a; 16]);
        }
        let mut f = vec![0x4f, 0x70, 0xdd, 0x3b];
        f.resize(29, 0);
        f.extend(stored_zlib(&m));
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("client.version"), &f).expect("write");
        let s = Session::open(dir.path()).expect("open");
        match s
            .preview("client.version", Options::default())
            .expect("preview")
        {
            Preview::Text { text, .. } => {
                assert!(text.starts_with("2\t7\n"), "{text}");
                let md5 = "5a".repeat(16);
                assert!(
                    text.contains(&format!("data\\Packs\\B.pak\t4\t{md5}")),
                    "{text}"
                );
            }
            _ => panic!("expected text"),
        }
        // A damaged file still previews (as it did before).
        std::fs::write(dir.path().join("client.version"), &f[..40]).expect("write");
        let s = Session::open(dir.path()).expect("open");
        assert!(s.preview("client.version", Options::default()).is_ok());
    }

    #[test]
    fn damaged_game_version_file_still_previews() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("game.version"), b"\0\0\0\0ver5").expect("write");
        let s = Session::open(dir.path()).expect("open");
        assert!(s.preview("game.version", Options::default()).is_ok());
    }

    #[test]
    fn game_version_is_read_from_the_profiles_folder() {
        let dir = data_dir();
        let s = Session::open(dir.path()).expect("open");
        assert_eq!(s.game_version(), None);
        std::fs::create_dir(dir.path().join("profiles")).expect("mkdir");
        std::fs::write(
            dir.path().join("profiles/Game.Version"),
            version_bytes(b"AOGV", "17.0.4.2.78"),
        )
        .expect("write");
        let v = s.game_version().expect("version");
        assert_eq!(
            (v.head.as_str(), v.version.as_str()),
            ("AOGV", "17.0.4.2.78")
        );
    }

    /// A layout 1 `.loc` payload (see `docs/formats/loc.md`).
    fn loc_v1(items: &[(&str, &str)]) -> Vec<u8> {
        let utf16 = |s: &str| {
            let mut v: Vec<u8> = s.encode_utf16().flat_map(u16::to_le_bytes).collect();
            v.extend_from_slice(&[0, 0]);
            while !v.len().is_multiple_of(4) {
                v.push(0);
            }
            v
        };
        let count = items.len();
        let table_len = count * 12;
        let (mut keys, mut key_pos) = (Vec::new(), Vec::new());
        for (i, (k, _)) in items.iter().enumerate() {
            key_pos.push((table_len + keys.len() - i * 12, k.len() + 1));
            keys.extend_from_slice(k.as_bytes());
            keys.push(0);
        }
        while !keys.len().is_multiple_of(4) {
            keys.push(0);
        }
        let sizes_pos = table_len + keys.len();
        let (mut texts, mut sizes) = (Vec::new(), Vec::new());
        for (_, t) in items {
            sizes.push((t.encode_utf16().count(), texts.len()));
            texts.extend_from_slice(&utf16(t));
        }
        let mut out = Vec::new();
        for v in [0u32, sizes_pos as u32, 8, count as u32] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for (i, (pos, size)) in key_pos.iter().enumerate() {
            for v in [*pos as u32, *size as u32, i as u32] {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out.extend_from_slice(&keys);
        for (len, pos) in sizes {
            out.extend_from_slice(&(len as u32).to_le_bytes());
            out.extend_from_slice(&(pos as u32).to_le_bytes());
        }
        out.extend_from_slice(&[0u8; 8]);
        out.extend_from_slice(&texts);
        out
    }

    #[test]
    fn loc_files_are_paged_filtered_and_searched() {
        let dir = data_dir();
        let items: Vec<(String, String)> = (0..12)
            .map(|i| (format!("Spells/S{i}.Name.txt"), format!("Spell number {i}")))
            .chain([(
                "Spells/Fire.Name.txt".to_string(),
                "Огненный шар".to_string(),
            )])
            .collect();
        let refs: Vec<(&str, &str)> = items
            .iter()
            .map(|(k, t)| (k.as_str(), t.as_str()))
            .collect();
        std::fs::write(dir.path().join("pack.loc"), loc_v1(&refs)).expect("write");
        let s = Session::open(dir.path()).expect("open");

        let p = s.loc_page("pack.loc", "", 0, 5).expect("page");
        assert_eq!((p.total, p.matched, p.items.len()), (13, 13, 5));
        let p = s.loc_page("pack.loc", "", 10, 5).expect("page");
        assert_eq!(
            p.items.iter().map(|i| i.id).collect::<Vec<_>>(),
            vec![10, 11, 12]
        );
        let p = s.loc_page("pack.loc", "ШАР", 0, 50).expect("filter");
        assert_eq!((p.matched, p.items[0].id), (1, 12));
        let p = s.loc_page("pack.loc", "s1", 0, 50).expect("filter by key");
        assert_eq!(p.matched, 3, "S1, S10, S11: {:?}", p.items);
        let root = s.loc_folder("pack.loc", "", "", 100).expect("root");
        assert_eq!(
            (root.folders.clone(), root.here),
            (vec![("Spells".to_string(), 13)], 0)
        );
        let spells = s.loc_folder("pack.loc", "Spells/", "", 5).expect("folder");
        assert!(spells.folders.is_empty());
        assert_eq!((spells.here, spells.items.len()), (13, 5));
        let found = s.loc_folder("pack.loc", "", "шар", 100).expect("query");
        assert_eq!(found.folders, vec![("Spells".to_string(), 1)]);
        let found = s
            .loc_folder("pack.loc", "Spells/", "fire", 100)
            .expect("query");
        assert_eq!((found.here, found.items.len()), (1, 1));
        assert!(s.loc_folder("loose.txt", "", "", 5).is_err());
        assert!(s.loc_page("loose.txt", "", 0, 5).is_err());
        assert!(s.loc_page("missing.loc", "", 0, 5).is_err());

        let hits = s.search_text("огненный", 10).expect("search");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!((hits[0].path.as_str(), hits[0].id), ("pack.loc", Some(12)));
        let pv = preview::preview(
            "pack.loc",
            &std::fs::read(dir.path().join("pack.loc")).expect("read"),
            None,
            Options::default(),
            &Limits::default(),
        );
        assert_eq!(
            pv,
            Preview::Loc {
                count: 13,
                keys: true
            }
        );
    }

    #[test]
    fn text_search_looks_inside_plain_and_utf16_texts() {
        let dir = data_dir();
        let mut utf16 = vec![0xff, 0xfe];
        utf16.extend(
            "Огненный ШАР\nдалеко"
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );
        pak(
            &dir.path().join("Packs/B.pak"),
            &[("t/spell.txt", &utf16), ("t/other.bin", b"fireball")],
        );
        std::fs::write(dir.path().join("note.txt"), b"A Fireball hits.\nNext line").expect("write");
        let s = Session::open(dir.path()).expect("open");

        let hits = s.search_text("  fireball ", 10).expect("search");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].path, "note.txt");
        assert!(hits[0].snippet.contains("Fireball hits."));
        assert!(!hits[0].snippet.contains('\n'));

        let hits = s.search_text("шар", 10).expect("search");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(hits[0].path.ends_with("t/spell.txt"));
        assert!(hits[0].snippet.contains("ШАР"));

        assert!(s.search_text("", 10).expect("empty").is_empty());
        assert!(s.search_text("zzz-none", 10).expect("none").is_empty());
        assert_eq!(s.search_text("l", 1).expect("limit").len(), 1);
    }

    #[test]
    fn excerpt_is_short_and_marks_cuts() {
        let long = format!("{}needle{}", "a".repeat(100), "b".repeat(200));
        let x = excerpt(&long, "needle").expect("hit");
        assert!(x.starts_with('…') && x.ends_with('…') && x.contains("needle"));
        assert!(x.chars().count() < 140);
        assert_eq!(
            excerpt("short needle", "needle").as_deref(),
            Some("short needle")
        );
        assert_eq!(excerpt("abc", "x"), None);
    }

    #[test]
    fn build_info_is_read_from_rev_text() {
        let rev = b"DATE = 04.06.2010\nVersion = 1.1.02.0\nURL: svn://x/y\nRevision: 168362\n\
                    Last Changed Date: 2010-06-03 22:54:08 +0400 (\xd2\xe1)\n";
        let i = parse_build_info(rev).expect("info");
        assert_eq!(i.version, "1.1.02.0");
        assert_eq!(i.revision, "168362");
        assert_eq!(i.date, "2010-06-03");
        assert_eq!(parse_build_info(b""), None);
        assert_eq!(parse_build_info(b"nothing here\n\xff\xfe"), None);
    }

    const SERVER_TXT: &[u8] = b"Version Info File \r\nServer Version = 1.1.02.0 \r\nRevision = 168362 \r\n\
        Path: .\r\nRevision: 168362\r\nLast Changed Date: 2010-06-03 22:54:08 +0400 (\xd7\xf2, 03 \xe8\xfe\xed 2010)\r\n";

    #[test]
    fn server_version_txt_is_parsed() {
        let i = parse_build_info(SERVER_TXT).expect("info");
        assert!(i.server);
        assert_eq!(i.version, "1.1.02.0");
        assert_eq!(i.revision, "168362");
        assert_eq!(i.date, "2010-06-03");
        // A client `.rev` file is not a server's.
        let rev = parse_build_info(b"Version = 1.1.02.0\nRevision: 5\n").expect("rev");
        assert!(!rev.server);
    }

    #[test]
    fn server_version_is_found_around_the_opened_folder() {
        let dir = tempfile::tempdir().expect("tmp");
        let server = dir.path().join("Allods_Server/server");
        std::fs::create_dir_all(server.join("game")).expect("mkdir");
        std::fs::write(server.join("Version.txt"), SERVER_TXT).expect("write");
        for open in [
            "Allods_Server",             // the folder that holds `server`
            "Allods_Server/server",      // `Version.txt` right in it
            "Allods_Server/server/game", // two levels below the file
        ] {
            let s = Session::open(&dir.path().join(open)).expect("open");
            let i = s
                .build_info()
                .unwrap_or_else(|| panic!("no version for {open}"));
            assert!(i.server, "{open}");
            assert_eq!(
                (i.version.as_str(), i.revision.as_str()),
                ("1.1.02.0", "168362")
            );
        }
        // The folder that holds `Allods_Server` finds it as well (one folder below)...
        let s = Session::open(dir.path()).expect("open");
        assert!(s.build_info().is_some_and(|i| i.server));
        // ...but a server two folders below the opened one is not searched for.
        let deep = tempfile::tempdir().expect("tmp");
        std::fs::create_dir_all(deep.path().join("a/Allods_Server/server")).expect("mkdir");
        std::fs::write(
            deep.path().join("a/Allods_Server/server/Version.txt"),
            SERVER_TXT,
        )
        .expect("write");
        let s = Session::open(deep.path()).expect("open");
        assert!(s.build_info().is_none());
    }

    #[test]
    fn a_version_txt_that_is_not_a_servers_is_ignored() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("Version.txt"), b"Version = 1.2.3\n").expect("write");
        let s = Session::open(dir.path()).expect("open");
        assert!(s.server_version().is_none());
        // An empty, binary or too big file does not break the lookup.
        std::fs::write(dir.path().join("Version.txt"), [0xff, 0xfe, 0, 1]).expect("write");
        assert!(
            Session::open(dir.path())
                .expect("open")
                .server_version()
                .is_none()
        );
        std::fs::write(dir.path().join("Version.txt"), vec![b'x'; 70_000]).expect("write");
        assert!(
            Session::open(dir.path())
                .expect("open")
                .server_version()
                .is_none()
        );
    }

    #[test]
    fn a_rev_file_wins_over_a_server_version_txt() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("Version.txt"), SERVER_TXT).expect("write");
        std::fs::write(dir.path().join("7.rev"), b"Version = 9.9\nRevision: 7\n").expect("write");
        let i = Session::open(dir.path())
            .expect("open")
            .build_info()
            .expect("info");
        assert_eq!((i.version.as_str(), i.server), ("9.9", false));
    }

    #[test]
    fn game_version_is_found_in_the_root_the_parent_and_its_profiles() {
        let bytes = version_bytes(b"ver5", "1.2.3");
        // client/{data/Packs, Profiles/game.version}: opening `data` still finds it.
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir_all(dir.path().join("client/data/Packs")).expect("mkdir");
        std::fs::create_dir_all(dir.path().join("client/Profiles")).expect("mkdir");
        std::fs::write(dir.path().join("client/Profiles/game.version"), &bytes).expect("write");
        let s = Session::open(&dir.path().join("client/data")).expect("open");
        assert_eq!(s.game_version().expect("parent profiles").version, "1.2.3");
        // Opening `Packs` two levels below the client root works as well.
        let s = Session::open(&dir.path().join("client/data/Packs")).expect("open");
        assert_eq!(
            s.game_version().expect("grandparent profiles").version,
            "1.2.3"
        );
        // Directly in the opened folder.
        let flat = tempfile::tempdir().expect("tmp");
        std::fs::write(flat.path().join("Game.Version"), &bytes).expect("write");
        let s = Session::open(flat.path()).expect("open");
        assert_eq!(s.game_version().expect("root").version, "1.2.3");
    }

    #[test]
    fn complete_path_lists_folders_and_paks_by_prefix() {
        let dir = tempfile::tempdir().expect("tmp");
        for d in ["Data", "data2", "Other"] {
            std::fs::create_dir(dir.path().join(d)).expect("mkdir");
        }
        std::fs::write(dir.path().join("Data.pak"), b"x").expect("write");
        std::fs::write(dir.path().join("data.txt"), b"x").expect("write");
        let base = format!("{}/", dir.path().display());
        let got = complete_path(&format!("{base}da"));
        assert_eq!(
            got,
            vec![
                format!("{base}Data/"),
                format!("{base}Data.pak"),
                format!("{base}data2/")
            ]
        );
        assert_eq!(complete_path(&base).len(), 4);
        assert!(complete_path(&format!("{base}zzz")).is_empty());
        assert!(complete_path("no separator").is_empty());
        assert!(complete_path("").is_empty());
        assert!(complete_path("/definitely/not/a/folder/x").is_empty());
    }

    #[test]
    fn damaged_game_version_is_none() {
        assert_eq!(parse_game_version(b""), None);
        assert_eq!(parse_game_version(&[0; 11]), None);
        let mut long = version_bytes(b"AOGV", "1.2");
        long[8] = 99; // claims more text than there is
        assert_eq!(parse_game_version(&long), None);
        let mut bad = version_bytes(b"AOGV", "ab");
        bad[12] = 0xff;
        assert_eq!(parse_game_version(&bad), None);
    }

    #[test]
    fn census_counts_files_by_type_and_skips_folders() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir_all(dir.path().join("data/Mods")).expect("mkdir");
        std::fs::write(dir.path().join("data/a.(Texture).bin"), b"12").expect("write");
        std::fs::write(dir.path().join("data/a.(Texture).hi.bin"), b"123").expect("write");
        std::fs::write(dir.path().join("data/b.txt"), b"1").expect("write");
        std::fs::write(dir.path().join("data/Mods/c.txt"), b"1").expect("write");
        let s = Session::open(dir.path()).expect("open");
        let c = s.census_skipping(&["mods"]).expect("census");
        assert_eq!(c.files, 3);
        let names: Vec<&str> = c.types.iter().map(|t| t.0.as_str()).collect();
        assert_eq!(names, [".(texture).bin", ".(texture).hi.bin", ".txt"]);
        assert_eq!(s.census().expect("census").files, 4);
    }

    #[test]
    fn census_counts_files_by_kind() {
        let dir = data_dir();
        pak(
            &dir.path().join("Packs/B.pak"),
            &[
                ("m/a.(Geometry).bin", b"12345"),
                ("m/a.(Texture).bin", b"123"),
                ("s/music.fsb", b"1234"),
            ],
        );
        let s = Session::open(dir.path()).expect("open");
        let c = s.census().expect("census");
        assert_eq!((c.files, c.paks), (7, 2));
        assert_eq!(c.bytes, 2 + 2 + 1 + 5 + 5 + 3 + 4);
        let get = |k: FileKind| c.kinds.iter().find(|e| e.0 == k).map(|e| (e.1, e.2));
        assert_eq!(get(FileKind::Text), Some((3, 8)));
        assert_eq!(get(FileKind::Model), Some((1, 5)));
        assert_eq!(get(FileKind::Texture), Some((1, 3)));
        assert_eq!(get(FileKind::Audio), Some((1, 4)));
        assert_eq!(get(FileKind::Video), None);
    }

    #[test]
    fn find_kind_lists_paths_and_respects_the_limit() {
        let dir = data_dir();
        let s = Session::open(dir.path()).expect("open");
        let all = s.find_kind(FileKind::Text, 10).expect("find");
        assert_eq!(all.len(), 3);
        assert!(all.contains(&"Packs/A.pak/x/hello.txt".to_string()));
        assert_eq!(s.find_kind(FileKind::Text, 2).expect("find").len(), 2);
        assert!(s.find_kind(FileKind::Video, 10).expect("find").is_empty());
    }

    #[test]
    fn folder_and_archive_look_like_one_tree() {
        let dir = data_dir();
        let s = Session::open(dir.path()).expect("open");
        let root = s.list("").expect("root");
        assert_eq!(
            root.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
            ["Packs", "loose.txt"]
        );
        let packs = s.list("Packs").expect("packs");
        assert!(packs[0].is_pak && packs[0].is_dir);
        let inside = s.list("Packs/A.pak").expect("inside");
        assert_eq!(
            inside.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
            ["x", "top.txt"]
        );
        assert_eq!(inside[0].files, Some(2));
        let x = s.list("/Packs/A.pak/x/").expect("x");
        assert_eq!(x[0].name, "y");
        assert_eq!(x[1].kind, FileKind::Text);
    }

    #[test]
    fn files_are_read_and_previewed() {
        let dir = data_dir();
        let s = Session::open(dir.path()).expect("open");
        assert_eq!(s.read("Packs/A.pak/x/hello.txt").expect("read"), b"hi");
        assert_eq!(s.read("loose.txt").expect("read"), b"loose");
        match s
            .preview("Packs/A.pak/x/hello.txt", Options::default())
            .expect("preview")
        {
            Preview::Text { text, .. } => assert_eq!(text, "hi"),
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            s.preview("Packs/A.pak/x/y/z.bin", Options::default())
                .expect("preview"),
            Preview::Binary { len: 2, .. }
        ));
    }

    #[test]
    fn bounded_reads_support_loose_files_and_pak_entries() {
        let dir = data_dir();
        let session = Session::open(dir.path()).expect("open");

        assert_eq!(
            session.read_bounded("loose.txt", 5).expect("loose"),
            b"loose"
        );
        assert_eq!(
            session
                .read_bounded("Packs/A.pak/x/hello.txt", 2)
                .expect("pak entry"),
            b"hi"
        );
        assert!(matches!(
            session.read_bounded("loose.txt", 4),
            Err(SessionError::Failed(_))
        ));
        assert!(matches!(
            session.read_bounded("Packs/A.pak/x/hello.txt", 1),
            Err(SessionError::Failed(_))
        ));
    }

    #[test]
    fn bad_paths_are_errors_not_panics() {
        let dir = data_dir();
        let s = Session::open(dir.path()).expect("open");
        for bad in ["..", "Packs/../..", "C:/x", "a\\b", "Packs/./A.pak"] {
            assert!(
                matches!(s.list(bad), Err(SessionError::BadPath(_))),
                "{bad}"
            );
        }
        assert!(matches!(s.list("nope"), Err(SessionError::NotFound(_))));
        assert!(matches!(
            s.list("loose.txt"),
            Err(SessionError::WrongKind(_))
        ));
        assert!(matches!(s.read("Packs"), Err(SessionError::WrongKind(_))));
        assert!(matches!(
            s.read("Packs/A.pak/missing"),
            Err(SessionError::NotFound(_))
        ));
        assert!(matches!(
            s.list("Packs/A.pak/missing"),
            Err(SessionError::NotFound(_))
        ));
        assert!(s.audio_wav("loose.txt", 0).is_err());
    }

    #[test]
    fn export_helpers_fail_cleanly_on_other_files() {
        let dir = data_dir();
        let s = Session::open(dir.path()).expect("open");
        assert!(s.obj("loose.txt").is_err());
        assert!(s.glb("loose.txt").is_err());
        assert!(s.mesh("loose.txt").is_err());
        assert!(s.obj("nope").is_err());
    }

    #[test]
    fn sharp_texture_sibling_is_found_by_the_game_naming() {
        let dir = tempfile::tempdir().expect("tmp");
        pak(
            &dir.path().join("T.pak"),
            &[
                ("a.(Texture).bin", b"lo"),
                ("a.hi.(Texture).bin", b"hi"),
                ("b.bin", b"x"),
            ],
        );
        let s = Session::open(dir.path()).expect("open");
        assert_eq!(
            s.hi_sibling("T.pak/a.(Texture).bin").as_deref(),
            Some(&b"hi"[..])
        );
        assert!(s.hi_sibling("T.pak/a.hi.(Texture).bin").is_none());
        assert!(s.hi_sibling("T.pak/b.bin").is_none());
        // a damaged sharp level leaves the plain picture visible
        let level = {
            let mut blob = [0u32.to_le_bytes(), 32u32.to_le_bytes()].concat();
            blob.extend([0x55u8; 32]);
            let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            std::io::Write::write_all(&mut e, &blob).expect("zlib");
            e.finish().expect("zlib")
        };
        pak(
            &dir.path().join("D.pak"),
            &[("d.(Texture).bin", &level), ("d.(Texture).hi.bin", b"junk")],
        );
        let s = Session::open(dir.path()).expect("reopen");
        let shown = s
            .preview("D.pak/d.(Texture).bin", Options::default())
            .expect("preview");
        assert!(matches!(shown, Preview::Image { .. }));
        // 7.0: another name, in the archive beside it
        pak(&dir.path().join("C.pak"), &[("c.(Texture).bin", b"low")]);
        pak(
            &dir.path().join("C.h.pak"),
            &[("c.(Texture).hi.bin", b"sharp")],
        );
        let s = Session::open(dir.path()).expect("reopen");
        assert_eq!(
            s.hi_sibling("C.pak/c.(Texture).bin").as_deref(),
            Some(&b"sharp"[..])
        );
    }

    #[test]
    fn kinds_look_into_files() {
        let dir = data_dir();
        let s = Session::open(dir.path()).expect("open");
        let k = s.kinds(&[
            "Packs/A.pak/x/hello.txt".into(),
            "Packs/A.pak/x/y/z.bin".into(),
            "missing".into(),
        ]);
        assert_eq!(k[0].1, FileKind::Text);
        assert_eq!(k[1].1, FileKind::Other);
        assert_eq!(k[2].1, FileKind::Other);
    }

    #[test]
    fn search_looks_into_folders_and_archives() {
        let dir = data_dir();
        pak(&dir.path().join("Packs/bad.pak"), &[]);
        std::fs::write(dir.path().join("Packs/broken.pak"), b"nope").expect("write");
        let s = Session::open(dir.path()).expect("open");
        let mut hits = s.search("HELLO", 10).expect("search");
        hits.sort();
        assert_eq!(hits, ["Packs/A.pak/x/hello.txt"]);
        let mut txt = s.search(".txt", 10).expect("search");
        txt.sort();
        assert_eq!(
            txt,
            [
                "Packs/A.pak/top.txt",
                "Packs/A.pak/x/hello.txt",
                "loose.txt"
            ]
        );
        assert_eq!(s.search(".txt", 1).expect("search").len(), 1);
        assert!(s.search("  ", 5).expect("search").is_empty());
        assert!(s.search("zzz", 5).expect("search").is_empty());
    }

    #[test]
    fn search_can_be_limited_to_a_folder() {
        let dir = data_dir();
        let s = Session::open(dir.path()).expect("open");
        let mut inside = s.search_in("Packs/A.pak", ".txt", 10).expect("search");
        inside.sort();
        assert_eq!(inside, ["Packs/A.pak/top.txt", "Packs/A.pak/x/hello.txt"]);
        assert_eq!(
            s.search_in("Packs/A.pak/x", ".txt", 10).expect("search"),
            ["Packs/A.pak/x/hello.txt"]
        );
        assert_eq!(s.search_in("", ".txt", 10).expect("search").len(), 3);
        // Folders and packs are found by name as well; their hit ends with a slash.
        assert!(
            s.search("A.pak", 10)
                .expect("search")
                .contains(&"Packs/A.pak/".to_string())
        );
        assert!(s.search_in("Packs/nope", ".txt", 10).is_err());
        assert!(
            s.search_text_in("Packs/A.pak/x", "zzz", 10)
                .expect("text search")
                .is_empty()
        );
    }

    #[test]
    fn texts_and_loc_files_export_as_txt_html_and_xml() {
        let dir = data_dir();
        std::fs::write(dir.path().join("note.txt"), b"a < b & \"c\"\x01\n").expect("write");
        std::fs::write(
            dir.path().join("p.loc"),
            loc_v1(&[("Spells/Fire.Name.txt", "Fire <&> ball")]),
        )
        .expect("write");
        let s = Session::open(dir.path()).expect("open");
        let get = |p: &str, f: &str| {
            String::from_utf8(s.export_text(p, f).expect("export")).expect("utf8")
        };
        assert_eq!(get("note.txt", "txt"), "a < b & \"c\"\x01\n");
        let html = get("note.txt", "html");
        assert!(
            html.contains("<pre>a &lt; b &amp; &quot;c&quot;\n</pre>"),
            "{html}"
        );
        let xml = get("note.txt", "xml");
        assert!(
            xml.contains("<text name=\"note.txt\">a &lt; b &amp; &quot;c&quot;\n</text>"),
            "{xml}"
        );
        assert_eq!(get("p.loc", "txt"), "Spells/Fire.Name.txt\tFire <&> ball\n");
        let xml = get("p.loc", "xml");
        assert!(
            xml.contains("key=\"Spells/Fire.Name.txt\">Fire &lt;&amp;&gt; ball</item>"),
            "{xml}"
        );
        assert_eq!(
            get("p.loc", "csv"),
            "\u{feff}id,key,text\r\n0,\"Spells/Fire.Name.txt\",\"Fire <&> ball\"\r\n"
        );
        assert!(s.export_text("note.txt", "csv").is_err(), "CSV is for .loc");
        assert!(s.export_text("note.txt", "pdf").is_err());
        assert!(s.export_text("missing.txt", "txt").is_err());
        std::fs::write(dir.path().join("bad.loc"), b"junk").expect("write");
        let s = Session::open(dir.path()).expect("open");
        assert!(s.export_text("bad.loc", "txt").is_err());
    }

    #[test]
    fn zip_files_are_browsed_like_paks() {
        let dir = tempfile::tempdir().expect("tmp");
        pak(
            &dir.path().join("Mod.ZIP"),
            &[("docs/readme.txt", b"hello")],
        );
        let s = Session::open(dir.path()).expect("open");
        let root = s.list("").expect("root");
        assert!(root.iter().any(|i| i.name == "Mod.ZIP" && i.is_pak));
        let inner = s.list("Mod.ZIP/docs").expect("inside");
        assert_eq!(inner[0].name, "readme.txt");
        assert_eq!(s.read("Mod.ZIP/docs/readme.txt").expect("read"), b"hello");
        assert_eq!(
            complete_path(&format!("{}/Mo", dir.path().display())).len(),
            1
        );
        // A single zip can be opened directly, a plain text file cannot.
        assert!(Session::open(&dir.path().join("Mod.ZIP")).is_ok());
        std::fs::write(dir.path().join("a.txt"), b"x").expect("write");
        assert!(Session::open(&dir.path().join("a.txt")).is_err());
    }

    #[test]
    fn single_pak_and_damaged_pak() {
        let dir = data_dir();
        let one = Session::open(&dir.path().join("Packs/A.pak")).expect("open");
        let names: Vec<_> = one
            .list("A.pak")
            .expect("list")
            .into_iter()
            .map(|i| i.name)
            .collect();
        assert_eq!(names, ["x", "top.txt"]);
        let root: Vec<_> = one
            .list("")
            .expect("root")
            .into_iter()
            .map(|i| i.name)
            .collect();
        assert_eq!(root, ["A.pak"]);
        assert!(one.read("../loose.txt").is_err());

        let bad = dir.path().join("bad.pak");
        std::fs::write(&bad, b"not a zip").expect("write");
        assert!(Session::open(&bad).is_err());
        assert!(Session::open(&dir.path().join("loose.txt")).is_err());
        assert!(Session::open(&dir.path().join("missing")).is_err());
    }

    fn tar_file(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, data) in files {
            let mut h = [0u8; 512];
            h[..name.len()].copy_from_slice(name.as_bytes());
            h[124..135].copy_from_slice(format!("{:011o}", data.len()).as_bytes());
            h[156] = b'0';
            h[257..262].copy_from_slice(b"ustar");
            let sum: u32 = h
                .iter()
                .enumerate()
                .map(|(i, &b)| {
                    if (148..156).contains(&i) {
                        32
                    } else {
                        u32::from(b)
                    }
                })
                .sum();
            h[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
            out.extend_from_slice(&h);
            out.extend_from_slice(data);
            out.resize(out.len().div_ceil(512) * 512, 0);
        }
        out.extend_from_slice(&[0u8; 1024]);
        out
    }

    #[test]
    fn textures_are_found_in_other_archives_and_in_any_letter_case() {
        let dir = tempfile::tempdir().expect("tmp");
        let root = dir.path();
        // The model lies in A.pak; the skin only in BaseLoceng.pak, spelled in mixed case.
        pak(&root.join("A.pak"), &[("Chars/Hero.(Geometry).bin", b"g")]);
        pak(
            &root.join("BaseLoceng.pak"),
            &[("Chars/HeroSkin.(Texture).bin", b"t")],
        );
        pak(
            &root.join("Zeta.pak"),
            &[
                ("Chars/HeroSkin.(Texture).bin", b"t"),
                ("Chars/Hat.(Texture).bin", b"t"),
            ],
        );
        let s = Session::open(root).expect("open");
        // Names from the database are lower case; the English base archive beats `Zeta.pak`.
        assert_eq!(
            s.texture_vpath("A.pak/", "chars/heroskin"),
            "BaseLoceng.pak/Chars/HeroSkin.(Texture).bin"
        );
        assert_eq!(
            s.texture_vpath("A.pak/", "chars/hat"),
            "Zeta.pak/Chars/Hat.(Texture).bin"
        );
        // A texture of the model's own archive comes first.
        pak(
            &root.join("A.pak"),
            &[
                ("Chars/Hero.(Geometry).bin", b"g"),
                ("Chars/HeroSkin.(Texture).bin", b"t"),
            ],
        );
        let s = Session::open(root).expect("open");
        assert_eq!(
            s.texture_vpath("A.pak/", "chars/heroskin"),
            "A.pak/Chars/HeroSkin.(Texture).bin"
        );
        // Unknown name: the old same-folder path is returned (a loose file may be there).
        assert_eq!(
            s.texture_vpath("A.pak/", "chars/none"),
            "A.pak/chars/none.(Texture).bin"
        );
    }

    #[test]
    fn texture_lookup_stays_inside_a_single_opened_archive() {
        let dir = tempfile::tempdir().expect("tmp");
        pak(&dir.path().join("A.pak"), &[("X/One.(Texture).bin", b"t")]);
        pak(&dir.path().join("B.pak"), &[("X/Two.(Texture).bin", b"t")]);
        let s = Session::open(&dir.path().join("A.pak")).expect("open");
        assert_eq!(
            s.texture_vpath("A.pak/", "x/one"),
            "A.pak/X/One.(Texture).bin"
        );
        assert_eq!(
            s.texture_vpath("A.pak/", "x/two"),
            "A.pak/x/two.(Texture).bin"
        );
    }

    #[test]
    fn game_version_is_found_in_a_client_folder_inside_the_opened_one() {
        let dir = tempfile::tempdir().expect("tmp");
        let profiles = dir.path().join("Allods Online").join("Profiles");
        std::fs::create_dir_all(&profiles).expect("mkdir");
        let mut v = vec![0u8; 4];
        v.extend(b"ver5");
        v.extend(8u32.to_le_bytes());
        v.extend(b"18.0.0.5");
        std::fs::write(profiles.join("game.version"), v).expect("write");
        let s = Session::open(dir.path()).expect("open");
        let g = s.game_version().expect("version");
        assert_eq!((g.head.as_str(), g.version.as_str()), ("ver5", "18.0.0.5"));
    }

    #[test]
    fn game_version_falls_back_to_version_pak() {
        let dir = tempfile::tempdir().expect("tmp");
        // Version.pak of a client without `game.version`: GameCenterInfo and a short pak list.
        let list: Vec<u8> = (0..719)
            .flat_map(|i| format!("p{i}.pak\t1\t10\nf{i}.bin\t0\t1\t0\t0\n\n").into_bytes())
            .collect();
        pak(
            &dir.path().join("Version.pak"),
            &[
                (
                    "Version/GameCenterInfo.bin",
                    b"################################\r\n789",
                ),
                ("Version/DataPacksInfo.bin", &list),
            ],
        );
        let s = Session::open(dir.path()).expect("open");
        let g = s.game_version().expect("version");
        assert_eq!(g.head, "Version.pak");
        assert_eq!(g.version, "Allods Online 18.0 (Version.pak)");
        let info = s.version_pak_info().expect("info");
        assert_eq!((info.packs, info.files), (Some(719), Some(719)));
        // An unknown number is reported as the numbers, not guessed.
        let other = tempfile::tempdir().expect("tmp");
        pak(
            &other.path().join("Version.pak"),
            &[("Version/GameCenterInfo.bin", b"####\r\n999")],
        );
        let g = Session::open(other.path())
            .expect("open")
            .game_version()
            .expect("version");
        assert_eq!(g.version, "Version.pak: GameCenter 999");
        // The stub of client 7.0.
        let seven = tempfile::tempdir().expect("tmp");
        pak(
            &seven.path().join("Version.pak"),
            &[("Version/cork", &adv_core::clientid::CORK)],
        );
        let g = Session::open(seven.path())
            .expect("open")
            .game_version()
            .expect("version");
        assert_eq!(g.version, "Allods Online 7.0 (Version.pak)");
        // No Version.pak and no game.version: unknown.
        let none = tempfile::tempdir().expect("tmp");
        pak(&none.path().join("A.pak"), &[("x.txt", b"hi")]);
        assert!(
            Session::open(none.path())
                .expect("open")
                .game_version()
                .is_none()
        );
    }

    #[test]
    fn textured_glb_needs_a_binding_from_the_database() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("Hero.(Geometry).bin"), b"x").expect("write");
        let s = Session::open(dir.path()).expect("open");
        assert!(matches!(
            s.glb_textured("Hero.(Geometry).bin", None, None),
            Err(SessionError::NotFound(_))
        ));
        assert!(
            s.glb_textured("Missing.(Geometry).bin", None, None)
                .is_err()
        );
    }

    #[test]
    fn clips_of_finds_the_clips_next_to_a_model() {
        let dir = tempfile::tempdir().expect("tmp");
        let m = dir.path().join("Hero");
        std::fs::create_dir_all(m.join("Animations")).expect("dirs");
        std::fs::write(m.join("Hero.(Geometry).bin"), b"x").expect("write");
        std::fs::write(m.join("Hero.Walk.(SkeletalAnimation).bin"), b"x").expect("write");
        std::fs::write(m.join("Animations/Hero.Idle.(SkeletalAnimation).bin"), b"x")
            .expect("write");
        std::fs::write(m.join("Animations/notes.txt"), b"x").expect("write");
        let s = Session::open(dir.path()).expect("open");
        let clips = s.clips_of("Hero/Hero.(Geometry).bin").expect("clips");
        assert_eq!(
            clips,
            [
                "Hero/Animations/Hero.Idle.(SkeletalAnimation).bin",
                "Hero/Hero.Walk.(SkeletalAnimation).bin"
            ]
        );
        assert!(
            s.glb_animated("Hero/Hero.(Geometry).bin", &clips[0])
                .is_err()
        );
        assert!(s.clips_of("Missing/x.bin").expect("none").is_empty());
    }

    #[test]
    fn tar_tgz_and_gz_are_browsed_like_folders() {
        use std::io::Write;
        let dir = tempfile::tempdir().expect("tmp");
        let tar = tar_file(&[("sub/a.txt", b"hello"), ("b.txt", b"world")]);
        std::fs::write(dir.path().join("m.tar"), &tar).expect("write");
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(&tar).expect("gz");
        std::fs::write(dir.path().join("m.tgz"), e.finish().expect("finish")).expect("write");
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(b"plain").expect("gz");
        std::fs::write(dir.path().join("note.txt.gz"), e.finish().expect("finish")).expect("write");
        let s = Session::open(dir.path()).expect("open");
        let root = s.list("").expect("root");
        assert!(root.iter().all(|i| i.is_pak), "{root:?}");
        for archive in ["m.tar", "m.tgz"] {
            let names: Vec<_> = s
                .list(archive)
                .expect("list")
                .into_iter()
                .map(|i| i.name)
                .collect();
            assert_eq!(names, ["sub", "b.txt"], "{archive}");
            assert_eq!(
                s.read(&format!("{archive}/sub/a.txt")).expect("read"),
                b"hello"
            );
        }
        assert_eq!(s.read("note.txt.gz/note.txt").expect("read"), b"plain");
        assert!(Session::open(&dir.path().join("m.tgz")).is_ok());
    }

    #[test]
    fn base_pak_prefers_russian_then_english_and_skips_hires() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir(dir.path().join("Packs")).expect("mkdir");
        for n in [
            "BaseLocfra.pak",
            "BaseLoceng.pak",
            "BaseLocrus.pak",
            "BaseLocrus.HiRes.pak",
        ] {
            pak(&dir.path().join("Packs").join(n), &[("Bin/pack.bin", b"x")]);
        }
        let s = Session::open(dir.path()).expect("open");
        let picked = s.base_pak().expect("found");
        assert_eq!(picked.file_name().expect("name"), "BaseLocrus.pak");
        std::fs::remove_file(dir.path().join("Packs/BaseLocrus.pak")).expect("rm");
        let s = Session::open(dir.path()).expect("open");
        assert_eq!(
            s.base_pak().expect("found").file_name().expect("name"),
            "BaseLoceng.pak"
        );
    }

    #[test]
    fn base_pak_needs_the_database_file_itself_not_just_a_bin_folder() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir(dir.path().join("Packs")).expect("mkdir");
        // A localisation pack with other files in Bin/ is not the database.
        pak(
            &dir.path().join("Packs/BaseLoceng.pak"),
            &[("Bin/other.txt", b"x")],
        );
        pak(&dir.path().join("Packs/Bin.pak"), &[("Bin/pack.bin", b"x")]);
        let s = Session::open(dir.path()).expect("open");
        assert_eq!(
            s.base_pak().expect("found").file_name().expect("name"),
            "Bin.pak"
        );
    }

    #[test]
    fn base_pak_also_finds_bin_pak_and_skips_packs_without_a_database() {
        let dir = tempfile::tempdir().expect("tmp");
        pak(
            &dir.path().join("System.Mini.pak"),
            &[("Bin/pack.bin", b"x")],
        );
        pak(&dir.path().join("System.0.pak"), &[("Other/a.txt", b"x")]);
        pak(&dir.path().join("Bin.pak"), &[("Bin/pack.bin", b"x")]);
        let s = Session::open(dir.path()).expect("open");
        // `System.Mini.pak` is skipped, `Bin.pak` wins over `System.0.pak`, which has no `Bin/`.
        assert_eq!(
            s.base_pak().expect("found").file_name().expect("name"),
            "Bin.pak"
        );
    }

    #[test]
    fn the_sharp_level_can_be_left_out() {
        let level = |id: u32, size: usize| {
            let mut blob = [id.to_le_bytes(), u32::try_from(size).unwrap().to_le_bytes()].concat();
            blob.extend(vec![0x55u8; size]);
            let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            std::io::Write::write_all(&mut e, &blob).expect("zlib");
            e.finish().expect("zlib")
        };
        let dir = tempfile::tempdir().expect("tmp");
        pak(
            &dir.path().join("H.pak"),
            &[
                ("t.(Texture).bin", &level(1, 8)),
                ("t.(Texture).hi.bin", &level(0, 32)),
            ],
        );
        let s = Session::open(dir.path()).expect("open");
        let size = |hi| match s
            .preview_with("H.pak/t.(Texture).bin", Options::default(), hi)
            .expect("preview")
        {
            Preview::Image { width, .. } => width,
            other => panic!("not an image: {other:?}"),
        };
        assert_eq!((size(false), size(true)), (4, 8));
    }

    #[test]
    fn a_mini_pak_is_indexed_only_when_it_stands_alone() {
        let dir = tempfile::tempdir().expect("tmp");
        pak(&dir.path().join("Alone.Mini.pak"), &[("a.txt", b"x")]);
        pak(&dir.path().join("Twin.pak"), &[("b.txt", b"x")]);
        pak(&dir.path().join("Twin.Mini.pak"), &[("b.txt", b"x")]);
        pak(&dir.path().join("Big.HiRes.pak"), &[("c.txt", b"x")]);
        let mut found = Vec::new();
        collect_all_paks(dir.path(), 0, &mut found);
        let mut names: Vec<_> = found
            .iter()
            .map(|p| p.file_name().expect("name").to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["Alone.Mini.pak", "Twin.pak"]);
    }

    #[test]
    fn texture_without_database_still_previews() {
        let dir = tempfile::tempdir().expect("tmp");
        let mut tex = 0i32.to_le_bytes().to_vec();
        tex.extend(128i32.to_le_bytes());
        tex.extend([0u8; 128]);
        pak(&dir.path().join("T.pak"), &[("a.(Texture).bin", &tex)]);
        let s = Session::open(dir.path()).expect("open");
        assert_eq!(s.texture_db_size("T.pak/a.(Texture).bin"), None);
        assert!(matches!(
            s.preview("T.pak/a.(Texture).bin", Options::default()),
            Ok(Preview::Image { .. })
        ));
    }

    #[test]
    fn damaged_database_is_ignored() {
        let dir = tempfile::tempdir().expect("tmp");
        pak(
            &dir.path().join("BaseLocrus.pak"),
            &[("Bin/pack.bin", b"not a database")],
        );
        pak(
            &dir.path().join("M.pak"),
            &[("Maps/X/a.(Texture).bin", &[0u8; 8])],
        );
        let s = Session::open(dir.path()).expect("open");
        assert_eq!(s.texture_db_size("M.pak/Maps/X/a.(Texture).bin"), None);
    }
}

#[cfg(test)]
mod bind_coverage_tests {
    use super::*;
    use adv_core::binding::ElementBinding;

    fn element(diffuse: Option<&str>) -> ElementBinding {
        ElementBinding {
            name: "body_0".into(),
            material: String::new(),
            index_begin: 0,
            index_end: 3,
            vertex_begin: 0,
            vertex_end: 4,
            diffuse: diffuse.map(str::to_owned),
            params: None,
        }
    }

    #[test]
    fn coverage_counts_resolved_and_missing() {
        let mut map = ModelBindings::new();
        map.insert(
            "a/hero.(geometry).xdb".into(),
            vec![
                element(Some("a/hero_body.(texture).xdb")),
                element(Some("a/missing.(texture).xdb")),
                element(None),
            ],
        );
        map.insert("b/empty.(geometry).xdb".into(), vec![]);
        let probe = |name: &str| name.contains("hero_body");
        let c = coverage_from(&map, &probe);
        assert_eq!(c.geometries, 1);
        assert_eq!(c.elements, 3);
        assert_eq!(c.elements_no_diffuse, 1);
        assert_eq!(c.textures_resolved, 1);
        assert_eq!(c.textures_missing, 1);
        assert_eq!(
            c.missing_samples,
            vec!["a/missing.(texture).xdb".to_owned()]
        );
    }
}
