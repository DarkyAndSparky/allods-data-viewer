//! Long operations shared by `adv` and the Tools tab of the app (the Duplicati pattern: one
//! engine, progress and cancellation belong to the engine, not to the front ends).

use adv_core::extract::{ExtractOptions, Outcome, extract_entry};
use adv_core::{Entry, Layer, Limits, PakArchive};
use serde_json::json;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A cancellation flag the front end owns; the engine checks it between entries. Cloneable,
/// so the front end keeps one `Arc` and hands a handle to every run. A paused flag makes the
/// progress callback block until the front end resumes (the Duplicati pause pattern): the
/// engine thread sleeps between entries instead of stopping.
#[derive(Debug, Default, Clone)]
pub struct Cancel(Arc<Flags>);

#[derive(Debug, Default)]
struct Flags {
    cancelled: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
}

impl Cancel {
    /// A fresh, not-cancelled flag.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A handle over the cancel and pause flags the front end already holds.
    #[must_use]
    pub fn from_flags(cancel: Arc<AtomicBool>, paused: Arc<AtomicBool>) -> Self {
        Self(Arc::new(Flags {
            cancelled: cancel,
            paused,
        }))
    }

    /// A handle over the cancel flag alone (no pause).
    #[must_use]
    pub fn from_flag(cancel: Arc<AtomicBool>) -> Self {
        Self::from_flags(cancel, Arc::new(AtomicBool::new(false)))
    }

