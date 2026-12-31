//! Writing a new `.pak` from an original one and replaced entry contents.
//!
//! Local records of unchanged entries are copied byte for byte, so an archive with no
//! replacements comes out identical (as long as its directory follows the last entry).

use crate::error::{Error, Result};
use crate::limits::Limits;
use crate::zipdir::{self, Record};
use flate2::{Compression, Crc, write::DeflateEncoder};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};

fn fit32(v: u64) -> Result<u32> {
    u32::try_from(v)
        .ok()
        .filter(|&v| v != u32::MAX)
        .ok_or_else(|| Error::unsupported("the result would need zip64"))
}

fn fit16(v: usize) -> Result<u16> {
    u16::try_from(v).map_err(|_| Error::format("field longer than 65535 bytes"))
}

struct CancelWriter<'a, W, F> {
    inner: &'a mut W,
    cancelled: &'a mut F,
}

impl<W: Write, F: FnMut() -> bool> Write for CancelWriter<'_, W, F> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if (self.cancelled)() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "packing cancelled",
            ));
        }
        self.inner.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

fn copy<R: Read + Seek, W: Write>(r: &mut R, out: &mut W, from: u64, to: u64) -> Result<()> {
    r.seek(SeekFrom::Start(from))?;
    let wanted = to.saturating_sub(from);
    if std::io::copy(&mut r.by_ref().take(wanted), out)? != wanted {
        return Err(Error::format("source ends early"));
    }
    Ok(())
}

/// Whether `data` is what the directory record describes (size and CRC-32).
///
/// The map paks of client 4.0.2 write stored entries whose payload is a zlib stream and whose
/// CRC refers to the inflated content (`docs/formats/pak.md`); for those the raw bytes are
/// accepted when their size matches the record and the inflated CRC agrees.
#[must_use]
pub fn unchanged(record: &Record, data: &[u8]) -> bool {
    let mut crc = Crc::new();
    crc.update(data);
    if crc.sum() == record.crc32 && data.len() as u64 == u64::from(record.size) {
        return true;
    }
    // The stored-zlib quirk: sizes describe the stored bytes, the CRC the inflated content.
    if data.len() as u64 == u64::from(record.size)
        && record.compressed_size == record.size
        && data.first() == Some(&0x78)
        && matches!(data.get(1), Some(0x01 | 0x5E | 0x9C | 0xDA))
    {
        let cap = Limits::default().max_inflated_size;
        let mut out = Vec::new();
        if flate2::read::ZlibDecoder::new(data)
            .take(cap + 1)
            .read_to_end(&mut out)
            .is_ok()
            && out.len() as u64 <= cap
        {
            let mut crc = Crc::new();
            crc.update(&out);
            return crc.sum() == record.crc32;
        }
    }
    false
}

/// Writes `source` to `out`, taking new contents for the directory indices in `replaced`.
///
/// # Errors
///
/// Fails on a bad or zip64 source, an unknown index, a replaced entry whose method is neither
/// stored nor deflate, or a read or write error.
pub fn pack<R: Read + Seek, W: Write>(
    source: &mut R,
    replaced: &HashMap<usize, Vec<u8>>,
    out: &mut W,
) -> Result<()> {
    pack_with_cancel(source, replaced, out, || false)
}

