//! `adv geom uv` and `adv audio wave`.

use std::process::Command;

fn adv(args: &[&str]) -> (Option<i32>, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_adv"))
        .args(args)
        .output()
        .expect("run");
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// A geometry file: one triangle of three 32-byte vertices with UVs at the unit corners.
fn geometry() -> Vec<u8> {
    let mut v = Vec::new();
    for uv in [[0.0f32, 0.0], [1.0, 0.0], [0.0, 1.0]] {
        for f in [0.0f32, 0.0, 0.0, uv[0], uv[1], 0.0, 0.0, 0.0] {
            v.extend_from_slice(&f.to_le_bytes());
        }
    }
    let mut d = Vec::new();
    d.extend_from_slice(&0u32.to_le_bytes());
    d.extend_from_slice(&(v.len() as u32).to_le_bytes());
    d.extend_from_slice(&v);
    d.extend_from_slice(&0u32.to_le_bytes());
    d.extend_from_slice(&6u32.to_le_bytes());
    for i in [0u16, 1, 2] {
        d.extend_from_slice(&i.to_le_bytes());
    }
    d.extend_from_slice(&0u32.to_le_bytes());
    d.extend_from_slice(&0u32.to_le_bytes());
    d
}

#[test]
fn geom_uv_writes_a_png_and_never_replaces() {
    let dir = tempfile::tempdir().expect("tmp");
    let g = dir.path().join("m.(Geometry).bin");
    std::fs::write(&g, geometry()).expect("write");
    let png = dir.path().join("uv.png");
    let (g_s, p_s) = (g.to_str().expect("utf-8"), png.to_str().expect("utf-8"));
    let (code, out, err) = adv(&[
        "geom", "uv", g_s, "-o", p_s, "--size", "64", "--stride", "32",
    ]);
    assert_eq!(code, Some(0), "{out}{err}");
    assert_eq!(&std::fs::read(&png).expect("png")[..4], b"\x89PNG");
    let (code, ..) = adv(&["geom", "uv", g_s, "-o", p_s, "--stride", "32"]);
    assert_eq!(code, Some(1), "an existing file is refused");
    let (code, ..) = adv(&[
        "geom",
        "uv",
        g_s,
        "-o",
        p_s,
        "--overwrite",
        "--size",
        "0",
        "--stride",
        "32",
    ]);
    assert_eq!(code, Some(1), "size 0 is refused");
}

#[test]
fn audio_wave_refuses_what_it_cannot_read() {
    let dir = tempfile::tempdir().expect("tmp");
    let f = dir.path().join("a.fsb");
    std::fs::write(&f, b"not a bank").expect("write");
    let f_s = f.to_str().expect("utf-8");
    assert_eq!(adv(&["audio", "wave", f_s]).0, Some(1));
    assert_eq!(
        adv(&["audio", "wave", "no/such.fsb", "--index", "0"]).0,
        Some(1)
    );
}

#[test]
fn absurd_sizes_are_refused_or_capped() {
    let dir = tempfile::tempdir().expect("tmp");
    let g = dir.path().join("m.(Geometry).bin");
    std::fs::write(&g, geometry()).expect("write");
    let png = dir.path().join("uv.png");
    let (g_s, p_s) = (g.to_str().expect("utf-8"), png.to_str().expect("utf-8"));
    assert_eq!(
        adv(&[
            "geom",
            "uv",
            g_s,
            "-o",
            p_s,
            "--size",
            "4294967295",
            "--stride",
            "32"
        ])
        .0,
        Some(1)
    );
}
