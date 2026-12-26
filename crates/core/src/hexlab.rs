//! Byte-level analysis for the Hex workspace and `adv hex`: dump, search patterns, entropy,
//! byte classes, strings, signatures, the data inspector, checksums and range comparison.
//!
//! Everything here works on a byte slice and allocates a result bounded by an explicit limit,
//! so the same functions serve the command line, the desktop commands and the tests. Nothing
//! here claims to parse a format: the results are hints (see `docs/HEX-VIEWER.md`).

use std::fmt::Write as _;

/// The widest dump row `dump` accepts.
pub const MAX_DUMP_WIDTH: usize = 64;
/// Longest search pattern in bytes, after text encoding.
pub const MAX_PATTERN: usize = 256;

/// Counts of the byte classes of a sample (the classes colour the bytes of the Hex workspace).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ByteClasses {
    /// `0x00`.
    pub null: u64,
    /// Tab, line feed, carriage return and space.
    pub whitespace: u64,
    /// Printable ASCII `0x21..=0x7E`.
    pub printable: u64,
    /// Other ASCII control codes (`0x01..=0x1F` and `0x7F`, apart from the whitespace ones).
    pub control: u64,
    /// `0x80..=0xFF`.
    pub high: u64,
}

/// The class of one byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteClass {
    /// `0x00`.
    Null,
    /// Whitespace.
    Whitespace,
    /// Printable ASCII.
    Printable,
    /// Control code.
    Control,
    /// `0x80..=0xFF`.
    High,
}

/// Which class a byte belongs to.
#[must_use]
pub fn class_of(byte: u8) -> ByteClass {
    match byte {
        0 => ByteClass::Null,
        b'\t' | b'\n' | b'\r' | b' ' => ByteClass::Whitespace,
        0x21..=0x7E => ByteClass::Printable,
        0x80..=0xFF => ByteClass::High,
        _ => ByteClass::Control,
    }
}

/// Counts the classes of `bytes`.
#[must_use]
pub fn classes(bytes: &[u8]) -> ByteClasses {
    let mut c = ByteClasses::default();
    for &b in bytes {
        match class_of(b) {
            ByteClass::Null => c.null += 1,
            ByteClass::Whitespace => c.whitespace += 1,
            ByteClass::Printable => c.printable += 1,
            ByteClass::Control => c.control += 1,
            ByteClass::High => c.high += 1,
        }
    }
    c
}

/// How often every byte value occurs.
#[must_use]
pub fn histogram(bytes: &[u8]) -> [u64; 256] {
    let mut h = [0u64; 256];
    for &b in bytes {
        h[usize::from(b)] += 1;
    }
    h
}

/// Shannon entropy of `bytes` in bits per byte (`0.0` for no bytes, at most `8.0`).
#[must_use]
pub fn entropy(bytes: &[u8]) -> f64 {
    entropy_of(&histogram(bytes), bytes.len() as u64)
}

fn entropy_of(counts: &[u64; 256], total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    let t = total as f64;
    counts
        .iter()
        .filter(|&&c| c > 0)
        .map(|&c| {
            let p = c as f64 / t;
            -p * p.log2()
        })
        .sum()
}

/// Entropy of every `block` bytes (the last block may be shorter), at most `max_blocks` of them.
#[must_use]
pub fn entropy_blocks(bytes: &[u8], block: usize, max_blocks: usize) -> Vec<f64> {
    if block == 0 {
        return Vec::new();
    }
    bytes.chunks(block).take(max_blocks).map(entropy).collect()
}

/// What a given entropy usually means: a hint, not a verdict.
#[must_use]
pub fn entropy_hint(bits: f64) -> &'static str {
    match bits {
        b if b < 0.5 => "empty or constant",
        b if b < 3.5 => "sparse, tables or padding",
        b if b < 5.5 => "text or structured data",
        b if b < 7.5 => "mixed binary or lightly packed",
        _ => "compressed or encrypted looking",
    }
}

/// One row of a hex dump.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DumpRow {
    /// Absolute offset of the first byte of the row.
    pub offset: u64,
    /// The bytes of the row (the last row may be shorter).
    pub bytes: Vec<u8>,
}

/// Cuts `bytes` (which start at `base`) into rows of `width` bytes.
#[must_use]
pub fn dump(bytes: &[u8], base: u64, width: usize) -> Vec<DumpRow> {
    let width = width.clamp(1, MAX_DUMP_WIDTH);
    bytes
        .chunks(width)
        .enumerate()
        .map(|(i, c)| DumpRow {
            offset: base + (i * width) as u64,
            bytes: c.to_vec(),
        })
        .collect()
}

/// The text column of a dump: printable ASCII as is, everything else as `.`.
#[must_use]
pub fn ascii_column(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| {
            if (0x20..0x7F).contains(&b) {
                char::from(b)
            } else {
                '.'
            }
        })
        .collect()
}

/// Renders rows as classic `hexdump -C` text: offset, bytes grouped in 8, `|ascii|`.
#[must_use]
pub fn format_dump(rows: &[DumpRow], width: usize) -> String {
    let width = width.clamp(1, MAX_DUMP_WIDTH);
    let digits = rows.last().map_or(8, |r| {
        format!("{:X}", r.offset + r.bytes.len() as u64)
            .len()
            .max(8)
    });
    let mut out = String::new();
    for row in rows {
        let _ = write!(out, "{:0digits$X}  ", row.offset);
        for i in 0..width {
            match row.bytes.get(i) {
                Some(b) => {
                    let _ = write!(out, "{b:02X} ");
                }
                None => out.push_str("   "),
            }
            if i % 8 == 7 && i + 1 < width {
                out.push(' ');
            }
        }
        let _ = writeln!(out, " |{}|", ascii_column(&row.bytes));
    }
    out
}

/// A search pattern: bytes and a mask (`0xFF` = must match, `0x00` = any byte).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    /// The bytes to find.
    pub bytes: Vec<u8>,
    /// One mask byte per pattern byte.
    pub mask: Vec<u8>,
}

