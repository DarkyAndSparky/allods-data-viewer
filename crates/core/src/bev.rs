//! `.bev` files: FMOD Designer event projects (`FEV `) as shipped with the game.
//!
//! The file is a zlib stream. The inflated data starts with a block that is not understood
//! (128 bytes in the sample), then a RIFF `FEV ` container follows. Only the parts that were
//! checked against a real file are read: the format version, the project name, the languages
//! and the string table with the event and wave paths. The event data itself (chunk `LGCY`)
//! is listed by size and not decoded. See `docs/formats/fsb4.md`.

use crate::error::{Error, Result};
use crate::limits::Limits;
use crate::pak::looks_like_zlib;
use flate2::read::ZlibDecoder;
use std::io::Read;

/// How far into the file the RIFF header is searched for.
const RIFF_SEARCH: usize = 1024;
/// Most strings that are read from the string table.
const MAX_STRINGS: usize = 1_000_000;

/// What was read from a `.bev`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bev {
    /// `FMT ` chunk value (`0x00450000` in the sample).
    pub version: u32,
    /// Project name (chunk `PROP`).
    pub project: String,
    /// Language names (chunk `LANG`).
    pub languages: Vec<String>,
    /// String table (chunk `STRR`): suffixes, event names and `/`-paths of events.
    pub strings: Vec<String>,
    /// Every chunk of the project list with its size, in order.
    pub chunks: Vec<(String, u32)>,
    /// Wave bank names (`FEV1` files of client 1.1; empty for the RIFF variant).
    pub banks: Vec<String>,
    /// Category paths (`FEV1` only).
    pub categories: Vec<String>,
    /// Wave file names (`FEV1` only).
    pub waves: Vec<String>,
    /// Events as `group/sub/event [category]` (`FEV1` only, when the event tree was read).
    pub events: Vec<String>,
    /// Sound definitions with their playlists (`FEV1` only; empty when not found).
    pub sound_defs: Vec<crate::fev1::SoundDef>,
}

/// The sound definitions as text lines for a listing: `name  (mode N, M entries)`, then one
/// indented line per playlist entry: `file  [bank #index, length ms]` or `(pause, weight)`.
#[must_use]
pub fn sound_def_lines(defs: &[crate::fev1::SoundDef]) -> Vec<String> {
    use crate::fev1::PlaylistEntry;
    let mut out = Vec::new();
    for d in defs {
        out.push(format!(
            "{}  (mode {}, {} entries)",
            d.name,
            d.mode,
            d.entries.len()
        ));
        for e in &d.entries {
            out.push(match e {
                PlaylistEntry::Wave(w) => {
                    format!("  {}  [{} #{}, {} ms]", w.file, w.bank, w.index, w.length)
                }
                PlaylistEntry::Silence { weight } => format!("  (pause, weight {weight})"),
            });
        }
    }
    out
}

fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    d.get(o..o.checked_add(4)?)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn text(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

/// The file inside a `.bev`: its inflated form when it is a zlib stream, else the data itself.
///
/// # Errors
/// Fails when the zlib stream is damaged or inflates beyond the limit.
pub fn unpack(data: &[u8], limits: &Limits) -> Result<Vec<u8>> {
    if !looks_like_zlib(data) {
        return Ok(data.to_vec());
    }
    let cap = limits.max_inflated_size;
    let mut out = Vec::new();
    ZlibDecoder::new(data)
        .take(cap + 1)
        .read_to_end(&mut out)
        .map_err(|e| Error::format(format!("bev: {e}")))?;
    if out.len() as u64 > cap {
        return Err(Error::limit("bev inflates beyond the limit"));
    }
    Ok(out)
}

/// Reads a `.bev` (zlib-compressed) or an already inflated one.
///
/// # Errors
/// Fails when the data is not a FEV container, or is damaged in a way that makes a chunk
/// run past the end. Chunks that are not understood are only listed.
pub fn parse(data: &[u8], limits: &Limits) -> Result<Bev> {
    if crate::fev1::is_fev1(data, limits) {
        let f = crate::fev1::parse(data, limits)?;
        let events: Vec<String> = f
            .groups
            .iter()
            .flat_map(crate::fev1::EventGroup::events_with_paths)
            .map(|(path, e)| format!("{path} [{}]", e.category))
            .collect();
        return Ok(Bev {
            version: f.version,
            project: f.project,
            languages: Vec::new(),
            chunks: vec![
                ("wave banks".to_owned(), f.wave_banks.len() as u32),
                ("categories".to_owned(), f.categories.len() as u32),
                ("names".to_owned(), f.names.len() as u32),
                ("wave files".to_owned(), f.waves.len() as u32),
            ],
            strings: f.names,
            banks: f.wave_banks.into_iter().map(|b| b.name).collect(),
            categories: f.categories,
            waves: f.waves,
            events,
            sound_defs: f.sound_defs,
        });
    }
    let inflated;
    let d: &[u8] = if looks_like_zlib(data) {
        let cap = limits.max_inflated_size;
        let mut out = Vec::new();
        ZlibDecoder::new(data)
            .take(cap + 1)
            .read_to_end(&mut out)
            .map_err(|e| Error::format(format!("bev: {e}")))?;
        if out.len() as u64 > cap {
            return Err(Error::limit("bev inflates beyond the limit"));
        }
        inflated = out;
        &inflated
    } else {
        data
    };
    let head = &d[..d.len().min(RIFF_SEARCH)];
    let start = head
        .windows(12)
        .position(|w| &w[..4] == b"RIFF" && &w[8..12] == b"FEV ")
        .ok_or_else(|| Error::format("bev: no FEV container found"))?;
    let riff_size = u32_at(d, start + 4).ok_or_else(|| Error::format("bev: cut off"))? as usize;
    let end = start
        .checked_add(8)
        .and_then(|s| s.checked_add(riff_size))
        .map_or(d.len(), |e| e.min(d.len()));
    let mut bev = Bev::default();
    let mut pos = start + 12;
    while pos + 8 <= end {
        let tag = &d[pos..pos + 4];
        let size = u32_at(d, pos + 4).ok_or_else(|| Error::format("bev: cut off"))? as usize;
        let body = pos + 8;
        let body_end = body
            .checked_add(size)
            .filter(|e| *e <= end)
            .ok_or_else(|| {
                Error::format(format!("bev: chunk at offset {pos} runs past the end"))
            })?;
        match tag {
            b"FMT " => bev.version = u32_at(d, body).unwrap_or(0),
            b"LIST" if size >= 4 && d.get(body..body + 4) == Some(b"PROJ") => {
                read_project(&d[body + 4..body_end], &mut bev)?;
            }
            _ => bev
                .chunks
                .push((String::from_utf8_lossy(tag).into_owned(), size as u32)),
        }
        pos = body_end + (size & 1);
    }
    Ok(bev)
}

fn read_project(d: &[u8], bev: &mut Bev) -> Result<()> {
    let mut pos = 0usize;
    let mut lgcy: Option<usize> = None;
    while pos + 8 <= d.len() {
        let tag = &d[pos..pos + 4];
        let size = u32_at(d, pos + 4).unwrap_or(0) as usize;
        let body = pos + 8;
        let end = body
            .checked_add(size)
            .filter(|e| *e <= d.len())
            .ok_or_else(|| Error::format("bev: project chunk runs past the end"))?;
        let b = &d[body..end];
        match tag {
            b"PROP" => {
                let n = u32_at(b, 0).unwrap_or(0) as usize;
                bev.project = text(
                    b.get(4..4usize.saturating_add(n).min(b.len()))
                        .unwrap_or(&[]),
                );
            }
            b"LANG" => bev.languages = read_languages(b),
            b"STRR" => bev.strings = read_strings(b)?,
            b"LGCY" if bev.version == LGCY_045 => lgcy = Some(body),
            _ => {}
        }
        bev.chunks
            .push((String::from_utf8_lossy(tag).into_owned(), size as u32));
        pos = end + (size & 1);
    }
    // The names of the definitions are indexes into `STRR`, which follows `LGCY`.
    if let Some(at) = lgcy {
        let strings = bev.strings.clone();
        read_lgcy(&d[at..], &strings, bev);
    }
    Ok(())
}

/// Format version of the Cloud Pirates projects, whose `LGCY` chunk holds the wave banks and the
/// sound definitions in the layout read here.
const LGCY_045: u32 = 0x0045_0000;
/// Sound definitions of a project at most.
const MAX_DEFS_045: usize = 100_000;
/// Playlist entries of a project at most.
const MAX_TOTAL_045: usize = 2_000_000;

/// A `u32` length (with the NUL) and a printable text that ends with a NUL at `at`: the text
/// and the offset after it.
fn prefixed(d: &[u8], at: usize) -> Option<(String, usize)> {
    let n = u32_at(d, at)? as usize;
    if !(2..=300).contains(&n) {
        return None;
    }
    let b = d.get(at + 4..at + 4 + n)?;
    if b[n - 1] != 0 || !b[..n - 1].iter().all(|&c| (32..127).contains(&c)) {
        return None;
    }
    Some((text(b), at + 4 + n))
}

/// The `LGCY` chunk of a 0x45 project: the wave banks at its head and the sound definitions.
/// The bank list is `u32, u32, the project name`, then 28 bytes (`bank count, 1, flags, 32,
/// two words, 0`), then a name per bank, each followed by 20 bytes (`flags, 32, two words,
/// 0`) but the last one (the categories follow at once). A sound definition is
/// `[name index, mode, count]` (the mode is 0 in every definition but the rocket launcher; a
/// definition may be empty) and `count` entries of `[0, weight, length, path with its NUL,
/// flags, wave index in the bank, length in ms]`; the string table gives the names. The wave
/// index and length were checked against the streams of `ASS_Cannons.bsb`. Nothing of it is
/// read when the first entry is not where the layout puts it.
fn read_lgcy(d: &[u8], strings: &[String], bev: &mut Bev) {
    if let Some((name, p)) = prefixed(d, 8)
        && name == bev.project
        && let Some(count) = u32_at(d, p)
    {
        let mut q = p + 28;
        for _ in 0..count.min(256) {
            let Some((bank, nq)) = prefixed(d, q) else {
                break;
            };
            bev.banks.push(bank);
            q = nq;
            if prefixed(d, q).is_none() {
                q += 20;
            }
        }
    }
    bev.sound_defs = read_defs_045(d, strings);
}

/// The sound definitions of a 0x45 `LGCY` chunk (see [`read_lgcy`]), anchored at every wave
/// path: a path is an entry of the definition whose header (`name index, mode, count`) is the
/// nearest one in front of it. An entry of another kind than a wave (not decoded) is skipped.
fn read_defs_045(d: &[u8], strings: &[String]) -> Vec<crate::fev1::SoundDef> {
    use crate::fev1::{PlaylistEntry, SoundDef, WaveEntry};
    // `[name index, mode, count]` where the name is a `/` path.
    let header = |at: usize| -> Option<(usize, u32)> {
        let (name, mode, count) = (u32_at(d, at)?, u32_at(d, at + 4)?, u32_at(d, at + 8)?);
        let path = strings.get(name as usize)?;
        (path.starts_with('/') && mode < 64 && (1..=100_000).contains(&count))
            .then_some((name as usize, mode))
    };
    let mut defs: Vec<SoundDef> = Vec::new();
    // Where the previous entry ended (after its trailer): the next entry starts there, or a
    // definition header does.
    let mut cursor: Option<usize> = None;
    let mut total = 0usize;
    let mut i = 0usize;
    while let Some(at) = d[i..]
        .windows(5)
        .position(|w| w == b".wav\0")
        .map(|p| i + p)
    {
        i = at + 5;
        // The path runs up to `.wav\0`; its length word sits in front of it and counts the NUL.
        let is_path = |s: usize| {
            s >= 12
                && u32_at(d, s - 4) == Some((at + 5 - s) as u32)
                && d[s..at].iter().all(|&c| (32..127).contains(&c))
        };
        let Some(start) = (at.saturating_sub(300)..=at).find(|&s| is_path(s)) else {
            continue;
        };
        let entry = start - 12;
        let Some(0) = u32_at(d, entry) else {
            continue;
        };
        let Some(weight) = u32_at(d, entry + 4).filter(|w| (1..=10_000).contains(w)) else {
            continue;
        };
        let Some((file, after)) = prefixed(d, entry + 8) else {
            continue;
        };
        // Flags (0 in `ASS_Cannons`, 1 in `ASS`), the wave index in its bank, the length in ms.
        let (Some(index), Some(length)) = (u32_at(d, after + 4), u32_at(d, after + 8)) else {
            continue;
        };
        if index > 1_000_000 || length > 10_000_000 {
            continue;
        }
        let head = entry.checked_sub(12).and_then(&header);
        match head {
            Some((name, mode)) if cursor != Some(entry) && defs.len() < MAX_DEFS_045 => {
                defs.push(SoundDef {
                    name: strings[name].clone(),
                    mode,
                    entries: Vec::new(),
                });
            }
            _ if defs.is_empty() => continue,
            _ => {}
        }
        total += 1;
        if total > MAX_TOTAL_045 {
            break;
        }
        defs.last_mut()
            .expect("not empty")
            .entries
            .push(PlaylistEntry::Wave(WaveEntry {
                weight,
                file,
                bank: String::new(),
                index,
                length,
            }));
        cursor = Some(after + 12);
    }
    defs
}

/// `u32` count, then (`u32` length, text with a NUL) for each.
fn read_languages(b: &[u8]) -> Vec<String> {
    let count = u32_at(b, 0).unwrap_or(0) as usize;
    let mut out = Vec::new();
    let mut pos = 4usize;
    for _ in 0..count.min(64) {
        let Some(n) = u32_at(b, pos) else { break };
        let n = n as usize;
        let Some(s) = b.get(pos + 4..pos.saturating_add(4).saturating_add(n)) else {
            break;
        };
        out.push(text(s));
        pos += 4 + n;
    }
    out
}

/// `u32` count, `count` offsets into the text that follows, then NUL-terminated strings.
fn read_strings(b: &[u8]) -> Result<Vec<String>> {
    let count = u32_at(b, 0).ok_or_else(|| Error::format("bev: string table is cut off"))? as usize;
    if count > MAX_STRINGS {
        return Err(Error::limit("bev: too many strings"));
    }
    let base = count
        .checked_mul(4)
        .and_then(|n| n.checked_add(4))
        .filter(|b0| *b0 <= b.len())
        .ok_or_else(|| Error::format("bev: string table is cut off"))?;
    let blob = &b[base..];
    let mut out = Vec::with_capacity(count.min(blob.len()));
    for i in 0..count {
        let off = u32_at(b, 4 + i * 4).unwrap_or(u32::MAX) as usize;
        let s = blob
            .get(off..)
            .ok_or_else(|| Error::format(format!("bev: string {i} points outside the table")))?;
        out.push(text(s));
    }
    Ok(out)
}

impl Bev {
    /// Strings that are paths (start with `/`) and the other names, in file order.
    #[must_use]
    pub fn split_strings(&self) -> (Vec<String>, Vec<String>) {
        let (paths, names): (Vec<_>, Vec<_>) = self
            .strings
            .iter()
            .cloned()
            .partition(|x| x.starts_with('/'));
        (names, paths)
    }

    /// The sound definitions an event plays, closest first, with a distance: the sum over the
    /// name parts of 0 (equal), 1 (equal after case, a `Cannon_` prefix or a `_`) or 2 (a
    /// typo); a part that is further apart rules the definition out. The 0x45 projects keep
    /// the link from an event to its definitions in a part of `LGCY` that is not decoded, so
    /// they are matched by name: the definition `/A/B/Single` or `/A/B/Multi` is the event
    /// `A/B` or `A/B_Multi` (the project's own group in front of the event is allowed), and
    /// `/A/Single` is the event `A/Single`. Only the closest definitions are returned; among
    /// those with the same distance the shorter name comes first (`/Heal/Heavy/Single` is the
    /// player's own shot, `/Cannons_Other/Heal/Heavy/Single` the same shot of another player).
    pub fn definitions_for<'a>(&'a self, event: &str) -> Vec<(&'a crate::fev1::SoundDef, u32)> {
        let e: Vec<&str> = event.split('/').filter(|s| !s.is_empty()).collect();
        if e.is_empty() {
            return Vec::new();
        }
        let last = e[e.len() - 1];
        // `Small_Multi` is the event `Small` played by a multi-shot weapon.
        let multi = last.eq_ignore_ascii_case("Multi") || last.ends_with("_Multi");
        let base = last.strip_suffix("_Multi").unwrap_or(last);
        let groups = &e[..e.len() - 1];
        // The last group when the event name repeats or replaces it (`Small_Idle`, `ImpactWood`).
        let groups_head = groups.split_last().map_or(&[][..], |(_, h)| h);
        let mut out: Vec<(&crate::fev1::SoundDef, u32)> = Vec::new();
        for d in &self.sound_defs {
            let p: Vec<&str> = d.name.trim_start_matches('/').split('/').collect();
            let Some((leaf, head)) = p.split_last() else {
                continue;
            };
            let mut best: Option<u32> = None;
            let leaf_cost = u32::from(close(last, leaf));
            // `/A/B/Single`: the leaf is the shot type, the rest names the event.
            let shot_type = (*leaf == "Single" && !multi) || (*leaf == "Multi" && multi);
            if shot_type
                && let Some((name, g)) = head.split_last()
                && close(base, name) <= 2
                && let Some(s) = suffix_distance(groups, g)
            {
                best = Some(s + u32::from(close(base, name)));
            }
            // `/A/Single`: the leaf is the event itself.
            if leaf_cost <= 2
                && let Some(s) = suffix_distance(groups, head)
                && best.is_none_or(|b| s + leaf_cost < b)
            {
                best = Some(s + leaf_cost);
            }
            // `/A/B/Small_Idle` is the event `A/B/idle` and `/A/B/Small_Run_lpp` the event
            // `A/B/Run`: the leaf holds the event name as a word of its own.
            let (low_leaf, low_last) = (leaf.to_ascii_lowercase(), last.to_ascii_lowercase());
            let inside = format!("_{low_last}_");
            let word_cost = if low_leaf.ends_with(&low_last) {
                Some(1)
            } else if low_leaf.starts_with(&format!("{low_last}_")) || low_leaf.contains(&inside) {
                Some(2)
            } else {
                None
            };
            // The group in front of the leaf repeats the event's group (`Small_Idle` under
            // `/ASS/Engine/Small`), so it has to agree with it.
            if let Some(cost) = word_cost
                && let Some((own, g)) = head.split_last()
                && let Some(s) = suffix_distance(groups_head, g)
                && close(groups.last().copied().unwrap_or(""), own) <= 2
                && best.is_none_or(|b| s + cost < b)
            {
                best = Some(s + cost);
            }
            // `/A/Impact/Wood` is the event `A/ImpactWood`: the event name joins the last
            // group and the leaf.
            if let Some((name, g)) = head.split_last()
                && low_last.starts_with(&name.to_ascii_lowercase())
                && last[name.len()..].eq_ignore_ascii_case(leaf)
                && let Some(s) = suffix_distance(groups_head, g)
                && best.is_none_or(|b| s + 1 < b)
            {
                best = Some(s + 1);
            }
            if let Some(distance) = best {
                out.push((d, distance));
            }
        }
        out.sort_by_key(|(d, distance)| (*distance, d.name.len()));
        if let Some(best) = out.first().map(|(_, s)| *s) {
            out.retain(|(_, s)| *s == best);
        }
        out
    }
}

