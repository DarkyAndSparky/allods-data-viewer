//! `adv work`: the saved work folder.

#[test]
fn work_folder_is_saved_shown_and_cleared() {
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("adv-work.txt");
    let run = |args: &[&str]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_adv"))
            .env("ADV_WORK_FILE", &file)
            .env_remove("ADV_WORK_DIR")
            .args(args)
            .output()
            .expect("run");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    assert!(run(&["work"]).contains("(default)"));
    let target = dir.path().join("results");
    run(&["work", "default", target.to_str().expect("utf-8")]);
    let shown = run(&["work", "show"]);
    assert!(
        shown.contains("results") && shown.contains("(saved)"),
        "{shown}"
    );
    run(&["work", "clear"]);
    assert!(!file.exists());
}