    /// Asks the engine to stop at the next entry boundary.
    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::SeqCst);
        // un-pause so the engine can observe the cancellation and exit
        self.0.paused.store(false, Ordering::SeqCst);
    }

    /// True when [`Cancel::cancel`] was called.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst)
    }

    /// Pauses the engine at the next entry boundary.
    pub fn pause(&self) {
        self.0.paused.store(true, Ordering::SeqCst);
    }

    /// Resumes a paused engine.
    pub fn resume(&self) {
        self.0.paused.store(false, Ordering::SeqCst);
    }

    /// True when the engine is paused.
    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.0.paused.load(Ordering::SeqCst)
    }

    /// Blocks while paused (called by the engine between entries); returns immediately when
    /// cancelled or resumed. Light polling (50 ms) instead of a condvar: the pause is a UI
    /// convenience, not a synchronization point.
    pub fn wait_while_paused(&self) {
        while self.0.paused.load(Ordering::SeqCst) && !self.0.cancelled.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

/// Progress callback: entries done, entries total, the entry being processed.
pub type Progress<'a> = &'a mut dyn FnMut(u32, u32, &str);

/// True when the path is a `.pak` or a `.zip` by extension.
fn is_archive(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pak") || e.eq_ignore_ascii_case("zip"))
}

/// Every `.pak` file under `path` (a file is returned as itself).
/// # Errors
/// A read error of a directory listing.
pub fn collect_paks(path: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if path.is_dir() {
        let mut names = Vec::new();
        for entry in std::fs::read_dir(path)? {
            // A directory entry that cannot be read must fail the scan. Silently dropping it
            // would make Verify CRC report success for an incomplete set of archives.
            names.push(entry?.path());
        }
        names.sort();
        for p in names {
            if p.is_symlink() {
                continue;
            }
            if p.is_dir() {
                collect_paks(&p, out)?;
            } else if is_archive(&p) {
                out.push(p);
            }
        }
    } else if is_archive(path) {
        out.push(path.to_path_buf());
    }
    Ok(())
}

/// The result of [`extract_all_archive`].
#[derive(Debug, Default)]
pub struct ExtractAllReport {
    /// Directory records of the archive.
    pub entries: usize,
    /// Records that got no file on disk.
    pub not_written: usize,
    /// True when the run stopped on the cancellation flag.
    pub cancelled: bool,
    /// `name collision, not written: <path>` lines, as `adv extract-all` prints them.
    pub collisions: Vec<String>,
    /// `failed <entry>: <error>` lines.
    pub failed: Vec<String>,
    /// `skipped <name>: <reason>` lines of entries the archive layer refused.
    pub skipped: Vec<String>,
}

/// Unpacks a whole `.pak` into `output` with the manifest for a later `pack`
/// (roadmap R-1). The folder must not exist. The engine reports progress per
/// entry and stops between entries when `cancel` says so.
///
/// # Errors
/// A missing archive, a directory that exists, or an unreadable directory.
pub fn extract_all_archive(
    path: &Path,
    output: &Path,
    progress: Progress<'_>,
    cancel: &Cancel,
) -> Result<ExtractAllReport, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let mut file = File::open(path).map_err(|e| fail(&e))?;
    let directory = adv_core::zipdir::read(&mut file, &Limits::default()).map_err(|e| fail(&e))?;
    // The extract-all manifest currently maps files by path. Duplicate ZIP names would alias
    // two distinct records to one extracted file and silently corrupt a later pack operation.
    let mut names = std::collections::HashSet::new();
    for record in &directory.records {
        if !record.name.ends_with(b"/") && !names.insert(record.name.clone()) {
            return Err(fail(&format!(
                "archive contains duplicate entry name {:?}; extract-all refuses to risk data loss",
                String::from_utf8_lossy(&record.name)
            )));
        }
    }
    let mut pak =
        PakArchive::open(BufReader::new(file), Limits::default()).map_err(|e| fail(&e))?;
    std::fs::create_dir(output).map_err(|e| format!("{}: {e}", output.display()))?;
    let files = output.join("files");
    std::fs::create_dir(&files).map_err(|e| format!("{}: {e}", files.display()))?;
    let options = ExtractOptions {
        layer: Layer::Raw,
        overwrite: false,
        flat: false,
    };
    let list: Vec<Entry> = pak.entries().to_vec();
    let total = list.len() as u32;
    let mut report = ExtractAllReport {
        entries: directory.records.len(),
        ..Default::default()
    };
    let mut written: HashMap<String, String> = HashMap::new();
    for (i, e) in list.iter().enumerate() {
        cancel.wait_while_paused();
        if cancel.is_cancelled() {
            report.cancelled = true;
            report.not_written = directory
                .records
                .iter()
                .filter(|record| {
                    let name = String::from_utf8_lossy(&record.name);
                    !name.ends_with('/') && !written.contains_key(name.as_ref())
                })
                .count();
            drop(pak);
            // Do not leave a partial extraction that could be mistaken for a complete one.
            let _ = std::fs::remove_dir_all(output);
            return Ok(report);
        }
        progress(i as u32, total, e.path.as_str());
        match extract_entry(&mut pak, e, &files, options) {
            Ok(Outcome::Written { path: target, .. }) => {
                let relative = target.strip_prefix(&files).unwrap_or(&target);
                let relative = relative.to_string_lossy().replace('\\', "/");
                written.insert(e.path.as_str().to_owned(), relative);
            }
            Ok(Outcome::Exists(p)) => report
                .collisions
                .push(format!("name collision, not written: {}", p.display())),
            Err(err) => report.failed.push(format!("failed {}: {err}", e.path)),
        }
    }
    cancel.wait_while_paused();
    if cancel.is_cancelled() {
        report.cancelled = true;
        report.not_written = directory
            .records
            .iter()
            .filter(|record| {
                let name = String::from_utf8_lossy(&record.name);
                !name.ends_with('/') && !written.contains_key(name.as_ref())
            })
            .count();
        drop(pak);
        let _ = std::fs::remove_dir_all(output);
        return Ok(report);
    }
    for s in pak.skipped() {
        report
            .skipped
            .push(format!("skipped {:?}: {}", s.name, s.reason));
    }
    let missing = directory.records.iter().filter(|r| {
        let name = String::from_utf8_lossy(&r.name);
        !name.ends_with('/') && !written.contains_key(name.as_ref())
    });
    report.not_written = missing.count();
    let entries: Vec<_> = directory
        .records
        .iter()
        .map(|r| {
            let name = String::from_utf8_lossy(&r.name);
            let target = written.get(name.as_ref());
            json!({
                "name": name, "nameHex": hex(&r.name), "file": target,
                "versionMadeBy": r.version_made_by, "versionNeeded": r.version_needed,
                "flags": r.flags, "method": r.method, "time": r.time, "date": r.date,
                "crc32": r.crc32, "compressedSize": r.compressed_size, "size": r.size,
                "internalAttributes": r.internal_attributes,
                "externalAttributes": r.external_attributes,
                "localOffset": r.local_offset, "extraHex": hex(&r.extra),
                "commentHex": hex(&r.comment), "localExtraHex": hex(&r.local_extra),
            })
        })
        .collect();
    let manifest = json!({
        "format": 1, "commentHex": hex(&directory.comment), "entries": entries,
    });
    let target = output.join("manifest.json");
    std::fs::write(&target, manifest.to_string())
        .map_err(|e| format!("{}: {e}", target.display()))?;
    progress(total, total, "manifest");
    Ok(report)
}

/// The result of [`verify_crc`]: per-archive problem lines the front ends print as they are.
#[derive(Debug, Default)]
pub struct VerifyReport {
    /// Entries whose CRC matched.
    pub ok: u64,
    /// Broken entries and unreadable archives.
    pub bad: u64,
    /// True when the run stopped on the cancellation flag.
    pub cancelled: bool,
    /// `file!entry: error` lines, one per broken entry.
    pub problems: Vec<String>,
}

