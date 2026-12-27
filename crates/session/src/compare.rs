//! Compares one folder of two open clients: for every name in it, whether it is the same, differs
//! (and by how many files) or exists on one side only. Only catalogues are read: path, size and the
//! CRC32 an archive stores. Nothing is inflated, and loose files are compared by size.

use crate::{Session, SessionError, Target, is_pak};
use std::collections::BTreeMap;
use std::path::Path;

/// Every file below a path: relative path (inside archives too) to `(size, stored CRC32 or 0)`.
pub type Digest = BTreeMap<String, (u64, u32)>;

const MAX_FILES: usize = 2_000_000;
const MAX_DEPTH: usize = 32;

/// How one name of the folder compares between the two clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Same files with the same sizes and checksums.
    Same,
    /// Present in both, but some files differ.
    Differs,
    /// Only in the first client.
    OnlyA,
    /// Only in the second client.
    OnlyB,
}

/// The comparison of one name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// Name without the parent path.
    pub name: String,
    /// Names of the items behind it: one, or the parts `Name.pak`, `Name_1.pak`... of an archive.
    pub parts: Vec<String>,
    /// Overall result.
    pub status: Status,
    /// Files only in the second client.
    pub added: usize,
    /// Files only in the first client.
    pub removed: usize,
    /// Files in both whose size or stored checksum differs.
    pub changed: usize,
    /// Files in both that are identical.
    pub same: usize,
    /// Files below the name in the first client.
    pub files_a: usize,
    /// Files below the name in the second client.
    pub files_b: usize,
}

/// Counts the differences of two digests (same rule as `adv_core::pakdiff`).
fn tally(a: &Digest, b: &Digest) -> (usize, usize, usize, usize) {
    let (mut added, mut removed, mut changed, mut same) = (0, 0, 0, 0);
    for (path, (size, crc)) in a {
        match b.get(path) {
            None => removed += 1,
            Some((s2, c2)) => {
                if size != s2 || (*crc != 0 && *c2 != 0 && crc != c2) {
                    changed += 1;
                } else {
                    same += 1;
                }
            }
        }
    }
    added += b.keys().filter(|p| !a.contains_key(*p)).count();
    (added, removed, changed, same)
}

