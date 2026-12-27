//! Checksum manifests: a JSON list of the files of a folder with size and SHA-256, to compare a
//! client or a set of packs with an earlier state or with a published list. Nothing is modified.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;

use adv_core::hexlab::sha256_reader;
use serde_json::{Value, json};

/// One file of a manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Path relative to the folder, with `/` separators.
    pub path: String,
    /// Size in bytes.
    pub size: u64,
    /// SHA-256, lower-case hex.
    pub sha256: String,
}

/// The result of comparing a folder with a manifest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Files that match.
    pub ok: usize,
    /// Files whose size or checksum differs.
    pub changed: Vec<String>,
    /// Files listed in the manifest but not in the folder.
    pub missing: Vec<String>,
    /// Files in the folder that the manifest does not list.
    pub extra: Vec<String>,
}

impl Report {
    /// `true` when nothing differs.
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.changed.is_empty() && self.missing.is_empty() && self.extra.is_empty()
    }
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let rd = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for item in rd {
        let item = item.map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = item.path();
        let kind = item
            .file_type()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if kind.is_dir() {
            walk(root, &path, out)?;
        } else if kind.is_file() {
            let rel = path.strip_prefix(root).map_err(|e| e.to_string())?;
            let parts: Vec<String> = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            out.push(parts.join("/"));
        }
    }
    Ok(())
}

fn hash_file(root: &Path, rel: &str) -> Result<Entry, String> {
    let path = root.join(rel);
    let file = File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (size, sha256) = sha256_reader(file).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Entry {
        path: rel.to_string(),
        size,
        sha256,
    })
}

/// Lists and hashes every file under `root` (sorted by path).
///
/// # Errors
///
/// Fails when a folder or file cannot be read.
pub fn create(root: &Path) -> Result<Vec<Entry>, String> {
    let mut names = Vec::new();
    walk(root, root, &mut names)?;
    names.sort();
    names.iter().map(|n| hash_file(root, n)).collect()
}

/// How one file of a folder compares with the same path in another folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    /// Path relative to the folder.
    pub path: String,
    /// Size on the first side.
    pub size_a: u64,
    /// Size on the second side.
    pub size_b: u64,
    /// `None` when the sizes differ (nothing was hashed), else the two SHA-256 values.
    pub sums: Option<(String, String)>,
}

/// Two folders compared by checksum.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderSums {
    /// Files compared on both sides.
    pub compared: usize,
    /// Files with the same size and the same SHA-256.
    pub same: usize,
    /// Files that differ.
    pub changed: Vec<Changed>,
    /// Paths only below the first folder.
    pub only_a: Vec<String>,
    /// Paths only below the second folder.
    pub only_b: Vec<String>,
    /// Bytes that were hashed (files of different sizes are not read).
    pub hashed_bytes: u64,
}