/// The sum of [`close`] over the name parts, the shorter list against the end of the longer
/// one (the event may carry the project's own group in front, the definition may repeat the
/// event name as a group); `None` when one of the parts is unrelated (a typo is as far as it
/// goes).
fn suffix_distance(event: &[&str], head: &[&str]) -> Option<u32> {
    let (long, short) = if head.len() <= event.len() {
        (event, head)
    } else {
        (head, event)
    };
    if short.is_empty() {
        return None;
    }
    let tail = &long[long.len() - short.len()..];
    let mut total = 0u32;
    for (a, b) in short.iter().zip(tail) {
        let c = close(a, b);
        if c > 2 {
            return None;
        }
        total += u32::from(c);
    }
    Some(total)
}

/// How far two names are apart: 0 equal, 1 equal after case, `Cannon_` and `_` are ignored,
/// 2 two edits apart, 3 further.
fn close(a: &str, b: &str) -> u8 {
    if a == b {
        return 0;
    }
    let norm = |s: &str| {
        s.to_ascii_lowercase()
            .replace("cannon_", "")
            .replace('_', "")
    };
    let (x, y) = (norm(a), norm(b));
    if x == y {
        return 1;
    }
    // A shared ending of five letters or more (`MachineTelegraph`, `EngineTelegraph`).
    let common = x
        .chars()
        .rev()
        .zip(y.chars().rev())
        .take_while(|(p, q)| p == q)
        .count();
    if edits(&x, &y) <= 2 || common >= 5 {
        2
    } else {
        3
    }
}

