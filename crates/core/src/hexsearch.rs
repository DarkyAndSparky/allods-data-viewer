//! Regular-expression search over bytes and carving of embedded files by signature.
//!
//! Patterns run in byte mode (no Unicode): `\xFF` is the byte 0xFF, `.` is any byte (newlines too)
//! and `(?i)` ignores ASCII case. The `regex` engine takes linear time and the compiled size is
//! capped, so an untrusted pattern cannot run away.

use crate::hexlab::{SignatureHit, scan_signatures};
use regex::bytes::{Regex, RegexBuilder};

/// Compiled size cap of a pattern.
const SIZE_LIMIT: usize = 1 << 20;
/// Cap of the lazy DFA cache while matching.
const DFA_LIMIT: usize = 8 << 20;

/// Compiles a byte-mode pattern.
///
/// # Errors
/// Returns the engine's message when the pattern is invalid or too big.
pub fn compile(pattern: &str, ignore_case: bool) -> Result<Regex, String> {
    if pattern.is_empty() {
        return Err("the pattern is empty".to_owned());
    }
    RegexBuilder::new(pattern)
        .unicode(false)
        .case_insensitive(ignore_case)
        .dot_matches_new_line(true)
        .size_limit(SIZE_LIMIT)
        .dfa_size_limit(DFA_LIMIT)
        .build()
        .map_err(|e| e.to_string())
}

/// Matches of `re` that start at or after `from`, as `(offset, length)`, at most `limit`.
/// Empty matches are skipped.
#[must_use]
pub fn find_regex(bytes: &[u8], re: &Regex, from: usize, limit: usize) -> Vec<(usize, usize)> {
    let Some(tail) = bytes.get(from..) else {
        return Vec::new();
    };
    re.find_iter(tail)
        .filter(|m| m.end() > m.start())
        .take(limit)
        .map(|m| (from + m.start(), m.end() - m.start()))
        .collect()
}

/// A file found inside other data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carved {
    /// Offset of the first byte.
    pub offset: usize,
    /// Length in bytes.
    pub len: usize,
    /// The signature that was recognised.
    pub name: &'static str,
    /// A file extension for the piece.
    pub ext: &'static str,
    /// True when the length comes from the format itself, false when it is a guess (up to the next
    /// signature, the end of the data or the size cap).
    pub exact: bool,
}

fn ext_of(name: &str) -> &'static str {
    match name {
        "PNG image" => "png",
        "JPEG image" => "jpg",
        "GIF image" => "gif",
        "DDS texture" => "dds",
        "ZIP archive" => "zip",
        "7-Zip archive" => "7z",
        "GZIP stream" => "gz",
        "XZ stream" => "xz",
        "Ogg container" => "ogg",
        "RIFF container" => "riff",
        "FMOD FSB5 bank" | "FMOD FSB4 bank" => "fsb",
        "FMOD event project" => "fev",
        "Windows executable" => "exe",
        "ELF executable" => "elf",
        "SQLite database" => "sqlite",
        "PDF document" => "pdf",
        "RAR archive" => "rar",
        "Zstandard stream" => "zst",
        "FLAC audio" => "flac",
        "Matroska / WebM" => "mkv",
        "BZip2 stream" => "bz2",
        n if n.starts_with("TIFF") => "tif",
        _ => "bin",
    }
}

fn u32_at(b: &[u8], o: usize, big: bool) -> Option<usize> {
    let raw: [u8; 4] = b.get(o..o + 4)?.try_into().ok()?;
    Some(
        (if big {
            u32::from_be_bytes(raw)
        } else {
            u32::from_le_bytes(raw)
        }) as usize,
    )
}

/// The length a format states about itself, when the start of `b` allows it.
fn exact_len(name: &str, b: &[u8]) -> Option<usize> {
    match name {
        "PNG image" => {
            let mut pos = 8usize;
            loop {
                let len = u32_at(b, pos, true)?;
                let kind = b.get(pos + 4..pos + 8)?;
                pos = pos.checked_add(len)?.checked_add(12)?;
                if kind == b"IEND" {
                    return (pos <= b.len()).then_some(pos);
                }
            }
        }
        "JPEG image" => b
            .windows(2)
            .skip(2)
            .position(|w| w == [0xFF, 0xD9])
            .map(|p| p + 4),
        "ZIP archive" => {
            let at = b.windows(4).position(|w| w == b"PK\x05\x06")?;
            let comment = usize::from(u16::from_le_bytes(
                b.get(at + 20..at + 22)?.try_into().ok()?,
            ));
            let end = at + 22 + comment;
            (end <= b.len()).then_some(end)
        }
        "RIFF container" => {
            let end = u32_at(b, 4, false)?.checked_add(8)?;
            (end >= 12 && end <= b.len()).then_some(end)
        }
        _ => None,
    }
}

