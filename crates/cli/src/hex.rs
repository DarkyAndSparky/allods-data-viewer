//! `adv hex`: the byte-level tools of the Hex workspace on the command line. The analysis itself
//! lives in `adv_core::hexlab`; this module reads the bytes (a loose file or a `.pak` entry),
//! cuts the requested window and prints the result as text or JSON.

use super::{open, refuse_existing};
use adv_core::Layer;
use adv_core::hexlab::{self, DiffRange, Pattern, TextEncoding};
use clap::{Args, Subcommand};
use serde_json::json;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// The default cap on bytes held in memory for one command.
const MAX_SIZE: u64 = 256 * 1024 * 1024;

/// A number in decimal or `0x` hexadecimal.
fn number(text: &str) -> Result<u64, String> {
    let t = text.trim().replace('_', "");
    let parsed = match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => t.parse(),
    };
    parsed.map_err(|_| format!("`{text}` is not a number (decimal or 0x hexadecimal)"))
}

/// Where the bytes come from and which window of them a command works on.
#[derive(Args, Clone)]
pub struct Source {
    /// A file, or a `.pak` when `--entry` is given.
    pub file: PathBuf,
    /// Entry inside the `.pak` (its decoded bytes are used).
    #[arg(long)]
    pub entry: Option<String>,
    /// First byte of the window (decimal or `0x` hex).
    #[arg(long, default_value = "0", value_parser = number)]
    pub offset: u64,
    /// Length of the window in bytes; the rest of the data when absent.
    #[arg(long, value_parser = number)]
    pub length: Option<u64>,
    /// Refuse windows larger than this many bytes (the window is held in memory).
    #[arg(long, default_value_t = MAX_SIZE, value_parser = number)]
    pub max_size: u64,
}