/// Checks the CRC of every entry of every `.pak` under `path` (roadmap W-4, the engine of
/// `adv verify`). Progress is per archive; the engine stops between archives on cancel.
pub fn verify_crc(
    path: &Path,
    progress: Progress<'_>,
    cancel: &Cancel,
) -> Result<VerifyReport, String> {
    let mut files = Vec::new();
    collect_paks(path, &mut files).map_err(|e| format!("{}: {e}", path.display()))?;
    let total = files.len() as u32;
    let mut report = VerifyReport::default();
    for (i, f) in files.iter().enumerate() {
        cancel.wait_while_paused();
        if cancel.is_cancelled() {
            report.cancelled = true;
            return Ok(report);
        }
        progress(i as u32, total, &f.display().to_string());
        let Ok(file) = File::open(f) else {
            report.bad += 1;
            report
                .problems
                .push(format!("{} cannot be opened", f.display()));
            continue;
        };
        let mut pak = match PakArchive::open(BufReader::new(file), Limits::default()) {
            Ok(p) => p,
            Err(e) => {
                report.bad += 1;
                report.problems.push(format!("{}: {e}", f.display()));
                continue;
            }
        };
        let list: Vec<Entry> = pak.entries().to_vec();
        for e in &list {
            cancel.wait_while_paused();
            if cancel.is_cancelled() {
                report.cancelled = true;
                return Ok(report);
            }
            match pak.read(e, Layer::Raw) {
                Ok(_) => report.ok += 1,
                Err(err) => {
                    report.bad += 1;
                    report
                        .problems
                        .push(format!("{}!{}: {err}", f.display(), e.path));
                }
            }
        }
        for skipped in pak.skipped() {
            report.bad += 1;
            report.problems.push(format!(
                "{}!{}: skipped ({})",
                f.display(),
                skipped.name,
                skipped.reason
            ));
        }
    }
    progress(total, total, "done");
    Ok(report)
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02X}")).collect()
}

/// The result of [`pack_from_manifest`].
#[derive(Debug, Default)]
pub struct PackReport {
    /// Directory entries of the archive.
    pub entries: usize,
    /// Entries whose extracted content replaced the original.
    pub changed: usize,
    /// True when the run stopped on the cancellation flag.
    pub cancelled: bool,
}

