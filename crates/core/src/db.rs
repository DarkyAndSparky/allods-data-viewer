//! Resource databases (`.bin`), V2 layouts for x86 and x64 clients.
//!
//! Only the container is read: version buffer, the metadata tables (resource names,
//! struct names), the position of the data image and the pointer-fix table. The data
//! image itself (a raw memory dump of C++ objects) is not decoded. The layout is
//! documented in `docs/formats/bin-db.md`.

use crate::error::{Error, Result};
use crate::limits::Limits;
use crate::pak::looks_like_zlib;
use flate2::read::ZlibDecoder;
use std::io::Read;

const MAX_BUCKETS: usize = 1 << 20;

/// One named resource (a `.xdb`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbFile {
    /// Resource name, for example `Maps/Domination02/MapResource.xdb`.
    pub name: String,
    /// Database id; it is the byte offset of the root object in the data image.
    pub db_id: u64,
}

/// A parsed database (metadata only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Database {
    /// The 12 byte version buffer.
    pub version: [u8; 12],
    /// Struct names without the `struct NDb::` prefix.
    pub structs: Vec<String>,
    /// Named resources, sorted by database id.
    pub files: Vec<DbFile>,
    /// Range of the data image inside the inflated payload.
    pub data: std::ops::Range<usize>,
    /// Number of pointer-fix entries.
    pub fix_count: usize,
    /// Position of the first fix entry inside the payload.
    pub fixes_at: usize,
    /// Pointer width of this V2 database (4 for x86, 8 for x64).
    pub pointer_size: usize,
    /// Size of one pointer-fix entry (twice the pointer width).
    pub fix_entry_size: usize,
    /// Names of the referenced `.pak` files (chunk 6), when present.
    pub packs: Vec<String>,
}

fn i32_at(d: &[u8], pos: usize) -> Result<i32> {
    d.get(
        pos..pos
            .checked_add(4)
            .ok_or_else(|| Error::format("offset overflow"))?,
    )
    .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    .ok_or_else(|| Error::format(format!("read past end at {pos}")))
}

fn i64_at(d: &[u8], pos: usize) -> Result<i64> {
    d.get(
        pos..pos
            .checked_add(8)
            .ok_or_else(|| Error::format("offset overflow"))?,
    )
    .map(|b| {
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        i64::from_le_bytes(a)
    })
    .ok_or_else(|| Error::format(format!("read past end at {pos}")))
}

/// Resolves a field-relative offset: the target is `field + rel`.
fn target(field: usize, rel: i32) -> Result<usize> {
    usize::try_from(field as i64 + i64::from(rel)).map_err(|_| Error::format("negative target"))
}

pub(crate) fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn count(value: i32, what: &str, limits: &Limits) -> Result<usize> {
    let n = usize::try_from(value).map_err(|_| Error::format(format!("negative {what} count")))?;
    if n > MAX_BUCKETS.max(usize::try_from(limits.max_entries).unwrap_or(usize::MAX)) {
        return Err(Error::limit(format!("{what} count {n} too large")));
    }
    Ok(n)
}

/// Inflates a database file (a zlib stream) with the size limit applied.
///
/// # Errors
///
/// Fails on I/O errors, zlib errors, or when the inflated size exceeds the limit.
pub fn inflate_db(mut input: impl Read, limits: &Limits) -> Result<Vec<u8>> {
    let cap = limits.max_entry_size;
    let mut raw = Vec::new();
    (&mut input).take(cap + 1).read_to_end(&mut raw)?;
    if raw.len() as u64 > cap {
        return Err(Error::limit("database file too large"));
    }
    if !looks_like_zlib(&raw) {
        return Err(Error::format("database is not a zlib stream"));
    }
    let mut out = Vec::new();
    ZlibDecoder::new(raw.as_slice())
        .take(cap + 1)
        .read_to_end(&mut out)
        .map_err(|e| Error::format(format!("zlib: {e}")))?;
    if out.len() as u64 > cap {
        return Err(Error::limit("inflated database too large"));
    }
    Ok(out)
}

/// Layout of a resource database, told apart from its first bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// 32-bit chunks starting at offset 0 (Cloud Pirates, client 10.0); see [`crate::db32`].
    Bits32,
    /// 32-bit V2 layout (clients 15.0–16.x).
    V2_32,
    /// 64-bit V2 layout (clients 17.0+).
    V2,
    /// Anything that does not match a known database container layout.
    Unsupported,
}

