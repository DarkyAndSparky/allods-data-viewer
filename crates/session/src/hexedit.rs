//! Editing a copy: byte replacements are written to a new file, the original is never opened for
//! writing. Edits keep the size (no bytes are inserted or removed), so every offset stays valid.

use crate::{Session, SessionError, Target};
use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// The most bytes all edits of one copy may replace.
pub const MAX_EDIT_BYTES: usize = 16 * 1024 * 1024;
/// The most edits of one copy.
pub const MAX_EDITS: usize = 100_000;

/// New bytes for the range that starts at `offset`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// First byte replaced.
    pub offset: u64,
    /// The bytes written there (the range is as long as this).
    pub bytes: Vec<u8>,
}

/// What a saved copy holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Saved {
    /// Size of the copy (the same as the original).
    pub bytes: u64,
    /// Number of edits applied.
    pub edits: usize,
}

/// Where the bytes of the original come from.
#[derive(Debug, Clone, Copy)]
pub enum CopySource<'a> {
    /// A loose file; it is copied by the operating system and never read whole into memory.
    File(&'a Path),
    /// Bytes already in memory (an archive entry).
    Bytes(&'a [u8]),
}

/// `0x10=DE AD` as an edit: an offset (decimal or `0x`), `=`, hexadecimal digits (spaces allowed).
///
/// # Errors
///
/// Fails for a missing `=`, a bad offset or an odd or non-hexadecimal byte text.
pub fn parse_set(text: &str) -> Result<Edit, String> {
    let (at, hex) = text
        .split_once('=')
        .ok_or_else(|| format!("`{text}`: write OFFSET=HEXBYTES, for example 0x10=DEAD"))?;
    let at = at.trim().replace('_', "");
    let offset = match at.strip_prefix("0x").or_else(|| at.strip_prefix("0X")) {
        Some(h) => u64::from_str_radix(h, 16),
        None => at.parse(),
    }
    .map_err(|_| format!("`{at}` is not an offset (decimal or 0x hexadecimal)"))?;
    let digits: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
    if digits.is_empty()
        || !digits.len().is_multiple_of(2)
        || !digits.chars().all(|c| c.is_ascii_hexdigit())
    {
        return Err(format!("`{hex}` is not whole hexadecimal bytes"));
    }
    let bytes = (0..digits.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&digits[i..i + 2], 16).unwrap_or(0))
        .collect();
    Ok(Edit { offset, bytes })
}

/// Checks that the edits fit a resource of `size` bytes and the limits.
///
/// # Errors
///
/// Names the first edit that is empty, runs past the end, or exceeds a limit.
pub fn validate(size: u64, edits: &[Edit]) -> Result<(), String> {
    if edits.len() > MAX_EDITS {
        return Err(format!("more than {MAX_EDITS} edits"));
    }
    let mut total = 0usize;
    for (i, e) in edits.iter().enumerate() {
        if e.bytes.is_empty() {
            return Err(format!("edit {}: no bytes", i + 1));
        }
        total += e.bytes.len();
        let end = e.offset.checked_add(e.bytes.len() as u64);
        if end.is_none_or(|end| end > size) {
            return Err(format!(
                "edit {} (0x{:X}, {} bytes) runs past the end of the {size}-byte resource; an edit never changes the size",
                i + 1,
                e.offset,
                e.bytes.len()
            ));
        }
    }
    if total > MAX_EDIT_BYTES {
        return Err(format!("more than {MAX_EDIT_BYTES} edited bytes"));
    }
    Ok(())
}

