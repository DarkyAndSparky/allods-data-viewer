//! Reading `.pak` archives (ZIP files) with safety limits.

use crate::error::{Error, Result};
use crate::limits::Limits;
use crate::vpath::VPath;
use flate2::read::ZlibDecoder;
use std::io::{Read, Seek, Write};
use zip::{CompressionMethod, ZipArchive};

/// Compression method of an entry at the ZIP layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Stored without compression.
    Stored,
    /// Deflate.
    Deflate,
    /// Anything else; such entries cannot be read.
    Other,
}

/// Which layer of an entry's data is returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// Data as stored in the ZIP, without removing the extra zlib layer.
    Raw,
    /// Data with the extra zlib layer removed when the entry has one.
    Decoded,
}

/// One accepted entry of an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Validated path inside the archive.
    pub path: VPath,
    /// Size after the ZIP layer.
    pub size: u64,
    /// Size as stored in the archive.
    pub packed_size: u64,
    /// CRC32 stored in the archive.
    pub crc32: u32,
    /// ZIP compression method.
    pub method: Method,
    index: usize,
}

impl Entry {
    /// An entry of a non-ZIP archive; `index` is the reader's own number of the entry.
    pub(crate) fn external(path: VPath, size: u64, packed_size: u64, index: usize) -> Self {
        Self {
            path,
            size,
            packed_size,
            crc32: 0,
            method: Method::Stored,
            index,
        }
    }

    /// The reader's own number of the entry.
    pub(crate) fn index(&self) -> usize {
        self.index
    }
}

/// An entry that was not accepted, with the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// Name as stored (lossy for display).
    pub name: String,
    /// Why the entry was rejected.
    pub reason: String,
}

/// An opened `.pak`.
pub struct PakArchive<R: Read + Seek> {
    zip: ZipArchive<R>,
    entries: Vec<Entry>,
    skipped: Vec<Skipped>,
    limits: Limits,
}

/// Returns true when `head` starts like a zlib stream.
#[must_use]
pub fn looks_like_zlib(head: &[u8]) -> bool {
    head.len() >= 2 && head[0] == 0x78 && matches!(head[1], 0x01 | 0x5E | 0x9C | 0xDA)
}

fn map_io(err: std::io::Error) -> Error {
    if err.kind() == std::io::ErrorKind::InvalidData
        && err.to_string().to_ascii_lowercase().contains("checksum")
    {
        Error::crc(err.to_string())
    } else {
        Error::Io(err)
    }
}

fn map_zip(err: zip::result::ZipError) -> Error {
    match err {
        zip::result::ZipError::Io(e) => map_io(e),
        zip::result::ZipError::UnsupportedArchive(m) => Error::unsupported(m.to_string()),
        other => Error::format(other.to_string()),
    }
}

/// True when the zip layer rejected the entry because its CRC did not match.
fn is_zip_crc_error(err: &zip::result::ZipError) -> bool {
    let zip::result::ZipError::Io(e) = err else {
        return false;
    };
    is_crc_io(e)
}

fn is_crc_io(e: &std::io::Error) -> bool {
    e.kind() == std::io::ErrorKind::InvalidData
        && e.to_string().to_ascii_lowercase().contains("checksum")
}

/// CRC32 of the bytes (via `flate2`, which the workspace already depends on).
fn crc32_slice(d: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(d);
    c.sum()
}

fn check_inner_ratio(output: u64, input: u64, limits: &Limits, path: &VPath) -> Result<()> {
    if output > limits.ratio_floor
        && output / input.max(1) > limits.max_ratio
    {
        return Err(Error::limit(format!(
            "{}: inner zlib ratio exceeds {}:1 ({} output bytes from {} input bytes)",
            path, limits.max_ratio, output, input
        )));
    }
    Ok(())
}