/// Classifies a database from its first bytes without inflating all of it.
///
/// `raw` is the file as stored (zlib stream or plain). Only the first 48 bytes are inflated,
/// so this is cheap even for a file that inflates to hundreds of megabytes.
#[must_use]
pub fn probe_layout(raw: &[u8]) -> Layout {
    let mut head = Vec::with_capacity(48);
    if looks_like_zlib(raw) {
        if ZlibDecoder::new(raw)
            .take(48)
            .read_to_end(&mut head)
            .is_err()
        {
            return Layout::Unsupported;
        }
    } else {
        head.extend_from_slice(raw.get(..48.min(raw.len())).unwrap_or_default());
    }
    let word = |at: usize| -> Option<i32> {
        let b = head.get(at..at.checked_add(4)?)?;
        Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    if word(0) == Some(0) && word(4) == Some(8) {
        return Layout::Bits32;
    }
    if word(12) != Some(2) {
        return Layout::Unsupported;
    }

    // V2 x86: 12-byte version, then (id:u32, size:u32), then five
    // (relative offset, count) pairs. The third pair is the struct-name table.
    let x86_size = word(16).and_then(|n| usize::try_from(n).ok());
    let x86_structs = word(40);
    let x86_size_ok = x86_size.is_some_and(|n| n >= 40);
    // The x86 struct-name count is at absolute offset 40. Do not fall
    // back to the low 32 bits of the chunk size: a valid x64 header has the
    // same low word and would otherwise be misclassified as x86.
    let x86_ok = x86_size_ok && x86_structs.is_some_and(|n| (1..=5000).contains(&n));

    // V2 x64: chunk size is u64 and the metadata directory starts at 24.
    // Revisions 1147+ moved the struct table to pair 1 and removed file names.
    let x64_size = head.get(16..24).map(|b| {
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        u64::from_le_bytes(a)
    });
    let x64_structs = word(44);
    let x64_shifted =
        word(36).is_some_and(|n| (1..=5000).contains(&n)) && x64_structs == Some(65_521);
    let x64_size_ok = x64_size.is_some_and(|n| n >= 40 && n <= i32::MAX as u64);
    let x64_ok = x64_size_ok
        && (x64_structs.is_some_and(|n| (1..=5000).contains(&n))
            || x64_shifted
            || x64_size.is_some_and(|n| n > head.len().saturating_sub(24) as u64));

    // x86 stores a 32-bit chunk size followed by a directory whose third
    // pair contains the struct count. In compact/synthetic files the first
    // directory offset can be zero, making the same bytes look like a small
    // x64 size. Prefer the x86 candidate when its struct count is plausible
    // and the x64 struct-table positions are not.
    let x64_struct_count = x64_structs.is_some_and(|n| (1..=5000).contains(&n));
    if x86_ok && !x64_struct_count && !x64_shifted {
        Layout::V2_32
    } else if x64_ok {
        Layout::V2
    } else if x86_ok {
        Layout::V2_32
    } else {
        Layout::Unsupported
    }
}

/// Recognises a resource database by its V2 chunk framing, with a legacy-buffer fallback.
/// Returns the 12 version bytes; unknown version buffers are accepted when the framing is valid.
#[must_use]
pub fn db_signature(data: &[u8]) -> Option<[u8; 12]> {
    let mut head = [0u8; 12];
    if looks_like_zlib(data) {
        ZlibDecoder::new(data).read_exact(&mut head).ok()?;
    } else {
        head.copy_from_slice(data.get(..12)?);
    }

    // Keep recognising the historical V2 buffer used by existing clients/tools,
    // including intentionally truncated database headers in archives.
    if head[1..8] == [0x02, 0x2e, 0x59, 0x73, 0x04, 0x00, 0x00] {
        return Some(head);
    }
    matches!(probe_layout(data), Layout::V2_32 | Layout::V2).then_some(head)
}

/// True when every entry of the table is a `struct NDb::` name.
fn structs_are_names(meta: &[u8], (at, n): (usize, usize), pointer_size: usize) -> bool {
    let stride = 8 + pointer_size;
    (0..n).all(|i| {
        let Some(e) = i.checked_mul(stride).and_then(|v| at.checked_add(v)) else {
            return false;
        };
        let (Some(rel), Some(size)) = (i32_at(meta, e).ok(), i32_at(meta, e + 4).ok()) else {
            return false;
        };
        let (Ok(t), Ok(size)) = (target(e, rel), usize::try_from(size)) else {
            return false;
        };
        t.checked_add(size)
            .and_then(|end| meta.get(t..end))
            .is_some_and(|b| b.starts_with(b"struct NDb::"))
    })
}

/// Reads the struct names and the bucketed resource names from the two directory tables.
fn read_tables(
    meta: &[u8],
    (files_at, files_n): (usize, usize),
    (structs_at, structs_n): (usize, usize),
    pointer_size: usize,
    limits: &Limits,
) -> Result<(Vec<String>, Vec<DbFile>)> {
    let stride = 8 + pointer_size;
    // Struct names.
    let mut structs = Vec::with_capacity(structs_n);
    for i in 0..structs_n {
        let e = structs_at
            .checked_add(
                i.checked_mul(stride)
                    .ok_or_else(|| Error::format("overflow"))?,
            )
            .ok_or_else(|| Error::format("overflow"))?;
        let rel = i32_at(meta, e)?;
        let size =
            usize::try_from(i32_at(meta, e + 4)?).map_err(|_| Error::format("bad name size"))?;
        let at = target(e, rel)?;
        let raw = meta
            .get(
                at..at
                    .checked_add(size)
                    .ok_or_else(|| Error::format("name overflow"))?,
            )
            .ok_or_else(|| Error::format("struct name runs past end"))?;
        let raw = raw.split(|&b| b == 0).next().unwrap_or(raw);
        let name = String::from_utf8_lossy(raw);
        structs.push(
            name.strip_prefix("struct NDb::")
                .unwrap_or(&name)
                .to_owned(),
        );
    }

    // Resource names, bucketed.
    let mut files = Vec::new();
    for b in 0..files_n {
        let bucket = files_at + b * 8;
        let rel = i32_at(meta, bucket)?;
        let n = count(i32_at(meta, bucket + 4)?, "bucket", limits)?;
        if n == 0 {
            continue;
        }
        let recs = target(bucket, rel)?;
        for r in 0..n {
            if files.len() as u64 >= limits.max_entries {
                return Err(Error::limit("too many resources"));
            }
            let rec = recs
                .checked_add(
                    r.checked_mul(stride)
                        .ok_or_else(|| Error::format("overflow"))?,
                )
                .ok_or_else(|| Error::format("overflow"))?;
            let rel = i32_at(meta, rec)?;
            let size = usize::try_from(i32_at(meta, rec + 4)?)
                .ok()
                .filter(|s| *s >= 9)
                .ok_or_else(|| Error::format("bad name block size"))?;
            let db_id = pointer_at(meta, rec + 8, pointer_size)?;
            let blk = target(rec, rel)?;
            let stored = i32_at(meta, blk + 4)? as u32;
            let name_at = blk + 8;
            let name = meta
                .get(
                    name_at
                        ..name_at
                            .checked_add(size - 9)
                            .ok_or_else(|| Error::format("name overflow"))?,
                )
                .ok_or_else(|| Error::format("resource name runs past end"))?;
            if adler32(name) != stored {
                return Err(Error::format(format!(
                    "checksum mismatch for resource at {name_at}"
                )));
            }
            files.push(DbFile {
                name: String::from_utf8_lossy(name).into_owned(),
                db_id,
            });
        }
    }
    Ok((structs, files))
}

/// Parses an inflated V2 x86 or x64 database.
///
/// # Errors
///
/// [`Error::Format`] for anything that does not follow the layout, [`Error::Limit`] for
/// absurd counts.
pub fn parse_db(d: &[u8], limits: &Limits) -> Result<Database> {
    let pointer_size = match probe_layout(d) {
        Layout::V2_32 => 4,
        Layout::V2 => 8,
        _ => return Err(Error::format("not a supported V2 resource database")),
    };
    parse_db_with_pointer_size(d, pointer_size, limits)
}

/// Reads a pointer-sized unsigned value from a V2 metadata/chunk field.
fn pointer_at(d: &[u8], pos: usize, pointer_size: usize) -> Result<u64> {
    match pointer_size {
        4 => {
            let b = d
                .get(
                    pos..pos
                        .checked_add(4)
                        .ok_or_else(|| Error::format("offset overflow"))?,
                )
                .ok_or_else(|| Error::format(format!("read past end at {pos}")))?;
            Ok(u64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])))
        }
        8 => u64::try_from(i64_at(d, pos)?)
            .map_err(|_| Error::format("negative pointer-sized value")),
        _ => Err(Error::format("invalid V2 pointer width")),
    }
}