/// Parses `DE AD ?? EF` or `DEADBEEF` (`??` or `?` is any byte).
///
/// # Errors
/// Names the first problem: odd digit count, a non-hex character, no bytes or too many.
pub fn parse_hex_pattern(text: &str) -> Result<Pattern, String> {
    let mut bytes = Vec::new();
    let mut mask = Vec::new();
    let compact: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    let mut i = 0;
    while i < compact.len() {
        if compact[i] == '?' {
            i += if compact.get(i + 1) == Some(&'?') {
                2
            } else {
                1
            };
            bytes.push(0);
            mask.push(0);
            continue;
        }
        let pair = compact
            .get(i..i + 2)
            .ok_or_else(|| "the hex pattern has an odd number of digits".to_owned())?;
        let byte = u8::from_str_radix(&pair.iter().collect::<String>(), 16)
            .map_err(|_| format!("`{}` is not a hex byte", pair.iter().collect::<String>()))?;
        bytes.push(byte);
        mask.push(0xFF);
        i += 2;
    }
    check_pattern(Pattern { bytes, mask })
}

fn check_pattern(p: Pattern) -> Result<Pattern, String> {
    if p.bytes.is_empty() {
        return Err("the pattern is empty".to_owned());
    }
    if p.bytes.len() > MAX_PATTERN {
        return Err(format!("the pattern is longer than {MAX_PATTERN} bytes"));
    }
    Ok(p)
}

/// The text encodings a text search can use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextEncoding {
    /// 7-bit ASCII (other characters are refused).
    Ascii,
    /// UTF-8.
    Utf8,
    /// UTF-16, little-endian.
    Utf16Le,
    /// UTF-16, big-endian.
    Utf16Be,
}

impl TextEncoding {
    /// Reads `ascii`, `utf8`, `utf16le` or `utf16be` (also with a dash or underscore).
    ///
    /// # Errors
    /// Lists the accepted names.
    pub fn parse(name: &str) -> Result<Self, String> {
        match name.to_ascii_lowercase().replace(['-', '_'], "").as_str() {
            "ascii" => Ok(Self::Ascii),
            "utf8" => Ok(Self::Utf8),
            "utf16le" | "utf16" => Ok(Self::Utf16Le),
            "utf16be" => Ok(Self::Utf16Be),
            _ => Err(format!(
                "unknown encoding `{name}`: use ascii, utf8, utf16le or utf16be"
            )),
        }
    }
}

/// The pattern that finds `text` in the given encoding.
///
/// # Errors
/// For text that is empty, not ASCII in ASCII mode, or longer than [`MAX_PATTERN`] bytes.
pub fn text_pattern(text: &str, encoding: TextEncoding) -> Result<Pattern, String> {
    let bytes: Vec<u8> = match encoding {
        TextEncoding::Ascii => {
            if !text.is_ascii() {
                return Err("ASCII search takes 7-bit characters only".to_owned());
            }
            text.as_bytes().to_vec()
        }
        TextEncoding::Utf8 => text.as_bytes().to_vec(),
        TextEncoding::Utf16Le => text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        TextEncoding::Utf16Be => text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
    };
    let mask = vec![0xFF; bytes.len()];
    check_pattern(Pattern { bytes, mask })
}

/// Whether `window` (as long as the pattern) matches it under the mask.
#[must_use]
pub fn matches_at(window: &[u8], pattern: &Pattern) -> bool {
    window.len() == pattern.bytes.len()
        && window
            .iter()
            .zip(&pattern.bytes)
            .zip(&pattern.mask)
            .all(|((&w, &p), &m)| w & m == p & m)
}

/// Offsets (relative to `bytes`) where `pattern` matches, from `from`, at most `limit` of them.
/// Overlapping matches are all reported.
#[must_use]
pub fn find(bytes: &[u8], pattern: &Pattern, from: usize, limit: usize) -> Vec<usize> {
    let n = pattern.bytes.len();
    if n == 0 || bytes.len() < n || limit == 0 {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for start in from..=bytes.len() - n {
        if matches_at(&bytes[start..start + n], pattern) {
            hits.push(start);
            if hits.len() >= limit {
                break;
            }
        }
    }
    hits
}

/// A string found in the bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundString {
    /// Offset of the first byte.
    pub offset: usize,
    /// How it is stored.
    pub encoding: &'static str,
    /// The text (printable ASCII only).
    pub text: String,
}

