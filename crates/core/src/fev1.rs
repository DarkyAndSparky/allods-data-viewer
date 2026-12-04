//! `FEV1` event files, the binary variant of the FMOD Designer event project that client 1.1
//! ships as `.bev` (the files of client 7.0 are RIFF `FEV `, see [`crate::bev`]).
//!
//! A `.bev` is either the file itself or a zlib stream of it. The file starts with its own length
//! (without these four bytes), then `FEV1`, a version word and two more words. What is read
//! exactly, and checked against real files of client 1.1.00.41 (version `0x3D0000`):
//!
//! - the project name,
//! - the wave banks (streaming type, maximum streams, an 8 byte id, name),
//! - the category tree (name, volume, pitch, 8 bytes, number of children, children).
//!
//! - the tree of event groups with their user properties and, for every event, its fixed part
//!   (volume, pitch, priority, playbacks, mode word, distances, number of layers, id) and its
//!   category. The variable part of an event (layers, parameters, envelopes) is **not decoded**:
//!   the end of an event is found by its last item, the name of its category after a word 1.
//!
//! The rest of the file (the sound definitions and the reverbs) is **not decoded** either. The
//! names found there are listed in file order ([`Fev1::names`]) and the wave file names
//! separately ([`Fev1::waves`]). See `docs/formats/fev1.md`.

use crate::error::{Error, Result};
use crate::limits::Limits;
use crate::pak::looks_like_zlib;
use flate2::read::ZlibDecoder;
use std::io::Read;

/// Most wave banks read.
const MAX_BANKS: usize = 4096;
/// Deepest category tree read.
const MAX_DEPTH: usize = 16;
/// Most categories read.
const MAX_CATEGORIES: usize = 65_536;
/// Longest name accepted (bytes, with the terminating zero).
const MAX_NAME: usize = 260;
/// Most names listed.
const MAX_NAMES: usize = 1_000_000;
/// Deepest group tree read.
const MAX_GROUP_DEPTH: usize = 32;
/// Most events read.
const MAX_EVENTS: usize = 1_000_000;
/// Longest variable part of an event searched for its category (bytes).
const MAX_EVENT_TAIL: usize = 256 * 1024;
/// The first version that stores an 8 byte id in every wave bank.
const VERSION_BANK_ID: u32 = 0x003D_0000;

/// A wave bank of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaveBank {
    /// Streaming type word as stored (`0x100` and `0x200` were seen).
    pub streaming: u32,
    /// Most streams played at once.
    pub max_streams: u32,
    /// The 8 byte id stored before the name (versions from `0x3D0000` on), else zero.
    pub id: [u8; 8],
    /// Bank name; the file is `<name>.bsb` or `<name>.fsb`.
    pub name: String,
}

/// A user property of an event group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserProperty {
    /// Property name (`ALTNAME`).
    pub name: String,
    /// The value as text: a number or the string.
    pub value: String,
}

/// The fixed part of an event, read for version `0x3D0000` and later (checked on that version
/// only; the same part of version `0x390000` has another layout, not known).
#[derive(Debug, Clone, PartialEq)]
pub struct EventDetails {
    /// The 16 byte id stored after the name.
    pub id: [u8; 16],
    /// Volume (`1.0` is unchanged).
    pub volume: f32,
    /// Pitch (0 is unchanged).
    pub pitch: f32,
    /// Priority (128 is the default).
    pub priority: u32,
    /// Most instances playing at once.
    pub max_playbacks: u32,
    /// The mode word: in two events of `Placeholder.bev` it is `0x00180008` and `0x00280010`;
    /// the bit `0x08` or `0x10` says 2D or 3D (FMOD `FMOD_2D` is `0x08`, `FMOD_3D` is `0x10`).
    pub mode: u32,
    /// Distance from which the volume falls.
    pub min_distance: f32,
    /// Distance at which the sound is no longer heard.
    pub max_distance: f32,
    /// Number of layers declared by the event (their content is not decoded).
    pub layers: u32,
}

/// An event: its name, its category and, for version `0x3D0000` and later, the fixed part.
#[derive(Debug, Clone, PartialEq)]
pub struct FevEvent {
    /// Event name.
    pub name: String,
    /// Name of the category the event belongs to (`sfx`).
    pub category: String,
    /// The fixed part; `None` for versions where its layout is not known.
    pub details: Option<EventDetails>,
}

/// A group of events; groups nest.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EventGroup {
    /// Group name.
    pub name: String,
    /// User properties.
    pub properties: Vec<UserProperty>,
    /// Groups inside this one.
    pub groups: Vec<EventGroup>,
    /// Events of this group.
    pub events: Vec<FevEvent>,
}

