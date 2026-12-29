//! `adv query`: files found by kind, name and size; bad words are named.

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_adv"))
        .args(args)
        .output()
        .expect("run");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn query_lists_files_by_properties_in_text_and_json() {
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::create_dir_all(dir.path().join("sub")).expect("mkdir");
    std::fs::write(dir.path().join("a.txt"), b"1").expect("write");
    std::fs::write(dir.path().join("sub/b.txt"), vec![b'x'; 50]).expect("write");
    let d = dir.path().to_str().expect("utf-8");
    let (code, out, _) = run(&["query", d, "--min-size", "10"]);
    assert_eq!(code, Some(0));
    assert_eq!(out.trim(), "sub/b.txt\ttext\t50");
    let (_, out, _) = run(&["query", d, "--name", "*.TXT", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_str(&out).expect("json");
    assert_eq!(v["files"].as_array().map(Vec::len), Some(2));
    let (_, out, _) = run(&["query", d, "--kind", "texture"]);
    assert!(out.is_empty());
    let (code, _, err) = run(&["query", d, "--kind", "sprite"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("unknown kind"), "{err}");
}

#[test]
fn model_limits_select_models_that_can_be_read_only() {
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::write(dir.path().join("x.(Geometry).bin"), b"junk").expect("write");
    std::fs::write(dir.path().join("note.txt"), b"hello").expect("write");
    let d = dir.path().to_str().expect("utf-8");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_adv"))
        .args(["query", d, "--min-vertices", "1"])
        .output()
        .expect("run");
    // A model that cannot be read has no counts, so it does not pass; a text file never does.
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).trim().is_empty());
}
