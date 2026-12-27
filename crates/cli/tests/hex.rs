//! `adv hex`: every command on a loose file and on a `.pak` entry, text and JSON, and the errors.

use std::io::Write;
use std::path::Path;

fn adv(args: &[&str]) -> (Result<u8, String>, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = adv_cli::run_args(
        args.iter().map(|s| (*s).to_owned()).collect(),
        &mut out,
        &mut err,
    );
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

fn ok(args: &[&str]) -> String {
    let (code, out, err) = adv(args);
    assert_eq!(code, Ok(0), "{args:?}: {err}{out}");
    out
}

fn sample(dir: &Path) -> std::path::PathBuf {
    let path = dir.join("sample.bin");
    let mut data = b"RIFFxxxx".to_vec();
    data.extend(b"hello world, hello\0\0");
    data.extend("Name".encode_utf16().flat_map(u16::to_le_bytes));
    data.extend([0, 0, 0x78, 0x56, 0x34, 0x12, 0, 0, 0x80, 0x3F]);
    data.extend(b"OggS");
    std::fs::write(&path, &data).expect("write");
    path
}

fn pak(dir: &Path, entry: &str, payload: &[u8]) -> std::path::PathBuf {
    let path = dir.join("t.pak");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&path).expect("create"));
    z.start_file(
        entry,
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
    )
    .expect("start");
    z.write_all(payload).expect("write");
    z.finish().expect("finish");
    path
}

#[test]
fn dump_shows_the_window_in_text_and_json() {
    let dir = tempfile::tempdir().expect("dir");
    let f = sample(dir.path());
    let f = f.to_str().expect("utf8");
    let text = ok(&["hex", "dump", f, "--offset", "0x8", "--length", "16"]);
    assert!(
        text.starts_with("00000008  68 65 6C 6C 6F 20 77 6F"),
        "{text}"
    );
    assert!(text.contains("|hello world, hel|"));
    let json: serde_json::Value = serde_json::from_str(&ok(&[
        "hex", "dump", f, "--length", "20", "--width", "8", "--json",
    ]))
    .expect("json");
    assert_eq!(json["rows"].as_array().map(Vec::len), Some(3));
    assert_eq!(json["rows"][0]["ascii"], "RIFFxxxx");
    assert_eq!(json["bytes"], 20);
    assert!(json["total"].as_u64().expect("total") > 20);
}

#[test]
fn find_reports_hex_and_text_matches_and_exits_1_without_any() {
    let dir = tempfile::tempdir().expect("dir");
    let f = sample(dir.path());
    let f = f.to_str().expect("utf8");
    let out = ok(&["hex", "find", f, "68 65 6C 6C 6F"]);
    assert!(
        out.contains("0x00000008") && out.contains("0x00000015"),
        "{out}"
    );
    assert!(out.contains("2 match(es)"));
    assert!(ok(&["hex", "find", f, "Name", "--text", "utf16le"]).contains("1 match(es)"));
    assert!(ok(&["hex", "find", f, "6F ?? 77", "--limit", "5"]).contains("1 match(es)"));
    let (code, out, _) = adv(&["hex", "find", f, "FF FF FF FF"]);
    assert_eq!(code, Ok(1));
    assert!(out.contains("0 match(es)"));
    let json: serde_json::Value = serde_json::from_str(&ok(&[
        "hex", "find", f, "hello", "--text", "ascii", "--limit", "1", "--json",
    ]))
    .expect("json");
    assert_eq!(json["matches"][0]["offset"], 8);
    assert_eq!(json["limited"], true);
}

#[test]
fn bad_patterns_and_numbers_are_named() {
    let dir = tempfile::tempdir().expect("dir");
    let f = sample(dir.path());
    let f = f.to_str().expect("utf8");
    assert!(
        adv(&["hex", "find", f, "ABC"])
            .0
            .is_err_and(|e| e.contains("odd"))
    );
    assert!(adv(&["hex", "find", f, "é", "--text", "ascii"]).0.is_err());
    assert!(
        adv(&["hex", "find", f, "a", "--text", "latin1"])
            .0
            .is_err_and(|e| e.contains("unknown encoding"))
    );
    let (code, _, err) = adv(&["hex", "dump", f, "--offset", "zz"]);
    assert_eq!(code, Ok(2));
    assert!(err.contains("not a number"), "{err}");
}

