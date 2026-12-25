//! `adv manifest`, `adv doctor --manifest` and `adv hex sum --compare`.

use std::path::Path;

fn adv(args: &[&str]) -> (Result<u8, String>, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = adv_cli::run_args(
        args.iter().map(|s| (*s).to_owned()).collect(),
        &mut out,
        &mut err,
    );
    (code, String::from_utf8_lossy(&out).into_owned())
}

fn p(path: &Path) -> &str {
    path.to_str().expect("utf-8 path")
}

#[test]
fn manifest_create_check_and_doctor() {
    let dir = tempfile::tempdir().expect("tmp");
    let client = dir.path().join("client");
    std::fs::create_dir_all(client.join("data")).expect("dir");
    std::fs::write(client.join("data/a.bin"), b"abc").expect("write");
    std::fs::write(client.join("game.version"), b"7.0.00.76").expect("write");
    let list = dir.path().join("list.json");

    let (code, out) = adv(&["manifest", "create", p(&client), "-o", p(&list)]);
    assert_eq!(code, Ok(0), "{out}");
    assert!(out.starts_with("2 files, 12 bytes"), "{out}");
    let (code, _) = adv(&["manifest", "create", p(&client), "-o", p(&list)]);
    assert!(
        code.is_err(),
        "an existing manifest is not replaced without --overwrite"
    );
    assert_eq!(
        adv(&[
            "manifest",
            "create",
            p(&client),
            "-o",
            p(&list),
            "--overwrite"
        ])
        .0,
        Ok(0)
    );

    let (code, out) = adv(&["manifest", "check", p(&client), p(&list)]);
    assert_eq!(code, Ok(0), "{out}");
    assert!(
        out.contains("2 ok, 0 changed, 0 missing, 0 extra: all files match"),
        "{out}"
    );

    std::fs::write(client.join("data/a.bin"), b"abd").expect("same size");
    std::fs::write(client.join("new.txt"), b"x").expect("extra");
    let (code, out) = adv(&["manifest", "check", p(&client), p(&list), "--json"]);
    assert_eq!(code, Ok(1), "{out}");
    let doc: serde_json::Value = serde_json::from_str(&out).expect("json");
    assert_eq!(doc["schema"], 1);
    assert_eq!(doc["changed"], serde_json::json!(["data/a.bin"]));
    assert_eq!(doc["extra"], serde_json::json!(["new.txt"]));
    assert_eq!(doc["match"], false);

    let (code, out) = adv(&["doctor", p(&client), "--manifest", p(&list)]);
    assert_eq!(
        code,
        Ok(2),
        "a failed manifest check fails the diagnostics: {out}"
    );
    assert!(
        out.contains("manifest") && out.contains("1 changed"),
        "{out}"
    );
    let (code, out) = adv(&[
        "doctor",
        p(&client),
        "--manifest",
        p(&dir.path().join("none.json")),
    ]);
    assert_eq!(code, Ok(2), "{out}");
}

#[test]
fn hex_sum_compare_reports_each_value() {
    let dir = tempfile::tempdir().expect("tmp");
    let (a, b, c) = (
        dir.path().join("a.bin"),
        dir.path().join("b.bin"),
        dir.path().join("c.bin"),
    );
    std::fs::write(&a, b"same bytes").expect("write");
    std::fs::write(&b, b"same bytes").expect("write");
    std::fs::write(&c, b"same bytez").expect("write");

    let (code, out) = adv(&["hex", "sum", p(&a), "--compare", p(&b)]);
    assert_eq!(code, Ok(0), "{out}");
    assert_eq!(out.matches("same").count(), 5, "{out}");
    let (code, out) = adv(&["hex", "sum", p(&a), "--compare", p(&c), "--json"]);
    assert_eq!(code, Ok(1), "{out}");
    let doc: serde_json::Value = serde_json::from_str(&out).expect("json");
    assert_eq!(doc["match"], false);
    assert_eq!(doc["sums"]["bytes"]["match"], true);
    assert_eq!(doc["sums"]["sha256"]["match"], false);
    // a window narrower than the difference compares equal
    let (code, _) = adv(&["hex", "sum", p(&a), "--compare", p(&c), "--length", "9"]);
    assert_eq!(code, Ok(0));
}
