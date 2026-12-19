//! `Profiles/game.version`: the version text and the file manifest of an installed client.
//!
//! Layout (see `docs/formats/game-version.md`): `ver5` is a 4 byte number, the tag, the length and
//! text of the version, a 4 byte number, then a zlib stream with the manifest. `ver3` (client
//! 1.0) is three 4 byte numbers, the tag, the version text and the manifest records without
//! compression. `Profiles/client.version` (client 5.0) has its own layout, see
//! [`parse_client_version`].

use crate::error::{Error, Result};
use crate::limits::Limits;
use std::io::Read;

const MAX_DIRS: u32 = 100_000;
const MAX_FILES: u32 = 1_000_000;
const MAX_VERSION_LEN: usize = 256;

/// One file of the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestFile {
    /// File name inside its directory.
    pub name: String,
    /// Size in bytes.
    pub size: u32,
    /// What is stored after the size (meaning not confirmed): two 16 byte values in `ver5`,
    /// one 4 byte value in `ver3`.
    pub hashes: Vec<u8>,
    /// One byte after the hashes (meaning not confirmed).
    pub flag: u8,
}

/// A directory of the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestDir {
    /// Directory path such as `/data/Mods/Docs/`.
    pub path: String,
    /// Files in it.
    pub files: Vec<ManifestFile>,
}

/// Parsed `game.version`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameVersion {
    /// Tag, for example `ver5`.
    pub tag: String,
    /// Version text, for example `18.0.00.05`.
    pub version: String,
    /// Manifest directories.
    pub dirs: Vec<ManifestDir>,
}

/// What differs between two manifests, as full paths such as `/data/Packs/Client.pak`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VersionDiff {
    /// Files only in the second manifest.
    pub added: Vec<String>,
    /// Files only in the first manifest.
    pub removed: Vec<String>,
    /// Files in both whose size differs, or whose checksum differs when both have the same width.
    pub changed: Vec<String>,
}

/// Compares two manifests file by file (directory path plus file name).
#[must_use]
pub fn diff(a: &GameVersion, b: &GameVersion) -> VersionDiff {
    use std::collections::BTreeMap;
    fn index(v: &GameVersion) -> BTreeMap<String, (u32, &[u8])> {
        let mut m = BTreeMap::new();
        for d in &v.dirs {
            for f in &d.files {
                m.insert(
                    format!("{}{}", d.path, f.name),
                    (f.size, f.hashes.as_slice()),
                );
            }
        }
        m
    }
    let (ia, ib) = (index(a), index(b));
    let mut out = VersionDiff::default();
    for (path, (size, hashes)) in &ia {
        match ib.get(path) {
            None => out.removed.push(path.clone()),
            Some((s2, h2)) => {
                let same_width = hashes.len() == h2.len();
                if size != s2 || (same_width && hashes != h2) {
                    out.changed.push(path.clone());
                }
            }
        }
    }
    out.added = ib
        .keys()
        .filter(|k| !ia.contains_key(*k))
        .cloned()
        .collect();
    out
}

struct Reader<'a> {
    d: &'a [u8],
    o: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self
            .o
            .checked_add(n)
            .filter(|&e| e <= self.d.len())
            .ok_or_else(|| Error::format(format!("game.version is cut off at {}", self.o)))?;
        let s = self.d.get(self.o..end).unwrap_or_default();
        self.o = end;
        Ok(s)
    }

    fn u32(&mut self) -> Result<u32> {
        let b: [u8; 4] = self
            .take(4)?
            .try_into()
            .map_err(|_| Error::format("game.version is cut off"))?;
        Ok(u32::from_le_bytes(b))
    }

    fn text(&mut self, max: usize) -> Result<String> {
        let n = self.u32()? as usize;
        if n > max {
            return Err(Error::limit("game.version text is too long"));
        }
        String::from_utf8(self.take(n)?.to_vec())
            .map_err(|_| Error::format("game.version text is not UTF-8"))
    }
}

/// Where the tag sits: `ver5` has it at offset 4, `ver3` at offset 12 (after three numbers).
fn tag_offset(data: &[u8]) -> Option<usize> {
    [4usize, 12]
        .into_iter()
        .find(|&o| data.get(o..o + 3) == Some(b"ver"))
}

/// Reads only the version text (no inflation). Returns the tag and the version text.
///
/// # Errors
///
/// [`Error::Format`] when the header does not fit.
pub fn read_version_text(data: &[u8]) -> Result<(String, String)> {
    let tag_at = tag_offset(data).ok_or_else(|| Error::format("game.version tag is not `ver*`"))?;
    let mut r = Reader { d: data, o: tag_at };
    let tag = String::from_utf8_lossy(r.take(4)?).into_owned();
    Ok((tag, r.text(MAX_VERSION_LEN)?))
}