/// Writes a new `.pak` from an `extract-all` folder and the original archive
/// (roadmap R-2, the engine of `adv pack`). Unchanged entries are copied from the source
/// byte for byte; the output file must not exist.
///
/// # Errors
/// The source, manifest or a replaced file cannot be read, the folder is inside a client
/// `data/Packs` without `i_know`, or the archive is not the one of this manifest.
pub fn pack_from_manifest(
    source: &Path,
    folder: &Path,
    output: &Path,
    i_know: bool,
    progress: Progress<'_>,
    cancel: &Cancel,
) -> Result<PackReport, String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{}: {e}", p.display());
    let full = std::path::absolute(output).map_err(|e| at(output, &e))?;
    // Resolve the nearest existing ancestor so a symlinked output directory cannot bypass
    // the client-data safety check. Preserve non-existing suffix components after resolution.
    let mut ancestor = full.as_path();
    let mut suffix = Vec::new();
    while !ancestor.exists() {
        let component = ancestor
            .file_name()
            .ok_or_else(|| at(output, &"cannot resolve output path"))?;
        suffix.push(component.to_os_string());
        ancestor = ancestor
            .parent()
            .ok_or_else(|| at(output, &"cannot resolve output path"))?;
    }
    let mut resolved = std::fs::canonicalize(ancestor).map_err(|e| at(output, &e))?;
    for component in suffix.iter().rev() {
        resolved.push(component);
    }
    let lower = resolved
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    if lower.contains("/data/packs/") && !i_know {
        return Err(at(
            output,
            &"inside a client folder; add --i-know to allow it",
        ));
    }
    let manifest_path = folder.join("manifest.json");
    let text = std::fs::read_to_string(&manifest_path).map_err(|e| at(&manifest_path, &e))?;
    let manifest: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| at(&manifest_path, &e))?;
    let entries = manifest["entries"]
        .as_array()
        .ok_or_else(|| at(&manifest_path, &"no entries"))?;
    let mut original = File::open(source).map_err(|e| at(source, &e))?;
    let directory =
        adv_core::zipdir::read(&mut original, &Limits::default()).map_err(|e| at(source, &e))?;
    if directory.records.len() != entries.len() {
        return Err(at(source, &"not the archive of this manifest"));
    }
    let mut unique_names = std::collections::HashSet::new();
    for record in &directory.records {
        if !record.name.ends_with(b"/") && !unique_names.insert(record.name.clone()) {
            return Err(at(
                source,
                &"archive contains duplicate entry names; refusing an ambiguous pack operation",
            ));
        }
    }
    let total = directory.records.len() as u32;
    let mut replaced = HashMap::new();
    for (i, (record, entry)) in directory.records.iter().zip(entries).enumerate() {
        cancel.wait_while_paused();
        if cancel.is_cancelled() {
            return Ok(PackReport {
                cancelled: true,
                ..Default::default()
            });
        }
        progress(i as u32, total, &String::from_utf8_lossy(&record.name));
        if entry["nameHex"].as_str() != Some(hex(&record.name).as_str())
            || entry["crc32"].as_u64() != Some(u64::from(record.crc32))
        {
            return Err(at(source, &"not the archive of this manifest"));
        }
        let Some(name) = entry["file"].as_str() else {
            continue;
        };
        let checked = adv_core::vpath::VPath::parse(name, Limits::default().max_path_len)
            .map_err(|e| at(&manifest_path, &e))?;
        let path = folder.join("files").join(checked.as_str());
        let data = std::fs::read(&path).map_err(|e| at(&path, &e))?;
        if !adv_core::pack::unchanged(record, &data) {
            replaced.insert(i, data);
        }
    }
    let changed = replaced.len();
    cancel.wait_while_paused();
    if cancel.is_cancelled() {
        return Ok(PackReport {
            entries: entries.len(),
            changed,
            cancelled: true,
        });
    }
    static TEMP_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let file_name = output.file_name().unwrap_or_default().to_string_lossy();
    let (temp_path, target) = (0..32)
        .find_map(|_| {
            let seq = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let candidate = parent.join(format!(
                ".{file_name}.adv-part-{}-{seq}",
                std::process::id()
            ));
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&candidate)
            {
                Ok(file) => Some(Ok((candidate, file))),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(e) => Some(Err(e)),
            }
        })
        .ok_or_else(|| at(output, &"could not allocate a unique temporary output"))?
        .map_err(|e| at(output, &e))?;
    let mut writer = std::io::BufWriter::new(target);
    let result = adv_core::pack::pack_with_cancel(&mut original, &replaced, &mut writer, || {
        cancel.wait_while_paused();
        cancel.is_cancelled()
    })
    .and_then(|()| std::io::Write::flush(&mut writer).map_err(Into::into));
    if let Err(e) = result {
        drop(writer);
        let _ = std::fs::remove_file(&temp_path);
        if cancel.is_cancelled() {
            return Ok(PackReport {
                entries: entries.len(),
                changed,
                cancelled: true,
            });
        }
        return Err(at(output, &e));
    }
    let sync_result = writer.get_ref().sync_all();
    drop(writer);
    if let Err(e) = sync_result {
        let _ = std::fs::remove_file(&temp_path);
        return Err(at(&temp_path, &e));
    }
    if cancel.is_cancelled() {
        let _ = std::fs::remove_file(&temp_path);
        return Ok(PackReport {
            entries: entries.len(),
            changed,
            cancelled: true,
        });
    }
    // hard_link is an atomic create-new publication: it never replaces an existing output.
    if let Err(e) = std::fs::hard_link(&temp_path, output) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(at(output, &e));
    }
    let _ = std::fs::remove_file(&temp_path);
    progress(total, total, "pack");
    Ok(PackReport {
        entries: entries.len(),
        changed,
        cancelled: false,
    })
}

/// The result of [`verify_roundtrip`]: the report lines in the order `adv verify-roundtrip`
/// prints them, the exit code (0 identical, 2 differs or incomplete), and the work folder
/// when it was kept for inspection.
#[derive(Debug, Default)]
pub struct RoundtripReport {
    /// The report lines in the order `adv verify-roundtrip` prints them.
    pub lines: Vec<String>,
    /// 0 when the cycle is identical, 2 when it differs or is incomplete.
    pub code: u8,
    /// True when the run stopped on the cancellation flag.
    pub cancelled: bool,
    /// Set when the work files were kept (`--keep` or a non-zero result).
    pub kept: Option<PathBuf>,
}

