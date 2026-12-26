//! `adv hex find --regex` and `adv hex carve`: the regular-expression search and the cutting of
//! embedded files out of a window. The engines live in `adv_core::hexsearch`.

use super::refuse_existing;
use adv_core::hexsearch;
use serde_json::json;
use std::io::Write;
use std::path::Path;

/// Prints the matches of a byte-mode regular expression over `bytes` (which start at `base`).
/// Returns the exit code: 0 when something matched, 1 otherwise.
pub fn find_regex(
    out: &mut dyn Write,
    bytes: &[u8],
    base: u64,
    pattern: &str,
    ignore_case: bool,
    limit: usize,
    json: bool,
) -> Result<u8, String> {
    let re = hexsearch::compile(pattern, ignore_case)?;
    let hits = hexsearch::find_regex(bytes, &re, 0, limit);
    if json {
        let list: Vec<_> = hits
            .iter()
            .map(|&(o, l)| json!({"offset": base + o as u64, "len": l}))
            .collect();
        let doc =
            json!({"schema": 1, "regex": pattern, "matches": list, "limited": hits.len() >= limit});
        writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?
        )
        .map_err(|e| e.to_string())?;
    } else {
        for &(o, l) in &hits {
            let shown = &bytes[o..o + l.min(16)];
            writeln!(
                out,
                "0x{:08X}  {:>6}  {}  |{}|",
                base + o as u64,
                l,
                shown
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(" "),
                adv_core::hexlab::ascii_column(shown)
            )
            .map_err(|e| e.to_string())?;
        }
        let more = if hits.len() >= limit {
            " (limit reached; raise --limit)"
        } else {
            ""
        };
        writeln!(out, "{} match(es){more}", hits.len()).map_err(|e| e.to_string())?;
    }
    Ok(u8::from(hits.is_empty()))
}

/// Finds embedded files by signature and, unless `list_only`, writes each to `dir`.
#[allow(clippy::too_many_arguments)]
pub fn carve(
    out: &mut dyn Write,
    bytes: &[u8],
    base: u64,
    dir: Option<&Path>,
    piece_max: usize,
    limit: usize,
    overwrite: bool,
    json: bool,
) -> Result<u8, String> {
    let pieces = hexsearch::carve(bytes, piece_max, limit);
    let mut rows = Vec::new();
    if let Some(dir) = dir {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    for (i, p) in pieces.iter().enumerate() {
        let name = format!("{:04}_{:08X}.{}", i + 1, base + p.offset as u64, p.ext);
        if let Some(dir) = dir {
            let target = dir.join(&name);
            refuse_existing(&target, overwrite)?;
            std::fs::write(&target, &bytes[p.offset..p.offset + p.len])
                .map_err(|e| format!("{}: {e}", target.display()))?;
        }
        rows.push((name, p));
    }
    if json {
        let list: Vec<_> = rows
            .iter()
            .map(|(name, p)| json!({"file": name, "offset": base + p.offset as u64, "len": p.len, "signature": p.name, "exact": p.exact}))
            .collect();
        let doc = json!({"schema": 1, "written": dir.is_some(), "pieces": list, "limited": pieces.len() >= limit});
        writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?
        )
        .map_err(|e| e.to_string())?;
    } else {
        for (name, p) in &rows {
            let guess = if p.exact { "" } else { "  (length guessed)" };
            writeln!(
                out,
                "0x{:08X}  {:>10}  {:<22} {name}{guess}",
                base + p.offset as u64,
                p.len,
                p.name
            )
            .map_err(|e| e.to_string())?;
        }
        let what = if dir.is_some() {
            "written"
        } else {
            "found (nothing written; pass -o DIR)"
        };
        writeln!(out, "{} piece(s) {what}", rows.len()).map_err(|e| e.to_string())?;
    }
    Ok(u8::from(rows.is_empty()))
}