/// Parses the whole file including the manifest.
///
/// # Errors
///
/// [`Error::Format`] / [`Error::Limit`] for damaged or oversized data.
pub fn parse(data: &[u8], limits: &Limits) -> Result<GameVersion> {
    let (tag, version) = read_version_text(data)?;
    let tag_at = tag_offset(data).unwrap_or(4);
    let after_text = tag_at + 8 + version.len();
    if tag_at == 12 {
        return parse_v3(data, after_text, tag, version, limits);
    }
    let mut r = Reader {
        d: data,
        o: after_text,
    };
    let _unknown = r.u32()?;
    let body = data.get(r.o..).unwrap_or_default();
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(body)
        .take(limits.max_inflated_size + 1)
        .read_to_end(&mut raw)
        .map_err(|e| Error::format(format!("game.version zlib error: {e}")))?;
    if raw.len() as u64 > limits.max_inflated_size {
        return Err(Error::limit(
            "game.version is larger than the inflated size limit",
        ));
    }
    let mut r = Reader { d: &raw, o: 0 };
    // `ver4` (client 1.1) keeps one 4 byte checksum per file, `ver5` and later two 16 byte values.
    let hash_len = if tag == "ver4" { 4 } else { 32 };
    let dir_count = r.u32()?;
    if dir_count > MAX_DIRS {
        return Err(Error::limit("game.version has too many directories"));
    }
    let mut dirs = Vec::new();
    for _ in 0..dir_count {
        dirs.push(read_dir(&mut r, hash_len, limits)?);
    }
    Ok(GameVersion { tag, version, dirs })
}

/// `ver3`: the directory records follow the version text directly, to the end of the file.
fn parse_v3(
    data: &[u8],
    start: usize,
    tag: String,
    version: String,
    limits: &Limits,
) -> Result<GameVersion> {
    let mut r = Reader { d: data, o: start };
    let mut dirs = Vec::new();
    while r.o < data.len() {
        if dirs.len() as u32 >= MAX_DIRS {
            return Err(Error::limit("game.version has too many directories"));
        }
        dirs.push(read_dir(&mut r, 4, limits)?);
    }
    Ok(GameVersion { tag, version, dirs })
}

/// One directory record: size of the record (counts its own 4 bytes in `ver3`; not used), path,
/// file count, then the files with `hash_len` hash bytes each.
fn read_dir(r: &mut Reader<'_>, hash_len: usize, limits: &Limits) -> Result<ManifestDir> {
    let _record_size = r.u32()?;
    let path = r.text(limits.max_path_len)?;
    let count = r.u32()?;
    if count > MAX_FILES {
        return Err(Error::limit("game.version directory has too many files"));
    }
    let mut files = Vec::new();
    for _ in 0..count {
        let name = r.text(limits.max_path_len)?;
        let size = r.u32()?;
        let hashes = r.take(hash_len)?.to_vec();
        let flag = *r.take(1)?.first().unwrap_or(&0);
        files.push(ManifestFile {
            name,
            size,
            hashes,
            flag,
        });
    }
    Ok(ManifestDir { path, files })
}

/// One file of `Profiles/client.version`: a pak, a program file, a profile or a mod file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientFile {
    /// Path from the client root, with backslashes, for example
    /// `data\Packs\Ships_Components.p2.pak`.
    pub path: String,
    /// Packed size: the length of the file compressed with zlib at the default level (6). Checked
    /// on 12 files of client 5.0.02.55.4; for a pak (already compressed) it is about the file size.
    pub packed_size: u64,
    /// MD5 of the file itself (unpacked). Checked on 17 files of client 5.0.02.55.4.
    pub md5: [u8; 16],
}

/// Parsed `Profiles/client.version` (client 5.0): the files of the client with packed sizes and
/// MD5 sums.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientVersion {
    /// The 29 header bytes before the zlib stream (not interpreted).
    pub header: Vec<u8>,
    /// Files in file order.
    pub files: Vec<ClientFile>,
}

/// Bytes before the zlib stream of `client.version`.
const CLIENT_HEADER_LEN: usize = 29;