/// The engine of `adv verify-roundtrip` (roadmap R-3): extract the copy, pack it, compare
/// byte for byte, and explain the first differing byte. The archive itself is never modified.
///
/// # Errors
/// The archive cannot be read, or the work folder cannot be created.
pub fn verify_roundtrip(
    path: &Path,
    keep: Option<&Path>,
    progress: Progress<'_>,
    cancel: &Cancel,
) -> Result<RoundtripReport, String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive.pak")
        .to_owned();
    let stamp = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    };
    let work = match keep {
        Some(dir) => {
            let dir = dir.join(format!("{name}.rt-{}-{}", std::process::id(), stamp()));
            std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            dir
        }
        // the same stamping as --keep: a crashed run must not block the next one
        None => std::env::temp_dir().join(format!(
            "adv-roundtrip-{name}-{}-{}",
            std::process::id(),
            stamp()
        )),
    };
    let copy = work.join(&name);
    let folder = work.join("out");
    let packed = work.join("repacked.pak");
    let mut report = RoundtripReport::default();
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    std::fs::copy(path, &copy).map_err(|e| format!("{}: {e}", copy.display()))?;
    // a hard error also keeps the work files; the report below says where they are
    let outcome = (|| -> Result<u8, String> {
        let mut step = |done: u32, total: u32, note: &str| {
            progress(done, total, note);
        };
        let extracted = extract_all_archive(&copy, &folder, &mut step, cancel)?;
        if extracted.cancelled {
            report.cancelled = true;
            return Ok(2);
        }
        for line in extracted
            .collisions
            .iter()
            .chain(&extracted.failed)
            .chain(&extracted.skipped)
        {
            report.lines.push(line.clone());
        }
        report.lines.push(format!(
            "Entries: {}, not written: {}",
            extracted.entries, extracted.not_written
        ));
        let packed_report = pack_from_manifest(&copy, &folder, &packed, true, &mut step, cancel)?;
        if packed_report.cancelled {
            report.cancelled = true;
            return Ok(2);
        }
        report.lines.push(format!(
            "Entries: {}, changed: {}",
            packed_report.entries, packed_report.changed
        ));
        match (extracted.not_written == 0, packed_report.changed) {
            (true, _) => match compare_files(&copy, &packed) {
                Ok(None) => {
                    let entries = File::open(&copy)
                        .ok()
                        .and_then(|mut f| adv_core::zipdir::read(&mut f, &Limits::default()).ok())
                        .map_or(0, |d| d.records.len());
                    report.lines.push(format!(
                        "Round trip OK: {entries} entries, output identical"
                    ));
                    Ok(0)
                }
                Ok(Some(offset)) => {
                    report.lines.push(format!(
                        "Round trip DIFFERS: first difference at byte {offset}"
                    ));
                    for line in difference_report(&folder.join("manifest.json"), &copy, offset) {
                        report.lines.push(format!("  {line}"));
                    }
                    Ok(2)
                }
                Err(e) => Err(e),
            },
            // extract-all or pack already reported what went wrong; do not hide it behind "identical"
            (false, _) => {
                report.lines.push(
                    "Round trip INCOMPLETE: extract-all or pack reported problems; \
                     the byte comparison was skipped"
                        .to_owned(),
                );
                Ok(2)
            }
        }
    })();
    match outcome {
        Ok(0) if keep.is_none() => {
            let _ = std::fs::remove_dir_all(&work);
        }
        code => {
            report.code = code.unwrap_or(2);
            report.kept = Some(work.clone());
            report
                .lines
                .push(format!("Work files kept: {}", work.display()));
        }
    }
    Ok(report)
}

/// Where a byte offset sits in an archive: inside one entry span (with the entry name), or
/// in the central directory or end record that `pack` writes anew.
fn locate_difference(source: &Path, offset: u64) -> (&'static str, Option<String>) {
    use std::io::{Read, Seek, SeekFrom};
    let unavailable = "archive; details unavailable";
    let Ok(mut file) = File::open(source) else {
        return (unavailable, None);
    };
    let Ok(directory) = adv_core::zipdir::read(&mut file, &Limits::default()) else {
        return (unavailable, None);
    };
    let len = std::fs::metadata(source).map_or(0, |m| m.len());
    let end_len = 22 + directory.comment.len() as u64;
    let end_at = len.saturating_sub(end_len);
    if file.seek(SeekFrom::Start(end_at + 16)).is_ok() {
        let mut word = [0u8; 4];
        if file.read_exact(&mut word).is_ok() {
            let directory_at = u64::from(u32::from_le_bytes(word));
            if offset >= directory_at {
                return ("central directory or end record, not in any entry", None);
            }
            let mut order: Vec<usize> = (0..directory.records.len()).collect();
            order.sort_by_key(|&i| directory.records[i].local_offset);
            for (n, &i) in order.iter().enumerate() {
                let start = u64::from(directory.records[i].local_offset);
                let next = order.get(n + 1).map_or(directory_at, |&j| {
                    u64::from(directory.records[j].local_offset)
                });
                if offset >= start && offset < next {
                    let name = String::from_utf8_lossy(&directory.records[i].name);
                    return ("entry span", Some(name.into_owned()));
                }
            }
        }
    }
    ("entry data area", None)
}