impl<R: Read + Seek> PakArchive<R> {
    /// Opens an archive and validates every entry name and size.
    ///
    /// Entries that break a rule are listed in [`PakArchive::skipped`] and cannot be
    /// extracted; the rest of the archive stays usable.
    ///
    /// # Errors
    ///
    /// Fails when the file is not a ZIP, or has more entries than the limit.
    pub fn open(reader: R, limits: Limits) -> Result<Self> {
        let mut zip = ZipArchive::new(reader).map_err(map_zip)?;
        let count = zip.len();
        if count as u64 > limits.max_entries {
            return Err(Error::limit(format!(
                "{count} entries, limit is {}",
                limits.max_entries
            )));
        }
        let mut entries = Vec::with_capacity(count);
        let mut skipped = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for index in 0..count {
            let file = zip.by_index_raw(index).map_err(map_zip)?;
            if file.is_dir() {
                continue;
            }
            let name = match file.name() {
                Ok(n) => n.into_owned(),
                Err(e) => {
                    skipped.push(Skipped {
                        name: String::from_utf8_lossy(file.name_raw()).into_owned(),
                        reason: format!("bad name: {e}"),
                    });
                    continue;
                }
            };
            let size = file.size();
            let packed = file.compressed_size();
            let method = match file.compression() {
                CompressionMethod::Stored => Method::Stored,
                CompressionMethod::Deflated => Method::Deflate,
                _ => Method::Other,
            };
            let mut reject = |reason: String| {
                skipped.push(Skipped {
                    name: name.clone(),
                    reason,
                });
            };
            let path = match VPath::parse(&name, limits.max_path_len) {
                Ok(p) => p,
                Err(e) => {
                    reject(e.to_string());
                    continue;
                }
            };
            if method == Method::Other {
                reject("unsupported compression method".to_owned());
                continue;
            }
            if size > limits.max_entry_size {
                reject(format!("size {size} exceeds {}", limits.max_entry_size));
                continue;
            }
            if size > limits.ratio_floor && size / packed.max(1) > limits.max_ratio {
                reject(format!("compression ratio above {}:1", limits.max_ratio));
                continue;
            }
            if !seen.insert(path.as_str().to_owned()) {
                reject("duplicate path".to_owned());
                continue;
            }
            entries.push(Entry {
                path,
                size,
                packed_size: packed,
                crc32: file.crc32(),
                method,
                index,
            });
        }
        Ok(Self {
            zip,
            entries,
            skipped,
            limits,
        })
    }

    /// Accepted entries in archive order.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Entries rejected while opening.
    #[must_use]
    pub fn skipped(&self) -> &[Skipped] {
        &self.skipped
    }

    /// Reads an entry into memory and returns the data and the layer actually returned.
    ///
    /// With [`Layer::Decoded`] a zlib layer is removed when the data starts like zlib and
    /// inflates cleanly; otherwise the data is returned as is (and reported as
    /// [`Layer::Raw`]). The ZIP CRC is checked in both cases.
    ///
    /// A stored entry whose payload is a zlib stream may carry the CRC of the *inflated*
    /// content instead of the CRC of the stored bytes (the map paks of client 4.0.2 are
    /// written this way: method 0, both directory sizes are the compressed size, and the CRC
    /// matches the data after the zlib layer is removed). For such an entry the reader falls
    /// back to the decoded bytes, and the report names the entry.
    ///
    /// # Errors
    ///
    /// Fails on I/O errors, a CRC mismatch, or when a size limit is exceeded.
    pub fn read(&mut self, entry: &Entry, layer: Layer) -> Result<(Vec<u8>, Layer)> {
        let max_output = self
            .limits
            .max_entry_size
            .max(self.limits.max_inflated_size);
        self.read_bounded(entry, layer, max_output)
    }