impl EventGroup {
    /// Every event of the group and below it with its path (`group/sub/event`).
    #[must_use]
    pub fn events_with_paths(&self) -> Vec<(String, &FevEvent)> {
        fn walk<'a>(g: &'a EventGroup, prefix: &str, out: &mut Vec<(String, &'a FevEvent)>) {
            let here = if prefix.is_empty() {
                g.name.clone()
            } else {
                format!("{prefix}/{}", g.name)
            };
            for e in &g.events {
                out.push((format!("{here}/{}", e.name), e));
            }
            for sub in &g.groups {
                walk(sub, &here, out);
            }
        }
        let mut out = Vec::new();
        walk(self, "", &mut out);
        out
    }
}

/// A wave of a sound definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaveEntry {
    /// Weight of the entry in the playlist (100 in every file seen).
    pub weight: u32,
    /// Wave file name as written in the project, for example `ie1/IE1_CommandBridge.wav`.
    pub file: String,
    /// Name of the wave bank that holds the wave.
    pub bank: String,
    /// Index of the wave in that bank.
    pub index: u32,
    /// Length of the wave in milliseconds (33 waves of `Music.bev` matched the durations of the
    /// streams of a `Music_Zone.fsb` within 30 ms).
    pub length: u32,
}

/// An entry of the playlist of a sound definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistEntry {
    /// A wave file.
    Wave(WaveEntry),
    /// An entry of type 2 with a weight and nothing else (a pause between the waves: the
    /// meaning is a guess from where it sits).
    Silence {
        /// Weight of the entry.
        weight: u32,
    },
}

/// A sound definition: a named playlist of waves that events play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundDef {
    /// Path such as `/AmbientsIndoor/Zones/IE1/CommandBridge`: the group path of the event that
    /// plays it and the event name, or a name of its own at the top (`/wwind_drone`).
    pub name: String,
    /// Playlist mode number: 0 in single wave definitions; 1, 2 and 3 are seen in definitions
    /// with several waves (not confirmed which is which).
    pub mode: u32,
    /// The playlist.
    pub entries: Vec<PlaylistEntry>,
}

/// What was read from a `FEV1` file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fev1 {
    /// Version word (`0x003D0000` in client 1.1.00.41).
    pub version: u32,
    /// Project name.
    pub project: String,
    /// Wave banks.
    pub wave_banks: Vec<WaveBank>,
    /// Category paths in file order, children after their parent: `master`, `master/music`.
    pub categories: Vec<String>,
    /// The event groups with their events. Empty when `events_read` is false.
    pub groups: Vec<EventGroup>,
    /// True when the tree of event groups was read to its end (see the module description);
    /// false when it did not fit (version `0x39` was not checked) and only the outline is given.
    pub events_read: bool,
    /// True when the wave banks and categories were read exactly; false when only the project name
    /// and the names below could be read.
    pub structured: bool,
    /// Names found after the category tree, in file order, without the wave files and without
    /// repeats: groups, events, parameters, sound definitions, reverbs, paths.
    pub names: Vec<String>,
    /// Wave file names (`.wav`, `.ogg`, `.mp3`) in file order, without repeats.
    pub waves: Vec<String>,
    /// The sound definitions with their playlists; empty when the table is not found.
    pub sound_defs: Vec<SoundDef>,
}

struct Reader<'a> {
    d: &'a [u8],
    p: usize,
}

impl Reader<'_> {
    fn u32(&mut self) -> Option<u32> {
        let b = self.d.get(self.p..self.p.checked_add(4)?)?;
        self.p += 4;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }

    fn skip(&mut self, n: usize) -> Option<()> {
        let end = self.p.checked_add(n)?;
        (end <= self.d.len()).then(|| self.p = end)
    }

    /// A length-prefixed string: the length counts the terminating zero.
    fn string(&mut self) -> Option<String> {
        let len = self.u32()? as usize;
        if len == 0 || len > MAX_NAME {
            return None;
        }
        let b = self.d.get(self.p..self.p.checked_add(len)?)?;
        self.p += len;
        let (text, zero) = b.split_at(len - 1);
        (zero == [0] && text.iter().all(|&c| (32..127).contains(&c)))
            .then(|| String::from_utf8_lossy(text).into_owned())
    }
}

