//! Registry of known resource-database versions.
//!
//! Every `Bin/pack.bin` starts with a version signature: 8 bytes in the old Bits32 layout
//! (chunk 0), or a 12-byte opaque buffer in V2 (x86 and x64). The V2 buffer changes between
//! client builds and is not a stable signature. This table maps known buffers
//! we know to the client they belong to and to the record layout family the readers use.
//!
//! Where a row comes from is stored with it (`source`). Rows copied from the MIT project
//! AllodsOnlineEditorTools (see `NOTICE`) were not checked against files of our own; the row of
//! client 1.1.00.41 was checked against a real `Bin/pack.bin` and its `Profiles/game.version`.
//! The status of each version is in `docs/SUPPORTED-VERSIONS.md`.

use crate::db::{self, Layout};
use crate::pak::looks_like_zlib;
use flate2::read::ZlibDecoder;
use std::io::Read;

/// Which record layouts the readers use for a database.
///
/// Only families the readers can tell apart are listed; everything else is [`Family::Other`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Client 1.1.x: `Geometry` 400 bytes, `ModelElement` 112 bytes (see `docs/formats/model-binding.md`).
    Client11,
    /// Clients 2.0–4.0.x: same `Geometry` head (modelElements at +180) with `ModelElement`
    /// grown to 128 bytes (linkedElements list added).
    Client30,
    /// Client 5.0.x: the Client30 element layouts with one 8-byte field dropped from the
    /// `Geometry` head (modelElements at +172; the fixes of a real record shift 180/204/224
    /// to 172/196/216).
    Client50,
    /// Cloud Pirates (1.1.5, 1.1.7, 1.2.3): `Geometry` 388 bytes with the node table at +184 and
    /// the elements at +220, `ModelElement` 112 bytes with 16-byte `Lod` entries and material
    /// records of its own (`SoloShipsCommonMaterialParams`, see `docs/formats/model-binding.md`).
    CloudPirates,
    /// Any other known or unknown client. Readers fall back to the 7.0 record layouts.
    Other,
}

/// One known signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownVersion {
    /// The signature bytes: 8 for [`Layout::Bits32`], 12 for either V2 architecture.
    pub signature: &'static [u8],
    /// Container layout of the database.
    pub layout: Layout,
    /// Client name as shown to the user.
    pub client: &'static str,
    /// Record layout family.
    pub family: Family,
    /// Where the row comes from.
    pub source: &'static str,
}

const EDITOR_TOOLS: &str = "AllodsOnlineEditorTools version table (not checked on our files)";