/// Parses `Profiles/client.version`: 29 header bytes, a zlib stream, and inside it records of a
/// one byte path length, the path, a `u64` packed size and the 16 byte MD5, up to the end.
///
/// # Errors
///
/// [`Error::Format`] / [`Error::Limit`] when the zlib stream is missing or damaged, or the
/// records do not fill it exactly.
pub fn parse_client_version(data: &[u8], limits: &Limits) -> Result<ClientVersion> {
    let body = data
        .get(CLIENT_HEADER_LEN..)
        .filter(|b| b.first() == Some(&0x78))
        .ok_or_else(|| Error::format("client.version has no zlib stream at offset 29"))?;
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(body)
        .take(limits.max_inflated_size + 1)
        .read_to_end(&mut raw)
        .map_err(|e| Error::format(format!("client.version zlib error: {e}")))?;
    if raw.len() as u64 > limits.max_inflated_size {
        return Err(Error::limit(
            "client.version is larger than the inflated size limit",
        ));
    }
    let mut r = Reader { d: &raw, o: 0 };
    let mut files = Vec::new();
    while r.o < raw.len() {
        if files.len() as u64 >= limits.max_entries {
            return Err(Error::limit("client.version has too many files"));
        }
        let len = usize::from(*r.take(1)?.first().unwrap_or(&0));
        let path = String::from_utf8(r.take(len)?.to_vec())
            .map_err(|_| Error::format("client.version path is not UTF-8"))?;
        let packed_size = u64::from_le_bytes(
            r.take(8)?
                .try_into()
                .map_err(|_| Error::format("client.version is cut off"))?,
        );
        let md5: [u8; 16] = r
            .take(16)?
            .try_into()
            .map_err(|_| Error::format("client.version is cut off"))?;
        files.push(ClientFile {
            path,
            packed_size,
            md5,
        });
    }
    Ok(ClientVersion {
        header: data[..CLIENT_HEADER_LEN].to_vec(),
        files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;

    fn text(s: &str) -> Vec<u8> {
        let mut v = (s.len() as u32).to_le_bytes().to_vec();
        v.extend(s.as_bytes());
        v
    }

    fn sample() -> Vec<u8> {
        let mut m = 1u32.to_le_bytes().to_vec();
        m.extend(20u32.to_le_bytes());
        m.extend(text("/bin/"));
        m.extend(1u32.to_le_bytes());
        m.extend(text("a.dll"));
        m.extend(7u32.to_le_bytes());
        m.extend([9u8; 32]);
        m.push(2);
        let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
        z.write_all(&m).unwrap();
        let z = z.finish().unwrap();
        let mut f = 0u32.to_le_bytes().to_vec();
        f.extend(b"ver5");
        f.extend(text("1.2.3"));
        f.extend((z.len() as u32).to_le_bytes());
        f.extend(z);
        f
    }

    fn gv(files: &[(&str, u32, u8)]) -> GameVersion {
        GameVersion {
            tag: "ver4".into(),
            version: "1".into(),
            dirs: vec![ManifestDir {
                path: "/data/".into(),
                files: files
                    .iter()
                    .map(|(n, size, h)| ManifestFile {
                        name: (*n).into(),
                        size: *size,
                        hashes: vec![*h; 4],
                        flag: 0,
                    })
                    .collect(),
            }],
        }
    }

    #[test]
    fn diff_lists_added_removed_and_changed() {
        let a = gv(&[
            ("keep", 1, 1),
            ("gone", 2, 2),
            ("size", 3, 3),
            ("sum", 4, 4),
        ]);
        let b = gv(&[("keep", 1, 1), ("new", 5, 5), ("size", 9, 3), ("sum", 4, 8)]);
        let d = diff(&a, &b);
        assert_eq!(d.added, vec!["/data/new".to_string()]);
        assert_eq!(d.removed, vec!["/data/gone".to_string()]);
        assert_eq!(
            d.changed,
            vec!["/data/size".to_string(), "/data/sum".to_string()]
        );
        assert_eq!(diff(&a, &a), VersionDiff::default());
    }

    #[test]
    fn ver4_is_read_with_four_byte_checksums() {
        let mut m = 1u32.to_le_bytes().to_vec();
        m.extend(20u32.to_le_bytes());
        m.extend(text("/bin/"));
        m.extend(1u32.to_le_bytes());
        m.extend(text("a.dll"));
        m.extend(7u32.to_le_bytes());
        m.extend([9u8; 4]);
        m.push(1);
        let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
        z.write_all(&m).unwrap();
        let z = z.finish().unwrap();
        let mut f = 0u32.to_le_bytes().to_vec();
        f.extend(b"ver4");
        f.extend(text("1.1.02.0"));
        f.extend((z.len() as u32).to_le_bytes());
        f.extend(z);
        let v = parse(&f, &Limits::default()).unwrap();
        assert_eq!(v.version, "1.1.02.0");
        assert_eq!(v.dirs[0].files[0].hashes, vec![9u8; 4]);
        assert!(parse(&f[..f.len() - 3], &Limits::default()).is_err());
    }

    #[test]
    fn manifest_is_read() {
        let g = parse(&sample(), &Limits::default()).unwrap();
        assert_eq!((g.tag.as_str(), g.version.as_str()), ("ver5", "1.2.3"));
        assert_eq!(g.dirs[0].path, "/bin/");
        let f = &g.dirs[0].files[0];
        assert_eq!((f.name.as_str(), f.size, f.flag), ("a.dll", 7, 2));
    }

    #[test]
    fn truncated_and_corrupted_data_is_rejected() {
        let s = sample();
        for cut in [0, 5, 10, 14, s.len() - 3] {
            assert!(parse(&s[..cut], &Limits::default()).is_err(), "cut {cut}");
        }
        let mut bad = s.clone();
        bad[4] = b'x';
        assert!(parse(&bad, &Limits::default()).is_err());
        let mut huge = s;
        huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse(&huge, &Limits::default()).is_err());
        assert!(read_version_text(&[0; 5]).is_err());
    }

    /// A `ver3` file: three numbers, the tag, the version text, uncompressed directory records.
    fn sample_v3() -> Vec<u8> {
        let mut f = 0x1511u32.to_le_bytes().to_vec();
        f.extend(0x952c_20b0u32.to_le_bytes());
        f.extend(5u32.to_le_bytes());
        f.extend(b"ver3");
        f.extend(text("1.0.02.8"));
        for (path, files) in [
            ("/Profiles/", vec![("a.cfg", 61u32)]),
            ("/bin/", vec![("g.exe", 9), ("l.exe", 7)]),
        ] {
            let mut rec = text(path);
            rec.extend((files.len() as u32).to_le_bytes());
            for (name, size) in files {
                rec.extend(text(name));
                rec.extend(size.to_le_bytes());
                rec.extend([0xa7, 0xf4, 0x74, 0x6b]);
                rec.push(1);
            }
            f.extend((rec.len() as u32 + 4).to_le_bytes());
            f.extend(rec);
        }
        f
    }

    #[test]
    fn ver3_is_read_with_four_byte_checksums() {
        let d = sample_v3();
        assert_eq!(
            read_version_text(&d).unwrap(),
            ("ver3".to_owned(), "1.0.02.8".to_owned())
        );
        let g = parse(&d, &Limits::default()).unwrap();
        assert_eq!(g.dirs.len(), 2);
        assert_eq!(g.dirs[1].path, "/bin/");
        assert_eq!(g.dirs[1].files.len(), 2);
        let f = &g.dirs[1].files[1];
        assert_eq!((f.name.as_str(), f.size, f.flag), ("l.exe", 7, 1));
        assert_eq!(f.hashes, [0xa7, 0xf4, 0x74, 0x6b]);
    }

    #[test]
    fn truncated_ver3_is_rejected() {
        let d = sample_v3();
        for cut in [13, 20, 30, d.len() - 1] {
            assert!(parse(&d[..cut], &Limits::default()).is_err(), "cut {cut}");
        }
    }

    fn client_file(records: &[(&str, u64)]) -> Vec<u8> {
        let mut m = Vec::new();
        for (path, size) in records {
            m.push(path.len() as u8);
            m.extend(path.as_bytes());
            m.extend(size.to_le_bytes());
            m.extend([0x5a; 16]);
        }
        let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
        z.write_all(&m).unwrap();
        let mut f = vec![0x4f, 0x70, 0xdd, 0x3b, 0];
        f.extend([7u8; 24]);
        f.extend(z.finish().unwrap());
        f
    }

    #[test]
    fn client_version_lists_the_paks() {
        let d = client_file(&[("data\\Packs\\A.pak", 3_387_997), ("data\\Packs\\B.pak", 5)]);
        let c = parse_client_version(&d, &Limits::default()).unwrap();
        assert_eq!(c.header.len(), 29);
        assert_eq!(c.files.len(), 2);
        assert_eq!(c.files[0].path, "data\\Packs\\A.pak");
        assert_eq!(c.files[0].packed_size, 3_387_997);
        assert_eq!(c.files[1].md5, [0x5a; 16]);
    }

    #[test]
    fn damaged_client_version_is_rejected() {
        let d = client_file(&[("data\\Packs\\A.pak", 1)]);
        let l = Limits::default();
        assert!(parse_client_version(&d[..20], &l).is_err());
        assert!(parse_client_version(&d[..d.len() - 4], &l).is_err());
        let mut no_zlib = d.clone();
        no_zlib[29] = 0;
        assert!(parse_client_version(&no_zlib, &l).is_err());
        // A record cut in the middle: inflate fine, records do not tile.
        let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
        z.write_all(&[5, b'a', b'b']).unwrap();
        let mut cut = d[..29].to_vec();
        cut.extend(z.finish().unwrap());
        assert!(parse_client_version(&cut, &l).is_err());
    }
}