/// Inflates `data` when it is a zlib stream.
fn inflate(data: &[u8], limits: &Limits) -> Result<Vec<u8>> {
    if !looks_like_zlib(data) {
        return Ok(data.to_vec());
    }
    let cap = limits.max_inflated_size;
    let mut out = Vec::new();
    ZlibDecoder::new(data)
        .take(cap + 1)
        .read_to_end(&mut out)
        .map_err(|e| Error::format(format!("fev1: {e}")))?;
    if out.len() as u64 > cap {
        return Err(Error::limit("fev1 inflates beyond the limit"));
    }
    Ok(out)
}

/// True when `data` (inflated or not) is a `FEV1` file.
#[must_use]
pub fn is_fev1(data: &[u8], limits: &Limits) -> bool {
    inflate(data, limits).is_ok_and(|d| d.get(4..8) == Some(b"FEV1"))
}

/// The `FEV1` file inside a `.bev`: the data itself, or its inflated form.
///
/// # Errors
/// Fails when the zlib stream is damaged or the data is not a `FEV1` file.
pub fn unpack(data: &[u8], limits: &Limits) -> Result<Vec<u8>> {
    let d = inflate(data, limits)?;
    if d.get(4..8) != Some(b"FEV1") {
        return Err(Error::format("fev1: not a FEV1 file"));
    }
    Ok(d)
}

fn read_categories(
    r: &mut Reader<'_>,
    parent: &str,
    depth: usize,
    out: &mut Vec<String>,
) -> Option<()> {
    if depth > MAX_DEPTH || out.len() >= MAX_CATEGORIES {
        return None;
    }
    let name = r.string()?;
    r.skip(16)?; // volume, pitch and 8 bytes of unknown values
    let path = if parent.is_empty() {
        name
    } else {
        format!("{parent}/{name}")
    };
    out.push(path.clone());
    let children = r.u32()? as usize;
    if children > MAX_CATEGORIES {
        return None;
    }
    for _ in 0..children {
        read_categories(r, &path, depth + 1, out)?;
    }
    Some(())
}

/// Reads the project name, the wave banks and the category tree; `None` when they do not fit the
/// layout. Returns the position after the category tree.
fn read_structure(d: &[u8], out: &mut Fev1) -> Option<usize> {
    let mut r = Reader { d, p: 8 };
    out.version = r.u32()?;
    r.skip(8)?;
    out.project = r.string()?;
    let banks = r.u32()? as usize;
    if banks > MAX_BANKS {
        return None;
    }
    for _ in 0..banks {
        let streaming = r.u32()?;
        let max_streams = r.u32()?;
        let mut id = [0u8; 8];
        if out.version >= VERSION_BANK_ID {
            id.copy_from_slice(d.get(r.p..r.p + 8)?);
            r.skip(8)?;
        }
        let name = r.string()?;
        out.wave_banks.push(WaveBank {
            streaming,
            max_streams,
            id,
            name,
        });
    }
    let mut categories = Vec::new();
    read_categories(&mut r, "", 0, &mut categories)?;
    out.categories = categories;
    Some(r.p)
}

fn read_properties(r: &mut Reader<'_>) -> Option<Vec<UserProperty>> {
    let n = r.u32()? as usize;
    if n > 4096 {
        return None;
    }
    let mut out = Vec::new();
    for _ in 0..n {
        let name = r.string()?;
        let value = match r.u32()? {
            0 => r.u32()?.to_string(),
            1 => r.f32()?.to_string(),
            2 => r.string()?,
            _ => return None,
        };
        out.push(UserProperty { name, value });
    }
    Some(out)
}

/// Reads one event: its name, the fixed part (when `with_details`), then searches the variable
/// part for the last item, a word 1 followed by the category name, which must be one of the
/// categories of the project.
fn read_event(
    r: &mut Reader<'_>,
    categories: &std::collections::HashSet<&str>,
    with_details: bool,
) -> Option<FevEvent> {
    r.skip(4)?; // 16 in all samples
    let name = r.string()?;
    let mut details = None;
    let mut from = r.p;
    if with_details {
        let mut id = [0u8; 16];
        id.copy_from_slice(r.d.get(r.p..r.p.checked_add(16)?)?);
        r.skip(16)?;
        let volume = r.f32()?;
        let pitch = r.f32()?;
        r.skip(8)?; // pitch and volume randomisation
        let priority = r.u32()?;
        let max_playbacks = r.u32()?;
        r.skip(4)?; // 10000 in all samples
        let mode = r.u32()?;
        let min_distance = r.f32()?;
        let max_distance = r.f32()?;
        // One word, the 2D speaker levels (8), the cone (3), the playback behaviour, doppler,
        // the two reverb levels, spread, fade in and out, spawn intensity and its randomisation,
        // pan level and the position randomisation.
        r.skip(92)?;
        let layers = r.u32()?;
        from = r.p;
        details = Some(EventDetails {
            id,
            volume,
            pitch,
            priority,
            max_playbacks,
            mode,
            min_distance,
            max_distance,
            layers,
        });
    }
    let to = r.d.len().min(from.saturating_add(MAX_EVENT_TAIL));
    let mut p = from;
    while p + 9 <= to {
        if r.d[p..p + 4] == [1, 0, 0, 0] {
            let mut probe = Reader { d: r.d, p: p + 4 };
            if let Some(category) = probe.string()
                && categories.contains(category.as_str())
            {
                r.p = probe.p;
                return Some(FevEvent {
                    name,
                    category,
                    details,
                });
            }
        }
        p += 1;
    }
    None
}