/// Parses an inflated V2 database using the architecture's pointer width.
///
/// x86 uses 32-bit chunk sizes, DbIds and fix entries; x64 uses 64-bit values.
/// The 12-byte version buffer is deliberately opaque: it is not a stable version signature.
fn parse_db_with_pointer_size(d: &[u8], pointer_size: usize, limits: &Limits) -> Result<Database> {
    if !matches!(pointer_size, 4 | 8) || d.len() < 12 + 4 + pointer_size {
        return Err(Error::format("database too short"));
    }
    let mut version = [0u8; 12];
    version.copy_from_slice(&d[..12]);

    // Chunk 2: metadata.
    if i32_at(d, 12)? != 2 {
        return Err(Error::format(
            "first chunk is not the metadata chunk (id 2)",
        ));
    }
    let meta_size = usize::try_from(pointer_at(d, 16, pointer_size)?)
        .map_err(|_| Error::format("bad metadata size"))?;
    let blob = 12 + 4 + pointer_size;
    let blob_end = blob
        .checked_add(meta_size)
        .filter(|e| *e <= d.len())
        .ok_or_else(|| Error::format("metadata chunk runs past end"))?;
    if meta_size < 5 * 8 {
        return Err(Error::format("metadata directory is truncated"));
    }
    let meta = &d[..blob_end];

    let dir = |i: usize| -> Result<(usize, usize)> {
        let field = blob + i * 8;
        let rel = i32_at(meta, field)?;
        let n = count(i32_at(meta, field + 4)?, "table", limits)?;
        Ok((target(field, rel)?, n))
    };
    // V2 revisions through 17.0 keep names in pair 1 and structs in pair 2.
    // Revision 1147+ moved the struct table to pair 1 and removed the file-name table.
    let (one, two) = (dir(1)?, dir(2)?);
    let (structs, mut files) = match read_tables(meta, one, two, pointer_size, limits) {
        Ok(t) => t,
        Err(first) => match read_tables(meta, (0, 0), one, pointer_size, limits) {
            Ok(t)
                if !t.0.is_empty()
                    && t.0.iter().all(|n| !n.starts_with("struct "))
                    && structs_are_names(meta, one, pointer_size) =>
            {
                t
            }
            _ => return Err(first),
        },
    };
    files.sort_by_key(|f| f.db_id);

    // Chunk 3: data image.
    let mut pos = blob_end;
    if i32_at(d, pos)? != 3 {
        return Err(Error::format("chunk 3 (data) expected after metadata"));
    }
    let data_size = usize::try_from(pointer_at(d, pos + 4, pointer_size)?)
        .map_err(|_| Error::format("bad data size"))?;
    let data_start = pos
        .checked_add(4 + pointer_size)
        .ok_or_else(|| Error::format("offset overflow"))?;
    let data_end = data_start
        .checked_add(data_size)
        .filter(|e| *e <= d.len())
        .ok_or_else(|| Error::format("data chunk runs past end"))?;
    pos = data_end;

    // Chunk 4: size is the number of pointer-fix entries, not the byte count.
    if i32_at(d, pos)? != 4 {
        return Err(Error::format("chunk 4 (fixes) expected after data"));
    }
    let fix_count = usize::try_from(pointer_at(d, pos + 4, pointer_size)?)
        .map_err(|_| Error::format("bad fix count"))?;
    if fix_count as u64 > limits.max_fixes {
        return Err(Error::limit("V2 fix count exceeds the limit"));
    }
    let fix_entry_size = pointer_size * 2;
    let fixes_at = pos
        .checked_add(4 + pointer_size)
        .ok_or_else(|| Error::format("offset overflow"))?;
    pos = fix_count
        .checked_mul(fix_entry_size)
        .and_then(|n| n.checked_add(fixes_at))
        .filter(|e| *e <= d.len())
        .ok_or_else(|| Error::format("fixes chunk runs past end"))?;

    // Optional chunks 5 and 6.
    let mut packs = Vec::new();
    if pos < d.len() {
        if i32_at(d, pos)? != 5 {
            return Err(Error::format("chunk 5 expected after fixes"));
        }
        let n = usize::try_from(pointer_at(d, pos + 4, pointer_size)?)
            .map_err(|_| Error::format("bad pak-ref count"))?;
        if n as u64 > limits.max_entries {
            return Err(Error::limit("pak-ref count exceeds the limit"));
        }
        pos = n
            .checked_mul(pointer_size)
            .and_then(|b| b.checked_add(pos + 4 + pointer_size))
            .filter(|e| *e <= d.len())
            .ok_or_else(|| Error::format("pak refs run past end"))?;
        if pos < d.len() {
            if i32_at(d, pos)? != 6 {
                return Err(Error::format("chunk 6 expected after chunk 5"));
            }
            let n = usize::try_from(pointer_at(d, pos + 4, pointer_size)?)
                .map_err(|_| Error::format("bad pack count"))?;
            if n as u64 > limits.max_entries {
                return Err(Error::limit("pack count exceeds the limit"));
            }
            pos = pos
                .checked_add(4 + pointer_size)
                .ok_or_else(|| Error::format("offset overflow"))?;
            for _ in 0..n {
                let len = usize::try_from(pointer_at(d, pos, pointer_size)?)
                    .map_err(|_| Error::format("bad pack name length"))?;
                if !len.is_multiple_of(2) {
                    return Err(Error::format("pack name has an odd UTF-16 byte length"));
                }
                let start = pos
                    .checked_add(pointer_size)
                    .ok_or_else(|| Error::format("offset overflow"))?;
                let end = start
                    .checked_add(len)
                    .filter(|e| *e <= d.len())
                    .ok_or_else(|| Error::format("pack name runs past end"))?;
                let raw = &d[start..end];
                let units: Vec<u16> = raw
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_le_bytes(*c))
                    .collect();
                packs.push(String::from_utf16_lossy(&units));
                pos = end;
            }
        }
    }

    Ok(Database {
        version,
        structs,
        files,
        data: data_start..data_end,
        fix_count,
        fixes_at,
        pointer_size,
        fix_entry_size,
        packs,
    })
}