#[test]
fn strings_entropy_histogram_and_sigs() {
    let dir = tempfile::tempdir().expect("dir");
    let f = sample(dir.path());
    let f = f.to_str().expect("utf8");
    let s = ok(&["hex", "strings", f, "--utf16"]);
    assert!(
        s.contains("hello world, hello") && s.contains("UTF-16LE") && s.contains("Name"),
        "{s}"
    );
    assert!(!ok(&["hex", "strings", f]).contains("UTF-16LE"));
    let e: serde_json::Value =
        serde_json::from_str(&ok(&["hex", "entropy", f, "--block", "16", "--json"])).expect("json");
    assert!(e["entropy"].as_f64().expect("entropy") > 1.0);
    assert!(e["blocks"].as_array().expect("blocks").len() >= 3);
    // a small `--max-blocks` raises the block size instead of cutting the file off
    let few: serde_json::Value = serde_json::from_str(&ok(&[
        "hex",
        "entropy",
        f,
        "--block",
        "1",
        "--max-blocks",
        "4",
        "--json",
    ]))
    .expect("json");
    assert_eq!(few["blocks"].as_array().map(Vec::len), Some(4));
    assert!(few["block"].as_u64().expect("block") > 1);
    let h = ok(&["hex", "histogram", f, "--top", "2"]);
    assert!(
        h.contains("printable") && h.contains("most common bytes:"),
        "{h}"
    );
    let sigs = ok(&["hex", "sigs", f]);
    assert!(
        sigs.contains("start: RIFF container") && sigs.contains("Ogg container"),
        "{sigs}"
    );
}

#[test]
fn regex_find_and_carve() {
    let dir = tempfile::tempdir().expect("dir");
    let mut data = b"..ID=042..id=7..".to_vec();
    let start = data.len();
    data.extend(b"\x89PNG\r\n\x1a\n");
    for (kind, n) in [(b"IHDR", 13usize), (b"IEND", 0)] {
        data.extend((n as u32).to_be_bytes());
        data.extend(kind);
        data.extend(vec![0u8; n + 4]);
    }
    data.extend(b"tail");
    let file = dir.path().join("blob.bin");
    std::fs::write(&file, &data).expect("write");
    let f = file.to_str().expect("utf8");

    let json: serde_json::Value =
        serde_json::from_str(&ok(&["hex", "find", f, r"ID=\d+", "--regex", "--json"]))
            .expect("json");
    assert_eq!(json["matches"][0]["offset"], 2);
    assert_eq!(json["matches"][0]["len"], 6);
    assert_eq!(json["matches"].as_array().expect("list").len(), 1);
    let both = ok(&["hex", "find", f, "id=", "--regex", "-i"]);
    assert!(both.contains("2 match(es)"), "{both}");
    assert!(adv(&["hex", "find", f, "(", "--regex"]).0.is_err());
    assert_eq!(adv(&["hex", "find", f, "nomatch", "--regex"]).0, Ok(1));

    let list = ok(&["hex", "carve", f]);
    assert!(
        list.contains("PNG image") && list.contains("nothing written"),
        "{list}"
    );
    let out = dir.path().join("pieces");
    let o = out.to_str().expect("utf8");
    ok(&["hex", "carve", f, "-o", o]);
    let piece = out.join(format!("0001_{start:08X}.png"));
    let bytes = std::fs::read(&piece).expect("piece");
    assert!(bytes.starts_with(b"\x89PNG"));
    assert_eq!(&bytes[..], &data[start..data.len() - 4]);
    // a second run refuses to replace, --overwrite allows it
    assert!(adv(&["hex", "carve", f, "-o", o]).0.is_err());
    ok(&["hex", "carve", f, "-o", o, "--overwrite"]);
    let missing = dir.path().join("missing.bin");
    assert!(
        adv(&["hex", "carve", missing.to_str().expect("utf8")])
            .0
            .is_err()
    );
}

