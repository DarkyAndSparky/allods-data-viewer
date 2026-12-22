//! Property-based round-trip tests per format (roadmap R-4).
//!
//! Each writer the project has is checked against the reversibility levels of
//! `docs/ROADMAP.md` section 1: **L0** a container written from unchanged data
//! comes out byte for byte (`.pak`, DDS blocks), **L1** decode then encode gives
//! equal data (WAV for PCM, PNG, glTF buffers). Formats we only decode (Vorbis,
//! CELT, IMA, DXT to PNG, `.bev`, databases, `.loc` until R-6) keep the original
//! stream and have no encoder, so no round trip exists for them; the reasons are
//! in the levels table of `docs/STATUS.md` section 5. `proptest` generates the
//! arbitrary inputs; the parsers here re-read what our own writers produced.

use crate::fsb::Pcm;
use crate::geometry::Geometry;
use crate::limits::Limits;
use crate::pack;
use crate::pak::{Layer, PakArchive};
use crate::texture::{self, Dxt, level_dims};
use crate::zipdir;
use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};
use proptest::prelude::*;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};

// --- .pak: L0 ------------------------------------------------------------

/// One generated zip entry with every directory field set.
#[derive(Debug, Clone)]
struct GenEntry {
    name: Vec<u8>,
    data: Vec<u8>,
    method: u16,
    flags: u16,
    version_made_by: u16,
    version_needed: u16,
    time: u16,
    date: u16,
    internal_attributes: u16,
    external_attributes: u32,
    extra: Vec<u8>,
    comment: Vec<u8>,
    local_extra: Vec<u8>,
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = Crc::new();
    crc.update(data);
    crc.sum()
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut z = DeflateEncoder::new(Vec::new(), Compression::default());
    z.write_all(data).expect("deflate write");
    z.finish().expect("deflate finish")
}

fn gen_data(max: usize) -> impl Strategy<Value = Vec<u8>> {
    proptest::collection::vec(any::<u8>(), 0..=max)
}

/// Names that pass `VPath::parse` and are never directories: one to three
/// non-empty segments of safe letters joined by `/`.
fn gen_name() -> impl Strategy<Value = Vec<u8>> {
    let letter = (0usize..5).prop_map(|i| b"abc0_"[i]);
    proptest::collection::vec(proptest::collection::vec(letter, 1..=6), 1..=3).prop_map(|parts| {
        let mut name = Vec::new();
        for (k, part) in parts.iter().enumerate() {
            if k > 0 {
                name.push(b'/');
            }
            name.extend(part);
        }
        name
    })
}

/// Well-formed extra field blocks (header id, size, content): the `zip` crate
/// that `PakArchive::open` builds on rejects anything else.
fn gen_extra() -> impl Strategy<Value = Vec<u8>> {
    proptest::collection::vec((any::<u16>(), gen_data(8)), 0..=3).prop_map(|blocks| {
        let mut out = Vec::new();
        for (id, content) in blocks {
            // The zip reader validates several well-known ids and rejects short bodies;
            // the game never writes them, so the generator keeps to the unregulated
            // range. 0x0001: zip64; 0x5455: extended timestamp; 0x6375: Info-ZIP
            // Unicode Comment; ids above 0x6F00 cover 0x7075 (Unicode Path), AES,
            // alignment and NTFS blocks.
            if id <= 1 || id == 0x5455 || id == 0x6375 || id > 0x6F00 {
                continue;
            }
            out.extend(id.to_le_bytes());
            out.extend((content.len() as u16).to_le_bytes());
            out.extend(&content);
        }
        out
    })
}