/// The `adv hex` commands.
#[derive(Subcommand)]
#[allow(missing_docs)]
pub enum HexCommand {
    /// Hex dump of a window: offset, bytes, text column.
    Dump {
        #[command(flatten)]
        source: Source,
        /// Bytes per row (1 to 64).
        #[arg(long, default_value_t = 16)]
        width: usize,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Find a byte pattern (`DE AD ?? EF`) or, with `--text`, a text in the given encoding.
    Find {
        #[command(flatten)]
        source: Source,
        /// The pattern: hex bytes (`??` is any byte), or the text with `--text`.
        pattern: String,
        /// Search for text: `ascii`, `utf8`, `utf16le` or `utf16be`.
        #[arg(long)]
        text: Option<String>,
        /// Treat the pattern as a regular expression over bytes (`\xFF` is a byte, `.` any byte).
        #[arg(long, conflicts_with = "text")]
        regex: bool,
        /// With `--regex`: ignore ASCII case.
        #[arg(long, short = 'i', requires = "regex")]
        ignore_case: bool,
        /// Stop after this many matches.
        #[arg(long, default_value_t = 100)]
        limit: usize,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Cut every file with a known signature (PNG, JPEG, ZIP, RIFF, DDS, FSB ...) out of the
    /// window into a folder. Without `-o` it only lists what it found.
    Carve {
        #[command(flatten)]
        source: Source,
        /// The folder to write the pieces to (created when missing); an existing piece is refused
        /// without `--overwrite`.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Replace pieces that already exist.
        #[arg(long)]
        overwrite: bool,
        /// Longest piece, in bytes, when its format does not state its length.
        #[arg(long, default_value_t = 64 * 1024 * 1024, value_parser = number)]
        piece_max: u64,
        /// Stop after this many pieces.
        #[arg(long, default_value_t = 100)]
        limit: usize,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// List the printable strings (ASCII, and with `--utf16` UTF-16 too).
    Strings {
        #[command(flatten)]
        source: Source,
        /// Shortest string, in characters.
        #[arg(long, default_value_t = 4)]
        min: usize,
        /// Also look for UTF-16 strings.
        #[arg(long)]
        utf16: bool,
        /// Stop after this many strings.
        #[arg(long, default_value_t = 1000)]
        limit: usize,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Entropy of the window and of every block of it (a hint: high means packed or encrypted).
    Entropy {
        #[command(flatten)]
        source: Source,
        /// Block size in bytes; raised when the window would need more than `--max-blocks`.
        #[arg(long, default_value = "4096", value_parser = number)]
        block: u64,
        /// At most this many blocks are listed.
        #[arg(long, default_value_t = 256)]
        max_blocks: usize,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Byte classes (null, whitespace, printable, control, high) and the most common byte values.
    Histogram {
        #[command(flatten)]
        source: Source,
        /// How many of the most common byte values to list.
        #[arg(long, default_value_t = 16)]
        top: usize,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Name the signature at the start and list the known signatures found inside the window.
    Sigs {
        #[command(flatten)]
        source: Source,
        /// Stop after this many signatures.
        #[arg(long, default_value_t = 200)]
        limit: usize,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// The data inspector: the integers and floats that start at `--at`, little- and big-endian.
    Inspect {
        #[command(flatten)]
        source: Source,
        /// Absolute offset to read at (decimal or `0x` hex); the window start when absent.
        #[arg(long, value_parser = number)]
        at: Option<u64>,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// CRC-32, Adler-32, MD5 and SHA-256 of the window (a loose file is streamed, any size).
    Sum {
        #[command(flatten)]
        source: Source,
        /// Compare with another loose file (same `--offset`/`--length`): prints each checksum of
        /// both and exits 1 when any differs. Use it to check a pack or a client file against a copy.
        #[arg(long)]
        compare: Option<PathBuf>,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Lay a JSON data template (named fields, types, counted arrays) over the window and print
    /// every field with its offset, size and value. See docs/CLI.md for the template format.
    Template {
        #[command(flatten)]
        source: Source,
        /// The template file (JSON).
        #[arg(short, long, conflicts_with = "builtin")]
        template: Option<PathBuf>,
        /// A built-in template for a documented format (`blobs`, `geometry`, `texture`,
        /// `game-version`, `example`, ...). With neither `-t` nor `--builtin` the built-in rules
        /// pick the template that fits the bytes.
        #[arg(short, long)]
        builtin: Option<String>,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Write the window to a new file (cut a byte range out of a file or an archive entry).
    Extract {
        #[command(flatten)]
        source: Source,
        /// The file to write; an existing file is refused without `--overwrite`.
        #[arg(short, long)]
        output: PathBuf,
        /// Replace the file when it exists.
        #[arg(long)]
        overwrite: bool,
    },
    /// Write a copy of a file (or archive entry) with some bytes replaced. The original is never
    /// changed and the size stays the same.
    Patch {
        /// A file, or a `.pak` with `--entry`.
        file: PathBuf,
        /// Entry inside the `.pak` (its decoded bytes are copied).
        #[arg(long)]
        entry: Option<String>,
        /// A replacement `OFFSET=HEXBYTES`, for example `0x10=DEAD`; may be repeated.
        #[arg(long = "set")]
        sets: Vec<String>,
        /// Bytes put in before an offset, `OFFSET=HEXBYTES` (the size grows); may be repeated.
        #[arg(long = "insert")]
        inserts: Vec<String>,
        /// Bytes removed, `OFFSET:COUNT` (the size shrinks); may be repeated. The groups are
        /// applied in this order: all `--delete`, then all `--insert`, then all `--set`; inside a
        /// group in the order given, each one using the offsets the earlier ones left.
        #[arg(long = "delete")]
        deletes: Vec<String>,
        /// The copy to write; the default is the original name with `_chg` before the extension,
        /// next to the original.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Replace the copy when it exists (the original is always refused).
        #[arg(long)]
        overwrite: bool,
        /// Largest archive entry to decode.
        #[arg(long, default_value_t = MAX_SIZE, value_parser = number)]
        max_size: u64,
    },
    /// Compare two inputs byte by byte: the runs that differ. Exit code 1 when they differ.
    Diff {
        /// The first file, or a `.pak` with `--entry-a`.
        a: PathBuf,
        /// The second file, or a `.pak` with `--entry-b`.
        b: PathBuf,
        /// Entry inside the first `.pak`.
        #[arg(long)]
        entry_a: Option<String>,
        /// Entry inside the second `.pak`.
        #[arg(long)]
        entry_b: Option<String>,
        /// Refuse inputs larger than this many bytes.
        #[arg(long, default_value_t = MAX_SIZE, value_parser = number)]
        max_size: u64,
        /// Stop after this many differing runs.
        #[arg(long, default_value_t = 100)]
        limit: usize,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
}

/// The window a command works on.
struct Window {
    bytes: Vec<u8>,
    /// Absolute offset of `bytes[0]`.
    base: u64,
    /// Size of the whole input.
    total: u64,
}

/// Reads the window of `source`; `default_len` caps the window when `--length` is absent.
fn load(source: &Source, default_len: Option<u64>) -> Result<Window, String> {
    let name = source.file.display();
    let total = match &source.entry {
        Some(_) => 0,
        None => std::fs::metadata(&source.file)
            .map_err(|e| format!("{name}: {e}"))?
            .len(),
    };
    let cap = |total: u64| -> Result<u64, String> {
        let start = source.offset.min(total);
        let len = source
            .length
            .or(default_len)
            .map_or(total - start, |l| l.min(total - start));
        if len > source.max_size {
            return Err(format!(
                "{name}: the window is {len} bytes, more than --max-size {}; pass --length or raise --max-size",
                source.max_size
            ));
        }
        Ok(len)
    };
    if let Some(entry) = &source.entry {
        let mut pak = open(&source.file)?;
        let e = pak
            .entries()
            .iter()
            .find(|e| e.path.as_str() == entry)
            .cloned()
            .ok_or_else(|| format!("no entry {entry:?} in {name} (see `adv list {name}`)"))?;
        let (data, _) = pak
            .read(&e, Layer::Decoded)
            .map_err(|e| format!("{name}: {e}"))?;
        let total = data.len() as u64;
        let start = source.offset.min(total);
        let len = cap(total)?;
        let bytes = data[start as usize..(start + len) as usize].to_vec();
        return Ok(Window {
            bytes,
            base: start,
            total,
        });
    }
    let start = source.offset.min(total);
    let len = cap(total)?;
    let mut file = File::open(&source.file).map_err(|e| format!("{name}: {e}"))?;
    file.seek(SeekFrom::Start(start))
        .map_err(|e| format!("{name}: {e}"))?;
    let mut bytes = Vec::new();
    file.take(len)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{name}: {e}"))?;
    Ok(Window {
        bytes,
        base: start,
        total,
    })
}

fn pattern_of(pattern: &str, text: Option<&str>) -> Result<Pattern, String> {
    match text {
        Some(enc) => hexlab::text_pattern(pattern, TextEncoding::parse(enc)?),
        None => hexlab::parse_hex_pattern(pattern),
    }
}

fn print_json(out: &mut dyn Write, doc: &serde_json::Value) -> Result<(), String> {
    writeln!(
        out,
        "{}",
        serde_json::to_string_pretty(doc).map_err(|e| e.to_string())?
    )
    .map_err(|e| e.to_string())
}

fn hex_of(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A one-line bar for a value from 0 to `max`.
fn bar(value: f64, max: f64) -> String {
    let n = ((value / max) * 32.0).round().clamp(0.0, 32.0) as usize;
    "#".repeat(n)
}

fn load_whole(path: &Path, entry: Option<&String>, max_size: u64) -> Result<Vec<u8>, String> {
    let source = Source {
        file: path.to_path_buf(),
        entry: entry.cloned(),
        offset: 0,
        length: None,
        max_size,
    };
    Ok(load(&source, None)?.bytes)
}

/// Checksums of the window. A loose file is read in 1 MiB pieces, so a whole pack or client
/// file of any size can be checked; an archive entry is decoded first and is bounded by `--max-size`.
fn sum_window(source: &Source) -> Result<hexlab::DigestSet, String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut d = hexlab::Digests::new();
    if source.entry.is_some() {
        d.update(&load(source, None)?.bytes);
        return Ok(d.finish());
    }
    let name = source.file.display();
    let mut f = std::fs::File::open(&source.file).map_err(|e| format!("{name}: {e}"))?;
    let total = f.metadata().map_err(|e| format!("{name}: {e}"))?.len();
    let start = source.offset.min(total);
    let mut left = source
        .length
        .map_or(total - start, |l| l.min(total - start));
    f.seek(SeekFrom::Start(start))
        .map_err(|e| format!("{name}: {e}"))?;
    let mut buf = vec![0u8; 1 << 20];
    while left > 0 {
        let want = usize::try_from(left.min(buf.len() as u64)).unwrap_or(buf.len());
        let n = f
            .read(&mut buf[..want])
            .map_err(|e| format!("{name}: {e}"))?;
        if n == 0 {
            break;
        }
        d.update(&buf[..n]);
        left -= n as u64;
    }
    Ok(d.finish())
}

/// Prints both sets of checksums and whether they agree; the exit code is 1 when they differ.
fn sum_compare(
    out: &mut dyn Write,
    a: &hexlab::DigestSet,
    b: &hexlab::DigestSet,
    json: bool,
) -> Result<u8, String> {
    let (crc_a, crc_b) = (format!("{:08X}", a.crc32), format!("{:08X}", b.crc32));
    let (ad_a, ad_b) = (format!("{:08X}", a.adler32), format!("{:08X}", b.adler32));
    let rows = [
        ("bytes", a.len.to_string(), b.len.to_string()),
        ("crc32", crc_a, crc_b),
        ("adler32", ad_a, ad_b),
        ("md5", a.md5.clone(), b.md5.clone()),
        ("sha256", a.sha256.clone(), b.sha256.clone()),
    ];
    let same = rows.iter().all(|(_, x, y)| x == y);
    if json {
        let fields: serde_json::Map<String, serde_json::Value> = rows
            .iter()
            .map(|(k, x, y)| ((*k).to_string(), json!({"a": x, "b": y, "match": x == y})))
            .collect();
        print_json(out, &json!({"schema": 1, "match": same, "sums": fields}))?;
    } else {
        for (k, x, y) in &rows {
            let mark = if x == y { "same" } else { "DIFF" };
            writeln!(
                out,
                "{k:<8} {mark}  {x}{}",
                if x == y {
                    String::new()
                } else {
                    format!("  |  {y}")
                }
            )
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(u8::from(!same))
}

/// Runs one `adv hex` command; the result is the exit code.
pub fn run_hex(command: HexCommand, out: &mut dyn Write) -> Result<u8, String> {
    match command {
        HexCommand::Dump {
            source,
            width,
            json,
        } => {
            let w = load(&source, Some(256))?;
            let rows = hexlab::dump(&w.bytes, w.base, width);
            if json {
                let rows: Vec<_> = rows.iter().map(|r| json!({"offset": r.offset, "hex": hex_of(&r.bytes), "ascii": hexlab::ascii_column(&r.bytes)})).collect();
                print_json(
                    out,
                    &json!({"schema": 1, "file": source.file.display().to_string(), "offset": w.base, "bytes": w.bytes.len(), "total": w.total, "rows": rows}),
                )?;
            } else {
                write!(out, "{}", hexlab::format_dump(&rows, width)).map_err(|e| e.to_string())?;
            }
            Ok(0)
        }
        HexCommand::Find {
            source,
            pattern,
            text,
            regex,
            ignore_case,
            limit,
            json,
        } => {
            if regex {
                let w = load(&source, None)?;
                return super::hex_carve::find_regex(
                    out,
                    &w.bytes,
                    w.base,
                    &pattern,
                    ignore_case,
                    limit,
                    json,
                );
            }
            let p = pattern_of(&pattern, text.as_deref())?;
            let w = load(&source, None)?;
            let hits = hexlab::find(&w.bytes, &p, 0, limit);
            if json {
                let list: Vec<_> = hits
                    .iter()
                    .map(|&h| json!({"offset": w.base + h as u64}))
                    .collect();
                print_json(
                    out,
                    &json!({"schema": 1, "pattern_bytes": p.bytes.len(), "matches": list, "limited": hits.len() >= limit}),
                )?;
            } else {
                for &h in &hits {
                    let end = (h + 16).min(w.bytes.len());
                    writeln!(
                        out,
                        "0x{:08X}  {:>10}  {}  |{}|",
                        w.base + h as u64,
                        w.base + h as u64,
                        hex_of(&w.bytes[h..end]),
                        hexlab::ascii_column(&w.bytes[h..end])
                    )
                    .map_err(|e| e.to_string())?;
                }
                writeln!(
                    out,
                    "{} match(es){}",
                    hits.len(),
                    if hits.len() >= limit {
                        " (limit reached; raise --limit or move --offset)"
                    } else {
                        ""
                    }
                )
                .map_err(|e| e.to_string())?;
            }
            Ok(u8::from(hits.is_empty()))
        }
        HexCommand::Carve {
            source,
            output,
            overwrite,
            piece_max,
            limit,
            json,
        } => {
            let w = load(&source, None)?;
            let cap = usize::try_from(piece_max).unwrap_or(usize::MAX);
            super::hex_carve::carve(
                out,
                &w.bytes,
                w.base,
                output.as_deref(),
                cap,
                limit,
                overwrite,
                json,
            )
        }
        HexCommand::Strings {
            source,
            min,
            utf16,
            limit,
            json,
        } => {
            let w = load(&source, None)?;
            let found = hexlab::strings(&w.bytes, min, utf16, limit);
            if json {
                let list: Vec<_> = found.iter().map(|f| json!({"offset": w.base + f.offset as u64, "encoding": f.encoding, "text": f.text})).collect();
                print_json(
                    out,
                    &json!({"schema": 1, "strings": list, "limited": found.len() >= limit}),
                )?;
            } else {
                for f in &found {
                    writeln!(
                        out,
                        "0x{:08X}  {:<8}  {}",
                        w.base + f.offset as u64,
                        f.encoding,
                        f.text
                    )
                    .map_err(|e| e.to_string())?;
                }
                writeln!(out, "{} string(s)", found.len()).map_err(|e| e.to_string())?;
            }
            Ok(0)
        }
        HexCommand::Entropy {
            source,
            block,
            max_blocks,
            json,
        } => {
            let w = load(&source, None)?;
            let block = block
                .max(1)
                .max((w.bytes.len() as u64).div_ceil(max_blocks.max(1) as u64))
                as usize;
            let total = hexlab::entropy(&w.bytes);
            let blocks = hexlab::entropy_blocks(&w.bytes, block, max_blocks);
            if json {
                let list: Vec<_> = blocks
                    .iter()
                    .enumerate()
                    .map(|(i, e)| json!({"offset": w.base + (i * block) as u64, "entropy": e}))
                    .collect();
                print_json(
                    out,
                    &json!({"schema": 1, "bytes": w.bytes.len(), "entropy": total, "hint": hexlab::entropy_hint(total), "block": block, "blocks": list}),
                )?;
            } else {
                writeln!(
                    out,
                    "{} bytes, entropy {total:.3} bits/byte ({})",
                    w.bytes.len(),
                    hexlab::entropy_hint(total)
                )
                .map_err(|e| e.to_string())?;
                for (i, e) in blocks.iter().enumerate() {
                    writeln!(
                        out,
                        "0x{:08X}  {e:5.2}  {:<32}  {}",
                        w.base + (i * block) as u64,
                        bar(*e, 8.0),
                        hexlab::entropy_hint(*e)
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
            Ok(0)
        }
        HexCommand::Histogram { source, top, json } => {
            let w = load(&source, None)?;
            let c = hexlab::classes(&w.bytes);
            let h = hexlab::histogram(&w.bytes);
            let mut common: Vec<(usize, u64)> = h
                .iter()
                .copied()
                .enumerate()
                .filter(|&(_, n)| n > 0)
                .collect();
            common.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            common.truncate(top);
            let pct = |n: u64| {
                if w.bytes.is_empty() {
                    0.0
                } else {
                    n as f64 * 100.0 / w.bytes.len() as f64
                }
            };
            if json {
                let list: Vec<_> = common
                    .iter()
                    .map(|&(b, n)| json!({"byte": b, "count": n}))
                    .collect();
                print_json(
                    out,
                    &json!({"schema": 1, "bytes": w.bytes.len(), "classes": {"null": c.null, "whitespace": c.whitespace, "printable": c.printable, "control": c.control, "high": c.high}, "common": list}),
                )?;
            } else {
                writeln!(out, "{} bytes", w.bytes.len()).map_err(|e| e.to_string())?;
                for (name, n) in [
                    ("null", c.null),
                    ("whitespace", c.whitespace),
                    ("printable", c.printable),
                    ("control", c.control),
                    ("high", c.high),
                ] {
                    writeln!(
                        out,
                        "{name:<11}{n:>12}  {:5.1}%  {}",
                        pct(n),
                        bar(pct(n), 100.0)
                    )
                    .map_err(|e| e.to_string())?;
                }
                writeln!(out, "most common bytes:").map_err(|e| e.to_string())?;
                for (b, n) in common {
                    writeln!(out, "  0x{b:02X}  {n:>10}  {:5.1}%", pct(n))
                        .map_err(|e| e.to_string())?;
                }
            }
            Ok(0)
        }
        HexCommand::Sigs {
            source,
            limit,
            json,
        } => {
            let w = load(&source, None)?;
            let head = hexlab::identify(&w.bytes);
            let hits = hexlab::scan_signatures(&w.bytes, limit);
            if json {
                let list: Vec<_> = hits
                    .iter()
                    .map(|h| json!({"offset": w.base + h.offset as u64, "name": h.name}))
                    .collect();
                print_json(
                    out,
                    &json!({"schema": 1, "start": head, "found": list, "limited": hits.len() >= limit}),
                )?;
            } else {
                writeln!(out, "start: {}", head.unwrap_or("no known signature"))
                    .map_err(|e| e.to_string())?;
                for h in &hits {
                    writeln!(out, "0x{:08X}  {}", w.base + h.offset as u64, h.name)
                        .map_err(|e| e.to_string())?;
                }
                writeln!(out, "{} signature(s) inside", hits.len()).map_err(|e| e.to_string())?;
            }
            Ok(0)
        }
        HexCommand::Inspect { source, at, json } => {
            let w = load(&source, None)?;
            let pos = at.unwrap_or(w.base);
            let rel = pos
                .checked_sub(w.base)
                .filter(|&r| r < w.bytes.len() as u64)
                .ok_or_else(|| {
                    format!(
                        "offset 0x{pos:X} is outside the window (0x{:X}..0x{:X})",
                        w.base,
                        w.base + w.bytes.len() as u64
                    )
                })? as usize;
            let le = hexlab::inspect(&w.bytes, rel, true);
            let be = hexlab::inspect(&w.bytes, rel, false);
            let show = |v: Option<String>| v.unwrap_or_else(|| "-".to_owned());
            let rows: Vec<(&str, Option<String>, Option<String>)> = vec![
                ("u8", le.u8.map(|v| v.to_string()), None),
                ("i8", le.i8.map(|v| v.to_string()), None),
                (
                    "u16",
                    le.u16.map(|v| v.to_string()),
                    be.u16.map(|v| v.to_string()),
                ),
                (
                    "i16",
                    le.i16.map(|v| v.to_string()),
                    be.i16.map(|v| v.to_string()),
                ),
                (
                    "u32",
                    le.u32.map(|v| v.to_string()),
                    be.u32.map(|v| v.to_string()),
                ),
                (
                    "i32",
                    le.i32.map(|v| v.to_string()),
                    be.i32.map(|v| v.to_string()),
                ),
                (
                    "u64",
                    le.u64.map(|v| v.to_string()),
                    be.u64.map(|v| v.to_string()),
                ),
                (
                    "i64",
                    le.i64.map(|v| v.to_string()),
                    be.i64.map(|v| v.to_string()),
                ),
                (
                    "f32",
                    le.f32.map(|v| format!("{v:.7}")),
                    be.f32.map(|v| format!("{v:.7}")),
                ),
                (
                    "f64",
                    le.f64.map(|v| format!("{v:.12}")),
                    be.f64.map(|v| format!("{v:.12}")),
                ),
            ];
            if json {
                let list: Vec<_> = rows
                    .iter()
                    .map(|(n, l, b)| json!({"type": n, "little": l, "big": b}))
                    .collect();
                print_json(out, &json!({"schema": 1, "offset": pos, "values": list}))?;
            } else {
                writeln!(out, "at 0x{pos:08X}  byte {}", hex_of(&w.bytes[rel..=rel]))
                    .map_err(|e| e.to_string())?;
                writeln!(
                    out,
                    "{:<5}{:>26}{:>26}",
                    "type", "little-endian", "big-endian"
                )
                .map_err(|e| e.to_string())?;
                for (n, l, b) in rows {
                    writeln!(out, "{n:<5}{:>26}{:>26}", show(l), show(b))
                        .map_err(|e| e.to_string())?;
                }
            }
            Ok(0)
        }
        HexCommand::Template {
            source,
            template,
            builtin,
            json,
        } => {
            let mut w = load(&source, None)?;
            // A zlib stream (most game resources) is laid out after inflating, as in the viewer.
            let mut inflated = false;
            if w.bytes.first() == Some(&0x78)
                && w.base == 0
                && let Ok(data) =
                    adv_core::geometry::inflate(&w.bytes, &adv_core::Limits::default())
            {
                w.bytes = data;
                inflated = true;
            }
            let names = || -> String {
                let all: Vec<&str> = adv_session::hextemplate::BUILTIN
                    .iter()
                    .map(|b| b.0)
                    .collect();
                all.join(", ")
            };
            let text = match (&template, &builtin) {
                (Some(path), _) => {
                    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?
                }
                (None, Some(name)) => adv_session::hextemplate::builtin(name)
                    .ok_or_else(|| {
                        format!("no built-in template {name:?}; the names are {}", names())
                    })?
                    .to_owned(),
                (None, None) => {
                    // no template named: the one the built-in rules pick for these bytes
                    let file_name = source
                        .file
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("");
                    let found = adv_session::hextemplate::suggest(&w.bytes, inflated, file_name);
                    let Some(best) = found.first() else {
                        return Err(format!(
                            "no built-in template fits; give -t FILE or --builtin NAME ({})",
                            names()
                        ));
                    };
                    if !json {
                        writeln!(out, "# template {}: {}", best.name, best.why)
                            .map_err(|e| e.to_string())?;
                    }
                    adv_session::hextemplate::builtin(&best.name)
                        .unwrap_or_default()
                        .to_owned()
                }
            };
            let l = adv_session::hextemplate::apply(&text, &w.bytes)?;
            let shift = |o: u64| o + w.base;
            if json {
                let fields: Vec<_> = l
                    .fields
                    .iter()
                    .map(|f| json!({"path": f.path, "offset": shift(f.offset), "len": f.len, "type": f.type_name, "value": f.value}))
                    .collect();
                print_json(
                    out,
                    &json!({"schema": 1, "name": l.name, "inflated": inflated, "fields": fields, "truncated": l.truncated, "error": l.error}),
                )?;
            } else {
                for f in &l.fields {
                    writeln!(
                        out,
                        "{:08X}  {:>6}  {:<7} {:<28} {}",
                        shift(f.offset),
                        f.len,
                        f.type_name,
                        f.path,
                        f.value
                    )
                    .map_err(|e| e.to_string())?;
                }
                if l.truncated {
                    writeln!(
                        out,
                        "(stopped at {} fields)",
                        adv_session::hextemplate::MAX_FIELDS
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
            match l.error {
                Some(e) => {
                    // in JSON the document above already carries the reason in "error"
                    if !json {
                        writeln!(out, "template stopped: {e}").map_err(|e| e.to_string())?;
                    }
                    Ok(1)
                }
                None => Ok(0),
            }
        }
        HexCommand::Sum {
            source,
            compare,
            json,
        } => {
            let d = sum_window(&source)?;
            if let Some(other) = compare {
                let b = sum_window(&Source {
                    file: other,
                    entry: None,
                    ..source.clone()
                })?;
                return sum_compare(out, &d, &b, json);
            }
            let (crc, adler, md5, sha) = (d.crc32, d.adler32, d.md5, d.sha256);
            if json {
                print_json(
                    out,
                    &json!({"schema": 1, "bytes": d.len, "crc32": format!("{crc:08X}"), "adler32": format!("{adler:08X}"), "md5": md5, "sha256": sha}),
                )?;
            } else {
                writeln!(
                    out,
                    "bytes:   {}\ncrc32:   {crc:08X}\nadler32: {adler:08X}\nmd5:     {md5}\nsha256:  {sha}",
                    d.len
                )
                .map_err(|e| e.to_string())?;
            }
            Ok(0)
        }
        HexCommand::Extract {
            source,
            output,
            overwrite,
        } => {
            refuse_existing(&output, overwrite)?;
            let w = load(&source, None)?;
            std::fs::write(&output, &w.bytes).map_err(|e| format!("{}: {e}", output.display()))?;
            writeln!(
                out,
                "wrote {} byte(s) from 0x{:X} to {}",
                w.bytes.len(),
                w.base,
                output.display()
            )
            .map_err(|e| e.to_string())?;
            Ok(0)
        }
        HexCommand::Patch {
            file,
            entry,
            sets,
            inserts,
            deletes,
            output,
            overwrite,
            max_size,
        } => {
            use adv_session::hexedit::{Op, parse_delete, parse_set};
            let mut ops = Vec::new();
            for d in &deletes {
                ops.push(parse_delete(d)?);
            }
            for i in &inserts {
                ops.push(Op::Insert(parse_set(i)?));
            }
            for s in &sets {
                ops.push(Op::Replace(parse_set(s)?));
            }
            if ops.is_empty() {
                return Err("nothing to do: give --set, --insert or --delete".to_owned());
            }
            let dest = output.unwrap_or_else(|| {
                let name = file
                    .file_name()
                    .map(|n| adv_session::hexedit::copy_name(&n.to_string_lossy()))
                    .unwrap_or_else(|| "copy_chg".to_owned());
                file.with_file_name(name)
            });
            let saved = if entry.is_some() {
                let data = load_whole(&file, entry.as_ref(), max_size)?;
                adv_session::hexedit::write_ops(
                    adv_session::hexedit::CopySource::Bytes(&data),
                    &dest,
                    &ops,
                    overwrite,
                )?
            } else {
                adv_session::hexedit::write_ops(
                    adv_session::hexedit::CopySource::File(&file),
                    &dest,
                    &ops,
                    overwrite,
                )?
            };
            writeln!(
                out,
                "wrote {} ({} byte(s), {} edit(s)); the original is unchanged",
                dest.display(),
                saved.bytes,
                saved.edits
            )
            .map_err(|e| e.to_string())?;
            Ok(0)
        }
        HexCommand::Diff {
            a,
            b,
            entry_a,
            entry_b,
            max_size,
            limit,
            json,
        } => {
            let (x, y) = (
                load_whole(&a, entry_a.as_ref(), max_size)?,
                load_whole(&b, entry_b.as_ref(), max_size)?,
            );
            let runs: Vec<DiffRange> = hexlab::diff_ranges(&x, &y, limit);
            if json {
                let list: Vec<_> = runs
                    .iter()
                    .map(|r| json!({"offset": r.offset, "length": r.len}))
                    .collect();
                print_json(
                    out,
                    &json!({"schema": 1, "a_bytes": x.len(), "b_bytes": y.len(), "differences": list, "limited": runs.len() >= limit}),
                )?;
            } else {
                for r in &runs {
                    let (from, to) = (r.offset, r.offset + r.len);
                    let side =
                        |d: &[u8]| hex_of(&d[from.min(d.len())..to.min(d.len()).min(from + 8)]);
                    writeln!(
                        out,
                        "0x{:08X}  {:>8} byte(s)  a: {}  b: {}",
                        r.offset,
                        r.len,
                        side(&x),
                        side(&y)
                    )
                    .map_err(|e| e.to_string())?;
                }
                writeln!(
                    out,
                    "{} difference(s); a is {} byte(s), b is {}",
                    runs.len(),
                    x.len(),
                    y.len()
                )
                .map_err(|e| e.to_string())?;
            }
            Ok(u8::from(!runs.is_empty()))
        }
    }
}