#[test]
fn template_names_the_fields_of_a_file() {
    let dir = tempfile::tempdir().expect("dir");
    let data = dir.path().join("t.bin");
    std::fs::write(&data, [b'A', b'D', b'V', b'!', 2, 0, 7, 9]).expect("write");
    let tpl = dir.path().join("t.json");
    std::fs::write(
        &tpl,
        r#"{ "name": "T", "fields": [ { "name": "magic", "type": "string", "len": 4 },
            { "name": "n", "type": "u16" },
            { "name": "v", "type": "array", "count": "n", "of": { "type": "u8" } } ] }"#,
    )
    .expect("write");
    let (d, t) = (data.to_str().expect("utf8"), tpl.to_str().expect("utf8"));
    let json: serde_json::Value =
        serde_json::from_str(&ok(&["hex", "template", d, "-t", t, "--json"])).expect("json");
    assert_eq!(json["name"], "T");
    let f = json["fields"].as_array().expect("fields");
    assert!(f.iter().any(|x| x["path"] == "v[1]" && x["offset"] == 7));
    assert!(ok(&["hex", "template", d, "-t", t]).contains("magic"));
    // a template that runs past the end still prints the fields before it, and exits 1
    std::fs::write(&data, [b'A', b'D', b'V', b'!', 9, 0, 7]).expect("write");
    let (code, out, err) = adv(&["hex", "template", d, "-t", t]);
    assert_eq!(code, Ok(1), "{err}");
    assert!(out.contains("magic") && out.contains("needs"), "{out}{err}");
    // a built-in template over a zlib texture resource: laid out after inflating
    {
        use std::io::Write as _;
        let mut raw = Vec::new();
        for (mip, n) in [(1i32, 4u32), (0, 16)] {
            raw.extend(mip.to_le_bytes());
            raw.extend(n.to_le_bytes());
            raw.extend(vec![7u8; n as usize]);
        }
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(&raw).expect("deflate");
        let tex = dir.path().join("x.(Texture).bin");
        std::fs::write(&tex, z.finish().expect("zlib")).expect("write");
        let json: serde_json::Value = serde_json::from_str(&ok(&[
            "hex",
            "template",
            tex.to_str().expect("utf8"),
            "--builtin",
            "texture",
            "--json",
        ]))
        .expect("json");
        assert_eq!(json["inflated"], true);
        assert!(
            json["fields"]
                .as_array()
                .expect("fields")
                .iter()
                .any(|f| f["path"] == "mips[1].pixels" && f["len"] == 16)
        );
        assert!(adv(&["hex", "template", d, "--builtin", "nope"]).0.is_err());
        // `d` is plain data no rule fits; the texture picks itself by its bytes
        let msg = adv(&["hex", "template", d])
            .0
            .expect_err("no template fits");
        assert!(msg.contains("no built-in template fits"), "{msg}");
        let auto = ok(&["hex", "template", tex.to_str().expect("utf8")]);
        assert!(auto.contains("# template texture"), "{auto}");
        assert!(auto.contains("mips[1].pixels"), "{auto}");
    }
    // a broken template is an error, not an exit code
    std::fs::write(&tpl, "{").expect("write");
    assert!(adv(&["hex", "template", d, "-t", t]).0.is_err());
}

#[test]
fn inspect_sum_and_extract() {
    let dir = tempfile::tempdir().expect("dir");
    let f = sample(dir.path());
    let fs = f.to_str().expect("utf8");
    let size = std::fs::metadata(&f).expect("meta").len();
    let at = size - 12; // the 78 56 34 12 word
    let at = format!("{at}");
    let json: serde_json::Value =
        serde_json::from_str(&ok(&["hex", "inspect", fs, "--at", &at, "--json"])).expect("json");
    let u32row = json["values"]
        .as_array()
        .expect("values")
        .iter()
        .find(|v| v["type"] == "u32")
        .expect("u32");
    assert_eq!(u32row["little"], "305419896");
    assert!(
        adv(&["hex", "inspect", fs, "--at", "99999"])
            .0
            .is_err_and(|e| e.contains("outside the window"))
    );
    let sum = ok(&["hex", "sum", fs, "--length", "9"]);
    assert!(sum.contains("bytes:   9"), "{sum}");
    let crc = adv_core::hexlab::crc32(&std::fs::read(&f).expect("read")[..9]);
    assert!(sum.contains(&format!("{crc:08X}")));
    assert!(
        sum.contains("md5:     ") && sum.contains("sha256:  "),
        "{sum}"
    );
    let out = dir.path().join("cut.bin");
    let outs = out.to_str().expect("utf8");
    ok(&[
        "hex", "extract", fs, "--offset", "8", "--length", "5", "-o", outs,
    ]);
    assert_eq!(std::fs::read(&out).expect("cut"), b"hello");
    assert!(
        adv(&["hex", "extract", fs, "-o", outs])
            .0
            .is_err_and(|e| e.contains("--overwrite"))
    );
    ok(&[
        "hex",
        "extract",
        fs,
        "--offset",
        "8",
        "--length",
        "3",
        "-o",
        outs,
        "--overwrite",
    ]);
    assert_eq!(std::fs::read(&out).expect("cut"), b"hel");
}

#[test]
fn diff_lists_the_runs_and_exits_1_when_inputs_differ() {
    let dir = tempfile::tempdir().expect("dir");
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    std::fs::write(&a, b"abcdefgh").expect("write");
    std::fs::write(&b, b"abXYefgh").expect("write");
    let (code, out, _) = adv(&[
        "hex",
        "diff",
        a.to_str().expect("utf8"),
        b.to_str().expect("utf8"),
    ]);
    assert_eq!(code, Ok(1));
    assert!(
        out.contains("0x00000002") && out.contains("2 byte(s)") && out.contains("1 difference(s)"),
        "{out}"
    );
    let (code, out, _) = adv(&[
        "hex",
        "diff",
        a.to_str().expect("utf8"),
        a.to_str().expect("utf8"),
    ]);
    assert_eq!(code, Ok(0));
    assert!(out.contains("0 difference(s)"));
}

