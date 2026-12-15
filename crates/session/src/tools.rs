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
/// so the front end keeps one `Arc` and hands a handle to every run.
#[derive(Debug, Default, Clone)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    /// A fresh, not-cancelled flag.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A handle over a flag the front end already holds.
    #[must_use]
    pub fn from_flag(flag: Arc<AtomicBool>) -> Self {
        Self(flag)
    }

    /// Asks the engine to stop at the next entry boundary.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// True when [`Cancel::cancel`] was called.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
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
        let mut names: Vec<PathBuf> = std::fs::read_dir(path)?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .collect();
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
        if cancel.is_cancelled() {
            report.cancelled = true;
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
        report.bad += pak.skipped().len() as u64;
    }
    progress(total, total, "done");
    Ok(report)
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02X}")).collect()
}