/// Levenshtein distance, counted up to 3.
fn edits(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur.push((prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()].min(3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::ZlibEncoder;
    use std::io::Write;

    fn chunk(tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut c = tag.to_vec();
        c.extend_from_slice(&(body.len() as u32).to_le_bytes());
        c.extend_from_slice(body);
        if body.len() % 2 == 1 {
            c.push(0);
        }
        c
    }

    fn strr(items: &[&str]) -> Vec<u8> {
        let mut offs = Vec::new();
        let mut blob = Vec::new();
        for s in items {
            offs.push(blob.len() as u32);
            blob.extend_from_slice(s.as_bytes());
            blob.push(0);
        }
        let mut b = (items.len() as u32).to_le_bytes().to_vec();
        for o in offs {
            b.extend_from_slice(&o.to_le_bytes());
        }
        b.extend_from_slice(&blob);
        b
    }

    fn sample() -> Vec<u8> {
        let mut prop = 5u32.to_le_bytes().to_vec();
        prop.extend_from_slice(b"Demo\0");
        let mut lang = 2u32.to_le_bytes().to_vec();
        for l in ["english", "russian"] {
            lang.extend_from_slice(&(l.len() as u32 + 1).to_le_bytes());
            lang.extend_from_slice(l.as_bytes());
            lang.push(0);
        }
        let mut list = b"PROJ".to_vec();
        list.extend(chunk(b"PROP", &prop));
        list.extend(chunk(b"LGCY", &[1, 2, 3]));
        list.extend(chunk(b"STRR", &strr(&["_rus", "Boss1", "/zones/A/Say1"])));
        list.extend(chunk(b"LANG", &lang));
        let mut inner = b"FEV ".to_vec();
        inner.extend(chunk(b"FMT ", &0x0045_0000u32.to_le_bytes()));
        inner.extend(chunk(b"LIST", &list));
        let mut d = vec![0xAAu8; 128];
        d.extend_from_slice(b"RIFF");
        d.extend_from_slice(&(inner.len() as u32).to_le_bytes());
        d.extend(inner);
        d
    }

    fn zlib(d: &[u8]) -> Vec<u8> {
        let mut e = ZlibEncoder::new(Vec::new(), Compression::default());
        e.write_all(d).expect("write");
        e.finish().expect("finish")
    }

    #[test]
    fn reads_project_languages_and_strings() {
        for data in [sample(), zlib(&sample())] {
            let b = parse(&data, &Limits::default()).expect("parse");
            assert_eq!(b.version, 0x0045_0000);
            assert_eq!(b.project, "Demo");
            assert_eq!(b.languages, ["english", "russian"]);
            assert_eq!(b.strings, ["_rus", "Boss1", "/zones/A/Say1"]);
            assert!(b.chunks.iter().any(|(t, s)| t == "LGCY" && *s == 3));
            let (names, paths) = b.split_strings();
            assert_eq!(names, ["_rus", "Boss1"]);
            assert_eq!(paths, ["/zones/A/Say1"]);
        }
    }

    #[test]
    fn data_without_a_container_is_an_error() {
        assert!(parse(b"", &Limits::default()).is_err());
        assert!(parse(&[7u8; 300], &Limits::default()).is_err());
        assert!(parse(&zlib(&[7u8; 300]), &Limits::default()).is_err());
    }

    #[test]
    fn truncated_files_are_errors_or_partial_never_a_panic() {
        let d = sample();
        for cut in 0..d.len() {
            let _ = parse(&d[..cut], &Limits::default());
        }
        let z = zlib(&d);
        for cut in 0..z.len() {
            let _ = parse(&z[..cut], &Limits::default());
        }
    }

    #[test]
    fn damaged_string_table_is_refused() {
        let mut d = sample();
        let at = d.windows(4).position(|w| w == b"STRR").expect("strr") + 8;
        let mut bad = d.clone();
        bad[at..at + 4].copy_from_slice(&0x00ff_ffffu32.to_le_bytes()); // count too large for the chunk
        assert!(parse(&bad, &Limits::default()).is_err());
        d[at + 4..at + 8].copy_from_slice(&0x7fff_0000u32.to_le_bytes()); // first offset outside
        assert!(parse(&d, &Limits::default()).is_err());
        let mut huge = sample();
        let at = huge.windows(4).position(|w| w == b"STRR").expect("strr") + 8;
        huge[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse(&huge, &Limits::default()).is_err());
    }

    #[test]
    fn chunk_past_the_end_is_refused() {
        let mut d = sample();
        let at = d.windows(4).position(|w| w == b"LGCY").expect("lgcy") + 4;
        d[at..at + 4].copy_from_slice(&0x00ff_ffffu32.to_le_bytes());
        assert!(parse(&d, &Limits::default()).is_err());
    }

    #[test]
    fn random_damage_never_panics() {
        let base = sample();
        let mut seed = 5u32;
        for _ in 0..2000 {
            let mut d = base.clone();
            for _ in 0..5 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let i = (seed >> 8) as usize % d.len();
                d[i] = (seed >> 24) as u8;
            }
            let _ = parse(&d, &Limits::default());
        }
    }

    #[test]
    fn inflate_has_an_output_cap() {
        let z = zlib(&vec![0u8; 100_000]);
        let limits = Limits {
            max_inflated_size: 1000,
            ..Limits::default()
        };
        assert!(parse(&z, &limits).is_err());
    }

    /// Words, then each text as `u32` length (with the NUL) and its bytes.
    fn words_and_texts(words: &[u32], texts: &[&str]) -> Vec<u8> {
        let mut d: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        for t in texts {
            d.extend_from_slice(&(t.len() as u32 + 1).to_le_bytes());
            d.extend_from_slice(t.as_bytes());
            d.push(0);
        }
        d
    }

    fn lgcy_045() -> Vec<u8> {
        // The banks: two sizes, the project name, `count, 1, flags, 32, two words, 0`, then a
        // name per bank with 20 bytes after each one but the last.
        let mut d = words_and_texts(&[24, 32], &["Demo"]);
        d.extend(words_and_texts(&[2, 1, 0x200, 32, 7, 8, 0], &["BankA"]));
        d.extend(words_and_texts(&[0x200, 32, 9, 10, 0], &["BankB"]));
        d.extend([0u8; 40]);
        // The definitions: `0, 0, count`, then `[name index, mode, count]` and the entries
        // `[0, weight, length, path, flags, wave index, length ms]`.
        let entry = |file: &str, flags: u32, index: u32, ms: u32| {
            words_and_texts(&[0, 100], &[file])
                .into_iter()
                .chain(flags.to_le_bytes())
                .chain(index.to_le_bytes())
                .chain(ms.to_le_bytes())
                .collect::<Vec<u8>>()
        };
        d.extend([0u32, 0, 3].iter().flat_map(|w| w.to_le_bytes()));
        d.extend([1u32, 0, 2].iter().flat_map(|w| w.to_le_bytes()));
        d.extend(entry("dir/a_01.wav", 0, 18, 2160));
        d.extend(entry("dir/a_02.wav", 1, 19, 1919));
        d.extend([2u32, 0, 1].iter().flat_map(|w| w.to_le_bytes()));
        d.extend(entry("dir/idle.wav", 1, 7, 91));
        // An entry of another kind (not decoded) sits between two definitions.
        d.extend([1u32, 2, 100, 16].iter().flat_map(|w| w.to_le_bytes()));
        d.extend([0u8; 16]);
        d.extend([4u32, 1, 1].iter().flat_map(|w| w.to_le_bytes()));
        d.extend(entry("dir/rocket.wav", 0, 43, 2739));
        d
    }

    fn project_045(lgcy: &[u8], names: &[&str]) -> crate::error::Result<Bev> {
        let mut list = b"PROJ".to_vec();
        list.extend(chunk(
            b"PROP",
            &(5u32
                .to_le_bytes()
                .iter()
                .chain(b"Demo\0")
                .copied()
                .collect::<Vec<u8>>()),
        ));
        list.extend(chunk(b"LGCY", lgcy));
        list.extend(chunk(b"STRR", &strr(names)));
        let mut inner = b"FEV ".to_vec();
        inner.extend(chunk(b"FMT ", &0x0045_0000u32.to_le_bytes()));
        inner.extend(chunk(b"LIST", &list));
        let mut d = vec![0xAAu8; 16];
        d.extend_from_slice(b"RIFF");
        d.extend_from_slice(&(inner.len() as u32).to_le_bytes());
        d.extend(inner);
        parse(&d, &Limits::default())
    }

    #[test]
    fn lgcy_of_a_045_project_gives_banks_and_definitions() {
        let b = project_045(
            &lgcy_045(),
            &[
                "",
                "/Cannon_Common/Heavy/Single",
                "/Cannon_Common/Heavy/Multi",
                "/A/Idle",
                "/R/Single",
            ],
        )
        .expect("project");
        assert_eq!(b.project, "Demo");
        assert_eq!(b.banks, ["BankA", "BankB"]);
        let lines = sound_def_lines(&b.sound_defs);
        assert_eq!(
            lines,
            [
                "/Cannon_Common/Heavy/Single  (mode 0, 2 entries)",
                "  dir/a_01.wav  [ #18, 2160 ms]",
                "  dir/a_02.wav  [ #19, 1919 ms]",
                "/Cannon_Common/Heavy/Multi  (mode 0, 1 entries)",
                "  dir/idle.wav  [ #7, 91 ms]",
                "/R/Single  (mode 1, 1 entries)",
                "  dir/rocket.wav  [ #43, 2739 ms]",
            ]
        );
        // A cut-off chunk and random damage never panic.
        for cut in [0, 1, 10, 60, 150] {
            let mut short = lgcy_045();
            short.truncate(short.len() - cut);
            assert!(project_045(&short, &["", "/A/B"]).is_ok());
        }
        let mut damaged = lgcy_045();
        for (i, b) in damaged.iter_mut().enumerate() {
            if i % 7 == 0 {
                *b = u8::MAX;
            }
        }
        assert!(project_045(&damaged, &["", "/A/B"]).is_ok());
    }

    #[test]
    fn definitions_are_matched_to_events_by_name() {
        use crate::fev1::{PlaylistEntry, SoundDef, WaveEntry};
        let defs: Vec<SoundDef> = [
            "/Cannon_Common/Small/Single",
            "/Cannon_Common/Small/Multi",
            "/Cannons_Other/Heal/Heavy/Single",
            "/Heal/Heavy/Single",
            "/Cannon_Rocket_Launcher/Single",
            "/Channel/Damge",
            "/ASS/Engine/Small/Small_Idle",
            "/ASS/Engine/Grand/Grand_Idle",
            "/ASS/Engine/Small/Small_Run_lpp",
            "/ASS/FX/Impact/Wood",
            "/ASS/Move/EngineTelegraph/Forward",
        ]
        .iter()
        .map(|n| SoundDef {
            name: (*n).to_owned(),
            mode: 0,
            entries: vec![PlaylistEntry::Wave(WaveEntry {
                weight: 100,
                file: "x.wav".to_owned(),
                bank: String::new(),
                index: 0,
                length: 0,
            })],
        })
        .collect();
        let bev = Bev {
            sound_defs: defs,
            ..Bev::default()
        };
        let closest = |event: &str| {
            let hits = bev.definitions_for(event);
            hits.first()
                .map(|(d, distance)| (d.name.as_str(), *distance))
        };
        assert_eq!(
            closest("Cannons/Cannon_Common/Small"),
            Some(("/Cannon_Common/Small/Single", 0))
        );
        assert_eq!(
            closest("Cannons/Cannon_Common/Small_Multi"),
            Some(("/Cannon_Common/Small/Multi", 0))
        );
        assert_eq!(
            closest("Cannons/RocketLauncher/Single"),
            Some(("/Cannon_Rocket_Launcher/Single", 1))
        );
        assert_eq!(
            closest("Cannons/Channels/Damage"),
            Some(("/Channel/Damge", 4))
        );
        // The player's own shot, not another player's.
        assert_eq!(
            closest("Cannons/Heal/Heavy"),
            Some(("/Heal/Heavy/Single", 0))
        );
        assert_eq!(
            closest("ASS/Engine/Small/idle"),
            Some(("/ASS/Engine/Small/Small_Idle", 1))
        );
        assert_eq!(
            closest("ASS/Engine/Small/Run"),
            Some(("/ASS/Engine/Small/Small_Run_lpp", 2))
        );
        assert_eq!(
            closest("ASS/FX/Damage/ImpactWood"),
            Some(("/ASS/FX/Impact/Wood", 1))
        );
        assert_eq!(
            closest("ASS/Move/MachineTelegraph/Forward"),
            Some(("/ASS/Move/EngineTelegraph/Forward", 1))
        );
        assert!(bev.definitions_for("Nothing/At/All").is_empty());
        assert!(bev.definitions_for("").is_empty());
    }

    #[test]
    fn sound_definitions_make_listing_lines() {
        use crate::fev1::{PlaylistEntry, SoundDef, WaveEntry};
        let defs = [SoundDef {
            name: "/A/B".to_owned(),
            mode: 1,
            entries: vec![
                PlaylistEntry::Wave(WaveEntry {
                    weight: 100,
                    file: "x/y.wav".to_owned(),
                    bank: "Bank".to_owned(),
                    index: 4,
                    length: 250,
                }),
                PlaylistEntry::Silence { weight: 100 },
            ],
        }];
        assert_eq!(
            sound_def_lines(&defs),
            [
                "/A/B  (mode 1, 2 entries)",
                "  x/y.wav  [Bank #4, 250 ms]",
                "  (pause, weight 100)"
            ]
        );
        assert!(sound_def_lines(&[]).is_empty());
    }
}