impl Database {
    /// Struct type name of each object whose pointer-fix entry carries a type tag.
    ///
    /// A Type or Generic fix (low bits 2 or 3) whose address is the object's
    /// database id and whose value is an index into [`Database::structs`].
    #[must_use]
    pub fn type_tags<'a>(&'a self, payload: &[u8]) -> std::collections::HashMap<u64, &'a str> {
        let mut out = std::collections::HashMap::new();
        for i in 0..self.fix_count {
            let Some(at) = i
                .checked_mul(self.fix_entry_size)
                .and_then(|n| self.fixes_at.checked_add(n))
            else {
                break;
            };
            let (Ok(data), Ok(value)) = (
                pointer_at(payload, at, self.pointer_size),
                pointer_at(payload, at + self.pointer_size, self.pointer_size),
            ) else {
                break;
            };
            // Type and Generic fixes carry the struct-table index in their value word.
            if !matches!(data & 3, 2 | 3) {
                continue;
            }
            let addr = (data >> 3).wrapping_mul(self.pointer_size as u64);
            if let Some(s) = usize::try_from(value)
                .ok()
                .and_then(|v| self.structs.get(v))
            {
                out.insert(addr, s.as_str());
            }
        }
        out
    }
}

/// Fields of an `NDb::Texture` object (layout verified on 1122 objects, see `docs/formats/bin-db.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureRecord {
    /// Database id of the object.
    pub db_id: u64,
    /// `TextureElementType` value (0 DXT1, 1 DXT3, 2 DXT5, 3 RGBA, 4 L8, ...).
    pub kind: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Mip level count as stored in the object.
    pub mips: u32,
}