/// Printable-ASCII strings of at least `min_len` characters, stored as ASCII or as UTF-16 (both
/// byte orders, both alignments), in offset order and without overlaps; at most `limit`.
#[must_use]
pub fn strings(bytes: &[u8], min_len: usize, utf16: bool, limit: usize) -> Vec<FoundString> {
    let min_len = min_len.max(1);
    let mut found = Vec::new();
    let mut start = None;
    for i in 0..=bytes.len() {
        let printable = bytes.get(i).is_some_and(|b| (0x20..0x7F).contains(b));
        match (printable, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                if i - s >= min_len {
                    found.push(FoundString {
                        offset: s,
                        encoding: "ASCII",
                        text: bytes[s..i].iter().map(|&b| char::from(b)).collect(),
                    });
                }
                start = None;
            }
            _ => {}
        }
    }
    if utf16 {
        for (le, name) in [(true, "UTF-16LE"), (false, "UTF-16BE")] {
            for align in 0..2 {
                let (mut s, mut text) = (None, String::new());
                let mut o = align;
                while o <= bytes.len() {
                    let unit = bytes.get(o..o + 2).map(|p| {
                        if le {
                            u16::from_le_bytes([p[0], p[1]])
                        } else {
                            u16::from_be_bytes([p[0], p[1]])
                        }
                    });
                    match unit {
                        Some(u) if (0x20..0x7F).contains(&u) => {
                            s.get_or_insert(o);
                            text.push(char::from(u as u8));
                        }
                        _ => {
                            if let Some(from) = s.take()
                                && text.chars().count() >= min_len
                            {
                                found.push(FoundString {
                                    offset: from,
                                    encoding: name,
                                    text: std::mem::take(&mut text),
                                });
                            }
                            text.clear();
                        }
                    }
                    o += 2;
                }
            }
        }
    }
    // The same text can be read as UTF-16LE and, one byte earlier, as UTF-16BE (a zero byte before
    // it is its neighbour's terminator): keep the little-endian reading, the usual one in game data.
    let little: Vec<(usize, usize, String)> = found
        .iter()
        .filter(|f| f.encoding == "UTF-16LE")
        .map(|f| (f.offset, f.offset + f.text.len() * 2, f.text.clone()))
        .collect();
    found.retain(|f| {
        f.encoding != "UTF-16BE"
            || !little.iter().any(|(from, to, text)| {
                *text == f.text && f.offset < *to && *from < f.offset + f.text.len() * 2
            })
    });
    found.sort_by_key(|f| f.offset);
    let mut out = Vec::new();
    let mut covered = 0usize;
    for f in found {
        if f.offset < covered {
            continue;
        }
        covered = f.offset + f.text.len() * if f.encoding == "ASCII" { 1 } else { 2 };
        out.push(f);
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// A known byte signature.
#[derive(Debug, Clone, Copy)]
pub struct KnownSignature {
    /// What it usually means.
    pub name: &'static str,
    /// The bytes at the start.
    pub bytes: &'static [u8],
}

/// The signatures the scan knows; matching one proves nothing about the rest of the file.
pub const SIGNATURES: &[KnownSignature] = &[
    KnownSignature {
        name: "PNG image",
        bytes: &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A],
    },
    KnownSignature {
        name: "JPEG image",
        bytes: &[0xFF, 0xD8, 0xFF],
    },
    KnownSignature {
        name: "GIF image",
        bytes: b"GIF8",
    },
    KnownSignature {
        name: "DDS texture",
        bytes: b"DDS ",
    },
    KnownSignature {
        name: "ZIP archive",
        bytes: &[b'P', b'K', 3, 4],
    },
    KnownSignature {
        name: "7-Zip archive",
        bytes: &[b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C],
    },
    KnownSignature {
        name: "GZIP stream",
        bytes: &[0x1F, 0x8B, 0x08],
    },
    KnownSignature {
        name: "XZ stream",
        bytes: &[0xFD, b'7', b'z', b'X', b'Z', 0],
    },
    KnownSignature {
        name: "Ogg container",
        bytes: b"OggS",
    },
    KnownSignature {
        name: "RIFF container",
        bytes: b"RIFF",
    },
    KnownSignature {
        name: "FMOD FSB5 bank",
        bytes: b"FSB5",
    },
    KnownSignature {
        name: "FMOD FSB4 bank",
        bytes: b"FSB4",
    },
    KnownSignature {
        name: "FMOD event project",
        bytes: b"FEV1",
    },
    KnownSignature {
        name: "Windows executable",
        bytes: b"MZ",
    },
    KnownSignature {
        name: "ELF executable",
        bytes: &[0x7F, b'E', b'L', b'F'],
    },
    KnownSignature {
        name: "SQLite database",
        bytes: b"SQLite format 3",
    },
    KnownSignature {
        name: "PDF document",
        bytes: b"%PDF-",
    },
    KnownSignature {
        name: "RAR archive",
        bytes: b"Rar!\x1A\x07",
    },
    KnownSignature {
        name: "Zstandard stream",
        bytes: &[0x28, 0xB5, 0x2F, 0xFD],
    },
    KnownSignature {
        name: "FLAC audio",
        bytes: b"fLaC",
    },
    KnownSignature {
        name: "Matroska / WebM",
        bytes: &[0x1A, 0x45, 0xDF, 0xA3],
    },
    KnownSignature {
        name: "TIFF image (little-endian)",
        bytes: &[b'I', b'I', 0x2A, 0x00],
    },
    KnownSignature {
        name: "TIFF image (big-endian)",
        bytes: &[b'M', b'M', 0x00, 0x2A],
    },
    KnownSignature {
        name: "ID3 tag (MP3 audio)",
        bytes: b"ID3",
    },
    KnownSignature {
        name: "BZip2 stream",
        bytes: b"BZh",
    },
    KnownSignature {
        name: "Windows icon (ICO)",
        bytes: &[0, 0, 1, 0],
    },
    KnownSignature {
        name: "Windows cursor (CUR)",
        bytes: &[0, 0, 2, 0],
    },
    KnownSignature {
        name: "Zlib stream (default)",
        bytes: &[0x78, 0x9C],
    },
    KnownSignature {
        name: "Zlib stream (best)",
        bytes: &[0x78, 0xDA],
    },
    KnownSignature {
        name: "Zlib stream (fast)",
        bytes: &[0x78, 0x01],
    },
    KnownSignature {
        name: "UTF-8 text (BOM)",
        bytes: &[0xEF, 0xBB, 0xBF],
    },
    KnownSignature {
        name: "UTF-16 little-endian text (BOM)",
        bytes: &[0xFF, 0xFE],
    },
    KnownSignature {
        name: "UTF-16 big-endian text (BOM)",
        bytes: &[0xFE, 0xFF],
    },
];

/// A signature found at an offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignatureHit {
    /// Offset of the first byte.
    pub offset: usize,
    /// Which signature.
    pub name: &'static str,
}

/// The signature `bytes` starts with, if any (the longest wins).
#[must_use]
pub fn identify(bytes: &[u8]) -> Option<&'static str> {
    SIGNATURES
        .iter()
        .filter(|s| bytes.starts_with(s.bytes))
        .max_by_key(|s| s.bytes.len())
        .map(|s| s.name)
}