/// `Name_2.pak` belongs to the archive `Name.pak` (1 to 3 digits after the last `_`); other names
/// are their own archive. The game splits big archives this way.
#[must_use]
pub fn archive_base(name: &str) -> String {
    let Some(stem) = name.strip_suffix(".pak") else {
        return name.to_owned();
    };
    if let Some((head, tail)) = stem.rsplit_once('_')
        && !head.is_empty()
        && (1..=3).contains(&tail.len())
        && tail.bytes().all(|b| b.is_ascii_digit())
    {
        return format!("{head}.pak");
    }
    name.to_owned()
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

impl Session {
    /// Lists every file below `vpath` with its size and stored checksum (a file gives one entry).
    ///
    /// # Errors
    ///
    /// Fails for a missing path or when there are more than two million files.
    pub fn digest(&self, vpath: &str) -> Result<Digest, SessionError> {
        self.digest_with(vpath, false)
    }

    /// Like [`Session::digest`]; with `group` the parts `Name_N.pak` of a folder are listed under
    /// `Name.pak`, as one archive (a later part replaces an earlier entry of the same path).
    ///
    /// # Errors
    ///
    /// Fails for a missing path or when there are more than two million files.
    pub fn digest_with(&self, vpath: &str, group: bool) -> Result<Digest, SessionError> {
        let mut out = Digest::new();
        match self.resolve(vpath)? {
            Target::Fs(p) if p.is_dir() => self.digest_dir(&p, "", 0, group, &mut out)?,
            Target::Fs(p) => {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if is_pak(&name) {
                    self.digest_pak(&p, "", &mut out)?;
                } else if let Ok(meta) = std::fs::metadata(&p) {
                    out.insert(name, (meta.len(), 0));
                }
            }
            Target::Pak { file, inner } => self.with_pak(&file, |open| {
                let want = format!("{inner}/");
                for e in open.pak.entries() {
                    let path = e.path.as_str();
                    let key = if inner.is_empty() {
                        Some(path)
                    } else if path == inner {
                        Some(path.rsplit('/').next().unwrap_or(path))
                    } else {
                        path.strip_prefix(want.as_str())
                    };
                    if let Some(k) = key {
                        out.insert(k.to_owned(), (e.size, e.crc32));
                    }
                }
                Ok(())
            })?,
        }
        Ok(out)
    }

    fn digest_pak(&self, file: &Path, prefix: &str, out: &mut Digest) -> Result<(), SessionError> {
        self.with_pak(file, |open| {
            for e in open.pak.entries() {
                out.insert(join(prefix, e.path.as_str()), (e.size, e.crc32));
            }
            Ok(())
        })?;
        if out.len() > MAX_FILES {
            return Err(SessionError::Failed("too many files to compare".into()));
        }
        Ok(())
    }

    fn digest_dir(
        &self,
        dir: &Path,
        prefix: &str,
        depth: usize,
        group: bool,
        out: &mut Digest,
    ) -> Result<(), SessionError> {
        if depth > MAX_DEPTH {
            return Ok(());
        }
        let rd = std::fs::read_dir(dir)
            .map_err(|e| SessionError::Failed(format!("{}: {e}", dir.display())))?;
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if dir == self.root && self.only.as_ref().is_some_and(|o| *o != name) {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let key = if group && kind.is_file() && is_pak(&name) {
                join(prefix, &archive_base(&name))
            } else {
                join(prefix, &name)
            };
            if kind.is_dir() {
                self.digest_dir(&entry.path(), &key, depth + 1, group, out)?;
            } else if kind.is_file() && is_pak(&name) {
                // A damaged archive is skipped; the rest of the folder is still compared.
                let _ = self.digest_pak(&entry.path(), &key, out);
            } else if kind.is_file() {
                let size = entry.metadata().map_or(0, |m| m.len());
                out.insert(key, (size, 0));
            }
            if out.len() > MAX_FILES {
                return Err(SessionError::Failed("too many files to compare".into()));
            }
        }
        Ok(())
    }
}

/// Compares the folder `vpath` of two clients, name by name, sorted by name. The parts of an
/// archive (`Name_N.pak`) are compared as one archive, named after `Name.pak`.
///
/// # Errors
///
/// Fails when the folder is missing on both sides or cannot be read.
pub fn compare_dir(a: &Session, b: &Session, vpath: &str) -> Result<Vec<Mark>, SessionError> {
    let list = |s: &Session| match s.list(vpath) {
        Ok(v) => Ok(v),
        Err(SessionError::NotFound(_) | SessionError::WrongKind(_)) => Ok(Vec::new()),
        Err(e) => Err(e),
    };
    let key = |it: &crate::Item| {
        if it.is_pak {
            archive_base(&it.name)
        } else {
            it.name.clone()
        }
    };
    // group name -> (members in A, members in B)
    type Members = (Vec<String>, Vec<String>);
    let mut groups: BTreeMap<String, Members> = BTreeMap::new();
    for it in list(a)? {
        groups.entry(key(&it)).or_default().0.push(it.name);
    }
    for it in list(b)? {
        groups.entry(key(&it)).or_default().1.push(it.name);
    }
    let digest_of = |s: &Session, members: &[String]| -> Result<Digest, SessionError> {
        let mut out = Digest::new();
        // Parts in name order: `Name.pak` first, then `Name_1.pak`, ...; a later part wins.
        let mut sorted: Vec<&String> = members.iter().collect();
        sorted.sort();
        for m in sorted {
            out.extend(s.digest_with(&join(vpath, m), true)?);
        }
        Ok(out)
    };
    let mut out = Vec::with_capacity(groups.len());
    for (name, (ma, mb)) in groups {
        let (da, db) = (digest_of(a, &ma)?, digest_of(b, &mb)?);
        let (added, removed, changed, same) = tally(&da, &db);
        let status = match (ma.is_empty(), mb.is_empty()) {
            (false, true) => Status::OnlyA,
            (true, false) => Status::OnlyB,
            _ if added + removed + changed == 0 => Status::Same,
            _ => Status::Differs,
        };
        let mut parts = ma;
        for m in mb {
            if !parts.contains(&m) {
                parts.push(m);
            }
        }
        out.push(Mark {
            name,
            parts,
            status,
            added,
            removed,
            changed,
            same,
            files_a: da.len(),
            files_b: db.len(),
        });
    }
    Ok(out)
}

/// One differing file of a whole-client comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathDiff {
    /// Path below the compared folder (inside archives too, parts joined under `Name.pak`).
    pub path: String,
    /// `added` (only in B), `removed` (only in A) or `changed`.
    pub kind: &'static str,
}