impl Database {
    /// Texture sizes by lower-case resource name (names ending in `(Texture).xdb`) as
    /// `(width, height)`; lets a caller drop the large payload.
    #[must_use]
    pub fn texture_sizes(&self, payload: &[u8]) -> std::collections::HashMap<String, (u32, u32)> {
        let mut out = std::collections::HashMap::new();
        for f in &self.files {
            if f.name.ends_with("(Texture).xdb")
                && let Some(r) = self.texture_record(payload, f.db_id)
            {
                out.insert(f.name.to_ascii_lowercase(), (r.width, r.height));
            }
        }
        out
    }

    /// Read the texture record at `db_id`; `None` if it does not fit in the data image.
    #[must_use]
    pub fn texture_record(&self, payload: &[u8], db_id: u64) -> Option<TextureRecord> {
        // The 160-byte Texture object layout is verified for V2 x64 only.
        if self.pointer_size != 8 {
            return None;
        }
        let base = self.data.start.checked_add(usize::try_from(db_id).ok()?)?;
        let obj = payload.get(base..base.checked_add(160)?)?;
        let w = |o: usize| u32::from_le_bytes([obj[o], obj[o + 1], obj[o + 2], obj[o + 3]]);
        Some(TextureRecord {
            db_id,
            mips: w(128),
            width: w(136),
            height: w(140),
            kind: w(144),
        })
    }
}

#[cfg(test)]
pub(crate) mod testutil {
    use super::adler32;

    fn pad8(v: &mut Vec<u8>) {
        while !v.len().is_multiple_of(8) {
            v.push(0);
        }
    }

    fn put32(v: &mut [u8], at: usize, x: i32) {
        v[at..at + 4].copy_from_slice(&x.to_le_bytes());
    }

