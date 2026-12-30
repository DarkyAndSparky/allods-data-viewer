//! `adv watch`: reports a file that appears while it looks, and ends by itself.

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
fn reports_a_new_file_and_stops_after_the_count() {
    let dir = tempfile::tempdir().expect("tmp");
    let d = dir.path().to_str().expect("utf-8").to_owned();
    let file = dir.path().join("new.txt");
    let writer = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        std::fs::write(file, b"x").expect("write");
    });
    let (code, out) = adv(&[
        "watch",
        &d,
        "--interval",
        "0.05",
        "--count",
        "1",
        "--timeout",
        "20",
    ]);
    writer.join().expect("writer");
    assert_eq!(code, Ok(0), "{out}");
    assert!(out.contains("added\t") && out.contains("new.txt"), "{out}");
    assert!(out.contains("1 report(s)"), "{out}");
}

#[test]
fn ends_at_the_timeout_and_refuses_bad_input() {
    let dir = tempfile::tempdir().expect("tmp");
    let d = dir.path().to_str().expect("utf-8");
    let (code, out) = adv(&["watch", d, "--interval", "0.05", "--timeout", "0"]);
    assert_eq!(code, Ok(0));
    assert!(out.contains("0 report(s)"), "{out}");
    assert!(adv(&["watch", "no/such/folder"]).0.is_err());
    assert!(adv(&["watch", d, "--interval", "0"]).0.is_err());
}

#[test]
fn a_huge_timeout_does_not_overflow_the_clock() {
    let dir = tempfile::tempdir().expect("tmp");
    let d = dir.path().to_str().expect("utf-8");
    let (code, _) = adv(&[
        "watch",
        d,
        "--interval",
        "0.01",
        "--count",
        "0",
        "--timeout",
        "18446744073709551615",
    ]);
    assert_eq!(code, Ok(0));
}