fn gen_entry() -> impl Strategy<Value = GenEntry> {
    (
        (gen_name(), gen_data(600)),
        (0usize..2, 0usize..4),
        (any::<u16>(), any::<u16>(), any::<u16>(), any::<u32>()),
        (gen_extra(), gen_data(16), gen_extra()),
    )
        .prop_map(
            |(
                (name, data),
                (method, flag),
                (made, needed, time, external),
                (extra, comment, local),
            )| {
                GenEntry {
                    name,
                    data,
                    method: if method == 0 { 0 } else { 8 },
                    flags: [0x0000, 0x0008, 0x0800, 0x0808][flag],
                    version_made_by: made,
                    version_needed: needed,
                    time,
                    date: u16::try_from(external & 0xFFFF).unwrap_or(0),
                    internal_attributes: u16::try_from(external >> 16).unwrap_or(0),
                    external_attributes: external,
                    extra,
                    comment,
                    local_extra: local,
                }
            },
        )
}

/// Builds a zip whose local records, central directory and end record all carry
/// the generated fields (offsets consistent, the directory follows the last entry).
/// Returns the bytes and the offset of the central directory.
fn build_zip(entries: &[GenEntry], archive_comment: &[u8]) -> (Vec<u8>, usize) {
    let packed: Vec<Vec<u8>> = entries
        .iter()
        .map(|e| {
            if e.method == 8 {
                deflate(&e.data)
            } else {
                e.data.clone()
            }
        })
        .collect();
    let mut out = Vec::new();
    let mut offsets = Vec::new();
    for (k, e) in entries.iter().enumerate() {
        offsets.push(out.len() as u32);
        out.extend_from_slice(b"PK\x03\x04");
        for v in [e.version_needed, e.flags, e.method, e.time, e.date] {
            out.extend(v.to_le_bytes());
        }
        for v in [crc32(&e.data), packed[k].len() as u32, e.data.len() as u32] {
            out.extend(v.to_le_bytes());
        }
        out.extend((e.name.len() as u16).to_le_bytes());
        out.extend((e.local_extra.len() as u16).to_le_bytes());
        out.extend(&e.name);
        out.extend(&e.local_extra);
        out.extend(&packed[k]);
    }
    let directory_at = out.len() as u32;
    for (k, e) in entries.iter().enumerate() {
        out.extend_from_slice(b"PK\x01\x02");
        for v in [
            e.version_made_by,
            e.version_needed,
            e.flags,
            e.method,
            e.time,
            e.date,
        ] {
            out.extend(v.to_le_bytes());
        }
        for v in [crc32(&e.data), packed[k].len() as u32, e.data.len() as u32] {
            out.extend(v.to_le_bytes());
        }
        out.extend((e.name.len() as u16).to_le_bytes());
        out.extend((e.extra.len() as u16).to_le_bytes());
        out.extend((e.comment.len() as u16).to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(e.internal_attributes.to_le_bytes());
        out.extend(e.external_attributes.to_le_bytes());
        out.extend(offsets[k].to_le_bytes());
        out.extend(&e.name);
        out.extend(&e.extra);
        out.extend(&e.comment);
    }
    let directory_len = out.len() as u32 - directory_at;
    out.extend_from_slice(b"PK\x05\x06");
    for v in [0u16, 0u16, entries.len() as u16, entries.len() as u16] {
        out.extend(v.to_le_bytes());
    }
    out.extend(directory_len.to_le_bytes());
    out.extend(directory_at.to_le_bytes());
    out.extend((archive_comment.len() as u16).to_le_bytes());
    out.extend(archive_comment);
    (out, directory_at as usize)
}

fn repack(source: &[u8], replaced: &HashMap<usize, Vec<u8>>) -> Vec<u8> {
    let mut out = Vec::new();
    pack::pack(&mut Cursor::new(source), replaced, &mut out).expect("pack");
    out
}

proptest! {
    // L0: packing an archive with no replacements must not move a byte.
    #[test]
    fn pack_unchanged_archive_is_byte_identical(
        entries in proptest::collection::vec(gen_entry(), 1..=5),
        comment in proptest::collection::vec(any::<u8>(), 0..=16),
    ) {
        let (zip, _) = build_zip(&entries, &comment);
        prop_assert_eq!(repack(&zip, &HashMap::new()), zip);
    }

    // Replaced entries read back with the new content; every other directory
    // field of every entry survives, and unchanged local records are copied
    // byte for byte (the base of `adv verify-roundtrip`).
    #[test]
    fn pack_replaces_entries_and_keeps_every_other_field(
        entries in proptest::collection::vec(gen_entry(), 1..=5),
        comment in proptest::collection::vec(any::<u8>(), 0..=16),
        chosen in proptest::collection::vec(any::<bool>(), 0..=5),
        fresh in proptest::collection::vec(gen_data(800), 0..=5),
    ) {
        let (zip, directory_at) = build_zip(&entries, &comment);
        let mut chosen = chosen;
        chosen.resize(entries.len(), false);
        let mut fresh = fresh;
        fresh.resize(entries.len(), Vec::new());
        let mut replaced: HashMap<usize, Vec<u8>> = HashMap::new();
        for (k, take) in chosen.iter().enumerate() {
            if *take {
                let mut d = fresh[k].clone();
                // never let a replacement look like a zlib stream to the pak layer
                if !d.is_empty() {
                    d[0] = b'A' + (d[0] % 26);
                }
                replaced.insert(k, d);
            }
        }
        let out = repack(&zip, &replaced);
        let src = zipdir::read(&mut Cursor::new(&zip), &Limits::default()).expect("read source");
        let dir = zipdir::read(&mut Cursor::new(&out), &Limits::default()).expect("read result");
        prop_assert_eq!(dir.comment, src.comment);
        prop_assert_eq!(dir.records.len(), src.records.len());
        // local spans of the source (central order equals local order here)
        let mut starts: Vec<usize> = src.records.iter().map(|r| r.local_offset as usize).collect();
        starts.push(directory_at);
        for (k, (s, r)) in src.records.iter().zip(&dir.records).enumerate() {
            if let Some(data) = replaced.get(&k) {
                prop_assert_eq!(&r.name, &s.name);
                prop_assert_eq!(&r.extra, &s.extra);
                prop_assert_eq!(&r.comment, &s.comment);
                prop_assert_eq!(&r.local_extra, &s.local_extra);
                prop_assert_eq!(r.version_made_by, s.version_made_by);
                prop_assert_eq!(r.version_needed, s.version_needed);
                prop_assert_eq!(r.method, s.method);
                prop_assert_eq!(r.time, s.time);
                prop_assert_eq!(r.date, s.date);
                prop_assert_eq!(r.internal_attributes, s.internal_attributes);
                prop_assert_eq!(r.external_attributes, s.external_attributes);
                prop_assert_eq!(r.flags & !0x0008, s.flags & !0x0008);
                prop_assert_eq!(r.flags & 0x0008, 0, "pack drops the data-descriptor flag");
                prop_assert_eq!(r.size, data.len() as u32);
                prop_assert_eq!(r.crc32, crc32(data));
                // the stored bytes decode to the replacement
                let head = r.local_offset as usize;
                let at = head + 30 + le16(&out, head + 26) as usize + le16(&out, head + 28) as usize;
                let stored = &out[at..at + r.compressed_size as usize];
                if r.method == 0 {
                    prop_assert_eq!(stored, data.as_slice());
                } else {
                    let mut back = Vec::new();
                    flate2::read::DeflateDecoder::new(stored)
                        .read_to_end(&mut back)
                        .expect("inflate");
                    prop_assert_eq!(&back, data);
                }
            } else {
                let mut s = s.clone();
                s.local_offset = r.local_offset;
                prop_assert_eq!(&s, r, "every directory field of an unchanged entry survives");
                let len = starts[k + 1] - starts[k];
                let at = r.local_offset as usize;
                prop_assert_eq!(&out[at..at + len], &zip[starts[k]..starts[k + 1]]);
            }
        }
        // the whole archive opens and the replacements come back through the pak layer;
        // `PakArchive::open` skips duplicates, so the check needs unique names
        let mut names: Vec<&[u8]> = entries.iter().map(|e| e.name.as_slice()).collect();
        names.sort_unstable();
        names.dedup();
        if names.len() == entries.len() {
            let mut pak =
                PakArchive::open(Cursor::new(out.clone()), Limits::default()).expect("open");
            for k in replaced.keys() {
                let entry = pak.entries()[*k].clone();
                let (data, _) = pak.read(&entry, Layer::Raw).expect("read entry");
                prop_assert_eq!(&data, &replaced[k]);
            }
        }
    }
}

// --- WAV for PCM16: L1 ---------------------------------------------------

/// The fields and samples a WAV reader would see in `Pcm::to_wav` output.
struct Wav {
    format_tag: u16,
    channels: u32,
    rate: u32,
    byte_rate: u32,
    block_align: u16,
    bits: u16,
    extensible: Option<(u32, [u8; 16])>,
    samples: Vec<i16>,
}

fn parse_wav(w: &[u8]) -> Option<Wav> {
    if w.len() < 12
        || w[0..4] != *b"RIFF"
        || w[8..12] != *b"WAVE"
        || le32(w, 4) as usize != w.len() - 8
    {
        return None;
    }
    let mut wav = Wav {
        format_tag: 0,
        channels: 0,
        rate: 0,
        byte_rate: 0,
        block_align: 0,
        bits: 0,
        extensible: None,
        samples: Vec::new(),
    };
    let (mut fmt_seen, mut data_seen) = (false, false);
    let mut at = 12usize;
    while at + 8 <= w.len() {
        let (id, size) = (&w[at..at + 4], le32(w, at + 4) as usize);
        let body = at + 8;
        if body + size > w.len() {
            return None;
        }
        match id {
            b"fmt " => {
                if size < 16 {
                    return None;
                }
                wav.format_tag = le16(w, body);
                wav.channels = u32::from(le16(w, body + 2));
                wav.rate = le32(w, body + 4);
                wav.byte_rate = le32(w, body + 8);
                wav.block_align = le16(w, body + 12);
                wav.bits = le16(w, body + 14);
                if wav.format_tag == 0xFFFE {
                    if size < 40 || le16(w, body + 16) != 22 || le16(w, body + 18) != 16 {
                        return None;
                    }
                    let mut guid = [0u8; 16];
                    guid.copy_from_slice(&w[body + 24..body + 40]);
                    wav.extensible = Some((le32(w, body + 20), guid));
                }
                fmt_seen = true;
            }
            b"data" => {
                for pair in w[body..body + size].as_chunks::<2>().0 {
                    wav.samples.push(i16::from_le_bytes([pair[0], pair[1]]));
                }
                data_seen = true;
            }
            _ => {}
        }
        at = body + size + (size & 1);
    }
    (fmt_seen && data_seen).then_some(wav)
}

proptest! {
    // L1: PCM16 becomes a WAV whose fields and samples read back unchanged.
    #[test]
    fn wav_carries_pcm_across_the_container(
        rate in 1000u32..=384_000,
        channels in 1u32..=10,
        samples in proptest::collection::vec(any::<i16>(), 1..=400),
    ) {
        let w = Pcm { rate, channels, samples: samples.clone() }.to_wav();
        let wav = parse_wav(&w).expect("parse wav");
        prop_assert_eq!(wav.format_tag, if channels > 2 { 0xFFFE } else { 1 });
        prop_assert_eq!(wav.channels, channels);
        prop_assert_eq!(wav.rate, rate);
        prop_assert_eq!(wav.block_align, (channels * 2) as u16);
        prop_assert_eq!(wav.byte_rate, rate * channels * 2);
        prop_assert_eq!(wav.bits, 16);
        prop_assert_eq!(wav.samples, samples);
        match wav.extensible {
            None => prop_assert!(channels <= 2, "more than two channels need WAVE_FORMAT_EXTENSIBLE"),
            Some((mask, guid)) => {
                prop_assert_eq!(mask, match channels { 6 => 0x3F, 8 => 0x63F, 10 => 0x3FF, _ => 0 });
                prop_assert_eq!(
                    guid,
                    [1u8, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71]
                );
            }
        }
    }
}

// --- PNG: L1 -------------------------------------------------------------

/// Reads back the RGBA pixels of a `write_png` file (signature, chunk CRCs,
/// IHDR fields, one IDAT of filter-0 rows, IEND).
fn parse_png(p: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if !p.starts_with(&b"\x89PNG\r\n\x1a\n"[..]) {
        return None;
    }
    let mut at = 8usize;
    let (mut width, mut height) = (0u32, 0u32);
    let (mut idat, mut seen_iend) = (None, false);
    while at + 8 <= p.len() {
        let size = u32::from_be_bytes([p[at], p[at + 1], p[at + 2], p[at + 3]]) as usize;
        let (kind, body) = (&p[at + 4..at + 8], at + 8);
        if body + size + 4 > p.len() {
            return None;
        }
        // the CRC covers the kind and the body
        let mut crc = !0u32;
        for b in &p[at + 4..body + size] {
            crc ^= u32::from(*b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        if !crc
            != u32::from_be_bytes([
                p[body + size],
                p[body + size + 1],
                p[body + size + 2],
                p[body + size + 3],
            ])
        {
            return None;
        }
        let bytes = &p[body..body + size];
        match kind {
            b"IHDR" => {
                if size != 13 || bytes[8..13] != [8, 6, 0, 0, 0] {
                    return None;
                }
                width = u32::from_be_bytes(bytes[0..4].try_into().ok()?);
                height = u32::from_be_bytes(bytes[4..8].try_into().ok()?);
            }
            b"IDAT" => idat = Some(bytes.to_vec()),
            b"IEND" => seen_iend = size == 0,
            _ => return None, // the writer emits exactly three chunks
        }
        at = body + size + 4;
    }
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(idat?.as_slice())
        .read_to_end(&mut raw)
        .ok()?;
    if !seen_iend {
        return None;
    }
    let row = width as usize * 4;
    let mut rgba = Vec::with_capacity(raw.len());
    for line in raw.chunks_exact(row + 1) {
        if line[0] != 0 {
            return None; // every row carries the "no filter" marker
        }
        rgba.extend_from_slice(&line[1..]);
    }
    (rgba.len() == row * height as usize).then_some((width, height, rgba))
}

proptest! {
    // L1: RGBA pixels survive the PNG container byte for byte.
    #[test]
    fn png_round_trip_of_arbitrary_pixels(
        width in 1u32..=32,
        height in 1u32..=32,
        pixels in proptest::collection::vec(any::<u8>(), 32 * 32 * 4),
    ) {
        let rgba = &pixels[..width as usize * height as usize * 4];
        let png = texture::write_png(width, height, rgba).expect("write png");
        let (w, h, back) = parse_png(&png).expect("parse png");
        prop_assert_eq!((w, h), (width, height));
        prop_assert_eq!(back.as_slice(), rgba);
    }
}

// --- DDS: blocks copied verbatim (L0 container over an L2 payload) --------

struct Dds {
    width: u32,
    height: u32,
    mip_count: u32,
    linear_size: u32,
    fourcc: [u8; 4],
    data: Vec<u8>,
}

fn parse_dds(d: &[u8]) -> Option<Dds> {
    if d.len() < 128 || d[0..4] != *b"DDS " {
        return None;
    }
    if le32(d, 4) != 124 || le32(d, 8) != (0x1 | 0x2 | 0x4 | 0x1000 | 0x2_0000 | 0x8_0000) {
        return None;
    }
    let dds = Dds {
        height: le32(d, 12),
        width: le32(d, 16),
        linear_size: le32(d, 20),
        mip_count: le32(d, 28),
        fourcc: [d[84], d[85], d[86], d[87]],
        data: d[128..].to_vec(),
    };
    (le32(d, 76) == 32 && le32(d, 80) == 4 && le32(d, 108) == (0x1000 | 0x40_0000 | 0x8))
        .then_some(dds)
}

proptest! {
    // The DXT payload is not re-encoded: every level comes out byte for byte.
    #[test]
    fn dds_carries_the_blocks_verbatim(
        format_index in 0usize..3,
        width in 1u32..=64,
        height in 1u32..=64,
        level_count in 1usize..=4,
        bytes in proptest::collection::vec(any::<u8>(), 16 * 1024),
    ) {
        let format = [Dxt::Dxt1, Dxt::Dxt3, Dxt::Dxt5][format_index];
        let mut levels: Vec<Vec<u8>> = Vec::new();
        let mut used = 0usize;
        for k in 0..level_count {
            let (w, h) = level_dims(width, height, k as i32);
            let len = format.level_size(w, h) as usize;
            levels.push(bytes[used..used + len].to_vec());
            used += len;
        }
        let refs: Vec<&[u8]> = levels.iter().map(Vec::as_slice).collect();
        let dds = texture::write_dds(width, height, format, &refs).expect("write dds");
        let parsed = parse_dds(&dds).expect("parse dds");
        prop_assert_eq!(parsed.width, width);
        prop_assert_eq!(parsed.height, height);
        prop_assert_eq!(parsed.mip_count, level_count as u32);
        prop_assert_eq!(parsed.linear_size, levels[0].len() as u32);
        prop_assert_eq!(parsed.fourcc, format.fourcc());
        prop_assert_eq!(parsed.data, levels.concat());
    }
}

// --- GLB: L1 for the glTF buffers ----------------------------------------

fn finite_f32() -> impl Strategy<Value = f32> {
    proptest::num::f32::ANY.prop_filter("finite", |v: &f32| v.is_finite())
}

fn le16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// Splits a `to_glb` file into its JSON document and binary chunk.
fn parse_glb(g: &[u8]) -> Option<(Value, &[u8])> {
    if g.len() < 20 || g[0..4] != *b"glTF" || le32(g, 4) != 2 {
        return None;
    }
    if le32(g, 8) as usize != g.len() {
        return None; // the header total must cover exactly the file
    }
    let json_len = le32(g, 12) as usize;
    if !json_len.is_multiple_of(4) || g[16..20] != *b"JSON" {
        return None;
    }
    let bin_at = 20 + json_len;
    if bin_at + 8 > g.len() || g[bin_at + 4..bin_at + 8] != *b"BIN\x00" {
        return None;
    }
    let bin_len = le32(g, bin_at) as usize;
    if !bin_len.is_multiple_of(4) || bin_at + 8 + bin_len != g.len() {
        return None;
    }
    let json = serde_json::from_slice(&g[20..bin_at]).ok()?;
    Some((json, &g[bin_at + 8..]))
}

fn num(v: &Value) -> f32 {
    v.as_f64().expect("json number") as f32
}

fn idx(v: &Value, key: &str) -> usize {
    v.get(key).expect(key).as_u64().expect("json integer") as usize
}

proptest! {
    // L1: positions, UVs and indices come out of the GLB binary chunk byte for
    // byte; counts, offsets and the min/max box match what went in.
    #[test]
    fn glb_carries_mesh_buffers_unchanged(
        count in 1usize..=40,
        coords in proptest::collection::vec(finite_f32(), 200),
        raw_indices in proptest::collection::vec(any::<u16>(), 3..=96),
    ) {
        let flat = &coords[..count * 5]; // three position and two UV floats per vertex
        let mut vertex_data = Vec::with_capacity(count * 24);
        for v in flat.as_chunks::<5>().0 {
            for c in v {
                vertex_data.extend(c.to_le_bytes());
            }
            vertex_data.resize(vertex_data.len() + 4, 0);
        }
        let take = raw_indices.len() - raw_indices.len() % 3;
        let indices: Vec<u16> =
            raw_indices[..take].iter().map(|i| i % count as u16).collect();
        let geometry = Geometry {
            vertex_data,
            stride: 24,
            indices: indices.clone(),
            tail_block: 0,
            tail: Vec::new(),
        };
        let glb = geometry.to_glb().expect("to_glb");
        let (json, bin) = parse_glb(&glb).expect("parse glb");

        let accessors = json.get("accessors").expect("accessors").as_array().expect("array");
        prop_assert_eq!(accessors.len(), 3, "a plain mesh has exactly three accessors");
        let pos = &accessors[0];
        prop_assert_eq!(idx(pos, "bufferView"), 0);
        prop_assert_eq!(idx(pos, "componentType"), 5126);
        prop_assert_eq!(idx(pos, "count"), count);
        prop_assert_eq!(pos.get("type").and_then(Value::as_str), Some("VEC3"));
        let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for v in flat.as_chunks::<5>().0 {
            for k in 0..3 {
                min[k] = min[k].min(v[k]);
                max[k] = max[k].max(v[k]);
            }
        }
        for k in 0..3 {
            prop_assert_eq!(num(&pos["min"][k]), min[k]);
            prop_assert_eq!(num(&pos["max"][k]), max[k]);
        }
        prop_assert_eq!(idx(&accessors[1], "bufferView"), 1);
        prop_assert_eq!(idx(&accessors[1], "count"), count);
        prop_assert_eq!(accessors[1].get("type").and_then(Value::as_str), Some("VEC2"));
        prop_assert_eq!(idx(&accessors[2], "bufferView"), 2);
        prop_assert_eq!(idx(&accessors[2], "componentType"), 5123);
        prop_assert_eq!(idx(&accessors[2], "count"), indices.len());

        let views = json.get("bufferViews").expect("views").as_array().expect("array");
        prop_assert_eq!(views.len(), 3, "a plain mesh has exactly three buffer views");
        prop_assert_eq!(idx(&views[0], "byteOffset"), 0);
        prop_assert_eq!(idx(&views[0], "byteLength"), count * 12);
        prop_assert_eq!(idx(&views[1], "byteOffset"), count * 12);
        prop_assert_eq!(idx(&views[1], "byteLength"), count * 8);
        prop_assert_eq!(idx(&views[2], "byteOffset"), count * 20);
        prop_assert_eq!(idx(&views[2], "byteLength"), indices.len() * 2);
        prop_assert_eq!(idx(&views[2], "target"), 34963);
        prop_assert_eq!(idx(&json["buffers"][0], "byteLength"), bin.len());

        let mut want_pos = Vec::new();
        let mut want_uv = Vec::new();
        for v in flat.as_chunks::<5>().0 {
            want_pos.extend(v[0..3].iter().flat_map(|c| c.to_le_bytes()));
            want_uv.extend(v[3..5].iter().flat_map(|c| c.to_le_bytes()));
        }
        let mut want_idx = Vec::new();
        for i in &indices {
            want_idx.extend(i.to_le_bytes());
        }
        prop_assert_eq!(&bin[..count * 12], want_pos.as_slice());
        prop_assert_eq!(&bin[count * 12..count * 20], want_uv.as_slice());
        let index_at = count * 20;
        prop_assert_eq!(&bin[index_at..index_at + indices.len() * 2], want_idx.as_slice());
        prop_assert!(
            bin[index_at + indices.len() * 2..].iter().all(|b| *b == 0),
            "the alignment padding stays zero"
        );

        let primitive = &json["meshes"][0]["primitives"][0];
        prop_assert_eq!(idx(primitive, "indices"), 2);
        prop_assert_eq!(idx(&primitive["attributes"], "POSITION"), 0);
        prop_assert_eq!(idx(&primitive["attributes"], "TEXCOORD_0"), 1);
        prop_assert!(json.get("skins").is_none(), "a mesh without a skeleton has no skin");
        prop_assert!(json.get("materials").is_none(), "an untextured mesh has no materials");
    }
}