/// `Name.ext` becomes `Name_chg.ext`, a name without an extension `Name_chg`.
#[must_use]
pub fn copy_name(name: &str) -> String {
    match name.rfind('.') {
        Some(dot) if dot > 0 => format!("{}_chg{}", &name[..dot], &name[dot..]),
        _ => format!("{name}_chg"),
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

/// Writes the original with `edits` applied to `dest`. The destination is built beside itself and
/// renamed into place, so a failure leaves nothing half-written; an existing destination is
/// refused unless `overwrite`, and the original itself is always refused.
///
/// # Errors
///
/// Fails for bad edits, the original as destination, an existing destination, or an I/O error.
pub fn write_copy(
    source: CopySource<'_>,
    dest: &Path,
    edits: &[Edit],
    overwrite: bool,
) -> Result<Saved, String> {
    let fail = |e: std::io::Error| format!("{}: {e}", dest.display());
    let size = match source {
        CopySource::File(p) => std::fs::metadata(p)
            .map_err(|e| format!("{}: {e}", p.display()))?
            .len(),
        CopySource::Bytes(b) => b.len() as u64,
    };
    validate(size, edits)?;
    if let CopySource::File(p) = source
        && same_file(p, dest)
    {
        return Err("the destination is the original file; a copy never replaces it".to_owned());
    }
    if dest.exists() && !overwrite {
        return Err(format!(
            "{} already exists; choose another name",
            dest.display()
        ));
    }
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or("the destination has no file name")?;
    let tmp: PathBuf = dest.with_file_name(format!(".{name}.adv-tmp"));
    let result = (|| -> Result<(), String> {
        match source {
            CopySource::File(p) => {
                std::fs::copy(p, &tmp).map_err(|e| format!("{}: {e}", p.display()))?;
            }
            CopySource::Bytes(b) => std::fs::write(&tmp, b).map_err(fail)?,
        }
        let mut f: File = OpenOptions::new().write(true).open(&tmp).map_err(fail)?;
        for e in edits {
            f.seek(SeekFrom::Start(e.offset)).map_err(fail)?;
            f.write_all(&e.bytes).map_err(fail)?;
        }
        f.flush().map_err(fail)?;
        drop(f);
        std::fs::rename(&tmp, dest).map_err(fail)
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(Saved {
        bytes: size,
        edits: edits.len(),
    })
}

/// Writes `len` bytes of the original from `offset` to `dest` (cutting a piece out). Same rules as
/// [`write_copy`]: a temporary name, a rename, never the original, nothing existing unless `overwrite`.
///
/// # Errors
///
/// Fails when the range is empty or past the end, the destination is the original or exists, or on I/O.
pub fn write_slice(
    source: CopySource<'_>,
    offset: u64,
    len: u64,
    dest: &Path,
    overwrite: bool,
) -> Result<u64, String> {
    use std::io::Read;
    let fail = |e: std::io::Error| format!("{}: {e}", dest.display());
    let size = match source {
        CopySource::File(p) => std::fs::metadata(p)
            .map_err(|e| format!("{}: {e}", p.display()))?
            .len(),
        CopySource::Bytes(b) => b.len() as u64,
    };
    if len == 0 || offset.checked_add(len).is_none_or(|end| end > size) {
        return Err(format!(
            "the range 0x{offset:X} +{len} is empty or past the end of the {size}-byte resource"
        ));
    }
    if let CopySource::File(p) = source
        && same_file(p, dest)
    {
        return Err("the destination is the original file; a piece never replaces it".to_owned());
    }
    if dest.exists() && !overwrite {
        return Err(format!(
            "{} already exists; choose another name",
            dest.display()
        ));
    }
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or("the destination has no file name")?;
    let tmp: PathBuf = dest.with_file_name(format!(".{name}.adv-tmp"));
    let result = (|| -> Result<(), String> {
        let mut out = File::create(&tmp).map_err(fail)?;
        match source {
            CopySource::File(p) => {
                let mut f = File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
                f.seek(SeekFrom::Start(offset)).map_err(fail)?;
                std::io::copy(&mut f.take(len), &mut out).map_err(fail)?;
            }
            CopySource::Bytes(b) => {
                let start = usize::try_from(offset).map_err(|e| e.to_string())?;
                let end = usize::try_from(offset + len).map_err(|e| e.to_string())?;
                out.write_all(&b[start..end]).map_err(fail)?;
            }
        }
        out.flush().map_err(fail)?;
        drop(out);
        std::fs::rename(&tmp, dest).map_err(fail)
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(len)
}

/// How much of the start of a resource [`Session::hex_carve`] looks at.
pub const CARVE_SCAN_BYTES: usize = 16 * 1024 * 1024;

impl Session {
    /// Finds files embedded in the first [`CARVE_SCAN_BYTES`] of a resource by their signatures
    /// (see [`adv_core::hexsearch::carve`]).
    ///
    /// # Errors
    ///
    /// The same as [`Session::read`] for an entry; a directory is refused.
    pub fn hex_carve(
        &self,
        vpath: &str,
        max_len: usize,
        limit: usize,
    ) -> Result<Vec<adv_core::hexsearch::Carved>, SessionError> {
        let data = match self.resolve(vpath)? {
            Target::Fs(path) if path.is_file() => {
                use std::io::Read;
                let mut buf = Vec::new();
                File::open(&path)
                    .and_then(|f| f.take(CARVE_SCAN_BYTES as u64).read_to_end(&mut buf))
                    .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))?;
                buf
            }
            Target::Fs(_) => return Err(SessionError::WrongKind(vpath.to_string())),
            Target::Pak { .. } => {
                let mut d = self.read(vpath)?;
                d.truncate(CARVE_SCAN_BYTES);
                d
            }
        };
        Ok(adv_core::hexsearch::carve(&data, max_len, limit))
    }

    /// Writes a byte range of a resource to `dest` (see [`write_slice`]).
    ///
    /// # Errors
    ///
    /// The same as [`Session::save_copy`].
    pub fn save_range(
        &self,
        vpath: &str,
        offset: u64,
        len: u64,
        dest: &Path,
        overwrite: bool,
    ) -> Result<u64, SessionError> {
        let failed = SessionError::Failed;
        match self.resolve(vpath)? {
            Target::Fs(path) if path.is_file() => {
                write_slice(CopySource::File(&path), offset, len, dest, overwrite).map_err(failed)
            }
            Target::Fs(_) => Err(SessionError::WrongKind(vpath.to_string())),
            Target::Pak { .. } => {
                let data = self.read(vpath)?;
                write_slice(CopySource::Bytes(&data), offset, len, dest, overwrite).map_err(failed)
            }
        }
    }

    /// Saves a copy of a resource with `edits` applied to `dest` (see [`write_copy`]). A loose file is
    /// copied as it is; an archive entry is decoded first, so the copy is a plain file.
    ///
    /// # Errors
    ///
    /// The same as [`Session::read`] for an entry, and those of [`write_copy`].
    pub fn save_copy(
        &self,
        vpath: &str,
        dest: &Path,
        edits: &[Edit],
        overwrite: bool,
    ) -> Result<Saved, SessionError> {
        let failed = SessionError::Failed;
        match self.resolve(vpath)? {
            Target::Fs(path) if path.is_file() => {
                write_copy(CopySource::File(&path), dest, edits, overwrite).map_err(failed)
            }
            Target::Fs(_) => Err(SessionError::WrongKind(vpath.to_string())),
            Target::Pak { .. } => {
                let data = self.read(vpath)?;
                write_copy(CopySource::Bytes(&data), dest, edits, overwrite).map_err(failed)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_set_reads_offsets_and_bytes() {
        let e = parse_set("0x10=DE ad BE ef").expect("parse");
        assert_eq!((e.offset, e.bytes), (16, vec![0xDE, 0xAD, 0xBE, 0xEF]));
        assert_eq!(parse_set("7=00").expect("dec").offset, 7);
        for bad in ["10", "x=00", "1=", "1=0", "1=zz"] {
            assert!(parse_set(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn validate_refuses_edits_that_change_the_size() {
        let e = |o, n: usize| Edit {
            offset: o,
            bytes: vec![0; n],
        };
        assert!(validate(8, &[e(4, 4)]).is_ok());
        assert!(
            validate(8, &[e(5, 4)])
                .unwrap_err()
                .contains("past the end")
        );
        assert!(validate(8, &[e(0, 0)]).is_err());
        assert!(validate(8, &[e(u64::MAX, 2)]).is_err());
    }

    #[test]
    fn copy_name_goes_before_the_last_extension() {
        assert_eq!(copy_name("Model.bin"), "Model_chg.bin");
        assert_eq!(copy_name("a.(Texture).bin"), "a.(Texture)_chg.bin");
        assert_eq!(copy_name("README"), "README_chg");
        assert_eq!(copy_name(".hidden"), ".hidden_chg");
    }

    #[test]
    fn a_copy_is_patched_and_the_original_stays() {
        let dir = tempfile::tempdir().expect("tmp");
        let src = dir.path().join("a.bin");
        std::fs::write(&src, [1u8, 2, 3, 4, 5, 6]).expect("write");
        let dest = dir.path().join("a_chg.bin");
        let edits = [Edit {
            offset: 2,
            bytes: vec![9, 9],
        }];
        let saved = write_copy(CopySource::File(&src), &dest, &edits, false).expect("copy");
        assert_eq!((saved.bytes, saved.edits), (6, 1));
        assert_eq!(std::fs::read(&dest).expect("read"), [1, 2, 9, 9, 5, 6]);
        assert_eq!(std::fs::read(&src).expect("read"), [1, 2, 3, 4, 5, 6]);
        // never over the original, never over an existing file without asking
        assert!(
            write_copy(CopySource::File(&src), &src, &edits, true)
                .unwrap_err()
                .contains("original")
        );
        assert!(
            write_copy(CopySource::File(&src), &dest, &edits, false)
                .unwrap_err()
                .contains("exists")
        );
        assert!(write_copy(CopySource::File(&src), &dest, &edits, true).is_ok());
        // bytes in memory (an archive entry); no temporary file stays behind
        let d2 = dir.path().join("e_chg.bin");
        write_copy(
            CopySource::Bytes(&[0, 0, 0]),
            &d2,
            &[Edit {
                offset: 1,
                bytes: vec![7],
            }],
            false,
        )
        .expect("bytes");
        assert_eq!(std::fs::read(&d2).expect("read"), [0, 7, 0]);
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .expect("dir")
            .map(|e| e.expect("e").file_name())
            .collect();
        assert!(
            names
                .iter()
                .all(|n| !n.to_string_lossy().ends_with(".adv-tmp")),
            "{names:?}"
        );
        // a bad edit leaves nothing
        let d3 = dir.path().join("x.bin");
        assert!(
            write_copy(
                CopySource::File(&src),
                &d3,
                &[Edit {
                    offset: 5,
                    bytes: vec![1, 2]
                }],
                false
            )
            .is_err()
        );
        assert!(!d3.exists());
    }
    #[test]
    fn a_piece_is_cut_out_of_the_original() {
        let dir = tempfile::tempdir().expect("tmp");
        let src = dir.path().join("p.bin");
        std::fs::write(&src, [0u8, 1, 2, 3, 4, 5]).expect("write");
        let out = dir.path().join("piece.bin");
        assert_eq!(
            write_slice(CopySource::File(&src), 2, 3, &out, false),
            Ok(3)
        );
        assert_eq!(std::fs::read(&out).expect("read"), [2, 3, 4]);
        assert!(write_slice(CopySource::File(&src), 4, 3, &out, true).is_err());
        assert!(write_slice(CopySource::File(&src), 0, 0, &out, true).is_err());
        assert!(
            write_slice(CopySource::File(&src), 0, 1, &out, false).is_err(),
            "exists"
        );
        assert!(
            write_slice(CopySource::File(&src), 0, 1, &src, true)
                .unwrap_err()
                .contains("original")
        );
        assert_eq!(std::fs::read(&src).expect("orig"), [0, 1, 2, 3, 4, 5]);
        let b = dir.path().join("b.bin");
        assert_eq!(
            write_slice(CopySource::Bytes(&[9, 8, 7]), 1, 2, &b, false),
            Ok(2)
        );
        assert_eq!(std::fs::read(&b).expect("read"), [8, 7]);
    }
}