/// The differing files below `vpath` of two clients, sorted by path, at most `limit` of them;
/// the flag tells that the list was cut.
///
/// # Errors
///
/// Fails when the path is missing on a side or too large.
pub fn diff_paths(
    a: &Session,
    b: &Session,
    vpath: &str,
    limit: usize,
) -> Result<(Vec<PathDiff>, bool), SessionError> {
    let (da, db) = (a.digest_with(vpath, true)?, b.digest_with(vpath, true)?);
    let mut out = Vec::new();
    for (path, (size, crc)) in &da {
        let kind = match db.get(path) {
            None => "removed",
            Some((s2, c2)) if size != s2 || (*crc != 0 && *c2 != 0 && crc != c2) => "changed",
            Some(_) => continue,
        };
        out.push(PathDiff {
            path: path.clone(),
            kind,
        });
    }
    out.extend(
        db.keys()
            .filter(|p| !da.contains_key(*p))
            .map(|p| PathDiff {
                path: p.clone(),
                kind: "added",
            }),
    );
    out.sort_by(|x, y| x.path.cmp(&y.path));
    let cut = out.len() > limit;
    out.truncate(limit);
    Ok((out, cut))
}

/// What reading the files that differ by size or checksum shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContentDiff {
    /// Files read from both sides.
    pub checked: usize,
    /// Files whose bytes really differ.
    pub different: Vec<String>,
    /// Files with another size or checksum in the archive but the same bytes.
    pub identical: Vec<String>,
    /// Files left unread because they could not be read.
    pub skipped: usize,
    /// Files that differ by size or checksum and are still waiting: ask again with a later `offset`.
    pub remaining: usize,
}