/// Explanation lines for a byte difference found by [`verify_roundtrip`]: which area holds
/// the first differing byte, and whether `pack` had to rewrite any entry. When no entry
/// differs, the difference is structural: a field that `pack` rebuilds, not entry content.
fn difference_report(manifest: &Path, source: &Path, offset: u64) -> Vec<String> {
    let (region, entry) = locate_difference(source, offset);
    let mut lines = vec![match entry {
        Some(name) => format!("first difference is inside entry: {name} ({region})"),
        None => format!("first difference is in the {region}"),
    }];
    let unavailable = |lines: &mut Vec<String>| {
        lines.push(
            "manifest.json is unreadable; whether pack rewrote an entry cannot be listed"
                .to_owned(),
        );
    };
    let Ok(text) = std::fs::read_to_string(manifest) else {
        unavailable(&mut lines);
        return lines;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        unavailable(&mut lines);
        return lines;
    };
    let Some(entries) = value["entries"].as_array() else {
        unavailable(&mut lines);
        return lines;
    };
    let Ok(mut original) = File::open(source) else {
        return lines;
    };
    let Ok(directory) = adv_core::zipdir::read(&mut original, &Limits::default()) else {
        return lines;
    };
    let mut rewritten = 0usize;
    for (i, entry) in entries.iter().enumerate() {
        let Some(record) = directory.records.get(i) else {
            continue;
        };
        let Some(name) = entry["file"].as_str() else {
            continue;
        };
        let data = std::fs::read(
            manifest
                .parent()
                .unwrap_or(Path::new("."))
                .join("files")
                .join(name),
        );
        if let Ok(d) = data
            && !adv_core::pack::unchanged(record, &d)
        {
            lines.push(format!("rewritten entry: {name}"));
            rewritten += 1;
        }
    }
    if rewritten == 0 {
        lines.push(
            "no entry content differs; the difference is in fields pack writes anew".to_owned(),
        );
    }
    lines
}

/// Byte-for-byte comparison that reports the first differing offset, or `None` when the
/// files are equal. Files of different length are compared over the common prefix first,
/// so a real difference is never hidden behind the length difference.
fn compare_files(a: &Path, b: &Path) -> Result<Option<u64>, String> {
    use std::io::Seek;
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{}: {e}", p.display());
    let mut fa = File::open(a).map_err(|e| at(a, &e))?;
    let mut fb = File::open(b).map_err(|e| at(b, &e))?;
    let mut ba = [0u8; 64 * 1024];
    let mut bb = [0u8; 64 * 1024];
    fa.rewind().map_err(|e| at(a, &e))?;
    fb.rewind().map_err(|e| at(b, &e))?;
    let mut offset = 0u64;
    loop {
        let na = read_fill(&mut fa, &mut ba).map_err(|e| at(a, &e))?;
        let nb = read_fill(&mut fb, &mut bb).map_err(|e| at(b, &e))?;
        let common = na.min(nb);
        if let Some(i) = ba[..common]
            .iter()
            .zip(bb[..common].iter())
            .position(|(x, y)| x != y)
        {
            return Ok(Some(offset + i as u64));
        }
        if na != nb {
            return Ok(Some(offset + common as u64));
        }
        if na == 0 {
            return Ok(None);
        }
        offset += common as u64;
    }
}