/// Every place a signature of at least 3 bytes occurs (short ones such as `MZ` or zlib headers
/// are too common inside data to scan for), in offset order, at most `limit`.
#[must_use]
pub fn scan_signatures(bytes: &[u8], limit: usize) -> Vec<SignatureHit> {
    let mut hits = Vec::new();
    let long: Vec<&KnownSignature> = SIGNATURES
        .iter()
        .filter(|s| {
            (s.bytes.len() >= 4 || s.name == "JPEG image")
                && !s.name.contains("(ICO)")
                && !s.name.contains("(CUR)")
        })
        .collect();
    for i in 0..bytes.len() {
        let rest = &bytes[i..];
        if let Some(s) = long
            .iter()
            .filter(|s| rest.starts_with(s.bytes) && (s.name != "JPEG image" || jpeg_marker(rest)))
            .max_by_key(|s| s.bytes.len())
        {
            hits.push(SignatureHit {
                offset: i,
                name: s.name,
            });
            if hits.len() >= limit {
                break;
            }
        }
    }
    hits
}

/// The values of the data inspector at one position.
#[derive(Debug, Clone, PartialEq)]
pub struct Inspection {
    /// Unsigned 8-bit.
    pub u8: Option<u8>,
    /// Signed 8-bit.
    pub i8: Option<i8>,
    /// Unsigned 16-bit.
    pub u16: Option<u16>,
    /// Signed 16-bit.
    pub i16: Option<i16>,
    /// Unsigned 32-bit.
    pub u32: Option<u32>,
    /// Signed 32-bit.
    pub i32: Option<i32>,
    /// Unsigned 64-bit.
    pub u64: Option<u64>,
    /// Signed 64-bit.
    pub i64: Option<i64>,
    /// 32-bit float.
    pub f32: Option<f32>,
    /// 64-bit float.
    pub f64: Option<f64>,
}

/// Reads the integer and float values that start at `at`, in the given byte order; a value that
/// does not fit before the end is `None`.
#[must_use]
pub fn inspect(bytes: &[u8], at: usize, little_endian: bool) -> Inspection {
    fn take<const N: usize>(bytes: &[u8], at: usize, le: bool) -> Option<[u8; N]> {
        let mut a: [u8; N] = bytes.get(at..at.checked_add(N)?)?.try_into().ok()?;
        if !le {
            a.reverse();
        }
        Some(a)
    }
    let le = little_endian;
    Inspection {
        u8: take::<1>(bytes, at, le).map(u8::from_le_bytes),
        i8: take::<1>(bytes, at, le).map(i8::from_le_bytes),
        u16: take::<2>(bytes, at, le).map(u16::from_le_bytes),
        i16: take::<2>(bytes, at, le).map(i16::from_le_bytes),
        u32: take::<4>(bytes, at, le).map(u32::from_le_bytes),
        i32: take::<4>(bytes, at, le).map(i32::from_le_bytes),
        u64: take::<8>(bytes, at, le).map(u64::from_le_bytes),
        i64: take::<8>(bytes, at, le).map(i64::from_le_bytes),
        f32: take::<4>(bytes, at, le).map(f32::from_le_bytes),
        f64: take::<8>(bytes, at, le).map(f64::from_le_bytes),
    }
}

/// CRC-32 lookup table (IEEE, reflected polynomial `0xEDB88320`).
const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 == 1 {
                (c >> 1) ^ 0xEDB8_8320
            } else {
                c >> 1
            };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

/// All checksums of a byte stream, fed in pieces so a pack of any size needs no memory.
pub struct Digests {
    len: u64,
    crc: u32,
    adler: (u32, u32),
    md5: md5::Md5,
    sha: sha2::Sha256,
}

/// The finished checksums of a [`Digests`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestSet {
    /// Number of bytes hashed.
    pub len: u64,
    /// CRC-32 (IEEE).
    pub crc32: u32,
    /// Adler-32.
    pub adler32: u32,
    /// MD5, lower-case hex.
    pub md5: String,
    /// SHA-256, lower-case hex.
    pub sha256: String,
}

impl Default for Digests {
    fn default() -> Self {
        Self::new()
    }
}

impl Digests {
    /// Starts an empty stream.
    #[must_use]
    pub fn new() -> Self {
        use md5::Digest;
        Self {
            len: 0,
            crc: 0xFFFF_FFFF,
            adler: (1, 0),
            md5: md5::Md5::new(),
            sha: sha2::Sha256::new(),
        }
    }

    /// Adds the next piece of the stream.
    pub fn update(&mut self, bytes: &[u8]) {
        use md5::Digest;
        self.len += bytes.len() as u64;
        for &b in bytes {
            self.crc = CRC_TABLE[usize::from((self.crc as u8) ^ b)] ^ (self.crc >> 8);
        }
        let (mut a, mut b) = self.adler;
        for chunk in bytes.chunks(5552) {
            for &x in chunk {
                a += u32::from(x);
                b += a;
            }
            a %= 65_521;
            b %= 65_521;
        }
        self.adler = (a, b);
        self.md5.update(bytes);
        self.sha.update(bytes);
    }

    /// Ends the stream.
    #[must_use]
    pub fn finish(self) -> DigestSet {
        use md5::Digest;
        let hex = |d: &[u8]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
        DigestSet {
            len: self.len,
            crc32: !self.crc,
            adler32: (self.adler.1 << 16) | self.adler.0,
            md5: hex(&self.md5.finalize()),
            sha256: hex(&self.sha.finalize()),
        }
    }
}

/// SHA-256 and size of everything `reader` yields, read in 1 MiB pieces (any size, no memory growth).
///
/// # Errors
///
/// Returns the read error of `reader`.
pub fn sha256_reader<R: std::io::Read>(mut reader: R) -> std::io::Result<(u64, String)> {
    use sha2::Digest;
    let mut hash = sha2::Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut len = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        len += n as u64;
    }
    Ok((
        len,
        hash.finalize().iter().map(|b| format!("{b:02x}")).collect(),
    ))
}

/// CRC-32 (the checksum of `.pak` entries and ZIP).
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut d = Digests::new();
    d.update(bytes);
    d.finish().crc32
}

