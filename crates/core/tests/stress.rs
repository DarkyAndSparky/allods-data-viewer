//! Stress tests: every parser gets random bytes, truncations and valid-looking inputs with
//! damaged headers (counts and sizes set to the values that break arithmetic). None of them may
//! panic, run out of memory or run for long; a refusal (an `Err`) is the right answer.
//! `PROPTEST_CASES` raises the number of cases (default here: 400 per parser).

use adv_core::limits::Limits;
use adv_core::pak::{Layer, PakArchive};
use proptest::prelude::*;
use std::io::Cursor;
use std::time::{Duration, Instant};

const INTERESTING: [u32; 9] = [
    0,
    1,
    2,
    0xff,
    0xffff,
    0x7fff_ffff,
    0x8000_0000,
    0xffff_ffff,
    0x0100_0000,
];

fn crc32(d: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in d {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 == 1 {
                (c >> 1) ^ 0xedb8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}

/// A ZIP with stored entries (what a `.pak` is).
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let off = out.len() as u32;
        let crc = crc32(data);
        let mut head = vec![0x50, 0x4b, 3, 4, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        head.extend_from_slice(&crc.to_le_bytes());
        head.extend_from_slice(&(data.len() as u32).to_le_bytes());
        head.extend_from_slice(&(data.len() as u32).to_le_bytes());
        head.extend_from_slice(&(name.len() as u16).to_le_bytes());
        head.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&head);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        let mut c = vec![0x50, 0x4b, 1, 2, 20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        c.extend_from_slice(&crc.to_le_bytes());
        c.extend_from_slice(&(data.len() as u32).to_le_bytes());
        c.extend_from_slice(&(data.len() as u32).to_le_bytes());
        c.extend_from_slice(&(name.len() as u16).to_le_bytes());
        c.extend_from_slice(&[0; 12]);
        c.extend_from_slice(&off.to_le_bytes());
        c.extend_from_slice(name.as_bytes());
        central.extend_from_slice(&c);
    }
    let cd = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&[0x50, 0x4b, 5, 6, 0, 0, 0, 0]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

fn geometry_seed() -> Vec<u8> {
    let mut v = Vec::new();
    for i in 0..4 {
        for f in [i as f32, 0.0, 0.0, 0.5, 0.5, 0.0, 0.0, 1.0] {
            v.extend_from_slice(&f.to_le_bytes());
        }
    }
    let mut d = Vec::new();
    d.extend_from_slice(&0u32.to_le_bytes());
    d.extend_from_slice(&(v.len() as u32).to_le_bytes());
    d.extend_from_slice(&v);
    d.extend_from_slice(&0u32.to_le_bytes());
    d.extend_from_slice(&12u32.to_le_bytes());
    for i in [0u16, 1, 2, 1, 2, 3] {
        d.extend_from_slice(&i.to_le_bytes());
    }
    d.extend_from_slice(&[0; 8]);
    d
}

fn texture_seed() -> Vec<u8> {
    let mut d = Vec::new();
    for (id, n) in [(0i32, 16usize), (1, 8)] {
        d.extend_from_slice(&id.to_le_bytes());
        d.extend_from_slice(&(n as i32).to_le_bytes());
        d.extend(std::iter::repeat_n(7u8, n));
    }
    d
}

fn wav_seed() -> Vec<u8> {
    let mut d = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
    d.extend_from_slice(&16u32.to_le_bytes());
    d.extend_from_slice(&[1, 0, 1, 0]);
    d.extend_from_slice(&8000u32.to_le_bytes());
    d.extend_from_slice(&16000u32.to_le_bytes());
    d.extend_from_slice(&[2, 0, 16, 0]);
    d.extend_from_slice(b"data");
    d.extend_from_slice(&8u32.to_le_bytes());
    d.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
    d
}

fn seeds() -> Vec<Vec<u8>> {
    let mut fsb = b"FSB5".to_vec();
    fsb.extend_from_slice(&[0; 60]);
    let mut loc = b"LOC\0".to_vec();
    loc.extend_from_slice(&[0; 40]);
    vec![
        zip(&[("a/b.txt", b"hello"), ("c.bin", &[1, 2, 3])]),
        geometry_seed(),
        texture_seed(),
        wav_seed(),
        fsb,
        loc,
        b"OggS\0\x02\0\0\0\0\0\0\0\0".to_vec(),
        b"FEV1\0\0\0\0".to_vec(),
        vec![0x78, 0x9c, 3, 0],
        vec![0; 64],
    ]
}

/// A seed with up to eight damaged 4-byte fields (mostly near the start), maybe cut short.
fn damaged() -> impl Strategy<Value = Vec<u8>> {
    (
        0..seeds().len(),
        proptest::collection::vec((0usize..96, 0..INTERESTING.len(), any::<bool>()), 0..8),
        proptest::option::of(0usize..200),
        proptest::collection::vec(any::<u8>(), 0..64),
    )
        .prop_map(|(which, edits, cut, tail)| {
            let mut d = seeds().swap_remove(which);
            for (at, v, from_end) in edits {
                let at = if from_end {
                    d.len().saturating_sub(at + 4)
                } else {
                    at
                };
                if let Some(s) = d.get_mut(at..at + 4) {
                    s.copy_from_slice(&INTERESTING[v].to_le_bytes());
                }
            }
            if let Some(c) = cut {
                d.truncate(d.len().saturating_sub(c));
            }
            d.extend_from_slice(&tail);
            d
        })
}

fn input() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        proptest::collection::vec(any::<u8>(), 0..2048),
        damaged(),
        damaged(),
    ]
}