/// Reads up to `buf.len()` bytes; a short read only counts as the end when it is zero.
fn read_fill(f: &mut File, buf: &mut [u8]) -> std::io::Result<usize> {
    use std::io::Read;
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

/// A texture `.bin` (and `.hi.bin`) with the levels of the original `like`, filled from a `.png`
/// or `.dds` of the same size (the engine of `adv tex import`). Returns one line per file written.
///
/// # Errors
///
/// Refuses, without writing, a picture or format that does not fit the original, and existing
/// output files unless `overwrite`.
pub fn texture_import(
    image: &Path,
    like: &Path,
    dxt: Option<u8>,
    output: &Path,
    overwrite: bool,
) -> Result<Vec<String>, String> {
    use adv_core::texencode;
    use adv_core::texture::{Dxt, Level, level_dims, read_levels};
    let limits = Limits::default();
    let stem = |p: &Path| -> Result<String, String> {
        let name = p.to_string_lossy().into_owned();
        match name.strip_suffix(".bin") {
            Some(s) if !s.ends_with(".hi") => Ok(s.to_owned()),
            _ => Err(format!("{name}: give the main .bin file (not the .hi.bin)")),
        }
    };
    let like_hi = PathBuf::from(format!("{}.hi.bin", stem(like)?));
    let out_hi = PathBuf::from(format!("{}.hi.bin", stem(output)?));
    let read = |p: &Path| -> Result<Vec<Level>, String> {
        let f = File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
        read_levels(BufReader::new(f), &limits).map_err(|e| format!("{}: {e}", p.display()))
    };
    let mut files = vec![(output.to_owned(), read(like)?)];
    if like_hi.is_file() {
        files.push((out_hi, read(&like_hi)?));
    }
    for (path, _) in &files {
        if !overwrite && path.symlink_metadata().is_ok() {
            return Err(format!(
                "{} already exists; pass --overwrite to replace it",
                path.display()
            ));
        }
    }

    let size = std::fs::metadata(image)
        .map_err(|e| format!("{}: {e}", image.display()))?
        .len();
    if size > limits.max_inflated_size {
        return Err(format!("{}: the picture is too large", image.display()));
    }
    let bytes = std::fs::read(image).map_err(|e| format!("{}: {e}", image.display()))?;
    let is_dds = bytes.starts_with(b"DDS ");
    let dds = if is_dds {
        Some(texencode::read_dds(&bytes).map_err(|e| e.to_string())?)
    } else {
        None
    };
    let xdb = PathBuf::from(format!("{}.xdb", stem(like)?));
    let desc = std::fs::read_to_string(xdb)
        .ok()
        .and_then(|t| adv_core::xdb::TextureDesc::parse(&t).ok());
    let format = match (dxt, &desc, &dds) {
        (Some(1), _, _) => Dxt::Dxt1,
        (Some(3), _, _) => Dxt::Dxt3,
        (Some(5), _, _) => Dxt::Dxt5,
        (Some(_), _, _) => return Err("--dxt must be 1, 3 or 5".into()),
        (None, Some(d), _) => d.format,
        (None, None, Some(d)) => d.format,
        (None, None, None) => {
            return Err("there is no .xdb next to the original: give --dxt 1, 3 or 5".into());
        }
    };
    let mut picture = match &dds {
        Some(_) => None,
        None => Some(texencode::read_png(&bytes).map_err(|e| e.to_string())?),
    };
    let (w, h) = match (&dds, &picture) {
        (Some(d), _) => (d.width, d.height),
        (None, Some(p)) => (p.width, p.height),
        (None, None) => return Err("no picture".into()),
    };
    if let Some(d) = &desc
        && (d.width, d.height) != (w, h)
    {
        return Err(format!(
            "the original is {}x{}, the new picture is {w}x{h}",
            d.width, d.height
        ));
    }
    if let Some(d) = &dds
        && d.format != format
    {
        return Err(format!(
            "the .dds is {:?} but the texture is {format:?}",
            d.format
        ));
    }
    // Every level of the original must have the size this format and picture give, so a wrong
    // size or format is refused before anything is written.
    for level in files.iter().flat_map(|(_, l)| l) {
        let (lw, lh) = level_dims(w, h, level.id);
        if level.data.len() as u64 != format.level_size(lw, lh) {
            return Err(format!(
                "level {} of the original has {} bytes, {format:?} at {lw}x{lh} needs {}: \
                 wrong picture size or format",
                level.id,
                level.data.len(),
                format.level_size(lw, lh)
            ));
        }
    }

    let last = files
        .iter()
        .flat_map(|(_, l)| l)
        .map(|l| l.id)
        .max()
        .ok_or("the original has no levels")?;
    let mut made = Vec::new();
    for id in 0..=last.clamp(0, 31) {
        let data = match (&dds, &mut picture) {
            (Some(d), _) => d.levels.get(id as usize).cloned(),
            (None, Some(p)) => {
                if id > 0 {
                    *p = texencode::half(p);
                }
                Some(texencode::encode_dxt(p, format).map_err(|e| e.to_string())?)
            }
            (None, None) => None,
        };
        made.push(data);
    }
    let mut written = Vec::new();
    for (path, original) in &files {
        let levels = original
            .iter()
            .map(|l| {
                let data = made.get(l.id as usize).cloned().flatten().ok_or_else(|| {
                    format!("the .dds has no mip level {}: save it with mip maps", l.id)
                })?;
                Ok(Level { id: l.id, data })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let bytes = texencode::write_levels(&levels).map_err(|e| e.to_string())?;
        written.push((path, bytes, levels.len()));
    }
    let mut lines = Vec::new();
    for (path, bytes, levels) in written {
        std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        lines.push(format!(
            "{}: {w}x{h} {format:?}, {levels} level(s)",
            path.display()
        ));
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pak(path: &Path) {
        use zip::write::SimpleFileOptions;
        let mut zw = zip::ZipWriter::new(std::fs::File::create(path).expect("create"));
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        zw.start_file("a/one.txt", opts).expect("start");
        std::io::Write::write_all(&mut zw, b"one").expect("write");
        zw.start_file("two.bin", opts).expect("start");
        std::io::Write::write_all(&mut zw, b"22").expect("write");
        zw.finish().expect("finish");
    }

    /// The full cycle on a small archive: extract, pack, compare — identical (L0).
    #[test]
    fn verify_roundtrip_is_identical_for_a_small_pak() {
        let dir = tempfile::tempdir().expect("tmp");
        let pak = dir.path().join("t.pak");
        make_pak(&pak);
        let mut progress = |_: u32, _: u32, _: &str| {};
        let report =
            verify_roundtrip(&pak, Some(dir.path()), &mut progress, &Cancel::new()).expect("run");
        assert_eq!(report.code, 0, "lines: {:?}", report.lines);
        assert!(
            report
                .lines
                .iter()
                .any(|l| l.contains("Round trip OK: 2 entries")),
            "lines: {:?}",
            report.lines
        );
    }

    #[test]
    fn extract_all_refuses_duplicate_entry_names_without_creating_output() {
        use zip::write::SimpleFileOptions;
        let dir = tempfile::tempdir().expect("tmp");
        let pak = dir.path().join("duplicates.pak");
        let mut zw = zip::ZipWriter::new(std::fs::File::create(&pak).expect("create"));
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        zw.start_file("same.bin", opts).expect("first entry");
        std::io::Write::write_all(&mut zw, b"first").expect("first payload");
        zw.start_file("same.bi2", opts).expect("second entry");
        std::io::Write::write_all(&mut zw, b"second").expect("second payload");
        zw.finish().expect("finish");
        // ZipWriter refuses to write a repeated name, so rename the second entry in the
        // finished bytes (same length, so every offset stays valid).
        let mut bytes = std::fs::read(&pak).expect("read");
        let mut renamed = 0;
        for at in 0..=bytes.len() - 8 {
            if bytes[at..at + 8] == *b"same.bi2" {
                bytes[at..at + 8].copy_from_slice(b"same.bin");
                renamed += 1;
            }
        }
        assert_eq!(renamed, 2, "local header and central directory");
        std::fs::write(&pak, bytes).expect("write");

        let output = dir.path().join("unpacked");
        let mut progress = |_: u32, _: u32, _: &str| {};
        let error = extract_all_archive(&pak, &output, &mut progress, &Cancel::new())
            .expect_err("duplicate names must be rejected before extraction");
        assert!(error.contains("duplicate entry name"), "{error}");
        assert!(!output.exists(), "no partial extraction should be created");
    }

    #[test]
    fn cancelled_extraction_removes_partial_output_and_counts_unwritten_entries() {
        let dir = tempfile::tempdir().expect("tmp");
        let pak = dir.path().join("t.pak");
        make_pak(&pak);
        let output = dir.path().join("unpacked");
        let cancel = Cancel::new();
        let mut progress = |done: u32, _: u32, _: &str| {
            if done == 0 {
                cancel.cancel();
            }
        };
        let report = extract_all_archive(&pak, &output, &mut progress, &cancel).expect("run");
        assert!(report.cancelled);
        assert!(report.not_written > 0);
        assert!(!output.exists(), "partial output must not remain");
    }

    /// The CRC engine counts the entries of a small archive.
    #[test]
    fn verify_crc_counts_a_small_pak() {
        let dir = tempfile::tempdir().expect("tmp");
        let pak = dir.path().join("t.pak");
        make_pak(&pak);
        let mut progress = |_: u32, _: u32, _: &str| {};
        let report = verify_crc(&pak, &mut progress, &Cancel::new()).expect("run");
        assert_eq!((report.ok, report.bad), (2, 0));
    }
    #[test]
    fn verify_crc_observes_cancellation_between_entries() {
        let dir = tempfile::tempdir().expect("tmp");
        let pak = dir.path().join("t.pak");
        make_pak(&pak);
        let cancel = Cancel::new();
        let mut progress = |_: u32, _: u32, _: &str| cancel.cancel();
        let report = verify_crc(&pak, &mut progress, &cancel).expect("run");
        assert!(report.cancelled);
        assert_eq!(report.ok, 0);
    }

    #[test]
    fn entry_names_are_completed_from_the_archive() {
        let dir = tempfile::tempdir().expect("tmp");
        let pak = dir.path().join("t.pak");
        make_pak(&pak);
        assert_eq!(crate::complete_entry(&pak, "A/"), ["a/one.txt"]);
        assert_eq!(crate::complete_entry(&pak, ""), ["a/one.txt", "two.bin"]);
        assert!(crate::complete_entry(&pak, "zz").is_empty());
        assert!(crate::complete_entry(&dir.path().join("none.pak"), "").is_empty());
    }
}