/// All known signatures.
pub const KNOWN: &[KnownVersion] = &[
    KnownVersion {
        signature: &[0x30, 0x49, 0x5B, 0x48, 0x26, 0x81, 0x6A, 0xA1],
        layout: Layout::Bits32,
        client: "Allods Online 1.0.05.41",
        family: Family::Client11,
        source: "client 1.0.05.41 pack.bin (survey 2027-01-01); family guessed from 1.0.04.22 and 1.1.00, not checked by bind-coverage",
    },
    KnownVersion {
        signature: &[0xB8, 0x16, 0x53, 0x34, 0x74, 0xA2, 0x6B, 0x8B],
        layout: Layout::Bits32,
        client: "Allods Online 1.0.06.36",
        family: Family::Client11,
        source: "client 1.0.06.36 pack.bin (survey 2027-01-01); family guessed from 1.0.04.22 and 1.1.00, not checked by bind-coverage",
    },
    KnownVersion {
        signature: &[0xE0, 0x05, 0xF5, 0x6E, 0xDD, 0x44, 0xF8, 0x7A],
        layout: Layout::Bits32,
        client: "Allods Online 2.0.01.10",
        family: Family::Client30,
        source: "client 2.0.01.10 pack.bin (survey 2027-01-01); family guessed from 2.0.4.49, not checked by bind-coverage",
    },
    KnownVersion {
        signature: &[0x2C, 0x83, 0x3A, 0x62, 0xAD, 0x79, 0x71, 0xC9],
        layout: Layout::Bits32,
        client: "Allods Online 6.0.03.35",
        family: Family::Client50,
        source: "client 6.0.03.35 pack.bin (survey 2027-01-01); family guessed from 5.0.02, the least certain one, not checked by bind-coverage",
    },
    KnownVersion {
        signature: &[0x24, 0x19, 0xFD, 0x3C, 0x1B, 0x6C, 0x73, 0x8A],
        layout: Layout::Bits32,
        client: "Allods Online 1.1.00.41",
        family: Family::Client11,
        source: "client release 1.1.00.41: Bin/pack.bin and Profiles/game.version (checked 2026-11-26)",
    },
    KnownVersion {
        signature: &[0x24, 0x20, 0x5A, 0x78, 0x0B, 0x45, 0x8A, 0xBD],
        layout: Layout::Bits32,
        client: "Allods Online 1.0.00",
        family: Family::Client11,
        source: "client 1.0.00.0 Bin.pak; Geometry fix offsets match the Client11 record (verified against 1.1.00.41)",
    },
    KnownVersion {
        signature: &[0xC4, 0x4E, 0xFE, 0x15, 0x65, 0x7A, 0xAC, 0xC3],
        layout: Layout::Bits32,
        client: "Allods Online 1.0.02",
        family: Family::Client11,
        source: "client 1.0.02.8 Bin.pak; Geometry fix offsets match the Client11 record",
    },
    KnownVersion {
        signature: &[0xB0, 0x34, 0xDC, 0x96, 0xB6, 0x21, 0xD9, 0x43],
        layout: Layout::Bits32,
        client: "Allods Online 1.0.03",
        family: Family::Client11,
        source: "clients 1.0.03.19 / 1.0.03.26.2 Bin.pak (same signature); Geometry fix offsets match the Client11 record",
    },
    KnownVersion {
        signature: &[0x74, 0x33, 0x2D, 0x63, 0xCD, 0x4A, 0xF2, 0x7D],
        layout: Layout::Bits32,
        client: "Allods Online 1.1.00",
        family: Family::Client11,
        source: "client 1.1.00.3 Bin.pak; Geometry fix offsets identical to 1.1.00.41 (28/88/180/204/224/340)",
    },
    KnownVersion {
        signature: &[0x04, 0x92, 0x73, 0xDA, 0xC6, 0x3E, 0x97, 0x49],
        layout: Layout::Bits32,
        client: "Allods Online 1.0.04.22",
        family: Family::Client11,
        source: "client 1.0.04.22 Bin/pack.bin (collected by the client campaign 2026-12-22; family guessed from 1.1, validated by bind-coverage)",
    },
    KnownVersion {
        signature: &[0x38, 0x61, 0x40, 0xC6, 0x2D, 0xB5, 0xCE, 0x23],
        layout: Layout::Bits32,
        client: "Allods Online 1.1.04.28",
        family: Family::Client11,
        source: "client 1.1.04.28 Bin/pack.bin (collected by the client campaign 2026-12-22)",
    },
    KnownVersion {
        signature: &[0x9C, 0xB2, 0xD0, 0xF2, 0xD5, 0xBE, 0x0A, 0x54],
        layout: Layout::Bits32,
        client: "Allods Online 2.0",
        family: Family::Client30,
        source: "docs/SUPPORTED-VERSIONS.md (2.0 BaseLoceng.pak); Geometry records read with the 128-byte elements only under Client30 (2.0.4.49 comparison)",
    },
    KnownVersion {
        signature: &[0x58, 0x47, 0xDB, 0x46, 0x93, 0x64, 0x49, 0x3C],
        layout: Layout::Bits32,
        client: "Allods Online 1.1.02.0",
        family: Family::Client11,
        source: EDITOR_TOOLS,
    },
    KnownVersion {
        signature: &[0x30, 0x4C, 0x70, 0xAC, 0x5A, 0x6F, 0x33, 0xD0],
        layout: Layout::Bits32,
        client: "Allods Online 1.1.04.44",
        family: Family::Other,
        source: EDITOR_TOOLS,
    },
    KnownVersion {
        signature: &[0x30, 0xFB, 0xAB, 0x7B, 0xFB, 0x87, 0x79, 0x8C],
        layout: Layout::Bits32,
        client: "Allods Online 2.0.04",
        family: Family::Client30,
        source: "client 2.0.4.49 EN BaseLoceng.pak, collected while reopening its geometry coverage",
    },
    KnownVersion {
        signature: &[0x94, 0x5D, 0x9B, 0xAE, 0xBF, 0xC5, 0x55, 0xE6],
        layout: Layout::Bits32,
        client: "Allods Online 3.0.02",
        family: Family::Client30,
        source: "client 3.0.2.33 DE BaseLocger.pak, collected while reopening its geometry coverage",
    },
    KnownVersion {
        signature: &[0x14, 0x2C, 0x33, 0xC4, 0x8A, 0x1D, 0x1E, 0xB6],
        layout: Layout::Bits32,
        client: "Allods Online 3.0.05",
        family: Family::Client30,
        source: "client 3.0.5.36 DE BaseLocger.pak, collected while reopening its geometry coverage",
    },
    KnownVersion {
        signature: &[0x60, 0x93, 0xDA, 0x9A, 0x3A, 0xD3, 0xAF, 0x36],
        layout: Layout::Bits32,
        client: "Allods Online 5.0.02",
        family: Family::Client50,
        source: "docs/SUPPORTED-VERSIONS.md (5.0); Geometry head verified on a real record: the fix offsets 180/204/224 of the 3.0 family sit at 172/196/216",
    },
    KnownVersion {
        signature: &[0x20, 0x60, 0xB4, 0x0B, 0x8C, 0xBE, 0x5B, 0x8D],
        layout: Layout::Bits32,
        client: "Allods Online 3.0",
        family: Family::Client30,
        source: EDITOR_TOOLS,
    },
    KnownVersion {
        signature: &[0x64, 0x1A, 0xD1, 0xD4, 0x8E, 0x1F, 0xD7, 0xEC],
        layout: Layout::Bits32,
        client: "Allods Online 4.0.02",
        family: Family::Client30,
        source: EDITOR_TOOLS,
    },
    KnownVersion {
        signature: &[0x70, 0x25, 0xBD, 0x50, 0x27, 0x72, 0x4A, 0x6D],
        layout: Layout::Bits32,
        client: "Allods Online 7.0.00",
        family: Family::Other,
        source: EDITOR_TOOLS,
    },
    KnownVersion {
        signature: &[0xDC, 0x1B, 0x2B, 0x50, 0x41, 0x8B, 0x8A, 0xF7],
        layout: Layout::Bits32,
        client: "Cloud Pirates 1.1.4.11",
        family: Family::CloudPirates,
        source: "client CloudPirates 1.1.4.11 BaseLocrus.pak/Bin/pack.bin (element layout checked on 1 489 Geometry records)",
    },
    KnownVersion {
        signature: &[0x84, 0x67, 0x0E, 0x41, 0x5B, 0x98, 0xAC, 0x0E],
        layout: Layout::Bits32,
        client: "Cloud Pirates 1.5",
        family: Family::CloudPirates,
        source: "client CloudPirates 1.1.5.32 BaseLoc*.pak/Bin/pack.bin (element layout checked on 1 770 Geometry records)",
    },
    KnownVersion {
        signature: &[0xB0, 0x77, 0xEC, 0x9F, 0x77, 0xA4, 0x0A, 0xA0],
        layout: Layout::Bits32,
        client: "Cloud Pirates 1.7.7",
        family: Family::CloudPirates,
        source: "client CloudPirates 1.1.7.7 BaseLoc*.pak/Bin/pack.bin (element layout checked on 1 772 Geometry records)",
    },
    KnownVersion {
        signature: &[0x44, 0x9B, 0x05, 0x54, 0xAD, 0xE8, 0xA1, 0xB6],
        layout: Layout::Bits32,
        client: "Cloud Pirates 1.2.3.0",
        family: Family::CloudPirates,
        source: "client «Пираты Штурм небес ПТС 1.2.3.0» BaseLoc*.pak/Bin/pack.bin (element layout checked on 1 408 Geometry records)",
    },
    KnownVersion {
        signature: &[0x44, 0x06, 0x8E, 0x78, 0xE8, 0xE6, 0x78, 0x76],
        layout: Layout::Bits32,
        client: "Allods Online 14.0.00.21",
        family: Family::Other,
        source: EDITOR_TOOLS,
    },
    KnownVersion {
        signature: &[0x98, 0x3A, 0x36, 0xAC, 0x75, 0xDB, 0x9E, 0xC5],
        layout: Layout::Bits32,
        client: "Allods Online 14.0.01.71",
        family: Family::Other,
        source: EDITOR_TOOLS,
    },
    KnownVersion {
        signature: &[
            0xC4, 0x02, 0x2E, 0x59, 0x73, 0x04, 0x00, 0x00, 0x44, 0x1E, 0x2B, 0x41,
        ],
        layout: Layout::V2,
        client: "Allods Online 17.0.01.55",
        family: Family::Other,
        source: EDITOR_TOOLS,
    },
];