/// Compares the files below `a` with those below `b` by path: a different size is a difference at
/// once, files of the same size are hashed with SHA-256 on both sides. With `only_ext` just the
/// files with that extension (case-insensitive, no dot) are looked at. `progress` is told the path
/// before each pair is hashed.
///
/// # Errors
///
/// Fails when a folder or file cannot be read.
pub fn compare_folders(
    a: &Path,
    b: &Path,
    only_ext: Option<&str>,
    progress: &mut dyn FnMut(&str),
) -> Result<FolderSums, String> {
    let list = |root: &Path| -> Result<Vec<String>, String> {
        let mut v = Vec::new();
        if root.is_file() {
            let name = root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            v.push(name);
        } else {
            walk(root, root, &mut v)?;
        }
        if let Some(ext) = only_ext {
            let dot = format!(".{}", ext.to_ascii_lowercase());
            v.retain(|p| p.to_ascii_lowercase().ends_with(&dot));
        }
        v.sort();
        Ok(v)
    };
    let (la, lb) = (list(a)?, list(b)?);
    let on = |root: &Path, rel: &str| -> std::path::PathBuf {
        if root.is_file() {
            root.to_path_buf()
        } else {
            root.join(rel)
        }
    };
    let mut out = FolderSums::default();
    // two single files are compared whatever they are called
    let direct = a.is_file() && b.is_file();
    let both: Vec<(String, String)> = if direct {
        vec![(la[0].clone(), lb[0].clone())]
    } else {
        la.iter()
            .filter(|p| lb.binary_search(p).is_ok())
            .map(|p| (p.clone(), p.clone()))
            .collect()
    };
    if !direct {
        out.only_a = la
            .iter()
            .filter(|p| lb.binary_search(p).is_err())
            .cloned()
            .collect();
        out.only_b = lb
            .iter()
            .filter(|p| la.binary_search(p).is_err())
            .cloned()
            .collect();
    }
    for (pa, pb) in both {
        let (fa, fb) = (on(a, &pa), on(b, &pb));
        let size = |p: &Path| {
            std::fs::metadata(p)
                .map(|m| m.len())
                .map_err(|e| format!("{}: {e}", p.display()))
        };
        let (sa, sb) = (size(&fa)?, size(&fb)?);
        out.compared += 1;
        if sa != sb {
            out.changed.push(Changed {
                path: pa,
                size_a: sa,
                size_b: sb,
                sums: None,
            });
            continue;
        }
        progress(&pa);
        let hash = |p: &Path| -> Result<String, String> {
            let f = File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
            sha256_reader(f)
                .map(|x| x.1)
                .map_err(|e| format!("{}: {e}", p.display()))
        };
        let (ha, hb) = (hash(&fa)?, hash(&fb)?);
        out.hashed_bytes += sa * 2;
        if ha == hb {
            out.same += 1;
        } else {
            out.changed.push(Changed {
                path: pa,
                size_a: sa,
                size_b: sb,
                sums: Some((ha, hb)),
            });
        }
    }
    Ok(out)
}

/// The manifest as a JSON document (`schema` 1).
#[must_use]
pub fn to_json(entries: &[Entry]) -> String {
    let files: Vec<Value> = entries
        .iter()
        .map(|e| json!({"path": e.path, "size": e.size, "sha256": e.sha256}))
        .collect();
    serde_json::to_string_pretty(&json!({"schema": 1, "files": files})).unwrap_or_default()
}

/// Reads a manifest written by [`to_json`].
///
/// # Errors
///
/// Fails for text that is not such a document.
pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let doc: Value = serde_json::from_str(text).map_err(|e| format!("not a manifest: {e}"))?;
    if doc.get("schema").and_then(Value::as_u64) != Some(1) {
        return Err("not a manifest: unknown or missing \"schema\"".into());
    }
    let files = doc
        .get("files")
        .and_then(Value::as_array)
        .ok_or("not a manifest: no \"files\" list")?;
    files
        .iter()
        .map(|f| {
            let path = f
                .get("path")
                .and_then(Value::as_str)
                .ok_or("a file has no \"path\"")?;
            let size = f
                .get("size")
                .and_then(Value::as_u64)
                .ok_or("a file has no \"size\"")?;
            let sha = f
                .get("sha256")
                .and_then(Value::as_str)
                .ok_or("a file has no \"sha256\"")?;
            if path.starts_with('/') || path.split('/').any(|p| p == "..") {
                return Err(format!("unsafe path in the manifest: {path}"));
            }
            Ok(Entry {
                path: path.to_string(),
                size,
                sha256: sha.to_ascii_lowercase(),
            })
        })
        .collect()
}

