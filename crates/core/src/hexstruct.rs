//! Named byte ranges of well-known container formats, read from the header of a sample.
//!
//! The ranges are what a structure view needs (PE sections, ICO images, PNG/RIFF chunks ...); they
//! never read outside the sample, but a range may point past its end when the resource is bigger.
//! Only plain header arithmetic is done here: nothing is decoded or executed.

/// A named range of the resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructMarker {
    /// Offset of the first byte.
    pub offset: u64,
    /// Length in bytes.
    pub len: u64,
    /// What the range is.
    pub label: String,
}

const MAX_MARKERS: usize = 96;

fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

fn put(out: &mut Vec<StructMarker>, offset: u64, len: u64, label: impl Into<String>) {
    if out.len() < MAX_MARKERS {
        out.push(StructMarker {
            offset,
            len,
            label: label.into(),
        });
    }
}

/// The named ranges of the format `sample` starts with; empty for an unknown format.
#[must_use]
pub fn markers(sample: &[u8]) -> Vec<StructMarker> {
    let mut out = Vec::new();
    if sample.starts_with(b"MZ") {
        pe(sample, &mut out);
    } else if sample.starts_with(b"\x89PNG\r\n\x1a\n") {
        png(sample, &mut out);
    } else if sample.starts_with(b"RIFF") && sample.len() >= 12 {
        riff(sample, &mut out);
    } else if sample.starts_with(b"DDS ") {
        put(&mut out, 0, 128, "DDS header (magic + DDS_HEADER)");
        put(&mut out, 128, 0, "Texture data starts here");
    } else if sample.starts_with(b"BM") {
        bmp(sample, &mut out);
    } else if sample.len() >= 6
        && sample[..2] == [0, 0]
        && matches!(sample[2], 1 | 2)
        && sample[3] == 0
    {
        ico(sample, &mut out);
    } else if sample.first() == Some(&0x78)
        && matches!(sample.get(1), Some(0x01 | 0x5E | 0x9C | 0xDA))
    {
        put(&mut out, 0, 2, "zlib header");
        put(
            &mut out,
            2,
            0,
            "Deflate data (compressed resource) starts here",
        );
    }
    out
}

/// Named ranges of an inflated Allods resource: a geometry (vertex, index and skeleton blocks) or
/// a texture container (`id`, `size`, data chunks). Offsets are inside the inflated data. Empty
/// when the data fits neither layout exactly.
#[must_use]
pub fn allods_markers(d: &[u8]) -> Vec<StructMarker> {
    let mut out = Vec::new();
    if geometry_blocks(d, &mut out) || texture_chunks(d, &mut out) {
        return out;
    }
    Vec::new()
}

fn geometry_blocks(d: &[u8], out: &mut Vec<StructMarker>) -> bool {
    let Some(vb) = u32_at(d, 4).map(|v| v as usize) else {
        return false;
    };
    let v_end = 8usize.saturating_add(vb);
    let Some(ib) = u32_at(d, v_end + 4).map(|v| v as usize) else {
        return false;
    };
    let i_end = v_end.saturating_add(8).saturating_add(ib);
    if vb == 0 || ib == 0 || ib % 6 != 0 || i_end > d.len() {
        return false;
    }
    put(out, 0, 8, "Geometry: vertex block header");
    put(out, 8, vb as u64, format!("Vertex data ({vb} bytes)"));
    put(out, v_end as u64, 8, "Index block header");
    put(
        out,
        (v_end + 8) as u64,
        ib as u64,
        format!("Index data ({} triangles)", ib / 6),
    );
    if let Some(tail) = u32_at(d, i_end + 4) {
        put(out, i_end as u64, 8, "Skeleton block header");
        put(
            out,
            (i_end + 8) as u64,
            u64::from(tail),
            format!("Skeleton data ({tail} bytes)"),
        );
    }
    true
}

fn texture_chunks(d: &[u8], out: &mut Vec<StructMarker>) -> bool {
    let (mut pos, mut found) = (0usize, Vec::new());
    while pos < d.len() {
        let (Some(id), Some(size)) = (u32_at(d, pos), u32_at(d, pos + 4)) else {
            return false;
        };
        let (id, size) = (id as i32, size as i32);
        if id < 0 || size < 0 {
            return false;
        }
        let end = pos + 8 + size as usize;
        if end > d.len() {
            return false;
        }
        found.push((pos, id, size));
        pos = end;
    }
    if found.is_empty() {
        return false;
    }
    for (pos, id, size) in found {
        put(
            out,
            pos as u64,
            8,
            format!("Texture chunk header (mip {id})"),
        );
        put(
            out,
            (pos + 8) as u64,
            size as u64,
            format!("Mip {id} data ({size} bytes)"),
        );
    }
    true
}