    /// Reads an entry while applying an additional caller-supplied output limit.
    ///
    /// This is used by random-access inspection tools that must not inflate an untrusted entry
    /// into an arbitrarily large `Vec`. Both the ZIP payload and the optional inner zlib output
    /// are bounded before `read_to_end` can grow their buffers beyond the requested cap.
    ///
    /// # Errors
    /// Fails on I/O errors, a CRC mismatch, or when either output layer exceeds its limit.
    pub fn read_bounded(
        &mut self,
        entry: &Entry,
        layer: Layer,
        max_output: u64,
    ) -> Result<(Vec<u8>, Layer)> {
        let cap = self.limits.max_entry_size.min(max_output);
        if entry.size > max_output {
            return Err(Error::limit(format!(
                "{}: entry size {} exceeds caller limit {max_output}",
                entry.path, entry.size
            )));
        }
        let mut raw = Vec::new();
        let failure = match self.zip.by_index(entry.index) {
            Ok(mut file) => match (&mut file)
                .take(cap.saturating_add(1))
                .read_to_end(&mut raw)
            {
                Ok(_) => None,
                Err(e) if is_crc_io(&e) => Some(zip::result::ZipError::Io(e)),
                Err(e) => return Err(map_io(e)),
            },
            Err(e) => Some(e),
        };
        if let Some(e) = failure {
            if is_zip_crc_error(&e) {
                // The zip crate checks the CRC over the bytes it returns; the failed attempt
                // has filled `raw` already, so the fresh read starts from an empty buffer.
                raw.clear();
                // Unwrap the second layer ourselves and compare the CRC with the inflated
                // content.
                let mut file = self.zip.by_index_raw(entry.index).map_err(map_zip)?;
                (&mut file)
                    .take(cap.saturating_add(1))
                    .read_to_end(&mut raw)
                    .map_err(map_io)?;
                if raw.len() as u64 > cap {
                    return Err(Error::limit(format!("{} exceeds {cap} bytes", entry.path)));
                }
                if looks_like_zlib(&raw) {
                    let infl_cap = self.limits.max_inflated_size.min(max_output);
                    let mut out = Vec::new();
                    let result = ZlibDecoder::new(raw.as_slice())
                        .take(infl_cap.saturating_add(1))
                        .read_to_end(&mut out);
                    if result.is_ok()
                        && out.len() as u64 <= infl_cap
                        && crc32_slice(&out) == entry.crc32
                    {
                        check_inner_ratio(out.len() as u64, raw.len() as u64, &self.limits, &entry.path)?;
                        // The stored bytes are what the archive holds; hand them back for a
                        // raw read and the inflated content for a decoded one.
                        return if layer == Layer::Raw {
                            Ok((raw, Layer::Raw))
                        } else {
                            Ok((out, Layer::Decoded))
                        };
                    }
                }
                return Err(Error::crc(format!(
                    "{}: stored bytes do not match the directory CRC and the zlib fallback does not either",
                    entry.path
                )));
            }
            return Err(map_zip(e));
        }
        if raw.len() as u64 > cap {
            return Err(Error::limit(format!("{} exceeds {cap} bytes", entry.path)));
        }
        if layer == Layer::Decoded && looks_like_zlib(&raw) {
            let cap = self.limits.max_inflated_size.min(max_output);
            let mut out = Vec::new();
            let result = ZlibDecoder::new(raw.as_slice())
                .take(cap.saturating_add(1))
                .read_to_end(&mut out);
            if result.is_ok() {
                if out.len() as u64 > cap {
                    return Err(Error::limit(format!(
                        "{} inflates beyond {cap} bytes",
                        entry.path
                    )));
                }
                check_inner_ratio(out.len() as u64, raw.len() as u64, &self.limits, &entry.path)?;
                return Ok((out, Layer::Decoded));
            }
        }
        Ok((raw, Layer::Raw))
    }

    /// Reads an entry and writes it to `out`.
    ///
    /// # Errors
    ///
    /// Same as [`PakArchive::read`], plus write errors.
    pub fn read_to(&mut self, entry: &Entry, layer: Layer, out: &mut impl Write) -> Result<Layer> {
        let (data, used) = self.read(entry, layer)?;
        out.write_all(&data)?;
        Ok(used)
    }
}

