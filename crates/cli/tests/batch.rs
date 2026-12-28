//! `adv batch`: steps run in order, stop at the first failure unless told otherwise.

fn run(args: &[&str]) -> (Option<i32>, String) {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_adv"))
        .args(args)
        .output()
        .expect("run");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn batch_runs_steps_in_order_and_stops_on_failure() {
    let dir = tempfile::tempdir().expect("tmp");
    let data = dir.path().join("a.bin");
    std::fs::write(&data, b"hello world").expect("write");
    let plan = dir.path().join("plan.json");
    let json = serde_json::json!({
        "vars": {"F": data.to_str().expect("utf-8")},
        "steps": [
            {"name": "sums", "args": ["hex", "sum", "${F}"]},
            ["hex", "dump", "${F}.missing"],
            ["hex", "sum", "${F}"]
        ]
    });
    std::fs::write(&plan, json.to_string()).expect("write");
    let p = plan.to_str().expect("utf-8");
    let (code, out) = run(&["batch", p]);
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("[1/3] sums") && out.contains("[2/3] hex dump"),
        "{out}"
    );
    assert!(
        out.contains("Stopped at step 2 of 3") && !out.contains("[3/3]"),
        "{out}"
    );
    let (code, out) = run(&["batch", p, "--keep-going"]);
    assert_eq!(code, Some(1));
    assert!(
        out.contains("[3/3]") && out.contains("3 step(s), 1 failed"),
        "{out}"
    );
    let (code, out) = run(&["batch", p, "--dry-run"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("adv hex sum") && !out.contains("->"), "{out}");
}
