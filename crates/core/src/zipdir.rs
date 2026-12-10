//! Every field of a ZIP central directory, kept so that an archive can later be written again.
//!
//! Zip64 and multi-disk archives are refused: no such `.pak` has been seen.

use crate::error::{Error, Result};
use crate::limits::Limits;
use std::io::{Read, Seek, SeekFrom};

/// One central directory record plus the extra field of its local header.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Record {
    pub version_made_by: u16,
    pub version_needed: u16,
    pub flags: u16,
    pub method: u16,
    pub time: u16,
    pub date: u16,
    pub crc32: u32,
    pub compressed_size: u32,
    pub size: u32,
    pub internal_attributes: u16,
    pub external_attributes: u32,
    pub local_offset: u32,
    pub name: Vec<u8>,
    pub extra: Vec<u8>,
    pub comment: Vec<u8>,
    pub local_extra: Vec<u8>,
}

/// The directory in its stored order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directory {
    /// Records in central directory order.
    pub records: Vec<Record>,
    /// Comment of the archive.
    pub comment: Vec<u8>,
}

fn le16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn bytes<R: Read>(r: &mut R, len: usize) -> Result<Vec<u8>> {
    let mut v = vec![0; len];
    r.read_exact(&mut v)?;
    Ok(v)
}

/// Reads the central directory.
///
/// # Errors
///
/// Fails when the file is not a ZIP, is truncated, uses zip64 or several disks, or has more
/// entries than the limit.
pub fn read<R: Read + Seek>(r: &mut R, limits: &Limits) -> Result<Directory> {
    let len = r.seek(SeekFrom::End(0))?;
    let tail_len = len.min(22 + 65_535);
    r.seek(SeekFrom::Start(len - tail_len))?;
    let tail = bytes(r, usize::try_from(tail_len).unwrap_or(0))?;
    let end = (0..=tail.len().saturating_sub(22))
        .rev()
        .find(|&i| {
            tail.get(i..i + 4) == Some(&b"PK\x05\x06"[..])
                && tail.len() >= i + 22
                && i + 22 + usize::from(le16(&tail, i + 20)) == tail.len()
        })
        .ok_or_else(|| Error::format("no end of central directory"))?;
    let e = &tail[end..];
    let (count, offset) = (le16(e, 10), le32(e, 16));
    if le16(e, 4) != 0 || le16(e, 6) != 0 || le16(e, 8) != count {
        return Err(Error::unsupported("multi-disk archive"));
    }
    if count == u16::MAX || offset == u32::MAX {
        return Err(Error::unsupported("zip64 archive"));
    }
    if u64::from(count) > limits.max_entries {
        return Err(Error::limit(format!("{count} entries")));
    }
    r.seek(SeekFrom::Start(u64::from(offset)))?;
    let mut records = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        let h = bytes(r, 46)?;
        if h[..4] != *b"PK\x01\x02" {
            return Err(Error::format("bad central directory record"));
        }
        let name = bytes(r, usize::from(le16(&h, 28)))?;
        let extra = bytes(r, usize::from(le16(&h, 30)))?;
        let comment = bytes(r, usize::from(le16(&h, 32)))?;
        records.push(Record {
            version_made_by: le16(&h, 4),
            version_needed: le16(&h, 6),
            flags: le16(&h, 8),
            method: le16(&h, 10),
            time: le16(&h, 12),
            date: le16(&h, 14),
            crc32: le32(&h, 16),
            compressed_size: le32(&h, 20),
            size: le32(&h, 24),
            internal_attributes: le16(&h, 36),
            external_attributes: le32(&h, 38),
            local_offset: le32(&h, 42),
            name,
            extra,
            comment,
            local_extra: Vec::new(),
        });
    }
    for record in &mut records {
        r.seek(SeekFrom::Start(u64::from(record.local_offset)))?;
        let h = bytes(r, 30)?;
        if h[..4] != *b"PK\x03\x04" {
            return Err(Error::format("bad local header"));
        }
        r.seek(SeekFrom::Current(i64::from(le16(&h, 26))))?;
        record.local_extra = bytes(r, usize::from(le16(&h, 28)))?;
    }
    Ok(Directory {
        records,
        comment: e[22..].to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pak::testutil::make_zip;
    use std::io::Cursor;

    #[test]
    fn keeps_order_names_and_sizes() {
        let zip = make_zip(&[("b.txt", b"two", false), ("a/c.txt", b"x", false)]);
        let d = read(&mut Cursor::new(zip), &Limits::default()).expect("read");
        let names: Vec<_> = d.records.iter().map(|r| r.name.as_slice()).collect();
        assert_eq!(names, [&b"b.txt"[..], b"a/c.txt"]);
        assert_eq!(d.records[0].size, 3);
    }

    #[test]
    fn rejects_garbage_and_truncation() {
        let limits = Limits::default();
        assert!(read(&mut Cursor::new(b"junk".to_vec()), &limits).is_err());
        let mut zip = make_zip(&[("a", b"1", false)]);
        zip.pop();
        assert!(read(&mut Cursor::new(zip), &limits).is_err());
    }
}
