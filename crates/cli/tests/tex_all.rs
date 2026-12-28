//! `adv tex convert-all`: walks a folder and reports textures it cannot read.

/// Runs the real binary: it has a big stack, while a test thread has too little for the
/// command-line parser in a debug build.
fn adv(args: &[&str]) -> (Option<i32>, String) {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_adv"))
        .args(args)
        .output()
        .expect("run");
    (
        out.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn convert_all_counts_unreadable_textures_and_skips_other_files() {
    let dir = tempfile::tempdir().expect("tmp");
    let src = dir.path().join("src/sub");
    std::fs::create_dir_all(&src).expect("mkdir");
    std::fs::write(src.join("Broken.(Texture).bin"), b"not a texture").expect("write");
    std::fs::write(src.join("notes.txt"), b"ignored").expect("write");
    let s = dir.path().join("src");
    let o = dir.path().join("out");
    let (code, text) = adv(&[
        "tex",
        "convert-all",
        s.to_str().expect("utf-8"),
        "-o",
        o.to_str().expect("utf-8"),
    ]);
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("0 texture(s)") && text.contains("1 failed"),
        "{text}"
    );
    let (code, text) = adv(&[
        "tex",
        "convert-all",
        o.to_str().expect("utf-8"),
        "-o",
        s.to_str().expect("utf-8"),
    ]);
    assert_eq!(code, Some(0), "{text}");
}