fn read_group(
    r: &mut Reader<'_>,
    categories: &std::collections::HashSet<&str>,
    with_details: bool,
    depth: usize,
    events_left: &mut usize,
) -> Option<EventGroup> {
    if depth > MAX_GROUP_DEPTH {
        return None;
    }
    let name = r.string()?;
    let properties = read_properties(r)?;
    let sub = r.u32()? as usize;
    let events = r.u32()? as usize;
    if sub > MAX_EVENTS || events > *events_left {
        return None;
    }
    *events_left -= events;
    let mut g = EventGroup {
        name,
        properties,
        ..EventGroup::default()
    };
    for _ in 0..sub {
        g.groups.push(read_group(
            r,
            categories,
            with_details,
            depth + 1,
            events_left,
        )?);
    }
    for _ in 0..events {
        g.events.push(read_event(r, categories, with_details)?);
    }
    Some(g)
}

/// Reads the tree of event groups that follows the category tree at `from`; `None` when it does
/// not fit. Returns the groups and the position after them.
fn read_groups(
    d: &[u8],
    from: usize,
    categories: &[String],
    with_details: bool,
) -> Option<(Vec<EventGroup>, usize)> {
    // Categories are named by their last path element in an event.
    let names: std::collections::HashSet<&str> = categories
        .iter()
        .map(|c| c.rsplit('/').next().unwrap_or(c))
        .collect();
    let mut r = Reader { d, p: from };
    let n = r.u32()? as usize;
    if n > MAX_EVENTS {
        return None;
    }
    let mut left = MAX_EVENTS;
    let mut groups = Vec::new();
    for _ in 0..n {
        groups.push(read_group(&mut r, &names, with_details, 0, &mut left)?);
    }
    Some((groups, r.p))
}

/// Every length-prefixed, zero-terminated printable string from `from` on, in file order.
fn scan_names(d: &[u8], from: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = from;
    while i + 5 <= d.len() && out.len() < MAX_NAMES {
        let len = u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]) as usize;
        if (2..=MAX_NAME).contains(&len)
            && let Some(b) = d.get(i + 4..i + 4 + len)
            && b[len - 1] == 0
            && b[..len - 1].iter().all(|&c| (32..127).contains(&c))
        {
            out.push(String::from_utf8_lossy(&b[..len - 1]).into_owned());
            i += 4 + len;
        } else {
            i += 1;
        }
    }
    out
}

/// Sound definitions of a file at most.
const MAX_DEFS: usize = 200_000;
/// Playlist entries of one sound definition at most.
const MAX_ENTRIES: usize = 100_000;
/// Playlist entries of a file at most.
const MAX_TOTAL_ENTRIES: usize = 2_000_000;
/// The table of sound definitions ends this close to the end of the file (12 to 28 bytes seen).
const TABLE_TAIL: usize = 256;

/// Reads the table of sound definitions that starts with its count at `p`: names that begin with
/// `/`, a mode and the playlist. Returns the definitions and the position after them.
fn read_sound_defs(d: &[u8], p: usize) -> Option<(Vec<SoundDef>, usize)> {
    let mut r = Reader { d, p };
    let count = r.u32()? as usize;
    if count == 0 || count > MAX_DEFS {
        return None;
    }
    let mut defs = Vec::new();
    let mut total = 0usize;
    for _ in 0..count {
        let name = r.string()?;
        if !name.starts_with('/') {
            return None;
        }
        let mode = r.u32()?;
        let n = r.u32()? as usize;
        total = total.checked_add(n)?;
        if n > MAX_ENTRIES || total > MAX_TOTAL_ENTRIES {
            return None;
        }
        let mut entries = Vec::new();
        for _ in 0..n {
            let kind = r.u32()?;
            let weight = r.u32()?;
            entries.push(match kind {
                0 => PlaylistEntry::Wave(WaveEntry {
                    weight,
                    file: r.string()?,
                    bank: r.string()?,
                    index: r.u32()?,
                    length: r.u32()?,
                }),
                2 => PlaylistEntry::Silence { weight },
                _ => return None,
            });
        }
        defs.push(SoundDef {
            name,
            mode,
            entries,
        });
    }
    Some((defs, r.p))
}

