//! `adv fs`: list, mkdir, move and copy.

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
fn folder_commands_never_replace_without_overwrite() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = dir.path();
    let p = |s: &str| root.join(s).to_str().expect("utf-8").to_owned();
    assert_eq!(adv(&["fs", "mkdir", &p("a/b")]).0, Ok(0));
    std::fs::write(root.join("a/b/x.txt"), b"1234").expect("write");
    std::fs::write(root.join("a/y.txt"), b"y").expect("write");

    let (code, out) = adv(&["fs", "ls", &p("a")]);
    assert_eq!(code, Ok(0));
    let lines: Vec<&str> = out.lines().collect();
    assert!(
        lines[0].ends_with("b/") && lines[1].ends_with("y.txt"),
        "{out}"
    );
    assert!(out.contains("1 folders, 1 files"), "{out}");

    // copy a tree into an existing folder; a second copy is refused
    assert_eq!(adv(&["fs", "mkdir", &p("dst")]).0, Ok(0));
    assert_eq!(adv(&["fs", "cp", &p("a"), &p("dst")]).0, Ok(0));
    assert_eq!(
        std::fs::read(root.join("dst/a/b/x.txt")).expect("copy"),
        b"1234"
    );
    assert!(adv(&["fs", "cp", &p("a"), &p("dst")]).0.is_err());
    assert_eq!(
        adv(&["fs", "cp", &p("a"), &p("dst"), "--overwrite"]).0,
        Ok(0)
    );
    assert!(
        adv(&["fs", "cp", &p("a"), &p("a/b/in")]).0.is_err(),
        "into itself"
    );

    // rename keeps the content, refuses an existing target
    assert_eq!(adv(&["fs", "mv", &p("a/y.txt"), &p("a/z.txt")]).0, Ok(0));
    assert!(!root.join("a/y.txt").exists() && root.join("a/z.txt").exists());
    std::fs::write(root.join("a/q.txt"), b"q").expect("write");
    assert!(adv(&["fs", "mv", &p("a/q.txt"), &p("a/z.txt")]).0.is_err());
    assert_eq!(std::fs::read(root.join("a/z.txt")).expect("z"), b"y");
    assert!(adv(&["fs", "mv", &p("missing"), &p("m")]).0.is_err());
}