/// What [`identify`] found in a database file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbIdent {
    /// Container layout.
    pub layout: Layout,
    /// The signature bytes as stored (8 or 12).
    pub signature: Vec<u8>,
    /// The registry row, when the signature is known.
    pub known: Option<&'static KnownVersion>,
}

impl DbIdent {
    /// The signature as upper-case hex.
    #[must_use]
    pub fn hex(&self) -> String {
        hex(&self.signature)
    }

    /// Client name, or `unknown` for a signature that is not in the registry.
    #[must_use]
    pub fn client(&self) -> &'static str {
        self.known.map_or("unknown", |k| k.client)
    }

    /// Record layout family; [`Family::Other`] for unknown signatures.
    #[must_use]
    pub fn family(&self) -> Family {
        self.known.map_or(Family::Other, |k| k.family)
    }
}

/// Upper-case hex text of `bytes`.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

/// Looks a signature up in the registry.
#[must_use]
pub fn lookup(signature: &[u8]) -> Option<&'static KnownVersion> {
    KNOWN.iter().find(|k| k.signature == signature)
}

/// First 20 bytes of the database, inflated when the file is a zlib stream.
fn head(data: &[u8]) -> Option<[u8; 20]> {
    let mut out = [0u8; 20];
    if looks_like_zlib(data) {
        ZlibDecoder::new(data).read_exact(&mut out).ok()?;
    } else {
        out.copy_from_slice(data.get(..20)?);
    }
    Some(out)
}