fn limits() -> Limits {
    // Small limits keep the bombs cheap; the checks are the same.
    Limits {
        max_entries: 1000,
        max_inflated_size: 8 << 20,
        max_entry_size: 8 << 20,
        ..Limits::default()
    }
}

/// Runs `f` and fails when it takes long: a parser must not be slow on small input.
fn quick(f: impl FnOnce()) {
    let t = Instant::now();
    f();
    assert!(
        t.elapsed() < Duration::from_secs(5),
        "took {:?}",
        t.elapsed()
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn archives(d in input()) {
        quick(|| {
            if let Ok(mut p) = PakArchive::open(Cursor::new(d), limits()) {
                let list = p.entries().to_vec();
                for e in list.iter().take(50) {
                    let _ = p.read(e, Layer::Raw);
                    let _ = p.read(e, Layer::Decoded);
                }
            }
        });
    }

    #[test]
    fn textures(d in input(), w in 0u32..40000, h in 0u32..40000) {
        quick(|| {
            let _ = adv_core::texture::parse_levels(&d);
            let _ = adv_core::texture::read_levels(Cursor::new(&d), &limits());
            let (w, h) = (w % 70, h % 70);
            for f in [adv_core::texture::Dxt::Dxt1, adv_core::texture::Dxt::Dxt3, adv_core::texture::Dxt::Dxt5] {
                let _ = adv_core::texture::decode_dxt(&d, w, h, f);
            }
            for r in [adv_core::texture::Raw::Rgb565, adv_core::texture::Raw::Rgba4444, adv_core::texture::Raw::Bgra8888, adv_core::texture::Raw::L8] {
                let _ = adv_core::texture::decode_raw(&d, w, h, r);
            }
        });
        // Huge sizes are refused before anything is allocated.
        prop_assert!(adv_core::texture::decode_dxt(&d, 40000, h, adv_core::texture::Dxt::Dxt1).is_err());
    }

    #[test]
    fn geometry(d in input(), stride in proptest::option::of(0usize..64)) {
        quick(|| {
            if let Ok(g) = adv_core::geometry::parse(&d, stride) {
                let _ = g.vertices();
                let _ = adv_core::uvmap::uv_png(&g, 16);
            }
            let _ = adv_core::geometry::inflate(&d, &limits());
        });
    }

    #[test]
    fn databases(d in input()) {
        quick(|| {
            let _ = adv_core::db::inflate_db(Cursor::new(&d), &limits());
            if let Ok(db) = adv_core::db::parse_db(&d, &limits()) {
                let _ = db.type_tags(&d);
                let _ = adv_core::dbgrep::grep(&d, &db, "a", 1, 50);
            }
            let _ = adv_core::db32::parse(&d, &limits());
        });
    }

    #[test]
    fn sound(d in input()) {
        quick(|| {
            let _ = adv_core::fsb::unwrap_bank(Cursor::new(&d), &limits());
            if let Ok(b) = adv_core::fsb::parse_bank(&d, &limits()) {
                for i in 0..b.streams.len().min(4) {
                    let _ = b.decode(&d, i);
                }
            }
            let _ = adv_core::fsb4::parse(&d, &limits());
            let _ = adv_core::wavepeaks::peaks(&d, 16);
            let _ = adv_core::bev::parse(&d, &limits());
            let _ = adv_core::fev1::parse(&d, &limits());
        });
    }

    #[test]
    fn others(d in input()) {
        quick(|| {
            let _ = adv_core::loc::parse_loc(&d, &limits());
            let _ = adv_core::blob::parse_blobs(&d);
            let _ = adv_core::animation::parse(&d);
            let _ = adv_core::animation::decode(&d);
            let _ = adv_core::ogv::parse(&d);
            let _ = adv_core::tdb::Tdb::parse(&d);
            let _ = adv_core::skeleton::Skeleton::parse(&d);
            if let Ok(s) = std::str::from_utf8(&d) {
                let _ = adv_core::xdb::TextureDesc::parse(s);
            }
            let _ = adv_core::xdb::TextureDesc::parse(&String::from_utf8_lossy(&d));
        });
    }
}