#[cfg(test)]
pub(crate) mod testutil {
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    /// Builds an in-memory ZIP from `(name, data, deflate)` triples.
    pub fn make_zip(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let mut zw = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data, deflate) in files {
            let method = if *deflate {
                CompressionMethod::Deflated
            } else {
                CompressionMethod::Stored
            };
            zw.start_file(
                *name,
                SimpleFileOptions::default().compression_method(method),
            )
            .expect("start file");
            zw.write_all(data).expect("write");
        }
        zw.finish().expect("finish").into_inner()
    }

    /// Wraps data in a zlib stream.
    pub fn zlib(data: &[u8]) -> Vec<u8> {
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(data).expect("zlib write");
        enc.finish().expect("zlib finish")
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::*;
    use super::*;
    use std::io::Cursor;

    fn open(bytes: Vec<u8>) -> PakArchive<Cursor<Vec<u8>>> {
        PakArchive::open(Cursor::new(bytes), Limits::default()).expect("open")
    }

    #[test]
    fn lists_and_reads_stored_and_deflate() {
        let payload = vec![7u8; 5000];
        let mut pak = open(make_zip(&[
            ("a.txt", b"hello", false),
            ("d/b.bin", &payload, true),
        ]));
        assert_eq!(pak.entries().len(), 2);
        let e = pak.entries()[1].clone();
        assert_eq!(e.method, Method::Deflate);
        assert_eq!(e.size, 5000);
        assert!(e.packed_size < 5000);
        let (data, layer) = pak.read(&e, Layer::Decoded).expect("read");
        assert_eq!(data, payload);
        assert_eq!(layer, Layer::Raw);
    }

    #[test]
    fn bounded_read_rejects_an_entry_above_the_callers_limit() {
        let payload = vec![0x5a; 4096];
        let mut pak = open(make_zip(&[("large.bin", &payload, false)]));
        let entry = pak.entries()[0].clone();

        assert!(matches!(
            pak.read_bounded(&entry, Layer::Raw, 1024),
            Err(Error::Limit(_))
        ));
        let (bytes, layer) = pak
            .read_bounded(&entry, Layer::Raw, payload.len() as u64)
            .expect("bounded read within limit");
        assert_eq!(bytes, payload);
        assert_eq!(layer, Layer::Raw);
    }

    #[test]
    fn bounded_decoded_read_limits_inner_zlib_inflation() {
        let expanded = vec![0xA5; 64 * 1024];
        let wrapped = zlib(&expanded);
        let mut pak = open(make_zip(&[("compressed.bin", &wrapped, false)]));
        let entry = pak.entries()[0].clone();
        assert!(entry.size < 1024);

        assert!(matches!(
            pak.read_bounded(&entry, Layer::Decoded, 1024),
            Err(Error::Limit(_))
        ));
    }

    #[test]
    fn removes_zlib_layer_only_when_asked() {
        let inner = b"inner text inner text inner text".to_vec();
        let mut pak = open(make_zip(&[("x.bin", &zlib(&inner), false)]));
        let e = pak.entries()[0].clone();
        let (decoded, l) = pak.read(&e, Layer::Decoded).expect("decoded");
        assert_eq!((decoded, l), (inner, Layer::Decoded));
        let (raw, l) = pak.read(&e, Layer::Raw).expect("raw");
        assert!(looks_like_zlib(&raw));
        assert_eq!(l, Layer::Raw);
    }

    #[test]
    fn nested_zlib_ratio_limit_is_enforced() {
        let expanded = vec![0x31; 64 * 1024];
        let wrapped = zlib(&expanded);
        let mut limits = Limits::default();
        limits.ratio_floor = 1;
        limits.max_ratio = 2;
        let mut pak = PakArchive::open(
            Cursor::new(make_zip(&[("ratio.bin", &wrapped, false)])),
            limits,
        )
        .expect("open");
        let entry = pak.entries()[0].clone();
        assert!(matches!(pak.read(&entry, Layer::Decoded), Err(Error::Limit(_))));
    }

    #[test]
    fn broken_zlib_is_treated_as_plain_data() {
        let mut fake = vec![0x78, 0x9C];
        fake.extend_from_slice(b"not really zlib data at all");
        let mut pak = open(make_zip(&[("x.bin", &fake, false)]));
        let e = pak.entries()[0].clone();
        let (data, l) = pak.read(&e, Layer::Decoded).expect("read");
        assert_eq!((data, l), (fake, Layer::Raw));
    }

    #[test]
    fn hostile_names_are_skipped() {
        let pak = open(make_zip(&[
            ("ok.txt", b"1", false),
            ("../evil.txt", b"2", false),
            ("/abs.txt", b"3", false),
        ]));
        assert_eq!(pak.entries().len(), 1);
        assert_eq!(pak.skipped().len(), 2);
    }

    #[test]
    fn not_a_zip_is_a_format_error() {
        let err = PakArchive::open(
            Cursor::new(b"hello world, not a zip".to_vec()),
            Limits::default(),
        );
        assert!(matches!(err, Err(Error::Format(_))));
    }

    #[test]
    fn truncated_archive_fails_cleanly() {
        let mut bytes = make_zip(&[("a.txt", b"hello world", false)]);
        bytes.truncate(bytes.len() / 2);
        assert!(PakArchive::open(Cursor::new(bytes), Limits::default()).is_err());
    }

    #[test]
    fn corrupted_data_is_a_crc_error() {
        let mut bytes = make_zip(&[("a.txt", b"hello world", false)]);
        let pos = bytes
            .windows(11)
            .position(|w| w == b"hello world")
            .expect("find");
        bytes[pos] ^= 0xFF;
        let mut pak = open(bytes);
        let e = pak.entries()[0].clone();
        assert!(matches!(pak.read(&e, Layer::Raw), Err(Error::Crc(_))));
    }

    /// The map paks of client 4.0.2: a stored entry whose bytes are a zlib stream and whose
    /// directory CRC (and sizes) refer to the inflated content, not the stored bytes.
    #[test]
    fn stored_entry_with_the_crc_of_the_inflated_content_reads() {
        let inner: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
        let wrapped = zlib(&inner);
        let mut bytes = make_zip(&[("Maps/m/lightmap.bin", &wrapped, false)]);
        let want = crc32_slice(&inner);
        // The local header holds the CRC at +14, the central directory entry at +16.
        bytes[14..18].copy_from_slice(&want.to_le_bytes());
        let cd = bytes
            .windows(4)
            .position(|w| w == b"PK\x01\x02")
            .expect("cd");
        bytes[cd + 16..cd + 20].copy_from_slice(&want.to_le_bytes());
        let mut pak = open(bytes.clone());
        let e = pak.entries()[0].clone();
        // A raw read hands back the stored bytes (the zlib stream), a decoded one the content.
        let (data, layer) = pak.read(&e, Layer::Raw).expect("read");
        assert_eq!(data, wrapped);
        assert_eq!(layer, Layer::Raw);
        let (data, layer) = pak.read(&e, Layer::Decoded).expect("decoded");
        assert_eq!(data, inner);
        assert_eq!(layer, Layer::Decoded);
        // A genuinely wrong CRC is still an error.
        bytes[cd + 16..cd + 20].copy_from_slice(&0xdead_beef_u32.to_le_bytes());
        let mut pak = open(bytes);
        let e = pak.entries()[0].clone();
        assert!(matches!(pak.read(&e, Layer::Raw), Err(Error::Crc(_))));
    }

    #[test]
    fn entry_count_limit_is_enforced() {
        let limits = Limits {
            max_entries: 1,
            ..Limits::default()
        };
        let bytes = make_zip(&[("a", b"1", false), ("b", b"2", false)]);
        assert!(matches!(
            PakArchive::open(Cursor::new(bytes), limits),
            Err(Error::Limit(_))
        ));
    }

    #[test]
    fn ratio_bomb_is_skipped() {
        let big = vec![0u8; 3 * 1024 * 1024];
        let limits = Limits {
            max_ratio: 100,
            ..Limits::default()
        };
        let pak = PakArchive::open(Cursor::new(make_zip(&[("bomb.bin", &big, true)])), limits)
            .expect("open");
        assert!(pak.entries().is_empty());
        assert!(pak.skipped()[0].reason.contains("ratio"));
    }

    #[test]
    fn inflated_size_limit_is_enforced() {
        let limits = Limits {
            max_inflated_size: 10,
            ..Limits::default()
        };
        let bytes = make_zip(&[("x.bin", &zlib(&[1u8; 100]), false)]);
        let mut pak = PakArchive::open(Cursor::new(bytes), limits).expect("open");
        let e = pak.entries()[0].clone();
        assert!(matches!(pak.read(&e, Layer::Decoded), Err(Error::Limit(_))));
    }
}