fn pe(b: &[u8], out: &mut Vec<StructMarker>) {
    let Some(pe) = u32_at(b, 0x3C).map(|v| v as usize) else {
        return;
    };
    put(out, 0, 64, "DOS header (MZ)");
    if pe > 64 && pe <= b.len() {
        put(out, 64, (pe - 64) as u64, "DOS stub");
    }
    if b.get(pe..pe + 4) != Some(b"PE\0\0") {
        return;
    }
    let (Some(count), Some(opt_len)) = (u16_at(b, pe + 6), u16_at(b, pe + 20)) else {
        return;
    };
    put(
        out,
        pe as u64,
        24,
        format!("PE signature + COFF header ({count} sections)"),
    );
    let opt = pe + 24;
    let magic = match u16_at(b, opt) {
        Some(0x10B) => "PE32",
        Some(0x20B) => "PE32+",
        _ => "unknown",
    };
    put(
        out,
        opt as u64,
        u64::from(opt_len),
        format!("Optional header ({magic})"),
    );
    let table = opt + usize::from(opt_len);
    put(out, table as u64, u64::from(count) * 40, "Section table");
    for i in 0..usize::from(count).min(48) {
        let at = table + i * 40;
        let Some(raw) = b.get(at..at + 40) else {
            break;
        };
        let name = String::from_utf8_lossy(&raw[..8]);
        let name = name.trim_end_matches('\0');
        let size = u64::from(u32::from_le_bytes([raw[16], raw[17], raw[18], raw[19]]));
        let ptr = u64::from(u32::from_le_bytes([raw[20], raw[21], raw[22], raw[23]]));
        if size > 0 && ptr > 0 {
            put(out, ptr, size, format!("Section {name} data"));
        }
    }
}

fn png(b: &[u8], out: &mut Vec<StructMarker>) {
    put(out, 0, 8, "PNG signature");
    let mut pos = 8usize;
    while let (Some(len), Some(kind)) = (
        b.get(pos..pos + 4)
            .map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]])),
        b.get(pos + 4..pos + 8),
    ) {
        let total = u64::from(len) + 12;
        put(
            out,
            pos as u64,
            total,
            format!("Chunk {}", String::from_utf8_lossy(kind)),
        );
        pos = match pos.checked_add(total as usize) {
            Some(p) if out.len() < MAX_MARKERS => p,
            _ => break,
        };
    }
}

fn riff(b: &[u8], out: &mut Vec<StructMarker>) {
    put(
        out,
        0,
        12,
        format!("RIFF header ({})", String::from_utf8_lossy(&b[8..12])),
    );
    let mut pos = 12usize;
    while let (Some(kind), Some(len)) = (b.get(pos..pos + 4), u32_at(b, pos + 4)) {
        let total = u64::from(len) + 8 + u64::from(len & 1);
        put(
            out,
            pos as u64,
            total,
            format!("Chunk '{}'", String::from_utf8_lossy(kind)),
        );
        pos = match pos.checked_add(total as usize) {
            Some(p) if out.len() < MAX_MARKERS => p,
            _ => break,
        };
    }
}

fn bmp(b: &[u8], out: &mut Vec<StructMarker>) {
    put(out, 0, 14, "BMP file header");
    if let Some(dib) = u32_at(b, 14) {
        put(out, 14, u64::from(dib), format!("DIB header ({dib} bytes)"));
    }
    if let Some(data) = u32_at(b, 10) {
        put(out, u64::from(data), 0, "Pixel data starts here");
    }
}