    /// Builds a compact V2 x86 database with one named resource, a type fix and pack names.
    pub fn build_x86(
        files: &[(&str, u32)],
        structs: &[&str],
        data_len: usize,
        tags: &[(u32, u32)],
    ) -> Vec<u8> {
        fn pad4(v: &mut Vec<u8>) {
            while !v.len().is_multiple_of(4) {
                v.push(0);
            }
        }
        let mut m = vec![0u8; 44]; // five directory pairs + resourceSystemVersion
        let buckets = 3usize;
        let barr = m.len();
        m.resize(barr + buckets * 8, 0);
        for b in 0..buckets {
            let mine: Vec<_> = files
                .iter()
                .filter(|(name, _)| adler32(name.as_bytes()) as usize % buckets == b)
                .collect();
            if mine.is_empty() {
                continue;
            }
            pad4(&mut m);
            let recs = m.len();
            m.resize(recs + mine.len() * 12, 0);
            for (i, (name, id)) in mine.iter().enumerate() {
                pad4(&mut m);
                let blk = m.len();
                m.extend_from_slice(&1i32.to_le_bytes());
                m.extend_from_slice(&adler32(name.as_bytes()).to_le_bytes());
                m.extend_from_slice(name.as_bytes());
                m.push(0);
                let rec = recs + i * 12;
                put32(&mut m, rec, (blk - rec) as i32);
                put32(&mut m, rec + 4, name.len() as i32 + 9);
                put32(&mut m, rec + 8, *id as i32);
            }
            put32(&mut m, barr + b * 8, (recs - (barr + b * 8)) as i32);
            put32(&mut m, barr + b * 8 + 4, mine.len() as i32);
        }
        pad4(&mut m);
        let sarr = m.len();
        m.resize(sarr + structs.len() * 12, 0);
        for (i, name) in structs.iter().enumerate() {
            let full = format!("struct NDb::{name}");
            let at = m.len();
            m.extend_from_slice(full.as_bytes());
            m.push(0);
            let e = sarr + i * 12;
            put32(&mut m, e, (at - e) as i32);
            put32(&mut m, e + 4, full.len() as i32 + 1);
        }
        pad4(&mut m);
        put32(&mut m, 8, (barr - 8) as i32);
        put32(&mut m, 12, buckets as i32);
        put32(&mut m, 16, (sarr - 16) as i32);
        put32(&mut m, 20, structs.len() as i32);

        let mut out = vec![
            0xAC, 0xF9, 0x5E, 0xCB, 0x52, 0x1B, 0x5F, 0x0B, 0xE8, 0x51, 0x92, 0xE4,
        ];
        out.extend_from_slice(&2i32.to_le_bytes());
        out.extend_from_slice(&(m.len() as i32).to_le_bytes());
        out.extend_from_slice(&m);
        out.extend_from_slice(&3i32.to_le_bytes());
        out.extend_from_slice(&(data_len as i32).to_le_bytes());
        out.resize(out.len() + data_len, 0);
        out.extend_from_slice(&4i32.to_le_bytes());
        out.extend_from_slice(&(tags.len() as i32).to_le_bytes());
        for (offset, index) in tags {
            out.extend_from_slice(&(((offset / 4) << 3) | 2).to_le_bytes());
            out.extend_from_slice(&index.to_le_bytes());
        }
        out.extend_from_slice(&5i32.to_le_bytes());
        out.extend_from_slice(&2i32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&4u32.to_le_bytes());
        let pack: Vec<u16> = "BaseLocrus.pak".encode_utf16().collect();
        out.extend_from_slice(&6i32.to_le_bytes());
        out.extend_from_slice(&1i32.to_le_bytes());
        out.extend_from_slice(&((pack.len() * 2) as i32).to_le_bytes());
        for unit in pack {
            out.extend_from_slice(&unit.to_le_bytes());
        }
        out
    }

