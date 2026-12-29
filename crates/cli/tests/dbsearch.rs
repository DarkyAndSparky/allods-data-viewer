//! `adv db grep`, `adv db summary` and `adv db list --struct` refuse what is not a database.
//! The search itself is tested on a built database in `adv-core` (`dbgrep`).

fn code(args: &[&str]) -> Option<i32> {
    std::process::Command::new(env!("CARGO_BIN_EXE_adv"))
        .args(args)
        .output()
        .expect("run")
        .status
        .code()
}

#[test]
fn database_commands_refuse_a_junk_file() {
    let dir = tempfile::tempdir().expect("tmp");
    let f = dir.path().join("pack.bin");
    std::fs::write(&f, b"junk junk junk").expect("write");
    let f = f.to_str().expect("utf-8");
    assert_eq!(code(&["db", "grep", f, "wolf"]), Some(1));
    assert_eq!(code(&["db", "summary", f]), Some(1));
    assert_eq!(code(&["db", "list", f, "--struct", "Texture"]), Some(1));
    assert_eq!(code(&["db", "grep", "no/such/file.bin", "x"]), Some(1));
}
