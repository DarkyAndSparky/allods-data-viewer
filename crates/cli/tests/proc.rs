//! `adv proc` against a child process of the test (a child may always be read, whatever the
//! `ptrace_scope` of the system). Linux only: the Windows reader is not run by the tests.
#![cfg(target_os = "linux")]

use std::process::{Child, Command, Stdio};

fn adv(args: &[&str]) -> (Result<u8, String>, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = adv_cli::run_args(
        args.iter().map(|s| (*s).to_owned()).collect(),
        &mut out,
        &mut err,
    );
    (code, String::from_utf8_lossy(&out).into_owned())
}

struct Kill(Child);
impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn child() -> (Kill, String) {
    let c = Command::new("sleep")
        .arg("60")
        .stdout(Stdio::null())
        .spawn()
        .expect("sleep");
    let pid = c.id().to_string();
    // Wait until the program is loaded (the maps list its file).
    for _ in 0..100 {
        if std::fs::read_to_string(format!("/proc/{pid}/maps")).is_ok_and(|m| m.contains("sleep")) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    (Kill(c), pid)
}

#[test]
fn looks_at_a_process_and_copies_memory() {
    let (_guard, pid) = child();
    let (code, out) = adv(&["proc", "list", "--name", "SLEE"]);
    assert_eq!(code, Ok(0));
    assert!(
        out.lines().any(|l| l.starts_with(&format!("{pid}\t"))),
        "{out}"
    );

    let (code, mods) = adv(&["proc", "modules", &pid]);
    assert_eq!(code, Ok(0));
    assert!(mods.contains("sleep"), "{mods}");
    let (_, regions) = adv(&["proc", "regions", &pid, "--readable"]);
    assert!(regions.contains("r-x"), "{regions}");
    assert!(adv(&["proc", "threads", &pid]).1.contains(&pid));

    // The first bytes of the program file are the ELF header.
    let first = mods.lines().next().expect("a module");
    let base = first.split('\t').next().expect("address").to_owned();
    let (code, hex) = adv(&["proc", "read", &pid, &base, "16"]);
    assert_eq!(code, Ok(0));
    assert!(hex.contains("7f 45 4c 46"), "{hex}");
    assert!(hex.contains(".ELF"), "{hex}");

    let dir = tempfile::tempdir().expect("tmp");
    let raw = dir.path().join("m.bin");
    let raw_s = raw.to_str().expect("utf-8");
    let (code, msg) = adv(&["proc", "dump", &pid, "--module", "sleep", "-o", raw_s]);
    assert_eq!(code, Ok(0), "{msg}");
    assert_eq!(&std::fs::read(&raw).expect("dump")[..4], b"\x7fELF");
    // Never replaces without --overwrite.
    let (again, _) = adv(&["proc", "dump", &pid, "--module", "sleep", "-o", raw_s]);
    assert!(again.is_err());
    let dmp = dir.path().join("m.dmp");
    let dmp_s = dmp.to_str().expect("utf-8");
    let (code, _) = adv(&[
        "proc",
        "dump",
        &pid,
        "--module",
        "sleep",
        "--minidump",
        "-o",
        dmp_s,
    ]);
    assert_eq!(code, Ok(0));
    assert_eq!(&std::fs::read(&dmp).expect("dmp")[..4], b"MDMP");
    // The size limit.
    let (limit, _) = adv(&[
        "proc",
        "dump",
        &pid,
        "--all",
        "--limit-mib",
        "0",
        "-o",
        raw_s,
        "--overwrite",
    ]);
    assert!(limit.is_err());
    assert!(adv(&["proc", "dump", &pid]).0.is_err());

    let (code, s) = adv(&[
        "proc",
        "strings",
        &pid,
        "--module",
        "sleep",
        "--min-len",
        "4",
        "--limit",
        "5",
    ]);
    assert_eq!(code, Ok(0));
    assert!(s.lines().count() <= 5 && !s.is_empty(), "{s}");
    let (code, st) = adv(&["proc", "stack", &pid]);
    assert_eq!(code, Ok(0), "{st}");
    assert!(st.starts_with(&format!("thread {pid} stack")), "{st}");
    assert!(adv(&["proc", "modules", "4294967294"]).0.is_err());
}