    /// Builds a small V2 x64 database: `files` as (name, db id), `structs` names, a data
    /// image of `data_len` bytes and `tags` as (offset, struct index) type fixes.
    pub fn build(
        files: &[(&str, u64)],
        structs: &[&str],
        data_len: usize,
        tags: &[(u64, i64)],
    ) -> Vec<u8> {
        let mut m = vec![0u8; 56];
        let buckets = 3usize;
        // file table: bucket array first
        let barr = m.len();
        m.resize(barr + buckets * 8, 0);
        for b in 0..buckets {
            let mine: Vec<_> = files
                .iter()
                .filter(|(n, _)| adler32(n.as_bytes()) as usize % buckets == b)
                .collect();
            if mine.is_empty() {
                continue;
            }
            pad8(&mut m);
            let recs = m.len();
            m.resize(recs + mine.len() * 16, 0);
            for (i, (name, id)) in mine.iter().enumerate() {
                pad8(&mut m);
                let blk = m.len();
                m.extend_from_slice(&1i32.to_le_bytes());
                m.extend_from_slice(&adler32(name.as_bytes()).to_le_bytes());
                m.extend_from_slice(name.as_bytes());
                m.push(0);
                let rec = recs + i * 16;
                put32(&mut m, rec, (blk - rec) as i32);
                put32(&mut m, rec + 4, name.len() as i32 + 9);
                m[rec + 8..rec + 16].copy_from_slice(&(*id as i64).to_le_bytes());
            }
            put32(&mut m, barr + b * 8, (recs - (barr + b * 8)) as i32);
            put32(&mut m, barr + b * 8 + 4, mine.len() as i32);
        }
        pad8(&mut m);
        let sarr = m.len();
        m.resize(sarr + structs.len() * 16, 0);
        for (i, s) in structs.iter().enumerate() {
            let full = format!("struct NDb::{s}");
            let at = m.len();
            m.extend_from_slice(full.as_bytes());
            m.push(0);
            let e = sarr + i * 16;
            put32(&mut m, e, (at - e) as i32);
            put32(&mut m, e + 4, full.len() as i32 + 1);
        }
        pad8(&mut m);
        put32(&mut m, 8, (barr - 8) as i32);
        put32(&mut m, 12, buckets as i32);
        put32(&mut m, 16, (sarr - 16) as i32);
        put32(&mut m, 20, structs.len() as i32);

        let mut out = vec![
            0xCC, 0x02, 0x2E, 0x59, 0x73, 4, 0, 0, 0x9F, 0x11, 0x89, 0x26,
        ];
        out.extend_from_slice(&2i32.to_le_bytes());
        out.extend_from_slice(&(m.len() as i64).to_le_bytes());
        out.extend_from_slice(&m);
        out.extend_from_slice(&3i32.to_le_bytes());
        out.extend_from_slice(&(data_len as i64).to_le_bytes());
        out.extend(std::iter::repeat_n(0u8, data_len));
        out.extend_from_slice(&4i32.to_le_bytes());
        out.extend_from_slice(&(tags.len() as i64).to_le_bytes());
        for (off, idx) in tags {
            out.extend_from_slice(&(((off / 8) << 3) | 2).to_le_bytes());
            out.extend_from_slice(&idx.to_le_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::build;
    use super::*;

    #[test]
    fn parses_names_structs_and_tags() {
        let d = build(
            &[
                ("Maps/A/MapResource.xdb", 64),
                ("Creatures/Beast.(Texture).xdb", 0),
                ("x.xdb", 200),
            ],
            &["Texture", "MapResource"],
            256,
            &[(0, 0), (64, 1)],
        );
        let db = parse_db(&d, &Limits::default()).expect("parse");
        assert_eq!(db.version[..4], [0xCC, 0x02, 0x2E, 0x59]);
        assert_eq!(db.structs, ["Texture", "MapResource"]);
        let names: Vec<_> = db
            .files
            .iter()
            .map(|f| (f.name.as_str(), f.db_id))
            .collect();
        assert_eq!(
            names,
            [
                ("Creatures/Beast.(Texture).xdb", 0),
                ("Maps/A/MapResource.xdb", 64),
                ("x.xdb", 200)
            ]
        );
        assert_eq!(db.data.len(), 256);
        assert_eq!(db.fix_count, 2);
        assert_eq!(db.pointer_size, 8);
        assert_eq!(db.fix_entry_size, 16);
        let tags = db.type_tags(&d);
        assert_eq!(tags.get(&0), Some(&"Texture"));
        assert_eq!(tags.get(&64), Some(&"MapResource"));
        assert!(db.packs.is_empty());
    }

    #[test]
    fn parses_v2_x86_database_and_pointer_sized_fix_entries() {
        let d = testutil::build_x86(
            &[("Maps/Test/MapResource.xdb", 8)],
            &["MapResource"],
            64,
            &[(8, 0)],
        );
        assert_eq!(probe_layout(&d), Layout::V2_32);
        let db = parse_db(&d, &Limits::default()).expect("parse x86 V2");
        assert_eq!(db.pointer_size, 4);
        assert_eq!(db.fix_entry_size, 8);
        assert_eq!(db.files[0].name, "Maps/Test/MapResource.xdb");
        assert_eq!(db.files[0].db_id, 8);
        assert_eq!(db.structs, ["MapResource"]);
        assert_eq!(db.data.len(), 64);
        assert_eq!(db.fix_count, 1);
        assert_eq!(db.type_tags(&d).get(&8), Some(&"MapResource"));
        assert_eq!(db.packs, ["BaseLocrus.pak"]);
    }

    #[test]
    fn build_1148_has_structs_in_table_one_and_no_names() {
        let mut d = build(&[], &["Texture", "Geometry"], 32, &[(0, 0)]);
        // Directory entries sit at 24 (chunk header 12 + 12 version bytes): move the struct
        // table into slot 1 and leave slot 2 empty, as the 1148 client does.
        let rel = i32::from_le_bytes(d[40..44].try_into().expect("4 bytes"));
        d[32..36].copy_from_slice(&(rel + 8).to_le_bytes());
        d[36..40].copy_from_slice(&2i32.to_le_bytes());
        d[40..48].fill(0);
        d[44..48].copy_from_slice(&65_521i32.to_le_bytes());
        let db = parse_db(&d, &Limits::default()).expect("parse");
        assert_eq!(db.structs, ["Texture", "Geometry"]);
        assert!(db.files.is_empty());
    }

    #[test]
    fn damaged_files_never_panic() {
        let d = build(&[("a.xdb", 0), ("b.xdb", 8)], &["T"], 32, &[(0, 0)]);
        for cut in 0..d.len() {
            let _ = parse_db(&d[..cut], &Limits::default());
        }
        for i in 0..d.len() {
            let mut x = d.clone();
            x[i] ^= 0xFF;
            let _ = parse_db(&x, &Limits::default());
        }
    }

    #[test]
    fn checksum_mismatch_is_detected() {
        let mut d = build(&[("abc.xdb", 0)], &["T"], 8, &[]);
        let pos = d.windows(7).position(|w| w == b"abc.xdb").expect("name");
        d[pos] = b'z';
        assert!(matches!(
            parse_db(&d, &Limits::default()),
            Err(Error::Format(_))
        ));
    }

    #[test]
    fn signature_is_found_plain_and_in_zlib() {
        let v = testutil::build(&[], &["Texture"], 8, &[]);
        assert_eq!(db_signature(&v).map(|h| h[0]), Some(0xCC));
        let z = crate::pak::testutil::zlib(&v);
        assert_eq!(db_signature(&z).map(|h| h[8]), Some(0x9F));
        // Existing tools and archive indexes may still carry the historical V2 buffer.
        let legacy = [0xCC, 0x02, 0x2E, 0x59, 0x73, 4, 0, 0, 1, 2, 3, 4];
        assert_eq!(db_signature(&legacy).map(|h| h[0]), Some(0xCC));
        assert!(db_signature(b"hello world, not a database").is_none());
        assert!(db_signature(&[]).is_none());
    }

    #[test]
    fn adler32_known_value() {
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn texture_record_reads_fields() {
        let mut payload = vec![0u8; 400];
        let base = 100;
        payload[base + 128..base + 132].copy_from_slice(&6u32.to_le_bytes());
        payload[base + 136..base + 140].copy_from_slice(&256u32.to_le_bytes());
        payload[base + 140..base + 144].copy_from_slice(&128u32.to_le_bytes());
        payload[base + 144..base + 148].copy_from_slice(&2u32.to_le_bytes());
        let db = Database {
            version: [0; 12],
            structs: vec![],
            files: vec![],
            data: base..payload.len(),
            fix_count: 0,
            fixes_at: 0,
            pointer_size: 8,
            fix_entry_size: 16,
            packs: vec![],
        };
        let r = db.texture_record(&payload, 0).expect("record");
        assert_eq!((r.width, r.height, r.kind, r.mips), (256, 128, 2, 6));
        assert!(db.texture_record(&payload, 300).is_none());
    }

    #[test]
    fn probe_layout_tells_layouts_apart() {
        let mut b32 = vec![0u8; 48];
        b32[4] = 8;
        assert_eq!(probe_layout(&b32), Layout::Bits32);
        let mut v2 = vec![0u8; 64];
        v2[12] = 2;
        v2[16..24].copy_from_slice(&56i64.to_le_bytes());
        v2[44..48].copy_from_slice(&1498i32.to_le_bytes());
        assert_eq!(probe_layout(&v2), Layout::V2);
        v2[44..48].copy_from_slice(&65521i32.to_le_bytes());
        v2[36..40].copy_from_slice(&1506i32.to_le_bytes());
        assert_eq!(probe_layout(&v2), Layout::V2);
        let mut v2x86 = vec![0u8; 64];
        v2x86[12..16].copy_from_slice(&2i32.to_le_bytes());
        v2x86[16..20].copy_from_slice(&44i32.to_le_bytes());
        v2x86[40..44].copy_from_slice(&1487i32.to_le_bytes());
        assert_eq!(probe_layout(&v2x86), Layout::V2_32);
        assert_eq!(probe_layout(&[1, 2, 3]), Layout::Unsupported);
        assert_eq!(probe_layout(&[]), Layout::Unsupported);
    }

    #[test]
    fn detects_architecture_from_real_client_v2_headers() {
        let samples = [
            (
                "ACF95ECB521B5F0BE85192E402000000E4C20D012C000000F1FF0000A448C000F10F0000D04CC100BD050000FC4DC200",
                Layout::V2_32,
            ),
            (
                "30DC552D6D16BA41E85192E40200000050D586010000000030000000F1FF000050B6FD00F10F000030C7FE00BD050000",
                Layout::V2,
            ),
            (
                "0CAD95515E84FAF9417A306802000000D0D619012C000000F1FF0000443CC900F10F00007C42CA00CF0500000847CB00",
                Layout::V2_32,
            ),
            (
                "30A13B367BA316D7417A306802000000A00099010000000030000000F1FF0000D0A50901F10F0000F0B80A01CF050000",
                Layout::V2,
            ),
        ];
        for (hex, expected) in samples {
            let bytes: Vec<u8> = hex
                .as_bytes()
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| {
                    let text = std::str::from_utf8(pair).expect("ASCII hex");
                    u8::from_str_radix(text, 16).expect("valid hex byte")
                })
                .collect();
            assert_eq!(probe_layout(&bytes), expected, "{hex}");
        }
    }

    #[test]
    fn texture_sizes_are_keyed_by_lower_case_name() {
        let mut payload = vec![0u8; 400];
        payload[136..140].copy_from_slice(&256u32.to_le_bytes());
        payload[140..144].copy_from_slice(&128u32.to_le_bytes());
        let db = Database {
            version: [0; 12],
            structs: vec![],
            files: vec![
                DbFile {
                    name: "Maps/X/A.(Texture).xdb".into(),
                    db_id: 0,
                },
                DbFile {
                    name: "Maps/X/B.(Geometry).xdb".into(),
                    db_id: 0,
                },
                DbFile {
                    name: "Maps/X/C.(Texture).xdb".into(),
                    db_id: 900,
                },
            ],
            data: 0..payload.len(),
            fix_count: 0,
            fixes_at: 0,
            pointer_size: 8,
            fix_entry_size: 16,
            packs: vec![],
        };
        let sizes = db.texture_sizes(&payload);
        assert_eq!(sizes.len(), 1);
        assert_eq!(sizes.get("maps/x/a.(texture).xdb"), Some(&(256, 128)));
    }
}
