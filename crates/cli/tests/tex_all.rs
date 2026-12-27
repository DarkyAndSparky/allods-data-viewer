//! `adv tex convert-all`: walks a folder and reports textures it cannot read.

fn adv(args: &[&str]) -> (Result<u8, String>, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = adv_cli::run_args(
        args.iter().map(|s| (*s).to_owned()).collect(),
        &mut out,
        &mut err,
    );
    (code, String::from_utf8_lossy(&out).into_owned())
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
    assert_eq!(code, Ok(1), "{text}");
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
    assert_eq!(code, Ok(0), "{text}");
}