/// Compares the folder with a manifest. Sizes are compared first, so a changed size is found
/// without reading the file.
///
/// # Errors
///
/// Fails when a folder or file cannot be read.
pub fn check(root: &Path, expected: &[Entry]) -> Result<Report, String> {
    let mut report = Report::default();
    let mut present = Vec::new();
    walk(root, root, &mut present)?;
    let want: BTreeMap<&str, &Entry> = expected.iter().map(|e| (e.path.as_str(), e)).collect();
    for e in expected {
        let path = root.join(&e.path);
        match std::fs::metadata(&path) {
            Err(_) => report.missing.push(e.path.clone()),
            Ok(m) if m.len() != e.size => report.changed.push(e.path.clone()),
            Ok(_) => {
                if hash_file(root, &e.path)?.sha256 == e.sha256 {
                    report.ok += 1;
                } else {
                    report.changed.push(e.path.clone());
                }
            }
        }
    }
    present.sort();
    report.extra = present
        .into_iter()
        .filter(|p| !want.contains_key(p.as_str()))
        .collect();
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_check_and_report_changes() {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir_all(dir.path().join("Packs")).expect("dir");
        std::fs::write(dir.path().join("Packs/a.pak"), b"abc").expect("write");
        std::fs::write(dir.path().join("b.txt"), b"hello").expect("write");
        let entries = create(dir.path()).expect("create");
        assert_eq!(
            entries.iter().map(|e| e.path.as_str()).collect::<Vec<_>>(),
            ["Packs/a.pak", "b.txt"]
        );
        assert_eq!(
            entries[0].sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let parsed = parse(&to_json(&entries)).expect("parse");
        assert_eq!(parsed, entries);
        assert!(check(dir.path(), &parsed).expect("check").is_ok());

        std::fs::write(dir.path().join("Packs/a.pak"), b"abd").expect("same size, other bytes");
        std::fs::write(dir.path().join("c.new"), b"x").expect("extra");
        std::fs::remove_file(dir.path().join("b.txt")).expect("remove");
        let r = check(dir.path(), &parsed).expect("check");
        assert_eq!(
            (r.ok, r.changed, r.missing, r.extra),
            (
                0,
                vec!["Packs/a.pak".to_string()],
                vec!["b.txt".to_string()],
                vec!["c.new".to_string()]
            )
        );
    }

    #[test]
    fn parse_rejects_foreign_and_unsafe_documents() {
        assert!(parse("[]").is_err());
        assert!(parse(r#"{"schema":2,"files":[]}"#).is_err());
        assert!(parse(r#"{"schema":1,"files":[{"path":"../x","size":1,"sha256":"00"}]}"#).is_err());
        assert!(
            parse(r#"{"schema":1,"files":[]}"#)
                .expect("empty")
                .is_empty()
        );
    }
    #[test]
    fn compare_folders_hashes_only_files_of_the_same_size() {
        let (a, b) = (
            tempfile::tempdir().expect("a"),
            tempfile::tempdir().expect("b"),
        );
        for (d, files) in [
            (
                &a,
                [
                    ("x.pak", &b"aaaa"[..]),
                    ("y.pak", b"same"),
                    ("z.pak", b"11"),
                    ("n.txt", b"t"),
                ],
            ),
            (
                &b,
                [
                    ("x.pak", b"aaab"),
                    ("y.pak", b"same"),
                    ("z.pak", b"1"),
                    ("w.pak", b"2"),
                ],
            ),
        ] {
            for (n, c) in files {
                std::fs::write(d.path().join(n), c).expect("write");
            }
        }
        let r = compare_folders(a.path(), b.path(), Some("pak"), &mut |_| {}).expect("compare");
        assert_eq!((r.compared, r.same), (3, 1));
        let x = r.changed.iter().find(|c| c.path == "x.pak").expect("x");
        assert!(x.sums.is_some());
        let z = r.changed.iter().find(|c| c.path == "z.pak").expect("z");
        assert_eq!((z.size_a, z.size_b, z.sums.is_none()), (2, 1, true));
        assert_eq!(r.only_b, ["w.pak"]);
        assert!(r.only_a.is_empty(), "n.txt is not a pack: {:?}", r.only_a);
        assert_eq!(r.hashed_bytes, 16); // x.pak and y.pak, both sides
        let all = compare_folders(a.path(), b.path(), None, &mut |_| {}).expect("all");
        assert_eq!(all.only_a, ["n.txt"]);
    }
}