/// Writes a new archive, checking cancellation between copied and compressed chunks.
pub fn pack_with_cancel<R, W, F>(
    source: &mut R,
    replaced: &HashMap<usize, Vec<u8>>,
    out: &mut W,
    mut cancelled: F,
) -> Result<()>
where
    R: Read + Seek,
    W: Write,
    F: FnMut() -> bool,
{
    let result = (|| {
        let mut out = CancelWriter {
            inner: out,
            cancelled: &mut cancelled,
        };
        let mut dir = zipdir::read(source, &Limits::default())?;
        if replaced.keys().any(|&i| i >= dir.records.len()) {
            return Err(Error::format("replacement for an unknown entry"));
        }
        // start of the central directory, from the end record
        let end_len = 22 + dir.comment.len() as u64;
        let len = source.seek(SeekFrom::End(0))?;
        source.seek(SeekFrom::Start(len - end_len + 16))?;
        let mut word = [0; 4];
        source.read_exact(&mut word)?;
        let directory_at = u64::from(u32::from_le_bytes(word));
    
        let mut order: Vec<usize> = (0..dir.records.len()).collect();
        order.sort_by_key(|&i| dir.records[i].local_offset);
        let starts: Vec<u64> = order
            .iter()
            .map(|&i| u64::from(dir.records[i].local_offset))
            .collect();
        let first = starts.first().copied().unwrap_or(directory_at);
        copy(source, &mut out, 0, first)?;
        let mut position = first;
        for (n, &i) in order.iter().enumerate() {
            if (out.cancelled)() {
                return Err(Error::from(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    "packing cancelled",
                )));
            }
            let next = starts.get(n + 1).copied().unwrap_or(directory_at);
            let record: &mut Record = &mut dir.records[i];
            record.local_offset = fit32(position)?;
            let Some(data) = replaced.get(&i) else {
                copy(source, &mut out, starts[n], next)?;
                position += next.saturating_sub(starts[n]);
                continue;
            };
            let packed = match record.method {
                0 => data.clone(),
                8 => {
                    let mut z = DeflateEncoder::new(Vec::new(), Compression::default());
                    for chunk in data.chunks(64 * 1024) {
                        if (out.cancelled)() {
                            return Err(Error::from(std::io::Error::new(
                                std::io::ErrorKind::Interrupted,
                                "packing cancelled",
                            )));
                        }
                        z.write_all(chunk)?;
                    }
                    z.finish()?
                }
                m => return Err(Error::unsupported(format!("compression method {m}"))),
            };
            let mut crc = Crc::new();
            crc.update(data);
            record.crc32 = crc.sum();
            record.size = fit32(data.len() as u64)?;
            record.compressed_size = fit32(packed.len() as u64)?;
            record.flags &= !0x0008; // sizes are in the header, no data descriptor
            let mut h = b"PK\x03\x04".to_vec();
            for v in [
                record.version_needed,
                record.flags,
                record.method,
                record.time,
                record.date,
            ] {
                h.extend(v.to_le_bytes());
            }
            for v in [record.crc32, record.compressed_size, record.size] {
                h.extend(v.to_le_bytes());
            }
            h.extend(fit16(record.name.len())?.to_le_bytes());
            h.extend(fit16(record.local_extra.len())?.to_le_bytes());
            h.extend(&record.name);
            h.extend(&record.local_extra);
            out.write_all(&h)?;
            out.write_all(&packed)?;
            position += (h.len() + packed.len()) as u64;
        }
    
        let mut central = Vec::new();
        for r in &dir.records {
            central.extend(b"PK\x01\x02");
            for v in [
                r.version_made_by,
                r.version_needed,
                r.flags,
                r.method,
                r.time,
                r.date,
            ] {
                central.extend(v.to_le_bytes());
            }
            for v in [r.crc32, r.compressed_size, r.size] {
                central.extend(v.to_le_bytes());
            }
            for v in [
                fit16(r.name.len())?,
                fit16(r.extra.len())?,
                fit16(r.comment.len())?,
                0,
                r.internal_attributes,
            ] {
                central.extend(v.to_le_bytes());
            }
            central.extend(r.external_attributes.to_le_bytes());
            central.extend(r.local_offset.to_le_bytes());
            central.extend(&r.name);
            central.extend(&r.extra);
            central.extend(&r.comment);
        }
        let count = fit16(dir.records.len())?;
        out.write_all(&central)?;
        let mut end = b"PK\x05\x06\0\0\0\0".to_vec();
        end.extend(count.to_le_bytes());
        end.extend(count.to_le_bytes());
        end.extend(fit32(central.len() as u64)?.to_le_bytes());
        end.extend(fit32(position)?.to_le_bytes());
        end.extend(fit16(dir.comment.len())?.to_le_bytes());
        end.extend(&dir.comment);
        out.write_all(&end)?;
        Ok(())
    })();
    match result {
        Err(Error::Io(error))
            if error.kind() == std::io::ErrorKind::Other
                && error.to_string() == "packing cancelled" =>
        {
            Err(Error::Io(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "packing cancelled",
            )))
        }
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pak::testutil::make_zip;
    use crate::pak::{Layer, PakArchive};
    use std::io::Cursor;

    fn run(source: &[u8], replaced: &HashMap<usize, Vec<u8>>) -> Vec<u8> {
        let mut out = Vec::new();
        pack(&mut Cursor::new(source), replaced, &mut out).expect("pack");
        out
    }

    #[test]
    fn unchanged_archive_is_identical() {
        for deflate in [false, true] {
            let zip = make_zip(&[("a.txt", b"aaaaaaaaaa", deflate), ("d/b", b"b", deflate)]);
            assert_eq!(run(&zip, &HashMap::new()), zip);
        }
    }

    #[test]
    fn pack_checks_cancellation_while_copying_chunks() {
        let zip = make_zip(&[("large.bin", &vec![7u8; 256 * 1024], false)]);
        let mut source = Cursor::new(zip);
        let mut output = Vec::new();
        let mut checks = 0usize;
        let result = pack_with_cancel(&mut source, &HashMap::new(), &mut output, || {
            checks += 1;
            checks > 2
        });
        assert!(matches!(
            result,
            Err(Error::Io(ref e)) if e.kind() == std::io::ErrorKind::Interrupted
        ));
        assert!(output.len() < 256 * 1024);
    }

    #[test]
    fn replaced_entry_reads_back_and_others_stay() {
        let zip = make_zip(&[("a", b"old", true), ("b", b"keep", true)]);
        let out = run(&zip, &HashMap::from([(0, b"a longer text".to_vec())]));
        let mut pak = PakArchive::open(Cursor::new(out), Limits::default()).expect("open");
        let entries = pak.entries().to_vec();
        let read =
            |pak: &mut PakArchive<_>, i: usize| pak.read(&entries[i], Layer::Raw).expect("read").0;
        assert_eq!(read(&mut pak, 0), b"a longer text");
        assert_eq!(read(&mut pak, 1), b"keep");
        let bad = HashMap::from([(9, Vec::new())]);
        assert!(pack(&mut Cursor::new(zip), &bad, &mut Vec::new()).is_err());
    }
}
