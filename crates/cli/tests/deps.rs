//! `adv deps`: a file that is not a model of the database is an error, and so is a bad format.

fn run(args: &[&str]) -> (Option<i32>, String) {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_adv"))
        .args(args)
        .output()
        .expect("run");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn deps_refuses_what_is_not_a_model() {
    let dir = tempfile::tempdir().expect("tmp");
    std::fs::write(dir.path().join("x.(Geometry).bin"), b"junk").expect("write");
    let d = dir.path().to_str().expect("utf-8");
    let (code, err) = run(&["deps", d, "x.(Geometry).bin"]);
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains("database") || err.contains("not"), "{err}");
    let (code, _) = run(&["deps", d, "x.(Geometry).bin", "--format", "xml"]);
    assert_eq!(code, Some(1));
}
