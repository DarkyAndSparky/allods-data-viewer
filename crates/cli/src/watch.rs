//! `adv watch`: look at a folder every few seconds and report what was added, changed or
//! removed. With `--verify` an added or changed `.pak` is read entry by entry, so a copy that
//! is still being written, or a damaged one, shows at once. It ends after `--count` reports or
//! `--timeout` seconds, so it cannot hang a console for ever.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use adv_core::{Entry, Layer};

type Snapshot = BTreeMap<PathBuf, (u64, Option<SystemTime>)>;

const MAX_FILES: usize = 500_000;

fn scan(dir: &Path, depth: usize, snap: &mut Snapshot) {
    if depth > 40 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        if snap.len() >= MAX_FILES {
            return;
        }
        let Ok(meta) = e.path().symlink_metadata() else {
            continue;
        };
        if meta.is_dir() {
            scan(&e.path(), depth + 1, snap);
        } else if meta.is_file() {
            snap.insert(e.path(), (meta.len(), meta.modified().ok()));
        }
    }
}

/// What changed between two looks: `(word, path)` in path order.
fn diff(old: &Snapshot, new: &Snapshot) -> Vec<(&'static str, PathBuf)> {
    let mut out = Vec::new();
    for (p, v) in new {
        match old.get(p) {
            None => out.push(("added", p.clone())),
            Some(o) if o != v => out.push(("changed", p.clone())),
            _ => {}
        }
    }
    for p in old.keys() {
        if !new.contains_key(p) {
            out.push(("removed", p.clone()));
        }
    }
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

fn verify_pak(path: &Path, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let mut pak = match crate::open(path) {
        Ok(p) => p,
        Err(e) => {
            say!(err, "{e}");
            return false;
        }
    };
    let list: Vec<Entry> = pak.entries().to_vec();
    let mut bad = pak.skipped().len();
    for e in &list {
        if let Err(e2) = pak.read(e, Layer::Raw) {
            bad += 1;
            say!(err, "{}!{}: {e2}", path.display(), e.path);
        }
    }
    say!(
        out,
        "verified\t{}\t{} entries, {bad} problem(s)",
        path.display(),
        list.len()
    );
    bad == 0
}

/// Runs `adv watch`.
///
/// # Errors
/// A message when the folder is not one or the interval is not usable.
pub fn run_watch(
    folder: &Path,
    interval: f64,
    count: Option<u32>,
    timeout: u64,
    verify: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, String> {
    if !folder.is_dir() {
        return Err(format!("{}: not a folder", folder.display()));
    }
    if !(0.01..=3600.0).contains(&interval) {
        return Err("--interval is from 0.01 to 3600 seconds".into());
    }
    let step = Duration::from_secs_f64(interval);
    // A huge timeout must not overflow the clock: cap it at about ten years.
    let end = Instant::now() + Duration::from_secs(timeout.min(315_360_000));
    let mut last = Snapshot::new();
    scan(folder, 0, &mut last);
    say!(out, "watching {} ({} files)", folder.display(), last.len());
    let _ = out.flush();
    let (mut reports, mut problems) = (0u32, false);
    while Instant::now() < end && count.is_none_or(|c| reports < c) {
        std::thread::sleep(step);
        let mut now = Snapshot::new();
        scan(folder, 0, &mut now);
        let changes = diff(&last, &now);
        last = now;
        if changes.is_empty() {
            continue;
        }
        reports += 1;
        for (word, p) in &changes {
            say!(out, "{word}\t{}", p.display());
        }
        if verify {
            for (word, p) in &changes {
                let pak = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("pak"));
                if *word != "removed" && pak {
                    problems |= !verify_pak(p, out, err);
                }
            }
        }
        let _ = out.flush();
    }
    say!(out, "{reports} report(s)");
    Ok(u8::from(problems))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_names_added_changed_removed() {
        let t = SystemTime::UNIX_EPOCH;
        let old: Snapshot = [("a".into(), (1, Some(t))), ("b".into(), (1, Some(t)))].into();
        let new: Snapshot = [("a".into(), (2, Some(t))), ("c".into(), (1, Some(t)))].into();
        let d = diff(&old, &new);
        assert_eq!(
            d,
            vec![
                ("changed", PathBuf::from("a")),
                ("removed", PathBuf::from("b")),
                ("added", PathBuf::from("c"))
            ]
        );
    }
}