/// Recognises a resource database and reads its version bytes without inflating the whole file.
///
/// V1 is identified by its chunk-0 header. V2 is identified structurally by the metadata chunk
/// and its pointer-width-specific directory; the 12-byte version buffer itself is opaque and may
/// change between client builds.
#[must_use]
pub fn identify(data: &[u8]) -> Option<DbIdent> {
    let h = head(data)?;
    let word = |at: usize| u32::from_le_bytes([h[at], h[at + 1], h[at + 2], h[at + 3]]);
    if word(0) == 0 && word(4) == 8 && word(16) == 1 {
        let signature = h[8..16].to_vec();
        return Some(DbIdent {
            layout: Layout::Bits32,
            known: lookup(&signature),
            signature,
        });
    }
    let signature = db::db_signature(data)?.to_vec();
    // Prefer a complete structural probe. A few archive-indexing call sites and
    // older tests intentionally pass only the historical 12-byte V2 header plus
    // a short stub; keep those detectable without treating them as parseable DBs.
    let layout = match db::probe_layout(data) {
        layout @ (Layout::V2_32 | Layout::V2) => layout,
        _ => Layout::V2,
    };
    Some(DbIdent {
        layout,
        known: lookup(&signature),
        signature,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::ZlibEncoder;
    use std::io::Write;

    fn db32_head(sig: [u8; 8]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend(0u32.to_le_bytes());
        v.extend(8u32.to_le_bytes());
        v.extend(sig);
        v.extend(1u32.to_le_bytes());
        v.extend(0u32.to_le_bytes());
        v.extend([0u8; 16]);
        v
    }

    fn zlib(d: &[u8]) -> Vec<u8> {
        let mut e = ZlibEncoder::new(Vec::new(), Compression::fast());
        e.write_all(d).expect("write");
        e.finish().expect("finish")
    }

    #[test]
    fn registry_rows_are_consistent() {
        for (i, k) in KNOWN.iter().enumerate() {
            let want = if k.layout == Layout::Bits32 { 8 } else { 12 };
            assert_eq!(k.signature.len(), want, "{}", k.client);
            for o in &KNOWN[i + 1..] {
                assert_ne!(k.signature, o.signature, "{} / {}", k.client, o.client);
            }
        }
    }

    #[test]
    fn client_1_1_row_is_found_plain_and_in_zlib() {
        let raw = db32_head([0x24, 0x19, 0xFD, 0x3C, 0x1B, 0x6C, 0x73, 0x8A]);
        for data in [raw.clone(), zlib(&raw)] {
            let id = identify(&data).expect("identified");
            assert_eq!(id.layout, Layout::Bits32);
            assert_eq!(id.hex(), "2419FD3C1B6C738A");
            assert_eq!(id.client(), "Allods Online 1.1.00.41");
            assert_eq!(id.family(), Family::Client11);
        }
    }

    #[test]
    fn unknown_32_bit_signature_is_reported_as_unknown() {
        let id = identify(&db32_head([1, 2, 3, 4, 5, 6, 7, 8])).expect("identified");
        assert_eq!(id.client(), "unknown");
        assert_eq!(id.family(), Family::Other);
        assert!(id.known.is_none());
    }

    #[test]
    fn cloud_pirates_rows_pick_their_family() {
        for (sig, client) in [
            (
                [0x84u8, 0x67, 0x0E, 0x41, 0x5B, 0x98, 0xAC, 0x0E],
                "Cloud Pirates 1.5",
            ),
            (
                [0xB0u8, 0x77, 0xEC, 0x9F, 0x77, 0xA4, 0x0A, 0xA0],
                "Cloud Pirates 1.7.7",
            ),
            (
                [0x44u8, 0x9B, 0x05, 0x54, 0xAD, 0xE8, 0xA1, 0xB6],
                "Cloud Pirates 1.2.3.0",
            ),
        ] {
            let id = identify(&db32_head(sig)).expect("identified");
            assert_eq!(id.layout, Layout::Bits32);
            assert_eq!(id.client(), client);
            assert_eq!(id.family(), Family::CloudPirates);
        }
    }

    #[test]
    fn sixty_four_bit_buffer_is_recognised() {
        let mut v = vec![
            0xC4, 0x02, 0x2E, 0x59, 0x73, 4, 0, 0, 0x44, 0x1E, 0x2B, 0x41,
        ];
        v.extend(2i32.to_le_bytes());
        v.extend(56i64.to_le_bytes());
        let mut meta = vec![0u8; 56];
        meta[44..48].copy_from_slice(&1498i32.to_le_bytes());
        v.extend(meta);
        let id = identify(&v).expect("identified");
        assert_eq!(id.layout, Layout::V2);
        assert_eq!(id.client(), "Allods Online 17.0.01.55");
    }

    #[test]
    fn unknown_v2_x86_version_buffer_is_still_identified() {
        let v = crate::db::testutil::build_x86(&[], &["Texture"], 8, &[]);
        let id = identify(&v).expect("structural V2 detection");
        assert_eq!(id.layout, Layout::V2_32);
        assert_eq!(id.client(), "unknown");
        assert!(id.known.is_none());
        assert_eq!(id.hex(), "ACF95ECB521B5F0BE85192E4");
    }

    #[test]
    fn historical_v2_header_remains_detectable_in_truncated_archive_entries() {
        let mut v = vec![0xCC, 0x02, 0x2E, 0x59, 0x73, 4, 0, 0, 1, 2, 3, 4];
        v.extend([0u8; 16]);
        let id = identify(&v).expect("legacy header recognition");
        assert_eq!(id.layout, Layout::V2);
        assert_eq!(id.hex(), "CC022E597304000001020304");
    }

    #[test]
    fn other_data_is_not_a_database() {
        assert!(identify(b"hello world, this is not a database").is_none());
        assert!(identify(&[]).is_none());
        // Chunk 0 with a wrong size, or a missing chunk 1, is not the 32-bit layout.
        let mut bad = db32_head([9; 8]);
        bad[4] = 7;
        assert!(identify(&bad).is_none());
        let mut bad = db32_head([9; 8]);
        bad[16] = 2;
        assert!(identify(&bad).is_none());
    }
}