/// Cuts every file that starts with a known signature out of `bytes`. A piece whose format states
/// its length ends there; any other piece ends at the next signature, the end of the data or
/// `max_len`, whichever is first. Signatures inside an earlier piece are not carved again. At
/// most `limit` pieces.
#[must_use]
pub fn carve(bytes: &[u8], max_len: usize, limit: usize) -> Vec<Carved> {
    let hits: Vec<SignatureHit> = scan_signatures(bytes, usize::MAX)
        .into_iter()
        .filter(|h| {
            !h.name.starts_with("UTF-") && !h.name.starts_with("Zlib") && !h.name.starts_with("ID3")
        })
        .collect();
    let mut out: Vec<Carved> = Vec::new();
    let mut covered = 0usize;
    for (i, hit) in hits.iter().enumerate() {
        if out.len() >= limit {
            break;
        }
        if hit.offset < covered {
            continue;
        }
        let rest = &bytes[hit.offset..];
        let window = &rest[..rest.len().min(max_len)];
        let (len, exact) = match exact_len(hit.name, window) {
            Some(n) => (n, true),
            None => {
                let next = hits[i + 1..]
                    .iter()
                    .find(|h2| h2.offset > hit.offset)
                    .map_or(bytes.len(), |h2| h2.offset);
                ((next - hit.offset).min(max_len), false)
            }
        };
        covered = hit.offset + len;
        out.push(Carved {
            offset: hit.offset,
            len,
            name: hit.name,
            ext: ext_of(hit.name),
            exact,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regex_works_on_bytes_and_skips_empty_matches() {
        let re = compile(r"AB[\x00-\x09]+", false).expect("pattern");
        let data = b"xxAB\x01\x02yyAB\x03";
        assert_eq!(find_regex(data, &re, 0, 10), vec![(2, 4), (8, 3)]);
        assert_eq!(find_regex(data, &re, 3, 10), vec![(8, 3)]);
        assert_eq!(find_regex(data, &re, 0, 1).len(), 1);
        assert!(find_regex(data, &compile("z*", false).expect("p"), 0, 5).is_empty());
        let ci = compile("ab", true).expect("pattern");
        assert_eq!(find_regex(b"..aB..", &ci, 0, 5), vec![(2, 2)]);
        assert_eq!(
            find_regex(b"a\nb", &compile("a.b", false).expect("p"), 0, 5),
            vec![(0, 3)]
        );
    }

    #[test]
    fn bad_and_huge_patterns_are_refused() {
        assert!(compile("(", false).is_err());
        assert!(compile("", false).is_err());
        assert!(compile(r"(\w{500}){500}", false).is_err());
    }

    fn png() -> Vec<u8> {
        let mut p = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, n) in [(b"IHDR", 13usize), (b"IEND", 0)] {
            p.extend((n as u32).to_be_bytes());
            p.extend(kind);
            p.extend(vec![0u8; n + 4]);
        }
        p
    }

    #[test]
    fn carve_cuts_files_by_their_own_length_and_guesses_the_rest() {
        let mut d = vec![0u8; 5];
        let start = d.len();
        d.extend(png());
        d.extend([1, 2, 3]);
        let gif_at = d.len();
        d.extend(b"GIF89a....");
        d.extend(b"OggS....");
        let pieces = carve(&d, 1 << 20, 10);
        assert_eq!(pieces[0].offset, start);
        assert_eq!(pieces[0].len, png().len());
        assert!(pieces[0].exact && pieces[0].ext == "png");
        assert_eq!(
            (pieces[1].offset, pieces[1].ext, pieces[1].exact),
            (gif_at, "gif", false)
        );
        assert_eq!(pieces[1].len, 10); // up to the next signature
        assert_eq!(pieces[2].ext, "ogg");
        assert_eq!(carve(&d, 4, 10)[1].len, 4);
        assert_eq!(carve(&d, 1 << 20, 1).len(), 1);
    }

    #[test]
    fn a_signature_inside_a_carved_piece_is_not_carved_again() {
        let mut inner = png();
        let mut outer = b"RIFF".to_vec();
        outer.extend(((inner.len() + 4) as u32).to_le_bytes());
        outer.extend(b"WAVE");
        outer.append(&mut inner);
        let pieces = carve(&outer, 1 << 20, 10);
        assert_eq!(pieces.len(), 1, "{pieces:?}");
        assert_eq!(pieces[0].ext, "riff");
    }
}