fn ico(b: &[u8], out: &mut Vec<StructMarker>) {
    let kind = if b[2] == 1 { "ICO" } else { "CUR" };
    let Some(count) = u16_at(b, 4) else {
        return;
    };
    put(out, 0, 6, format!("{kind} header ({count} image(s))"));
    for i in 0..usize::from(count).min(32) {
        let at = 6 + i * 16;
        let Some(e) = b.get(at..at + 16) else {
            break;
        };
        let dim = |v: u8| if v == 0 { 256 } else { u32::from(v) };
        let bpp = u16::from_le_bytes([e[6], e[7]]);
        let size = u64::from(u32::from_le_bytes([e[8], e[9], e[10], e[11]]));
        let ptr = u64::from(u32::from_le_bytes([e[12], e[13], e[14], e[15]]));
        put(
            out,
            at as u64,
            16,
            format!(
                "Directory entry {i}: {}x{}, {bpp} bpp",
                dim(e[0]),
                dim(e[1])
            ),
        );
        let inner = b.get(ptr as usize..ptr as usize + 4).map_or("", |h| {
            if h == b"\x89PNG" {
                " (PNG)"
            } else {
                " (BMP/DIB)"
            }
        });
        put(out, ptr, size, format!("Image {i} data{inner}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ico_lists_directory_entries_and_image_data() {
        let mut d = vec![0, 0, 1, 0, 2, 0];
        d.extend([16, 16, 0, 0, 1, 0, 32, 0, 40, 0, 0, 0, 38, 0, 0, 0]);
        d.extend([0, 0, 0, 0, 1, 0, 8, 0, 10, 0, 0, 0, 78, 0, 0, 0]);
        d.resize(100, 0);
        let m = markers(&d);
        assert_eq!(m[0].label, "ICO header (2 image(s))");
        assert!(
            m.iter()
                .any(|x| x.label == "Directory entry 1: 256x256, 8 bpp")
        );
        assert!(
            m.iter()
                .any(|x| x.offset == 38 && x.len == 40 && x.label.starts_with("Image 0 data"))
        );
    }

    #[test]
    fn pe_lists_headers_and_sections() {
        let mut d = vec![0u8; 0x400];
        d[..2].copy_from_slice(b"MZ");
        d[0x3C] = 0x80;
        d[0x80..0x84].copy_from_slice(b"PE\0\0");
        d[0x86] = 1; // one section
        d[0x94] = 0xE0; // optional header size
        d[0x98] = 0x0B;
        d[0x99] = 0x01;
        let s = 0x80 + 24 + 0xE0;
        d[s..s + 5].copy_from_slice(b".text");
        d[s + 16..s + 20].copy_from_slice(&0x100u32.to_le_bytes());
        d[s + 20..s + 24].copy_from_slice(&0x200u32.to_le_bytes());
        let labels: Vec<String> = markers(&d).into_iter().map(|m| m.label).collect();
        assert!(
            labels.contains(&"DOS header (MZ)".to_string()),
            "{labels:?}"
        );
        assert!(
            labels.contains(&"Optional header (PE32)".to_string()),
            "{labels:?}"
        );
        assert!(
            labels.contains(&"Section .text data".to_string()),
            "{labels:?}"
        );
    }

    #[test]
    fn png_and_riff_walk_their_chunks() {
        let mut p = b"\x89PNG\r\n\x1a\n".to_vec();
        p.extend([0, 0, 0, 13]);
        p.extend(b"IHDR");
        p.extend([0; 17]);
        assert!(
            markers(&p)
                .iter()
                .any(|m| m.label == "Chunk IHDR" && m.offset == 8 && m.len == 25)
        );
        let mut r = b"RIFF\x20\0\0\0WAVE".to_vec();
        r.extend(b"fmt \x10\0\0\0");
        r.extend([0; 16]);
        assert!(
            markers(&r)
                .iter()
                .any(|m| m.label == "Chunk 'fmt '" && m.len == 24)
        );
    }

    #[test]
    fn inflated_allods_texture_and_geometry_are_laid_out() {
        let mut t = Vec::new();
        for (id, n) in [(0u32, 16u32), (1, 4)] {
            t.extend(id.to_le_bytes());
            t.extend(n.to_le_bytes());
            t.extend(vec![7u8; n as usize]);
        }
        let m = allods_markers(&t);
        assert!(
            m.iter()
                .any(|x| x.label == "Mip 1 data (4 bytes)" && x.offset == 32),
            "{m:?}"
        );

        let mut g = vec![0u8; 4];
        g.extend(40u32.to_le_bytes());
        g.extend(vec![0u8; 40]);
        g.extend([0u8; 4]);
        g.extend(12u32.to_le_bytes());
        g.extend(vec![0u8; 12]);
        g.extend([0u8; 4]);
        g.extend(0u32.to_le_bytes());
        let m = allods_markers(&g);
        assert!(
            m.iter().any(|x| x.label == "Index data (2 triangles)"),
            "{m:?}"
        );
        assert!(allods_markers(&[1, 2, 3]).is_empty());
    }

    #[test]
    fn unknown_data_has_no_structure() {
        assert!(markers(&[1, 2, 3, 4, 5, 6, 7, 8]).is_empty());
    }
}