/// Finds the table of sound definitions after `from`: the first place where a count is followed
/// by a table that parses to the end of the file (up to [`TABLE_TAIL`] bytes of tail).
fn find_sound_defs(d: &[u8], from: usize) -> Vec<SoundDef> {
    let start = from.max(4);
    for q in start..d.len().saturating_sub(8) {
        if d[q + 4] != b'/' {
            continue;
        }
        let len = u32::from_le_bytes([d[q], d[q + 1], d[q + 2], d[q + 3]]) as usize;
        if !(2..=MAX_NAME).contains(&len) || d.get(q + 3 + len) != Some(&0) {
            continue;
        }
        if let Some((defs, end)) = read_sound_defs(d, q - 4)
            && d.len() - end < TABLE_TAIL
        {
            return defs;
        }
    }
    Vec::new()
}

fn is_wave(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.ends_with(".wav") || l.ends_with(".ogg") || l.ends_with(".mp3")
}

/// Reads a `FEV1` file (zlib-compressed or not).
///
/// A file whose wave banks and categories do not fit the layout still gives its project name (when
/// that can be read) and the names found in it, with `structured` false.
///
/// # Errors
/// Fails when the data is not a `FEV1` file or its project name cannot be read.
pub fn parse(data: &[u8], limits: &Limits) -> Result<Fev1> {
    let d = unpack(data, limits)?;
    let mut out = Fev1::default();
    let from = if let Some(end) = read_structure(&d, &mut out) {
        out.structured = true;
        match read_groups(&d, end, &out.categories, out.version >= VERSION_BANK_ID) {
            Some((groups, after)) => {
                out.groups = groups;
                out.events_read = true;
                after
            }
            None => end,
        }
    } else {
        // Keep what was read before the failure; the project name is needed at least.
        let mut r = Reader { d: &d, p: 8 };
        out.version = r.u32().unwrap_or(0);
        r.skip(8)
            .and_then(|()| r.string())
            .map(|n| out.project = n)
            .ok_or_else(|| Error::format("fev1: the project name cannot be read"))?;
        out.wave_banks.clear();
        out.categories.clear();
        r.p
    };
    let mut seen = std::collections::HashSet::new();
    for name in scan_names(&d, from) {
        if !seen.insert(name.clone()) {
            continue;
        }
        if is_wave(&name) {
            out.waves.push(name);
        } else {
            out.names.push(name);
        }
    }
    out.sound_defs = find_sound_defs(&d, from);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::ZlibEncoder;
    use std::io::Write;

    fn s(text: &str) -> Vec<u8> {
        let mut v = ((text.len() + 1) as u32).to_le_bytes().to_vec();
        v.extend(text.as_bytes());
        v.push(0);
        v
    }

    fn category(name: &str, children: &[Vec<u8>]) -> Vec<u8> {
        let mut v = s(name);
        v.extend(1.0f32.to_le_bytes());
        v.extend(0.0f32.to_le_bytes());
        v.extend([0u8; 8]);
        v.extend((children.len() as u32).to_le_bytes());
        for c in children {
            v.extend(c);
        }
        v
    }

    /// A small file: project `Proj`, one bank `Bank`, categories master/{music,sfx}, then a tail
    /// with a group, an event, a wave file and a path.
    fn sample(version: u32) -> Vec<u8> {
        let mut body = b"FEV1".to_vec();
        body.extend(version.to_le_bytes());
        body.extend(32u32.to_le_bytes());
        body.extend(40u32.to_le_bytes());
        body.extend(s("Proj"));
        body.extend(1u32.to_le_bytes());
        body.extend(0x100u32.to_le_bytes());
        body.extend(32u32.to_le_bytes());
        if version >= VERSION_BANK_ID {
            body.extend([1, 2, 3, 4, 5, 6, 7, 8]);
        }
        body.extend(s("Bank"));
        body.extend(category(
            "master",
            &[category("music", &[]), category("sfx", &[])],
        ));
        body.extend(1u32.to_le_bytes());
        body.extend(s("Group"));
        body.extend([0u8; 12]);
        body.extend(s("Event_1"));
        body.extend([0xAB; 16]);
        body.extend(s("Event_1"));
        body.extend(s("Hit.wav"));
        body.extend(s("/sound"));
        let mut file = (body.len() as u32).to_le_bytes().to_vec();
        file.extend(body);
        file
    }

    fn zlib(d: &[u8]) -> Vec<u8> {
        let mut e = ZlibEncoder::new(Vec::new(), Compression::fast());
        e.write_all(d).expect("write");
        e.finish().expect("finish")
    }

    fn wave(weight: u32, file: &str, bank: &str, index: u32, length: u32) -> Vec<u8> {
        let mut v = 0u32.to_le_bytes().to_vec();
        v.extend(weight.to_le_bytes());
        v.extend(s(file));
        v.extend(s(bank));
        v.extend(index.to_le_bytes());
        v.extend(length.to_le_bytes());
        v
    }

    fn sound_def(name: &str, mode: u32, entries: &[Vec<u8>]) -> Vec<u8> {
        let mut v = s(name);
        v.extend(mode.to_le_bytes());
        v.extend((entries.len() as u32).to_le_bytes());
        for e in entries {
            v.extend(e);
        }
        v
    }

    /// A pause entry: type 2 and a weight.
    fn pause() -> Vec<u8> {
        let mut v = 2u32.to_le_bytes().to_vec();
        v.extend(100u32.to_le_bytes());
        v
    }

    /// `sample()` with a table of sound definitions and a short tail added after the names.
    fn with_table(defs: &[Vec<u8>], tail: usize) -> Vec<u8> {
        let mut d = sample(0x003D_0000);
        d.drain(..4);
        d.extend((defs.len() as u32).to_le_bytes());
        for x in defs {
            d.extend(x);
        }
        d.extend(vec![0u8; tail]);
        let mut file = (d.len() as u32).to_le_bytes().to_vec();
        file.extend(d);
        file
    }

    #[test]
    fn sound_definitions_are_read_with_their_playlists() {
        let defs = [
            sound_def(
                "/Proj/Group/Event_1",
                0,
                &[wave(100, "a/hit.wav", "Bank", 3, 1500)],
            ),
            sound_def(
                "/Rocks",
                1,
                &[
                    wave(100, "r1.wav", "Bank", 0, 10),
                    wave(100, "r2.wav", "Bank", 1, 20),
                    pause(),
                ],
            ),
        ];
        let f = parse(&with_table(&defs, 12), &Limits::default()).expect("parse");
        assert_eq!(f.sound_defs.len(), 2);
        assert_eq!(f.sound_defs[0].name, "/Proj/Group/Event_1");
        assert_eq!(
            f.sound_defs[0].entries,
            [PlaylistEntry::Wave(WaveEntry {
                weight: 100,
                file: "a/hit.wav".to_owned(),
                bank: "Bank".to_owned(),
                index: 3,
                length: 1500,
            })]
        );
        assert_eq!(f.sound_defs[1].mode, 1);
        assert_eq!(f.sound_defs[1].entries.len(), 3);
        assert_eq!(
            f.sound_defs[1].entries[2],
            PlaylistEntry::Silence { weight: 100 }
        );
        // The wave files are still listed as before.
        assert!(f.waves.contains(&"r2.wav".to_owned()));
    }

    #[test]
    fn a_damaged_or_foreign_table_gives_no_definitions_and_no_error() {
        let ok = [sound_def("/A", 0, &[wave(100, "a.wav", "Bank", 0, 1)])];
        // cut in the middle of the wave entry
        let mut cut = with_table(&ok, 0);
        cut.truncate(cut.len() - 6);
        assert!(
            parse(&cut, &Limits::default())
                .expect("parse")
                .sound_defs
                .is_empty()
        );
        // an entry of an unknown type
        let mut bad = sound_def("/A", 0, &[wave(100, "a.wav", "Bank", 0, 1)]);
        let at = bad.len() - (8 + 4 + 6 + 4 + 5 + 8);
        bad[at..at + 4].copy_from_slice(&7u32.to_le_bytes());
        assert!(
            parse(&with_table(&[bad], 0), &Limits::default())
                .expect("parse")
                .sound_defs
                .is_empty()
        );
        // the name does not start with a slash
        let nameless = [sound_def("A", 0, &[])];
        assert!(
            parse(&with_table(&nameless, 0), &Limits::default())
                .expect("parse")
                .sound_defs
                .is_empty()
        );
        // a table that is not at the end of the file is not taken
        assert!(
            parse(&with_table(&ok, 400), &Limits::default())
                .expect("parse")
                .sound_defs
                .is_empty()
        );
        // huge counts do not allocate or loop
        let mut huge = sound_def("/A", 0, &[]);
        let n = huge.len();
        huge[n - 4..].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(
            parse(&with_table(&[huge], 0), &Limits::default())
                .expect("parse")
                .sound_defs
                .is_empty()
        );
    }

    #[test]
    fn project_banks_categories_and_names_are_read() {
        let f = parse(&sample(0x003D_0000), &Limits::default()).expect("parse");
        assert_eq!((f.version, f.project.as_str()), (0x003D_0000, "Proj"));
        assert!(f.structured);
        assert_eq!(f.wave_banks.len(), 1);
        assert_eq!(f.wave_banks[0].name, "Bank");
        assert_eq!(f.wave_banks[0].max_streams, 32);
        assert_eq!(f.wave_banks[0].id, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(f.categories, ["master", "master/music", "master/sfx"]);
        // The group is read as a group (no events); the strings after it are the outline.
        assert!(f.events_read);
        assert_eq!(f.groups[0].name, "Group");
        assert_eq!(f.names, ["Event_1", "/sound"]);
        assert_eq!(f.waves, ["Hit.wav"]);
    }

    #[test]
    fn an_older_version_has_no_bank_id_and_a_zlib_wrapper_is_opened() {
        let f = parse(&zlib(&sample(0x0039_0000)), &Limits::default()).expect("parse");
        assert!(f.structured, "{f:?}");
        assert_eq!(f.wave_banks[0].id, [0; 8]);
        assert_eq!(f.wave_banks[0].name, "Bank");
        assert_eq!(f.categories.len(), 3);
        assert_eq!(
            unpack(&zlib(&sample(0x003D_0000)), &Limits::default()).expect("unpack"),
            sample(0x003D_0000)
        );
    }

    #[test]
    fn a_file_that_does_not_fit_gives_the_project_and_the_names() {
        let mut bad = sample(0x003D_0000);
        // Break the bank count (after: length, FEV1, version, 8 bytes, "Proj\0" with its length).
        let at = 4 + 4 + 4 + 8 + 9;
        bad[at..at + 4].copy_from_slice(&9000u32.to_le_bytes());
        let f = parse(&bad, &Limits::default()).expect("parse");
        assert!(!f.structured);
        assert_eq!(f.project, "Proj");
        assert!(f.wave_banks.is_empty() && f.categories.is_empty());
        assert!(f.names.iter().any(|n| n == "Group"));
    }

    /// An event: the fixed part, 13 filler bytes (layers and parameters, not decoded), then the
    /// last item: a word 1 and the category name.
    fn event(name: &str, category: &str, layers: u32, max_dist: f32, mode: u32) -> Vec<u8> {
        let mut v = 16u32.to_le_bytes().to_vec();
        v.extend(s(name));
        v.extend([7u8; 16]);
        v.extend(0.5f32.to_le_bytes());
        v.extend(0.25f32.to_le_bytes());
        v.extend([0u8; 8]);
        v.extend(100u32.to_le_bytes());
        v.extend(3u32.to_le_bytes());
        v.extend(10_000u32.to_le_bytes());
        v.extend(mode.to_le_bytes());
        v.extend(1.0f32.to_le_bytes());
        v.extend(max_dist.to_le_bytes());
        v.extend([0u8; 92]);
        v.extend(layers.to_le_bytes());
        v.extend([9u8; 13]);
        v.extend(1u32.to_le_bytes());
        v.extend(s(category));
        v
    }

    fn group(name: &str, props: &[(&str, &str)], subs: &[Vec<u8>], events: &[Vec<u8>]) -> Vec<u8> {
        let mut v = s(name);
        v.extend((props.len() as u32).to_le_bytes());
        for (n, val) in props {
            v.extend(s(n));
            v.extend(2u32.to_le_bytes());
            v.extend(s(val));
        }
        v.extend((subs.len() as u32).to_le_bytes());
        v.extend((events.len() as u32).to_le_bytes());
        for g in subs.iter().chain(events) {
            v.extend(g);
        }
        v
    }

    /// Header, one bank, categories master/{music,sfx}, then `groups` and a tail.
    fn file_with_groups(groups: &[Vec<u8>]) -> Vec<u8> {
        let mut body = b"FEV1".to_vec();
        body.extend(0x003D_0000u32.to_le_bytes());
        body.extend([0u8; 8]);
        body.extend(s("Proj"));
        body.extend(1u32.to_le_bytes());
        body.extend(0x100u32.to_le_bytes());
        body.extend(32u32.to_le_bytes());
        body.extend([1u8; 8]);
        body.extend(s("Bank"));
        body.extend(category(
            "master",
            &[category("music", &[]), category("sfx", &[])],
        ));
        body.extend((groups.len() as u32).to_le_bytes());
        for g in groups {
            body.extend(g);
        }
        body.extend(s("Snd_1"));
        body.extend(s("a/b.wav"));
        let mut f = (body.len() as u32).to_le_bytes().to_vec();
        f.extend(body);
        f
    }

    #[test]
    fn the_event_tree_is_read_with_the_fixed_part_of_every_event() {
        let sub = group(
            "Sub",
            &[],
            &[],
            &[
                event("hit", "sfx", 2, 40.0, 0x0028_0010),
                event("miss", "music", 0, 10_000.0, 0x0018_0008),
            ],
        );
        let top = group(
            "Top",
            &[("ALTNAME", "Alt")],
            &[sub],
            &[event("top_ev", "sfx", 1, 5.0, 8)],
        );
        let f = parse(&file_with_groups(&[top]), &Limits::default()).expect("parse");
        assert!(f.events_read);
        assert_eq!(f.groups.len(), 1);
        assert_eq!(f.groups[0].properties[0].name, "ALTNAME");
        assert_eq!(f.groups[0].properties[0].value, "Alt");
        let all = f.groups[0].events_with_paths();
        let paths: Vec<&str> = all.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(paths, ["Top/top_ev", "Top/Sub/hit", "Top/Sub/miss"]);
        let hit = all.iter().find(|(p, _)| p.ends_with("hit")).expect("hit").1;
        assert_eq!(hit.category, "sfx");
        let d = hit.details.as_ref().expect("details");
        assert_eq!((d.priority, d.max_playbacks, d.layers), (100, 3, 2));
        assert_eq!((d.volume, d.pitch), (0.5, 0.25));
        assert_eq!(
            (d.min_distance, d.max_distance, d.mode),
            (1.0, 40.0, 0x0028_0010)
        );
        assert_eq!(d.id, [7; 16]);
        // What follows the tree is the outline: the group and event names are not repeated there.
        assert_eq!(f.names, ["Snd_1"]);
        assert_eq!(f.waves, ["a/b.wav"]);
    }

    #[test]
    fn an_older_version_gives_names_and_categories_but_no_numbers() {
        // Version 0x39: the fixed part is not read; the event is found by name and category.
        let mut d = file_with_groups(&[group("G", &[], &[], &[event("ev", "sfx", 1, 1.0, 8)])]);
        // The version word sits after the length and `FEV1`.
        d[8..12].copy_from_slice(&0x0039_0000u32.to_le_bytes());
        // Version 0x39 has no bank id: remove those 8 bytes after the bank header words.
        let at = 4 + 4 + 4 + 8 + 9 + 4 + 4 + 4;
        d.drain(at..at + 8);
        let total = (d.len() - 4) as u32;
        d[0..4].copy_from_slice(&total.to_le_bytes());
        let f = parse(&d, &Limits::default()).expect("parse");
        assert!(f.events_read, "{f:?}");
        let ev = &f.groups[0].events[0];
        assert_eq!((ev.name.as_str(), ev.category.as_str()), ("ev", "sfx"));
        assert!(ev.details.is_none());
    }

    #[test]
    fn an_event_with_an_unknown_category_falls_back_to_the_outline() {
        let g = group("G", &[], &[], &[event("ev", "nowhere", 0, 1.0, 8)]);
        let f = parse(&file_with_groups(&[g]), &Limits::default()).expect("parse");
        assert!(f.structured && !f.events_read && f.groups.is_empty());
        assert!(f.names.iter().any(|n| n == "G") && f.names.iter().any(|n| n == "ev"));
    }

    #[test]
    fn truncated_event_files_never_panic() {
        let g = group("G", &[("P", "v")], &[], &[event("ev", "sfx", 1, 1.0, 8)]);
        let d = file_with_groups(&[g]);
        for cut in 0..d.len() {
            let _ = parse(&d[..cut], &Limits::default());
        }
    }

    #[test]
    fn other_data_is_not_fev1_and_truncation_never_panics() {
        assert!(parse(b"RIFF....FEV ", &Limits::default()).is_err());
        assert!(!is_fev1(b"hello world", &Limits::default()));
        assert!(is_fev1(&sample(0x003D_0000), &Limits::default()));
        let d = sample(0x003D_0000);
        for cut in 0..d.len() {
            let _ = parse(&d[..cut], &Limits::default());
            let _ = parse(&zlib(&d[..cut]), &Limits::default());
        }
    }
}
