//! `adv vessel` options that need no client: a folder without ships is refused cleanly.

#[test]
fn glb_and_items_on_a_folder_without_ships_fail_with_a_message() {
    let dir = tempfile::tempdir().expect("tmp");
    let out = dir.path().join("ship.glb");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_adv"))
        .args(["vessel"])
        .arg(dir.path())
        .args([
            "Ship1",
            "--item",
            "Hull/V_1_1",
            "--paint",
            "Color_02",
            "--glb",
        ])
        .arg(&out)
        .output()
        .expect("run adv");
    assert_eq!(status.status.code(), Some(1));
    assert!(!status.stderr.is_empty());
    assert!(!out.exists());
}

#[test]
fn export_all_writes_a_folder_and_lists_nothing_for_other_kinds() {
    let src = tempfile::tempdir().expect("tmp");
    let out = tempfile::tempdir().expect("tmp");
    std::fs::create_dir_all(src.path().join("a/b")).expect("mkdir");
    std::fs::write(src.path().join("a/b/x.txt"), b"1").expect("write");
    let run = |mode: &str| {
        std::process::Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["export-all"])
            .arg(src.path())
            .args(["a", "--mode", mode, "-o"])
            .arg(out.path())
            .output()
            .expect("run adv")
    };
    let raw = run("raw");
    assert_eq!(raw.status.code(), Some(0));
    assert!(out.path().join("a_raw/b/x.txt").is_file());
    assert!(String::from_utf8_lossy(&raw.stdout).contains("1 files written"));
    assert_eq!(run("zip").status.code(), Some(1));
}