/// Reads a file given by a grouped path, where `Name.pak` stands for all parts `Name_N.pak`:
/// the highest part is tried first, then the others, and the plain name last.
fn read_grouped(s: &Session, full: &str) -> Result<Vec<u8>, SessionError> {
    let parts: Vec<&str> = full.split('/').collect();
    let Some(i) = parts.iter().position(|p| is_pak(p)) else {
        return s.read(full);
    };
    let (parent, name, inner) = (parts[..i].join("/"), parts[i], parts[i + 1..].join("/"));
    let mut names: Vec<String> = s
        .list(&parent)?
        .into_iter()
        .map(|it| it.name)
        .filter(|n| is_pak(n) && archive_base(n) == name)
        .collect();
    names.sort_by(|x, y| y.cmp(x));
    let mut last = SessionError::Failed(format!("{full}: not found"));
    for n in names {
        let target = if inner.is_empty() {
            join(&parent, &n)
        } else {
            join(&join(&parent, &n), &inner)
        };
        match s.read(&target) {
            Ok(d) => return Ok(d),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Reads the files below `vpath` that differ by size or stored checksum, on both sides, and
/// compares their bytes. The files are taken in path order: the first `offset` are passed over and at
/// most `limit` are read; `remaining` tells how many come after.
///
/// # Errors
///
/// Fails when the path is missing on a side.
pub fn content_diff(
    a: &Session,
    b: &Session,
    vpath: &str,
    offset: usize,
    limit: usize,
) -> Result<ContentDiff, SessionError> {
    let (da, db) = (a.digest_with(vpath, true)?, b.digest_with(vpath, true)?);
    let mut out = ContentDiff::default();
    let mut seen = 0usize;
    for (path, (size, crc)) in &da {
        let Some((s2, c2)) = db.get(path) else {
            continue;
        };
        if size == s2 && (*crc == 0 || *c2 == 0 || crc == c2) {
            continue;
        }
        seen += 1;
        if seen <= offset {
            continue;
        }
        if out.checked + out.skipped >= limit {
            out.remaining += 1;
            continue;
        }
        let full = join(vpath, path);
        match (read_grouped(a, &full), read_grouped(b, &full)) {
            (Ok(x), Ok(y)) => {
                out.checked += 1;
                if x == y {
                    out.identical.push(path.clone());
                } else {
                    out.different.push(path.clone());
                }
            }
            _ => out.skipped += 1,
        }
    }
    Ok(out)
}

/// How many bytes one [`hex_diff`] call compares at most.
pub const HEX_DIFF_SCAN_BYTES: u64 = 16 * 1024 * 1024;
const HEX_DIFF_CHUNK: usize = 64 * 1024;

/// The differing byte runs of one resource on two clients, one bounded page of them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HexDiff {
    /// `(offset, length)` of each run, in order; a run that reaches the end of the shorter file
    /// includes the bytes only the longer one has.
    pub runs: Vec<(u64, u64)>,
    /// Where the next call continues.
    pub next_offset: u64,
    /// True when everything from the asked offset to the end has been compared.
    pub complete: bool,
    /// Size of the resource on the first client.
    pub a_size: u64,
    /// Size of the resource on the second client.
    pub b_size: u64,
}

/// Compares `path_a` on client `a` with `path_b` on client `b` from `from`, collecting at most
/// `limit` runs of differing bytes and scanning at most [`HEX_DIFF_SCAN_BYTES`]. Runs are merged
/// across read windows; a run that straddles the end of one call is split there.
///
/// # Errors
///
/// Fails when a path cannot be read on its side.
pub fn hex_diff(
    a: &Session,
    b: &Session,
    path_a: &str,
    path_b: &str,
    from: u64,
    limit: usize,
) -> Result<HexDiff, SessionError> {
    let a_size = a.read_window(path_a, 0, 0)?.total_size;
    let b_size = b.read_window(path_b, 0, 0)?.total_size;
    let common = a_size.min(b_size);
    let end = common.min(from.saturating_add(HEX_DIFF_SCAN_BYTES));
    let mut out = HexDiff {
        a_size,
        b_size,
        ..HexDiff::default()
    };
    let mut pos = from.min(common);
    let push = |runs: &mut Vec<(u64, u64)>, start: u64, len: u64| match runs.last_mut() {
        Some(last) if last.0 + last.1 == start => last.1 += len,
        _ => runs.push((start, len)),
    };
    while pos < end {
        let want =
            usize::try_from((end - pos).min(HEX_DIFF_CHUNK as u64)).unwrap_or(HEX_DIFF_CHUNK);
        let (wa, wb) = (
            a.read_window(path_a, pos, want)?,
            b.read_window(path_b, pos, want)?,
        );
        let n = wa.bytes.len().min(wb.bytes.len());
        if n == 0 {
            break;
        }
        for r in adv_core::hexlab::diff_ranges(&wa.bytes[..n], &wb.bytes[..n], usize::MAX) {
            push(&mut out.runs, pos + r.offset as u64, r.len as u64);
        }
        pos += n as u64;
        if out.runs.len() > limit {
            out.runs.truncate(limit);
            let (o, l) = out.runs[limit - 1];
            out.next_offset = o + l;
            return Ok(out);
        }
    }
    out.next_offset = pos;
    if pos >= common {
        let longest = a_size.max(b_size);
        let joins = out.runs.last().is_some_and(|r| r.0 + r.1 == common);
        if longest > common && (out.runs.len() < limit || joins) {
            push(&mut out.runs, common.max(from), longest - common.max(from));
        }
        out.next_offset = longest;
        out.complete = true;
    }
    Ok(out)
}

/// How many bytes one [`sums_diff`] call hashes at most (both sides together).
pub const SUMS_BUDGET_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// The packs of one loose folder compared by checksum on two clients.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SumsDiff {
    /// Files looked at in this call (different size, or hashed on both sides).
    pub checked: usize,
    /// Files whose size or SHA-256 differs.
    pub different: Vec<String>,
    /// Files with the same size and SHA-256.
    pub identical: Vec<String>,
    /// Files left for the next call (continue at `offset + checked`).
    pub remaining: usize,
}

/// Compares the `.pak` files of the folder `vpath` that both clients have, by size first and then by
/// SHA-256 of the whole file. At most [`SUMS_BUDGET_BYTES`] are hashed per call; `offset` skips the
/// files already done (they are taken in name order).
///
/// # Errors
///
/// Fails when the folder is missing, is inside an archive, or a file cannot be read.
pub fn sums_diff(
    a: &Session,
    b: &Session,
    vpath: &str,
    offset: usize,
    budget: u64,
) -> Result<SumsDiff, SessionError> {
    let dir = |s: &Session| match s.resolve(vpath)? {
        Target::Fs(d) if d.is_dir() => Ok(d),
        _ => Err(SessionError::WrongKind(vpath.to_string())),
    };
    let (da, db) = (dir(a)?, dir(b)?);
    let packs = |s: &Session| -> Result<BTreeMap<String, u64>, SessionError> {
        Ok(s.list(vpath)?
            .into_iter()
            .filter(|i| i.is_pak)
            .filter_map(|i| i.size.map(|n| (i.name, n)))
            .collect())
    };
    let (pa, pb) = (packs(a)?, packs(b)?);
    let names: Vec<&String> = pa.keys().filter(|n| pb.contains_key(*n)).collect();
    let mut out = SumsDiff::default();
    let mut spent = 0u64;
    for (i, name) in names.iter().enumerate().skip(offset) {
        let (sa, sb) = (pa[*name], pb[*name]);
        if sa == sb && spent > 0 && spent + sa * 2 > budget {
            out.remaining = names.len() - i;
            break;
        }
        out.checked += 1;
        if sa != sb {
            out.different.push((*name).clone());
            continue;
        }
        let hash = |d: &Path| -> Result<String, SessionError> {
            let f = std::fs::File::open(d.join(name))
                .map_err(|e| SessionError::Failed(format!("{name}: {e}")))?;
            adv_core::hexlab::sha256_reader(f)
                .map(|x| x.1)
                .map_err(|e| SessionError::Failed(format!("{name}: {e}")))
        };
        spent += sa * 2;
        if hash(&da)? == hash(&db)? {
            out.identical.push((*name).clone());
        } else {
            out.different.push((*name).clone());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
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

    type Files<'a> = &'a [(&'a str, &'a [u8])];

    fn client(files: &[(&str, Files)], loose: &[(&str, &[u8])]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tmp");
        for (name, content) in files {
            pak(&dir.path().join(name), content);
        }
        for (name, data) in loose {
            std::fs::write(dir.path().join(name), data).expect("write");
        }
        dir
    }

    fn find<'a>(v: &'a [Mark], name: &str) -> &'a Mark {
        v.iter().find(|m| m.name == name).expect("mark")
    }

    #[test]
    fn marks_every_name_of_the_folder() {
        let a = client(
            &[
                ("Same.pak", &[("x.txt", b"1")]),
                ("Edit.pak", &[("a.txt", b"old"), ("gone.txt", b"g")]),
                ("OnlyA.pak", &[("q.txt", b"q")]),
            ],
            &[("loose.txt", b"abc")],
        );
        let b = client(
            &[
                ("Same.pak", &[("x.txt", b"1")]),
                ("Edit.pak", &[("a.txt", b"new!"), ("fresh.txt", b"f")]),
                ("OnlyB.pak", &[("r.txt", b"r"), ("s.txt", b"s")]),
            ],
            &[("loose.txt", b"abcd")],
        );
        let (sa, sb) = (
            Session::open(a.path()).expect("a"),
            Session::open(b.path()).expect("b"),
        );
        let v = compare_dir(&sa, &sb, "").expect("compare");
        assert_eq!(find(&v, "Same.pak").status, Status::Same);
        let e = find(&v, "Edit.pak");
        assert_eq!(e.status, Status::Differs);
        assert_eq!((e.added, e.removed, e.changed, e.same), (1, 1, 1, 0));
        assert_eq!(find(&v, "OnlyA.pak").status, Status::OnlyA);
        let ob = find(&v, "OnlyB.pak");
        assert_eq!((ob.status, ob.files_a, ob.files_b), (Status::OnlyB, 0, 2));
        assert_eq!(find(&v, "loose.txt").status, Status::Differs);
    }

    #[test]
    fn goes_into_a_pak_and_a_missing_folder_is_one_sided() {
        let a = client(
            &[("P.pak", &[("d/one.txt", b"1"), ("d/two.txt", b"2")])],
            &[],
        );
        let b = client(
            &[("P.pak", &[("d/one.txt", b"1"), ("d/two.txt", b"22")])],
            &[],
        );
        let (sa, sb) = (
            Session::open(a.path()).expect("a"),
            Session::open(b.path()).expect("b"),
        );
        let v = compare_dir(&sa, &sb, "P.pak/d").expect("compare");
        assert_eq!(find(&v, "one.txt").status, Status::Same);
        assert_eq!(find(&v, "two.txt").status, Status::Differs);
        let none = compare_dir(&sa, &sb, "P.pak/nope").expect("missing on both sides");
        assert!(none.is_empty());
    }

    #[test]
    fn parts_of_an_archive_are_one_archive() {
        let a = client(&[("P.pak", &[("f1.txt", b"1"), ("f2.txt", b"2")])], &[]);
        let b = client(
            &[
                ("P.pak", &[("f1.txt", b"1")]),
                ("P_1.pak", &[("f2.txt", b"2")]),
            ],
            &[],
        );
        let (sa, sb) = (
            Session::open(a.path()).expect("a"),
            Session::open(b.path()).expect("b"),
        );
        let v = compare_dir(&sa, &sb, "").expect("compare");
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].status, Status::Same);
        assert_eq!(v[0].parts, ["P.pak", "P_1.pak"]);
        assert_eq!(archive_base("Name_12.pak"), "Name.pak");
        assert_eq!(archive_base("Name_1234.pak"), "Name_1234.pak");
        assert_eq!(archive_base("_1.pak"), "_1.pak");
        assert_eq!(archive_base("x.txt"), "x.txt");
    }

    #[test]
    fn a_folder_with_split_archives_counts_them_as_one() {
        let dir = |files: &[(&str, Files)]| {
            let d = tempfile::tempdir().expect("tmp");
            std::fs::create_dir(d.path().join("Packs")).expect("mkdir");
            for (n, f) in files {
                pak(&d.path().join("Packs").join(n), f);
            }
            d
        };
        let a = dir(&[("P.pak", &[("f1.txt", b"1"), ("f2.txt", b"2")])]);
        let b = dir(&[
            ("P.pak", &[("f1.txt", b"1")]),
            ("P_1.pak", &[("f2.txt", b"2")]),
        ]);
        let (sa, sb) = (
            Session::open(a.path()).expect("a"),
            Session::open(b.path()).expect("b"),
        );
        let v = compare_dir(&sa, &sb, "").expect("compare");
        assert_eq!(v[0].name, "Packs");
        assert_eq!(v[0].status, Status::Same);
    }

    #[test]
    fn lists_differing_paths_of_the_whole_client() {
        let a = client(&[("P.pak", &[("d/a.txt", b"1"), ("d/b.txt", b"2")])], &[]);
        let b = client(
            &[(
                "P.pak",
                &[("d/a.txt", b"1"), ("d/b.txt", b"22"), ("d/c.txt", b"3")],
            )],
            &[],
        );
        let (sa, sb) = (
            Session::open(a.path()).expect("a"),
            Session::open(b.path()).expect("b"),
        );
        let (v, cut) = diff_paths(&sa, &sb, "", 10).expect("diff");
        assert!(!cut);
        let got: Vec<(&str, &str)> = v.iter().map(|d| (d.path.as_str(), d.kind)).collect();
        assert_eq!(
            got,
            [("P.pak/d/b.txt", "changed"), ("P.pak/d/c.txt", "added")]
        );
        let (short, cut) = diff_paths(&sa, &sb, "", 1).expect("diff");
        assert!(cut && short.len() == 1);
    }

    #[test]
    fn content_check_separates_real_changes_from_rebuilds() {
        let a = client(&[("P.pak", &[("x.txt", b"same"), ("y.txt", b"old")])], &[]);
        let b = client(&[("P.pak", &[("x.txt", b"same"), ("y.txt", b"new")])], &[]);
        let (sa, sb) = (
            Session::open(a.path()).expect("a"),
            Session::open(b.path()).expect("b"),
        );
        let c = content_diff(&sa, &sb, "P.pak", 0, 10).expect("content");
        assert_eq!(
            (c.checked, c.different.as_slice()),
            (1, &["y.txt".to_owned()][..])
        );
        assert!(c.identical.is_empty());
        assert_eq!(c.remaining, 0);
        let none = content_diff(&sa, &sb, "P.pak", 0, 0).expect("content");
        assert_eq!((none.checked, none.remaining), (0, 1));
        let past = content_diff(&sa, &sb, "P.pak", 1, 10).expect("content");
        assert_eq!((past.checked, past.remaining), (0, 0));
    }

    #[test]
    fn content_check_follows_files_moved_between_parts() {
        let a = client(&[("P.pak", &[("x.txt", b"same"), ("y.txt", b"old")])], &[]);
        let b = client(
            &[
                ("P.pak", &[("x.txt", b"same")]),
                ("P_1.pak", &[("y.txt", b"new")]),
            ],
            &[],
        );
        let (sa, sb) = (
            Session::open(a.path()).expect("a"),
            Session::open(b.path()).expect("b"),
        );
        let c = content_diff(&sa, &sb, "", 0, 10).expect("content");
        assert_eq!(c.different, vec!["P.pak/y.txt".to_owned()]);
        assert_eq!(c.skipped, 0);
    }

    #[test]
    fn digest_of_a_folder_includes_archive_contents() {
        let a = client(&[("P.pak", &[("d/one.txt", b"1")])], &[("l.txt", b"z")]);
        let s = Session::open(a.path()).expect("open");
        let d = s.digest("").expect("digest");
        assert!(d.contains_key("P.pak/d/one.txt") && d.contains_key("l.txt"));
        assert!(s.digest("nope").is_err());
    }
    #[test]
    fn hex_diff_finds_runs_across_windows_and_the_length_tail() {
        let mut x = vec![7u8; 150_000];
        let mut y = x.clone();
        y[10] = 0;
        y[65_535] = 1; // the last byte of one window ...
        y[65_536] = 1; // ... and the first of the next: one run
        y[140_000] = 9;
        y.extend_from_slice(&[1, 2, 3]);
        x[149_999] = 8;
        y[149_999] = 9;
        let a = client(&[], &[("f.bin", &x)]);
        let b = client(&[], &[("f.bin", &y)]);
        let (sa, sb) = (
            Session::open(a.path()).expect("a"),
            Session::open(b.path()).expect("b"),
        );
        let d = hex_diff(&sa, &sb, "f.bin", "f.bin", 0, 100).expect("diff");
        assert_eq!(
            d.runs,
            vec![(10, 1), (65_535, 2), (140_000, 1), (149_999, 4)]
        );
        assert!(d.complete);
        assert_eq!((d.a_size, d.b_size), (150_000, 150_003));
        let first = hex_diff(&sa, &sb, "f.bin", "f.bin", 0, 2).expect("diff");
        assert_eq!(first.runs, vec![(10, 1), (65_535, 2)]);
        assert!(!first.complete);
        let rest = hex_diff(&sa, &sb, "f.bin", "f.bin", first.next_offset, 2).expect("diff");
        assert_eq!(rest.runs, vec![(140_000, 1), (149_999, 4)]);
        assert!(rest.complete);
        let same = hex_diff(&sa, &sa, "f.bin", "f.bin", 0, 5).expect("same");
        assert!(same.runs.is_empty() && same.complete);
    }
    #[test]
    fn sums_diff_names_the_packs_whose_checksum_differs() {
        let a = client(
            &[],
            &[
                ("A.pak", b"same"),
                ("B.pak", b"abcd"),
                ("C.pak", b"x"),
                ("only.pak", b"1"),
                ("t.txt", b"q"),
            ],
        );
        let b = client(
            &[],
            &[
                ("A.pak", b"same"),
                ("B.pak", b"abce"),
                ("C.pak", b"xyz"),
                ("t.txt", b"r"),
            ],
        );
        let (sa, sb) = (
            Session::open(a.path()).expect("a"),
            Session::open(b.path()).expect("b"),
        );
        let d = sums_diff(&sa, &sb, "", 0, SUMS_BUDGET_BYTES).expect("sums");
        assert_eq!(d.identical, ["A.pak"]);
        assert_eq!(d.different, ["B.pak", "C.pak"]);
        assert_eq!((d.checked, d.remaining), (3, 0));
        // a small budget stops after a file; the next call continues
        let first = sums_diff(&sa, &sb, "", 0, 1).expect("first");
        assert_eq!((first.checked, first.remaining), (1, 2));
        let rest = sums_diff(&sa, &sb, "", first.checked, 1).expect("rest");
        assert_eq!(rest.checked + first.checked, 3 - rest.remaining);
    }
}