/// Adler-32 (the checksum at the end of a zlib stream).
#[must_use]
pub fn adler32(bytes: &[u8]) -> u32 {
    let mut d = Digests::new();
    d.update(bytes);
    d.finish().adler32
}

/// A run of bytes that differ between two inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffRange {
    /// Offset of the first differing byte.
    pub offset: usize,
    /// Number of bytes in the run (a length difference counts as one run at the end).
    pub len: usize,
}

/// The runs of differing bytes of `a` and `b`, at most `limit`. Bytes past the end of the
/// shorter input form one final run.
#[must_use]
pub fn diff_ranges(a: &[u8], b: &[u8], limit: usize) -> Vec<DiffRange> {
    let common = a.len().min(b.len());
    let mut runs: Vec<DiffRange> = Vec::new();
    let mut i = 0;
    while i < common && runs.len() < limit {
        if a[i] == b[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < common && a[i] != b[i] {
            i += 1;
        }
        runs.push(DiffRange {
            offset: start,
            len: i - start,
        });
    }
    if a.len() != b.len() && runs.len() < limit {
        let tail = a.len().abs_diff(b.len());
        match runs.last_mut() {
            Some(last) if last.offset + last.len == common => last.len += tail,
            _ => runs.push(DiffRange {
                offset: common,
                len: tail,
            }),
        }
    }
    runs
}

/// A JPEG start inside other data must be followed by a real first segment, or three bytes
/// `FF D8 FF` found in audio or compressed data would be reported as pictures.
fn jpeg_marker(rest: &[u8]) -> bool {
    match rest.get(3) {
        Some(0xE0) => rest.get(6..10) == Some(b"JFIF".as_slice()),
        Some(0xE1) => rest.get(6..10) == Some(b"Exif".as_slice()),
        Some(0xDB | 0xEE) => true,
        _ => false,
    }
}

/// Describes the header of `bytes` in more detail than [`identify`]: the kind of a PE file, the
/// subtype of a RIFF container, the image count of an icon, text kinds, Allods bank wrappers.
/// `total` is the size of the whole resource (some formats start with their own size).
#[must_use]
pub fn describe_header(bytes: &[u8], total: u64) -> Option<String> {
    let u16_at = |o: usize| {
        bytes
            .get(o..o + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
    };
    let u32_at = |o: usize| {
        bytes
            .get(o..o + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    if bytes.starts_with(b"MZ") {
        let pe = u32_at(0x3C).map(|o| o as usize);
        return Some(
            match pe.filter(|&o| bytes.get(o..o + 4) == Some(b"PE\0\0".as_slice())) {
                Some(o) => {
                    let arch = match u16_at(o + 4) {
                        Some(0x014C) => "x86",
                        Some(0x8664) => "x64",
                        Some(0xAA64) => "ARM64",
                        Some(0x01C4) => "ARM",
                        _ => "unknown CPU",
                    };
                    let kind = if u16_at(o + 22).is_some_and(|c| c & 0x2000 != 0) {
                        "DLL"
                    } else {
                        "EXE"
                    };
                    format!("Windows PE executable ({arch}, {kind})")
                }
                None => "DOS/Windows MZ executable".to_string(),
            },
        );
    }
    if bytes.starts_with(b"RIFF") && bytes.len() >= 12 {
        let kind = match &bytes[8..12] {
            b"WAVE" => "WAV audio".to_string(),
            b"WEBP" => "WebP image".to_string(),
            b"AVI " => "AVI video".to_string(),
            b"FEV " => "FMOD event project".to_string(),
            other => format!("RIFF container ({})", String::from_utf8_lossy(other)),
        };
        return Some(format!("{kind} (RIFF)"));
    }
    if bytes.starts_with(&[0, 0, 1, 0]) || bytes.starts_with(&[0, 0, 2, 0]) {
        let count = u16_at(4)?;
        let icon = bytes[2] == 1;
        // an entry is 16 bytes: width, height, colours, 0, planes, bits, size, offset
        let first = bytes.get(6..22)?;
        let sane = (1..=256).contains(&count)
            && first[3] == 0
            && u32::from_le_bytes([first[8], first[9], first[10], first[11]]) > 0;
        return sane.then(|| {
            format!(
                "{} ({count} image{})",
                if icon {
                    "Windows icon (ICO)"
                } else {
                    "Windows cursor (CUR)"
                },
                if count == 1 { "" } else { "s" }
            )
        });
    }
    if bytes.starts_with(b"BM") && matches!(u32_at(14), Some(12 | 40 | 52 | 56 | 108 | 124)) {
        return Some("BMP image".to_string());
    }
    if bytes.get(4..8) == Some(b"ftyp".as_slice()) {
        return Some("MP4 / QuickTime container".to_string());
    }
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] & 0xE0 == 0xE0 && bytes[1] & 0x06 != 0 {
        return Some("MP3 audio (frame sync)".to_string());
    }
    if bytes.get(4..8) == Some(b"FSB5".as_slice()) || bytes.get(4..8) == Some(b"FSB4".as_slice()) {
        let size_prefix = u32_at(0).is_some_and(|n| u64::from(n) == total);
        return Some(format!(
            "FMOD sound bank with a 4-byte {} prefix (Allods .bsb wrapper)",
            if size_prefix { "size" } else { "unknown" }
        ));
    }
    if let Some(name) = identify(bytes) {
        if name.starts_with("Zlib") {
            return Some(format!("{name}; Allods .bin resources are stored this way"));
        }
        return Some(name.to_string());
    }
    text_kind(bytes)
}

/// Recognises text: XML/SVG/HTML/JSON/script starts, otherwise plain text when nearly every byte
/// is printable and there is no zero byte.
fn text_kind(bytes: &[u8]) -> Option<String> {
    let head = &bytes[..bytes.len().min(512)];
    let text = String::from_utf8_lossy(head);
    let t = text.trim_start_matches('\u{feff}').trim_start();
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("<svg") || (lower.starts_with("<?xml") && lower.contains("<svg")) {
        return Some("SVG image (XML text)".to_string());
    }
    if lower.starts_with("<?xml") {
        return Some("XML text".to_string());
    }
    if lower.starts_with("<!doctype html") || lower.starts_with("<html") {
        return Some("HTML text".to_string());
    }
    if lower.starts_with("#!") {
        return Some("Script text (shebang)".to_string());
    }
    let c = classes(head);
    let printable = (c.printable + c.whitespace) * 100;
    if !head.is_empty()
        && c.null == 0
        && c.high == 0
        && c.control == 0
        && printable >= 95 * head.len() as u64
    {
        let first = t.chars().next();
        return Some(
            if matches!(first, Some('{' | '[')) {
                "Text (JSON-like)"
            } else {
                "Plain text"
            }
            .to_string(),
        );
    }
    None
}

/// Binary data holds many short runs of printable bytes by chance (audio samples read as UTF-16
/// look like `()+.+0,`); a real string is mostly letters, digits, spaces and path characters.
fn plausible_text(text: &str) -> bool {
    let total = text.chars().count().max(1);
    let wordy = text
        .chars()
        .filter(|c| c.is_alphanumeric() || " _.-/\\:".contains(*c))
        .count();
    wordy * 10 >= total * 7
}

/// Bytes per entropy block in an [`Analysis`].
pub const ANALYSIS_BLOCK: usize = 1024;

/// One 32-bit word of the header, read in both byte orders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderWord {
    /// Offset of the word.
    pub offset: usize,
    /// The four bytes as `AA BB CC DD`.
    pub hex: String,
    /// Little-endian value.
    pub u32_le: u32,
    /// Big-endian value.
    pub u32_be: u32,
    /// The four bytes as text (`.` for non-printable).
    pub ascii: String,
}

/// The heuristic overview of a sample (the start of a resource); not a format parser.
#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    /// Bytes analysed.
    pub sample_bytes: usize,
    /// Size of the whole resource.
    pub total_size: u64,
    /// Name of the header signature, or a "no known signature" text.
    pub signature: String,
    /// Shannon entropy in bits per byte.
    pub entropy: f64,
    /// Share of printable bytes (text and `\t \n \r`), percent.
    pub printable_percent: f64,
    /// Share of zero bytes, percent.
    pub zero_percent: f64,
    /// Bytes per class.
    pub classes: ByteClasses,
    /// Entropy of each [`ANALYSIS_BLOCK`]-byte block.
    pub blocks: Vec<f64>,
    /// Printable strings (ASCII and UTF-16).
    pub strings: Vec<FoundString>,
    /// Known signatures found after the first byte.
    pub markers: Vec<SignatureHit>,
    /// The first 64 bytes as 32-bit words.
    pub header_words: Vec<HeaderWord>,
    /// The most frequent byte values, most frequent first.
    pub common: Vec<(u8, u64)>,
    /// Lines about the structure of the resource, filled in by the caller that can parse it
    /// (the session adds what the viewer's own parsers found: model, texture, sound bank ...).
    pub notes: Vec<String>,
    /// Named byte ranges of a known container format (PE sections, ICO images, chunks ...).
    pub structure: Vec<crate::hexstruct::StructMarker>,
}

/// Analyses a sample; `total_size` is the size of the whole resource.
#[must_use]
pub fn analyze(sample: &[u8], total_size: u64) -> Analysis {
    let c = classes(sample);
    let n = sample.len().max(1) as f64;
    let signature = describe_header(sample, total_size)
        .unwrap_or_else(|| "Unknown / no known header signature".to_string());
    let hist = histogram(sample);
    let mut common: Vec<(u8, u64)> = hist
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .map(|(b, n)| (b as u8, *n))
        .collect();
    common.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    common.truncate(8);
    let header_words = sample
        .as_chunks::<4>()
        .0
        .iter()
        .take(16)
        .enumerate()
        .map(|(i, w)| HeaderWord {
            offset: i * 4,
            hex: w
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(" "),
            u32_le: u32::from_le_bytes([w[0], w[1], w[2], w[3]]),
            u32_be: u32::from_be_bytes([w[0], w[1], w[2], w[3]]),
            ascii: ascii_column(w.as_slice()),
        })
        .collect();
    Analysis {
        sample_bytes: sample.len(),
        total_size,
        signature,
        entropy: entropy(sample),
        printable_percent: (c.printable + c.whitespace) as f64 * 100.0 / n,
        zero_percent: c.null as f64 * 100.0 / n,
        classes: c,
        blocks: entropy_blocks(sample, ANALYSIS_BLOCK, 64),
        strings: strings(sample, 5, true, 400)
            .into_iter()
            .filter(|f| plausible_text(&f.text))
            .take(40)
            .collect(),
        markers: scan_signatures(sample, 33)
            .into_iter()
            .filter(|h| h.offset > 0)
            .take(32)
            .collect(),
        header_words,
        common,
        notes: Vec::new(),
        structure: crate::hexstruct::markers(sample),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn analysis_drops_chance_strings_of_binary_data() {
        let mut data = vec![0xFFu8, 0xFE];
        data.extend("()+.+0,".encode_utf16().flat_map(u16::to_le_bytes));
        data.extend([0xFF, 0xFF, 0x80, 0x00]);
        data.extend(b"h|}K\x01\x02Real name here\x03");
        let a = analyze(&data, data.len() as u64);
        let texts: Vec<&str> = a.strings.iter().map(|f| f.text.as_str()).collect();
        assert_eq!(texts, ["Real name here"], "{texts:?}");
    }

    #[test]
    fn headers_of_common_formats_are_described() {
        let mut pe = vec![0u8; 0x100];
        pe[..2].copy_from_slice(b"MZ");
        pe[0x3C] = 0x80;
        pe[0x80..0x84].copy_from_slice(b"PE\0\0");
        pe[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
        pe[0x80 + 22..0x80 + 24].copy_from_slice(&0x2022u16.to_le_bytes());
        assert_eq!(
            describe_header(&pe, 0x100).as_deref(),
            Some("Windows PE executable (x64, DLL)")
        );
        assert_eq!(
            describe_header(b"MZ\x90\0", 4).as_deref(),
            Some("DOS/Windows MZ executable")
        );
        assert_eq!(
            describe_header(b"RIFF\x24\0\0\0WAVEfmt ", 40).as_deref(),
            Some("WAV audio (RIFF)")
        );
        let mut ico = vec![0, 0, 1, 0, 2, 0];
        ico.extend([16, 16, 0, 0, 1, 0, 32, 0, 0x68, 0x04, 0, 0, 0x26, 0, 0, 0]);
        assert_eq!(
            describe_header(&ico, 2000).as_deref(),
            Some("Windows icon (ICO) (2 images)")
        );
        assert_eq!(
            describe_header(b"<?xml version=\"1.0\"?><svg width=\"1\"/>", 40).as_deref(),
            Some("SVG image (XML text)")
        );
        assert_eq!(
            describe_header(b"# a script\nWrite-Host hi\n", 25).as_deref(),
            Some("Plain text")
        );
        let mut bank = 20u32.to_le_bytes().to_vec();
        bank.extend(b"FSB5....");
        assert!(describe_header(&bank, 20).is_some_and(|d| d.contains("size prefix")));
        assert_eq!(describe_header(&[0xF0, 0x80, 0x00, 0x01], 4), None);
    }

    #[test]
    fn a_jpeg_start_inside_other_data_needs_a_real_first_segment() {
        let mut audio = vec![1u8; 64];
        audio.extend([0xFF, 0xD8, 0xFF, 0x00, 1, 2, 3]);
        assert!(scan_signatures(&audio, 8).is_empty());
        let mut jpeg = vec![1u8; 8];
        jpeg.extend([0xFF, 0xD8, 0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F', 0]);
        assert_eq!(
            scan_signatures(&jpeg, 8)
                .iter()
                .map(|h| h.name)
                .collect::<Vec<_>>(),
            ["JPEG image"]
        );
    }

    #[test]
    fn analysis_summarises_a_sample() {
        let mut data = b"DDS \0\0\0\0texture payload text".to_vec();
        data.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        let a = analyze(&data, 5000);
        assert_eq!(a.signature, "DDS texture");
        assert_eq!(a.total_size, 5000);
        assert_eq!(a.sample_bytes, data.len());
        assert_eq!(a.classes.null, 4);
        assert!(
            a.markers
                .iter()
                .any(|m| m.name == "PNG image" && m.offset > 0)
        );
        assert!(a.strings.iter().any(|f| f.text.contains("texture payload")));
        assert_eq!(a.header_words[0].hex, "44 44 53 20");
        assert_eq!(a.header_words[0].u32_le, 0x2053_4444);
        assert_eq!(a.header_words[0].ascii, "DDS ");
        assert!(a.common.len() <= 8 && a.common[0].1 >= a.common[a.common.len() - 1].1);
        assert_eq!(analyze(b"\xEF\xBB\xBFhi", 5).signature, "UTF-8 text (BOM)");
        assert!(
            analyze(&[0x78, 0x9C, 1], 3)
                .signature
                .starts_with("Zlib stream")
        );
        assert_eq!(analyze(&[], 0).sample_bytes, 0);
    }

    #[test]
    fn digests_match_known_vectors_and_do_not_depend_on_piece_size() {
        let whole = |data: &[u8]| {
            let mut d = Digests::new();
            d.update(data);
            d.finish()
        };
        let abc = whole(b"abc");
        assert_eq!(abc.md5, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            abc.sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(abc.crc32, 0x3524_41C2);
        assert_eq!(abc.adler32, 0x024D_0127);
        let data: Vec<u8> = (0..20_000u32).map(|i| (i * 7 + 3) as u8).collect();
        let mut pieces = Digests::new();
        for chunk in data.chunks(777) {
            pieces.update(chunk);
        }
        assert_eq!(pieces.finish(), whole(&data));
    }

    use super::*;

    #[test]
    fn classes_and_histogram_count_every_byte_once() {
        let data = [0, b' ', b'A', 1, 0x80, 0x7F];
        let c = classes(&data);
        assert_eq!(
            (c.null, c.whitespace, c.printable, c.control, c.high),
            (1, 1, 1, 2, 1)
        );
        assert_eq!(histogram(&data).iter().sum::<u64>(), data.len() as u64);
    }

    #[test]
    fn entropy_of_constant_and_uniform_data() {
        assert_eq!(entropy(&[]), 0.0);
        assert_eq!(entropy(&[7; 100]), 0.0);
        let all: Vec<u8> = (0..=255).collect();
        assert!((entropy(&all) - 8.0).abs() < 1e-9);
        assert_eq!(entropy_blocks(&[0; 10], 4, 100).len(), 3);
        assert_eq!(entropy_blocks(&[0; 10], 4, 2).len(), 2);
        assert!(entropy_blocks(&[0; 10], 0, 2).is_empty());
        assert_eq!(entropy_hint(7.9), "compressed or encrypted looking");
    }

    #[test]
    fn dump_formats_like_hexdump() {
        let rows = dump(b"Hello, Allods!\x00\x01", 0x10, 16);
        assert_eq!(rows.len(), 1);
        let text = format_dump(&rows, 16);
        assert_eq!(
            text,
            "00000010  48 65 6C 6C 6F 2C 20 41  6C 6C 6F 64 73 21 00 01  |Hello, Allods!..|\n"
        );
        assert_eq!(dump(&[0; 40], 0, 16).len(), 3);
        assert_eq!(
            dump(&[0; 5], 0, 0).len(),
            5,
            "a zero width is raised to one byte"
        );
    }

    #[test]
    fn hex_patterns_with_wildcards() {
        let p = parse_hex_pattern("DE AD ?? EF").expect("pattern");
        assert_eq!(p.bytes, [0xDE, 0xAD, 0, 0xEF]);
        assert_eq!(p.mask, [0xFF, 0xFF, 0, 0xFF]);
        assert_eq!(
            parse_hex_pattern("deadbeef").expect("compact").bytes,
            [0xDE, 0xAD, 0xBE, 0xEF]
        );
        assert!(parse_hex_pattern("ABC").is_err());
        assert!(parse_hex_pattern("ZZ").is_err());
        assert!(parse_hex_pattern("").is_err());
        assert!(parse_hex_pattern(&"AA".repeat(MAX_PATTERN + 1)).is_err());
    }

    #[test]
    fn text_patterns_in_every_encoding() {
        assert_eq!(
            text_pattern("Ab", TextEncoding::Ascii)
                .expect("ascii")
                .bytes,
            b"Ab"
        );
        assert_eq!(
            text_pattern("Ab", TextEncoding::Utf16Le).expect("le").bytes,
            [b'A', 0, b'b', 0]
        );
        assert_eq!(
            text_pattern("Ab", TextEncoding::Utf16Be).expect("be").bytes,
            [0, b'A', 0, b'b']
        );
        assert!(text_pattern("é", TextEncoding::Ascii).is_err());
        assert_eq!(
            text_pattern("é", TextEncoding::Utf8)
                .expect("utf8")
                .bytes
                .len(),
            2
        );
        assert!(TextEncoding::parse("UTF-16LE").is_ok());
        assert!(TextEncoding::parse("latin1").is_err());
    }

    #[test]
    fn find_reports_overlaps_and_honours_mask_from_and_limit() {
        let data = b"aaaa-ab-aXb";
        let p = text_pattern("aa", TextEncoding::Ascii).expect("p");
        assert_eq!(find(data, &p, 0, 10), [0, 1, 2]);
        assert_eq!(find(data, &p, 1, 10), [1, 2]);
        assert_eq!(find(data, &p, 0, 1), [0]);
        let wild = parse_hex_pattern("61 ?? 62").expect("p");
        assert_eq!(find(data, &wild, 0, 10), [8]);
        assert!(find(b"ab", &p, 0, 10).is_empty());
    }

    #[test]
    fn strings_in_ascii_and_utf16_without_overlap() {
        let mut data = b"\x00\x01hello worlds\x00\x00".to_vec();
        data.extend("Name".encode_utf16().flat_map(u16::to_le_bytes));
        data.extend([0, 0, b'a', b'b', 0]);
        let found = strings(&data, 4, true, 100);
        assert_eq!(
            found
                .iter()
                .map(|f| (f.encoding, f.text.as_str()))
                .collect::<Vec<_>>(),
            [("ASCII", "hello worlds"), ("UTF-16LE", "Name")]
        );
        assert_eq!(strings(&data, 4, false, 100).len(), 1);
        assert_eq!(strings(&data, 4, true, 1).len(), 1);
    }

    #[test]
    fn signatures_are_identified_and_scanned() {
        assert_eq!(identify(b"\x89PNG\r\n\x1a\nxxxx"), Some("PNG image"));
        assert_eq!(identify(b"MZ\x90"), Some("Windows executable"));
        assert_eq!(identify(b"nothing"), None);
        let mut data = vec![0u8; 20];
        data.extend(b"OggS");
        data.extend([0; 10]);
        data.extend(b"DDS ");
        let hits = scan_signatures(&data, 10);
        assert_eq!(
            hits.iter().map(|h| (h.offset, h.name)).collect::<Vec<_>>(),
            [(20, "Ogg container"), (34, "DDS texture")]
        );
        assert_eq!(scan_signatures(&data, 1).len(), 1);
        assert!(
            scan_signatures(b"MZ MZ x\x78\x9c", 10).is_empty(),
            "short signatures are not scanned for"
        );
    }

    #[test]
    fn inspector_reads_both_byte_orders_and_stops_at_the_end() {
        let data = [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08];
        let le = inspect(&data, 0, true);
        assert_eq!(
            (le.u16, le.u32, le.u64),
            (Some(0x0201), Some(0x0403_0201), Some(0x0807_0605_0403_0201))
        );
        let be = inspect(&data, 0, false);
        assert_eq!(
            (be.u16, be.u32, be.u64),
            (Some(0x0102), Some(0x0102_0304), Some(0x0102_0304_0506_0708))
        );
        let tail = inspect(&data, 6, true);
        assert_eq!((tail.u8, tail.u16, tail.u32), (Some(7), Some(0x0807), None));
        assert_eq!(inspect(&data, 8, true).u8, None);
        assert_eq!(inspect(&data, usize::MAX, true).u8, None);
        assert_eq!(inspect(&[0, 0, 0x80, 0x3F], 0, true).f32, Some(1.0));
        assert_eq!(inspect(&[0xFF], 0, true).i8, Some(-1));
    }

    #[test]
    fn checksums_match_known_values() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
        assert_eq!(adler32(b""), 1);
        let big = vec![0xFFu8; 100_000];
        assert_eq!(adler32(&big), adler32(&big), "long inputs do not overflow");
    }

    #[test]
    fn diff_ranges_group_runs_and_count_the_length_difference() {
        assert!(diff_ranges(b"abc", b"abc", 10).is_empty());
        assert_eq!(
            diff_ranges(b"abcdef", b"aXYdeZ", 10),
            [
                DiffRange { offset: 1, len: 2 },
                DiffRange { offset: 5, len: 1 }
            ]
        );
        assert_eq!(
            diff_ranges(b"abc", b"abcde", 10),
            [DiffRange { offset: 3, len: 2 }]
        );
        assert_eq!(
            diff_ranges(b"abX", b"abcde", 10),
            [DiffRange { offset: 2, len: 3 }]
        );
        assert_eq!(diff_ranges(b"aXbX", b"a-b-", 1).len(), 1);
    }
}