#[test]
fn pak_entries_are_read_decoded_and_missing_ones_are_named() {
    let dir = tempfile::tempdir().expect("dir");
    let p = pak(dir.path(), "a/b.bin", b"0123456789ABCDEF");
    let ps = p.to_str().expect("utf8");
    let out = ok(&[
        "hex", "dump", ps, "--entry", "a/b.bin", "--offset", "4", "--length", "6",
    ]);
    assert!(out.starts_with("00000004  34 35 36 37 38 39"), "{out}");
    let err = adv(&["hex", "dump", ps, "--entry", "nope"])
        .0
        .expect_err("missing entry");
    assert!(err.contains("no entry"), "{err}");
    let (code, _, _) = adv(&[
        "hex",
        "diff",
        ps,
        ps,
        "--entry-a",
        "a/b.bin",
        "--entry-b",
        "a/b.bin",
    ]);
    assert_eq!(code, Ok(0));
}

#[test]
fn a_window_over_the_size_limit_is_refused_and_a_short_window_is_fine() {
    let dir = tempfile::tempdir().expect("dir");
    let f = sample(dir.path());
    let f = f.to_str().expect("utf8");
    let err = adv(&["hex", "strings", f, "--max-size", "10"])
        .0
        .expect_err("too big");
    assert!(err.contains("--max-size"), "{err}");
    assert!(
        adv(&["hex", "strings", f, "--max-size", "10", "--length", "10"])
            .0
            .is_ok()
    );
    // an offset past the end is an empty window, not an error
    assert!(ok(&["hex", "dump", f, "--offset", "999999"]).is_empty());
}

#[test]
fn patch_inserts_and_deletes_bytes_in_a_copy() {
    let dir = tempfile::tempdir().expect("tmp");
    let src = dir.path().join("g.bin");
    std::fs::write(&src, [1u8, 2, 3, 4, 5, 6]).expect("write");
    let s = src.to_str().expect("utf8");
    let out = ok(&[
        "hex", "patch", s, "--delete", "0:2", "--insert", "2=AABB", "--set", "0=FF",
    ]);
    assert!(
        out.contains("6 byte(s)") && out.contains("3 edit(s)"),
        "{out}"
    );
    // delete 1 2 -> 3 4 5 6; insert before offset 2 -> 3 4 AA BB 5 6; set offset 0 -> FF 4 AA BB 5 6
    assert_eq!(
        std::fs::read(dir.path().join("g_chg.bin")).expect("copy"),
        [0xFF, 4, 0xAA, 0xBB, 5, 6]
    );
    assert_eq!(std::fs::read(&src).expect("orig"), [1u8, 2, 3, 4, 5, 6]);
    assert!(
        adv(&["hex", "patch", s, "-o", "n.bin"]).0.is_err(),
        "no operation"
    );
    assert!(
        adv(&["hex", "patch", s, "--delete", "5:9", "-o", "n.bin"])
            .0
            .is_err()
    );
}

#[test]
fn patch_writes_a_changed_copy_and_never_the_original() {
    let dir = tempfile::tempdir().expect("tmp");
    let src = dir.path().join("m.bin");
    std::fs::write(&src, [0u8; 8]).expect("write");
    let s = src.to_str().expect("utf8");
    let out = ok(&["hex", "patch", s, "--set", "0x2=DEAD", "--set", "7=FF"]);
    assert!(
        out.contains("m_chg.bin") && out.contains("2 edit(s)"),
        "{out}"
    );
    assert_eq!(
        std::fs::read(dir.path().join("m_chg.bin")).expect("copy"),
        [0, 0, 0xDE, 0xAD, 0, 0, 0, 0xFF]
    );
    assert_eq!(std::fs::read(&src).expect("orig"), [0u8; 8]);
    // an existing copy is refused, the size cannot change, the original cannot be the target
    assert!(adv(&["hex", "patch", s, "--set", "0=01"]).0.is_err());
    assert!(
        adv(&["hex", "patch", s, "--set", "7=0102", "-o", "x.bin"])
            .0
            .is_err()
    );
    assert!(
        adv(&["hex", "patch", s, "--set", "0=01", "-o", s, "--overwrite"])
            .0
            .is_err()
    );
    assert_eq!(std::fs::read(&src).expect("orig"), [0u8; 8]);
}
