//! End to end smoke tests for the compiled binary.

use std::process::Command;

fn adv() -> Command {
    Command::new(env!("CARGO_BIN_EXE_adv"))
}

#[test]
fn prints_version_line_without_arguments() {
    let output = adv().output().expect("failed to run adv");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.starts_with(&format!("Allods Data Viewer {}", env!("CARGO_PKG_VERSION"))),
        "unexpected output: {stdout}"
    );
}

#[test]
fn version_flag_works() {
    let output = adv().arg("--version").output().expect("failed to run adv");

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn unknown_flag_fails() {
    let output = adv()
        .arg("--no-such-flag")
        .output()
        .expect("failed to run adv");

    assert!(!output.status.success());
}

mod pak_commands {
    use std::io::Write;
    use std::process::Command;

    fn adv() -> Command {
        Command::new(env!("CARGO_BIN_EXE_adv"))
    }

    fn make_pak(dir: &std::path::Path) -> std::path::PathBuf {
        let path = dir.join("t.pak");
        let mut zw = zip::ZipWriter::new(std::fs::File::create(&path).expect("create"));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zw.start_file("a/one.txt", opts).expect("start");
        zw.write_all(b"one").expect("write");
        zw.start_file("two.bin", opts).expect("start");
        zw.write_all(b"22").expect("write");
        zw.finish().expect("finish");
        path
    }

    #[test]
    fn tree_shows_directories_and_kinds() {
        let dir = tempfile::tempdir().expect("tmp");
        let pak = make_pak(dir.path());
        let out = adv().arg("tree").arg(&pak).output().expect("run");
        assert!(out.status.success());
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(text.contains("a/  (1 files)"), "{text}");
        assert!(text.contains("  one.txt  [text]"), "{text}");
        assert!(text.contains("two.bin  [other]"), "{text}");

        let out = adv()
            .arg("tree")
            .arg(&pak)
            .args(["--dir", "nope"])
            .output()
            .expect("run");
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("no such directory"));
    }

    #[test]
    fn list_info_and_extract_work() {
        let dir = tempfile::tempdir().expect("tmp");
        let pak = make_pak(dir.path());

        let out = adv().arg("list").arg(&pak).output().expect("run");
        assert!(out.status.success());
        assert_eq!(String::from_utf8_lossy(&out.stdout), "a/one.txt\ntwo.bin\n");

        let out = adv().arg("info").arg(&pak).output().expect("run");
        assert!(String::from_utf8_lossy(&out.stdout).contains("Entries: 2"));

        let dest = dir.path().join("out");
        let out = adv()
            .arg("extract")
            .arg(&pak)
            .arg("-o")
            .arg(&dest)
            .args(["--filter", "*.txt"])
            .output()
            .expect("run");
        assert!(out.status.success());
        assert_eq!(std::fs::read(dest.join("a/one.txt")).expect("read"), b"one");
        assert!(!dest.join("two.bin").exists());

        let again = adv()
            .arg("extract")
            .arg(&pak)
            .arg("-o")
            .arg(&dest)
            .output()
            .expect("run");
        assert_eq!(
            again.status.code(),
            Some(2),
            "existing files give partial success"
        );
    }

    #[test]
    fn verify_and_json_work() {
        let dir = tempfile::tempdir().expect("tmp");
        let pak = make_pak(dir.path());
        let out = adv().arg("verify").arg(dir.path()).output().expect("run");
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stdout).contains("Verified: 2, problems: 0"));

        let out = adv()
            .args(["list", "--json"])
            .arg(&pak)
            .output()
            .expect("run");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("\"schema\": 1") && text.contains("a/one.txt"));
        let out = adv()
            .args(["info", "--json"])
            .arg(&pak)
            .output()
            .expect("run");
        assert!(String::from_utf8_lossy(&out.stdout).contains("\"entries\": 2"));

        let mut bytes = std::fs::read(&pak).expect("read");
        let pos = bytes.windows(5).position(|w| w == b"onePK").expect("find");
        bytes[pos] ^= 0xFF;
        std::fs::write(&pak, bytes).expect("write");
        let out = adv().arg("verify").arg(&pak).output().expect("run");
        assert_eq!(out.status.code(), Some(1));
    }

    #[test]
    fn missing_file_is_an_error() {
        let out = adv().args(["info", "no-such.pak"]).output().expect("run");
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("error:"));
    }

    #[test]
    fn skipped_entries_exit_2_in_text_and_json() {
        use std::io::Write;
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("t.pak");
        let mut zw = zip::ZipWriter::new(std::fs::File::create(&path).expect("create"));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zw.start_file("ok.txt", opts).expect("start");
        zw.write_all(b"ok").expect("write");
        // A name that `VPath` rejects, so the entry is listed in `skipped`.
        zw.start_file("../evil.txt", opts).expect("start");
        zw.write_all(b"evil").expect("write");
        zw.finish().expect("finish");

        let out = adv().args(["info"]).arg(&path).output().expect("run");
        assert_eq!(out.status.code(), Some(2), "text mode must match --json");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("Skipped: 1"), "{text}");

        let out = adv()
            .args(["info", "--json"])
            .arg(&path)
            .output()
            .expect("run");
        assert_eq!(out.status.code(), Some(2));

        let out = adv()
            .args(["info"])
            .arg(make_pak(dir.path()))
            .output()
            .expect("run");
        assert_eq!(out.status.code(), Some(0), "a clean pak is exit 0");
    }
}

mod loc_commands {
    use std::process::Command;

    fn adv() -> Command {
        Command::new(env!("CARGO_BIN_EXE_adv"))
    }

    /// Minimal layout 2 payload with the given texts (see docs/formats/loc.md).
    fn v2(texts: &[&str]) -> Vec<u8> {
        let mut area = Vec::new();
        let mut desc = Vec::new();
        for t in texts {
            desc.push((t.encode_utf16().count() as u64, area.len() as u64));
            let mut s: Vec<u8> = t.encode_utf16().flat_map(u16::to_le_bytes).collect();
            s.extend_from_slice(&[0, 0]);
            while !s.len().is_multiple_of(8) {
                s.push(0);
            }
            area.extend_from_slice(&s);
        }
        let mut out = Vec::new();
        out.extend_from_slice(&0x2689_119Fu64.to_le_bytes());
        out.extend_from_slice(&((texts.len() * 2) as u64).to_le_bytes());
        for (l, o) in desc {
            out.extend_from_slice(&l.to_le_bytes());
            out.extend_from_slice(&o.to_le_bytes());
        }
        out.extend_from_slice(&[0u8; 12]);
        out.extend_from_slice(&area);
        out
    }

    #[test]
    fn dump_and_search() {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("t.loc");
        std::fs::write(&file, v2(&["Hello, \"world\"", "Камень"])).expect("write");
        let adv = || Command::new(env!("CARGO_BIN_EXE_adv"));

        let out = adv()
            .args(["loc", "dump"])
            .arg(&file)
            .output()
            .expect("run");
        assert!(out.status.success());
        let text = String::from_utf8(out.stdout).expect("utf8");
        assert_eq!(
            text,
            "id,key,text\r\n0,,\"Hello, \"\"world\"\"\"\r\n1,,Камень\r\n"
        );

        let out = adv()
            .args(["loc", "dump", "--format", "json"])
            .arg(&file)
            .output()
            .expect("run");
        assert!(String::from_utf8_lossy(&out.stdout).contains("\"layout\": \"V2\""));

        let out = adv()
            .arg("search")
            .arg(dir.path())
            .arg("КАМЕНЬ")
            .output()
            .expect("run");
        assert!(String::from_utf8_lossy(&out.stdout).contains("Камень"));

        let bad = dir.path().join("bad.loc");
        std::fs::write(&bad, b"garbage garbage garbage").expect("write");
        let out = adv().args(["loc", "dump"]).arg(&bad).output().expect("run");
        assert_eq!(out.status.code(), Some(1));
    }

    #[test]
    fn dump_of_a_pak_names_the_archive() {
        use std::io::Write;
        let dir = tempfile::tempdir().expect("tmp");
        let pak = dir.path().join("t.pak");
        let mut zw = zip::ZipWriter::new(std::fs::File::create(&pak).expect("create"));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zw.start_file("texts.loc", opts).expect("start");
        zw.write_all(&v2(&["inside"]).len().to_le_bytes())
            .expect("write");
        zw.finish().expect("finish");

        let out = adv().args(["loc", "dump"]).arg(&pak).output().expect("run");
        assert_eq!(out.status.code(), Some(1));
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("this is a .pak archive"), "{err}");
        assert!(err.contains("--entry"), "{err}");
    }

    #[test]
    fn dump_to_an_existing_file_needs_overwrite() {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("t.loc");
        std::fs::write(&file, v2(&["one"])).expect("write");
        let out = dir.path().join("out.csv");
        let adv = || Command::new(env!("CARGO_BIN_EXE_adv"));

        let ok = adv()
            .args(["loc", "dump", "-o"])
            .arg(&out)
            .arg(&file)
            .output()
            .expect("run");
        assert!(
            ok.status.success(),
            "{}",
            String::from_utf8_lossy(&ok.stderr)
        );
        let first = std::fs::read(&out).expect("read");

        let refused = adv()
            .args(["loc", "dump", "-o"])
            .arg(&out)
            .arg(&file)
            .output()
            .expect("run");
        assert_eq!(refused.status.code(), Some(1));
        let err = String::from_utf8_lossy(&refused.stderr);
        assert!(
            err.contains("already exists") && err.contains("--overwrite"),
            "{err}"
        );
        assert_eq!(std::fs::read(&out).expect("read"), first, "not touched");

        let replaced = adv()
            .args(["loc", "dump", "-o"])
            .arg(&out)
            .arg("--overwrite")
            .arg(&file)
            .output()
            .expect("run");
        assert!(
            replaced.status.success(),
            "{}",
            String::from_utf8_lossy(&replaced.stderr)
        );
    }
}

mod tex_commands {
    use std::process::Command;

    pub fn bin(levels: &[(i32, &[u8])]) -> Vec<u8> {
        let mut v = Vec::new();
        for (id, d) in levels {
            v.extend_from_slice(&id.to_le_bytes());
            v.extend_from_slice(&(d.len() as i32).to_le_bytes());
            v.extend_from_slice(d);
        }
        v
    }

    #[test]
    fn info_and_convert() {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("T.(Texture).bin");
        // level 1 of an 8x8 DXT1 texture (4x4 pixels = one block) and level 0 sibling
        std::fs::write(&file, bin(&[(1, &[0, 0xF8, 0, 0, 0, 0, 0, 0])])).expect("write");
        let hi = dir.path().join("T.(Texture).hi.bin");
        std::fs::write(&hi, bin(&[(0, &[0u8; 32])])).expect("write");
        let adv = || Command::new(env!("CARGO_BIN_EXE_adv"));

        let out = adv()
            .args(["tex", "info"])
            .arg(&file)
            .output()
            .expect("run");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("Levels: 2") && text.contains("mip  0: 32 bytes"));

        let png = dir.path().join("o.png");
        let out = adv()
            .args(["tex", "convert", "--size", "8x8", "--dxt", "1", "-o"])
            .arg(&png)
            .arg(&file)
            .output()
            .expect("run");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(&std::fs::read(&png).expect("read")[..4], b"\x89PNG");

        let dds = dir.path().join("o.dds");
        let out = adv()
            .args([
                "tex", "convert", "--size", "8x8", "--dxt", "1", "--format", "dds", "-o",
            ])
            .arg(&dds)
            .arg(&file)
            .output()
            .expect("run");
        assert!(out.status.success());
        assert_eq!(std::fs::read(&dds).expect("read").len(), 128 + 32 + 8);

        let out = adv()
            .args(["tex", "convert", "--size", "16x16", "--dxt", "1", "-o"])
            .arg(&png)
            .arg(&file)
            .output()
            .expect("run");
        assert_eq!(out.status.code(), Some(1), "wrong size must fail");
    }
}

mod audio_commands {
    use std::process::Command;

    /// Smallest FSB5 with one 48 kHz mono stream named "Hello".
    fn fsb() -> Vec<u8> {
        let bits: u64 = (9 << 1) | (48_000u64 << 34);
        let mut names = 4u32.to_le_bytes().to_vec();
        names.extend_from_slice(b"Hello\0");
        let mut out = b"FSB5".to_vec();
        for v in [1u32, 1, 8, names.len() as u32, 0, 15] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.resize(60, 0);
        out.extend_from_slice(&bits.to_le_bytes());
        out.extend_from_slice(&names);
        out
    }

    #[test]
    fn list_and_export_errors() {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("a.fsb");
        std::fs::write(&file, fsb()).expect("write");
        let adv = || Command::new(env!("CARGO_BIN_EXE_adv"));

        let out = adv()
            .args(["audio", "list"])
            .arg(&file)
            .output()
            .expect("run");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(text.contains("Streams: 1") && text.contains("48000 Hz") && text.contains("Hello"));
        assert!(
            text.contains("codec mode 15 (Vorbis)"),
            "the codec must be named, not just numbered: {text}"
        );

        let out = adv()
            .args(["audio", "export", "--vgmstream", "no-such-tool-xyz", "-o"])
            .arg(dir.path().join("o"))
            .arg(&file)
            .output()
            .expect("run");
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("cannot run"));
        assert!(!dir.path().join("o/.adv-bank.tmp.fsb").exists());

        // The built-in decoder reports a stream it cannot decode and exits with 1.
        let out = adv()
            .env_remove("ADV_VGMSTREAM")
            .args(["audio", "export", "-o"])
            .arg(dir.path().join("o2"))
            .arg(&file)
            .output()
            .expect("run");
        assert_eq!(out.status.code(), Some(1));
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("stream 1") && err.contains("Vorbis"), "{err}");

        // Without -o the folder goes into the work folder (ADV_WORK_DIR, else the saved one).
        let work = dir.path().join("work");
        let out = adv()
            .env_remove("ADV_VGMSTREAM")
            .env("ADV_WORK_DIR", &work)
            .args(["audio", "export"])
            .arg(&file)
            .output()
            .expect("run");
        assert_eq!(out.status.code(), Some(1));
        let stem = file.file_stem().unwrap().to_string_lossy().into_owned();
        assert!(work.join(format!("{stem}_wav")).is_dir());

        std::fs::write(&file, b"junk junk junk").expect("write");
        let out = adv()
            .args(["audio", "list"])
            .arg(&file)
            .output()
            .expect("run");
        assert_eq!(out.status.code(), Some(1));
    }

    #[test]
    fn scan_counts_banks_in_files_and_archives() {
        use std::io::Write;
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("loose.fsb"), fsb()).expect("write");
        let pak = dir.path().join("t.pak");
        let mut zw = zip::ZipWriter::new(std::fs::File::create(&pak).expect("create"));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zw.start_file("SFX/x.bsb", opts).expect("start");
        zw.write_all(&fsb()).expect("write");
        zw.finish().expect("finish");
        std::fs::write(dir.path().join("junk.fsb"), b"not a bank").expect("write");

        let out = Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["audio", "scan", "--json"])
            .arg(dir.path())
            .output()
            .expect("run");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let doc: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
        assert_eq!(doc["banks"], 2, "{doc}");
        assert_eq!(doc["streams"], 2, "{doc}");
        assert_eq!(doc["error_count"], 1, "the junk file is an error: {doc}");
        assert!(doc["archives"].as_u64().expect("archives") >= 1);
        let modes = doc["modes"].as_array().expect("modes");
        assert_eq!(modes.len(), 1, "{doc}");
        assert!(
            modes[0]["mode"]
                .as_str()
                .expect("mode")
                .contains("FSB5 mode 15"),
            "{doc}"
        );

        // The text table names the same counts.
        let out = Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["audio", "scan"])
            .arg(dir.path())
            .output()
            .expect("run");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            text.contains("banks: 2") && text.contains("streams: 2"),
            "{text}"
        );
        assert!(text.contains("FSB5 mode 15 (Vorbis)"), "{text}");
    }

    #[test]
    fn size_and_format_come_from_the_xdb() {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("U.(UITexture).bin");
        std::fs::write(
            &file,
            super::tex_commands::bin(&[(0, &[0, 0xF8, 0, 0, 0, 0, 0, 0].repeat(4))]),
        )
        .expect("write");
        std::fs::write(
            dir.path().join("U.(UITexture).xdb"),
            "<UITexture><mipsNumber>1</mipsNumber><type>DXT1</type><width>8</width><height>8</height><realWidth>5</realWidth><realHeight>3</realHeight></UITexture>",
        )
        .expect("write");
        let adv = || Command::new(env!("CARGO_BIN_EXE_adv"));
        let png = dir.path().join("o.png");
        let out = adv()
            .args(["tex", "convert", "--crop", "-o"])
            .arg(&png)
            .arg(&file)
            .output()
            .expect("run");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let data = std::fs::read(&png).expect("read");
        assert_eq!(&data[16..24], &[0, 0, 0, 5, 0, 0, 0, 3], "cropped to 5x3");

        let info = adv()
            .args(["tex", "info"])
            .arg(&file)
            .output()
            .expect("run");
        assert!(String::from_utf8_lossy(&info.stdout).contains("8x8 (used 5x3)"));

        std::fs::remove_file(dir.path().join("U.(UITexture).xdb")).expect("rm");
        let out = adv()
            .args(["tex", "convert", "--overwrite", "-o"])
            .arg(&png)
            .arg(&file)
            .output()
            .expect("run");
        assert!(out.status.success(), "a guess is made without an .xdb");
        assert!(String::from_utf8_lossy(&out.stderr).contains("guess"));

        // 24 bytes of DXT1 data are 48 pixels: no power-of-two size fits, so nothing to guess.
        let odd = dir.path().join("V.(UITexture).bin");
        std::fs::write(&odd, super::tex_commands::bin(&[(0, &[0u8; 24])])).expect("write");
        let out = adv()
            .args(["tex", "convert", "--overwrite", "-o"])
            .arg(&png)
            .arg(&odd)
            .output()
            .expect("run");
        assert_eq!(out.status.code(), Some(1));
    }
}

mod db_commands {
    use std::process::Command;

    /// A database that is already inflated must be read, not reported as "too short".
    #[test]
    fn info_reads_an_inflated_64_bit_database() {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("pack.bin");
        // Signature, then a metadata chunk (id 2) that is cut off: the parser must get this far.
        let mut db = vec![0xCC, 2, 0x2E, 0x59, 0x73, 4, 0, 0, 1, 2, 3, 4];
        db.extend(2i32.to_le_bytes());
        db.extend(1000i64.to_le_bytes());
        db.extend([0u8; 64]);
        std::fs::write(&file, &db).expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["db", "summary"])
            .arg(&file)
            .output()
            .expect("run");
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(text.contains("runs past end"), "{text}");
    }

    #[test]
    fn find_locates_databases_inside_paks() {
        use std::io::Write;
        let dir = tempfile::tempdir().expect("tmp");
        let mut db = vec![0xCC, 2, 0x2E, 0x59, 0x73, 4, 0, 0, 1, 2, 3, 4];
        db.extend([0u8; 16]);
        let pak = dir.path().join("Some.Mini.pak");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&pak).expect("create"));
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("Maps_A.bin", opts).expect("start");
        zip.write_all(&db).expect("write");
        zip.start_file("x/B.(Texture).bin", opts).expect("start");
        zip.write_all(&db).expect("write");
        zip.start_file("notes.bin", opts).expect("start");
        zip.write_all(b"not a database").expect("write");
        zip.finish().expect("finish");
        let out_dir = dir.path().join("dbs");
        let out = Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["db", "find"])
            .arg(dir.path())
            .arg("-o")
            .arg(&out_dir)
            .output()
            .expect("run");
        assert!(out.status.success());
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            text.contains("Maps_A.bin") && text.contains("CC022E59"),
            "{text}"
        );
        assert!(
            !text.contains("Texture") && !text.contains("notes"),
            "{text}"
        );
        assert!(out_dir.join("Some.Mini").join("Maps_A.bin").exists());
    }

    #[test]
    fn find_names_the_client_of_a_32_bit_database() {
        use std::io::Write;
        let dir = tempfile::tempdir().expect("tmp");
        // Chunk 0 (size 8, the signature of client 1.1.00.41), then the start of chunk 1.
        let mut db = Vec::new();
        db.extend(0u32.to_le_bytes());
        db.extend(8u32.to_le_bytes());
        db.extend([0x24, 0x19, 0xFD, 0x3C, 0x1B, 0x6C, 0x73, 0x8A]);
        db.extend(1u32.to_le_bytes());
        db.extend([0u8; 16]);
        let pak = dir.path().join("Bin.pak");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&pak).expect("create"));
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("Bin/pack.bin", opts).expect("start");
        zip.write_all(&db).expect("write");
        zip.finish().expect("finish");
        let out = Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["db", "find"])
            .arg(dir.path())
            .output()
            .expect("run");
        assert!(out.status.success());
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            text.contains("Bin/pack.bin")
                && text.contains("2419FD3C1B6C738A")
                && text.contains("Allods Online 1.1.00.41"),
            "{text}"
        );
    }

    /// A clip with one bone named `Bip01`, no material tracks and a 2 frame, 30 per second header.
    fn clip_with_one_named_bone() -> Vec<u8> {
        let mut d = vec![0u8; 64];
        d[8..10].copy_from_slice(&30u16.to_le_bytes());
        d[10..12].copy_from_slice(&2u16.to_le_bytes());
        d[12..16].copy_from_slice(&(64u32 - 12).to_le_bytes());
        d[16..20].copy_from_slice(&1u32.to_le_bytes());
        d.extend([0u8; 20]);
        let table = d.len();
        d.extend([0u8; 8]);
        let text = d.len();
        d.extend(b"Bip01\0\0");
        d[table..table + 4].copy_from_slice(&((text - table) as u32).to_le_bytes());
        d[table + 4..table + 8].copy_from_slice(&7u32.to_le_bytes());
        d[20..24].copy_from_slice(&((table - 20) as u32).to_le_bytes());
        d[24..28].copy_from_slice(&1u32.to_le_bytes());
        let size = (d.len() - 8) as u32;
        d[4..8].copy_from_slice(&size.to_le_bytes());
        d
    }

    #[test]
    fn anim_info_lists_bones_and_materials() {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("X.(SkeletalAnimation).bin");
        std::fs::write(&file, clip_with_one_named_bone()).expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["anim", "--json"])
            .arg(&file)
            .output()
            .expect("run");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let doc: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
        assert_eq!(doc["fps"], 30);
        assert_eq!(doc["frames"], 2);
        assert_eq!(doc["bones"][0], "Bip01");
        assert_eq!(doc["materials"].as_array().map(Vec::len), Some(0));
        let text = Command::new(env!("CARGO_BIN_EXE_adv"))
            .arg("anim")
            .arg(&file)
            .output()
            .expect("run");
        let text = String::from_utf8_lossy(&text.stdout);
        assert!(
            text.contains("Bones: 1")
                && text.contains("Bip01")
                && text.contains("Material tracks: 0"),
            "{text}"
        );
        // Not a clip: a clean error, exit code 1.
        std::fs::write(&file, b"not a clip at all, just text").expect("write");
        let bad = Command::new(env!("CARGO_BIN_EXE_adv"))
            .arg("anim")
            .arg(&file)
            .output()
            .expect("run");
        assert_eq!(bad.status.code(), Some(1));
    }

    /// A tiny FEV1 file: project `Demo`, one wave bank `Bank`, a category `master`, one name and
    /// one wave file after the category tree.
    fn tiny_fev1() -> Vec<u8> {
        let s = |t: &str| {
            let mut v = ((t.len() + 1) as u32).to_le_bytes().to_vec();
            v.extend(t.as_bytes());
            v.push(0);
            v
        };
        let mut body = b"FEV1".to_vec();
        body.extend(0x003D_0000u32.to_le_bytes());
        body.extend([0u8; 8]);
        body.extend(s("Demo"));
        body.extend(1u32.to_le_bytes());
        body.extend(0x100u32.to_le_bytes());
        body.extend(32u32.to_le_bytes());
        body.extend([9u8; 8]);
        body.extend(s("Bank"));
        body.extend(s("master"));
        body.extend([0u8; 16]);
        body.extend(0u32.to_le_bytes());
        body.extend(s("Event_1"));
        body.extend(s("hit.wav"));
        let mut f = (body.len() as u32).to_le_bytes().to_vec();
        f.extend(body);
        f
    }

    #[test]
    fn bev_command_reads_a_fev1_project_and_unpacks_it() {
        use std::io::Write;
        let dir = tempfile::tempdir().expect("tmp");
        let plain = tiny_fev1();
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        z.write_all(&plain).expect("write");
        let packed = z.finish().expect("finish");
        let file = dir.path().join("Demo.bev");
        std::fs::write(&file, &packed).expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["bev", "--json"])
            .arg(&file)
            .output()
            .expect("run");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let doc: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
        assert_eq!(doc["project"], "Demo");
        assert_eq!(doc["waveBanks"][0], "Bank");
        assert_eq!(doc["categories"][0], "master");
        assert_eq!(doc["names"][0], "Event_1");
        assert_eq!(doc["waves"][0], "hit.wav");
        // Unpacking gives the inflated file and never overwrites.
        let unpacked = dir.path().join("Demo.fev");
        let ok = Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["bev", "--unpack"])
            .arg(&unpacked)
            .arg(&file)
            .output()
            .expect("run");
        assert!(
            ok.status.success(),
            "{}",
            String::from_utf8_lossy(&ok.stderr)
        );
        assert_eq!(std::fs::read(&unpacked).expect("read"), plain);
        let again = Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["bev", "--unpack"])
            .arg(&unpacked)
            .arg(&file)
            .output()
            .expect("run");
        assert_eq!(again.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&again.stderr).contains("already exists"));
        assert_eq!(std::fs::read(&unpacked).expect("read"), plain);
        let replaced = Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["bev"])
            .arg("--unpack")
            .arg(&unpacked)
            .arg("--overwrite")
            .arg(&file)
            .output()
            .expect("run");
        assert!(
            replaced.status.success(),
            "{}",
            String::from_utf8_lossy(&replaced.stderr)
        );
        assert_eq!(std::fs::read(&unpacked).expect("read"), plain);
    }

    #[test]
    fn info_and_errors() {
        let dir = tempfile::tempdir().expect("tmp");
        let bad = dir.path().join("x.bin");
        std::fs::write(&bad, b"not a database at all").expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["db", "info"])
            .arg(&bad)
            .output()
            .expect("run");
        assert!(!out.status.success());
        assert!(!String::from_utf8_lossy(&out.stderr).is_empty());
    }

    #[test]
    fn convert_with_bad_db_reports_error() {
        let dir = tempfile::tempdir().expect("tmp");
        let db = dir.path().join("pack.bin");
        std::fs::write(&db, b"junk").expect("write");
        let tex = dir.path().join("A.(Texture).bin");
        std::fs::write(&tex, b"x").expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["tex", "convert"])
            .arg(&tex)
            .arg("--db")
            .arg(&db)
            .arg("-o")
            .arg(dir.path().join("o.png"))
            .output()
            .expect("run");
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("pack.bin"));
    }
}

mod geom_commands {
    use crate::v2_bytes;
    use std::process::Command;

    fn sample() -> Vec<u8> {
        let mut v = Vec::new();
        for i in 0..3u32 {
            for f in [i as f32, 0.0, 0.0, 0.5, 0.5] {
                v.extend(f.to_le_bytes());
            }
            v.extend([0u8; 4]);
        }
        let mut d = vec![0u8; 4];
        d.extend((v.len() as u32).to_le_bytes());
        d.extend(&v);
        d.extend(1u32.to_le_bytes());
        d.extend(6u32.to_le_bytes());
        for i in [0u16, 1, 2] {
            d.extend(i.to_le_bytes());
        }
        d.extend(2u32.to_le_bytes());
        d.extend(0u32.to_le_bytes());
        d
    }

    #[test]
    fn info_and_obj() {
        let dir = tempfile::tempdir().expect("tmp");
        let f = dir.path().join("M.(Geometry).bin");
        std::fs::write(&f, sample()).expect("write");
        let adv = || Command::new(env!("CARGO_BIN_EXE_adv"));
        let out = adv().args(["geom", "info"]).arg(&f).output().expect("run");
        assert!(out.status.success());
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("Vertices: 3 (stride 24"), "{text}");
        assert!(text.contains("Triangles: 1"), "{text}");
        let obj = dir.path().join("m.obj");
        let out = adv()
            .args(["geom", "obj"])
            .arg(&f)
            .arg("-o")
            .arg(&obj)
            .output()
            .expect("run");
        assert!(out.status.success());
        assert!(
            std::fs::read_to_string(&obj)
                .expect("read")
                .contains("f 1/1 2/2 3/3")
        );
        let glb = dir.path().join("m.glb");
        let out = adv()
            .args(["geom", "glb"])
            .arg(&f)
            .arg("-o")
            .arg(&glb)
            .output()
            .expect("run");
        assert!(out.status.success());
        let bytes = std::fs::read(&glb).expect("read");
        assert_eq!(&bytes[0..4], b"glTF");
        let jl = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
        let json: serde_json::Value =
            serde_json::from_slice(&bytes[20..20 + jl]).expect("valid JSON");
        assert_eq!(json["asset"]["version"], "2.0");
        assert_eq!(json["accessors"][0]["count"], 3);
        assert_eq!(json["accessors"][2]["count"], 3);
    }

    #[test]
    fn damaged_file_is_an_error() {
        let dir = tempfile::tempdir().expect("tmp");
        let f = dir.path().join("bad.bin");
        std::fs::write(&f, [1u8, 2, 3]).expect("write");
        let out = Command::new(env!("CARGO_BIN_EXE_adv"))
            .args(["geom", "info"])
            .arg(&f)
            .output()
            .expect("run");
        assert_eq!(out.status.code(), Some(1));
    }

    #[test]
    fn a_loc_file_is_refused_and_obj_needs_overwrite() {
        let dir = tempfile::tempdir().expect("tmp");
        let adv = || Command::new(env!("CARGO_BIN_EXE_adv"));

        // The .loc magic must not be guessed into a stride answer.
        let loc = dir.path().join("t.loc");
        std::fs::write(&loc, v2_bytes(&["one", "two"])).expect("write");
        let out = adv()
            .args(["geom", "info"])
            .arg(&loc)
            .output()
            .expect("run");
        assert_eq!(out.status.code(), Some(1));
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("localization"), "{err}");

        let f = dir.path().join("M.(Geometry).bin");
        std::fs::write(&f, sample()).expect("write");
        let obj = dir.path().join("m.obj");
        let ok = adv()
            .args(["geom", "obj"])
            .arg(&f)
            .arg("-o")
            .arg(&obj)
            .output()
            .expect("run");
        assert!(
            ok.status.success(),
            "{}",
            String::from_utf8_lossy(&ok.stderr)
        );

        let refused = adv()
            .args(["geom", "obj"])
            .arg(&f)
            .arg("-o")
            .arg(&obj)
            .output()
            .expect("run");
        assert_eq!(refused.status.code(), Some(1));
        assert!(
            String::from_utf8_lossy(&refused.stderr).contains("already exists"),
            "{}",
            String::from_utf8_lossy(&refused.stderr)
        );

        let replaced = adv()
            .args(["geom", "obj"])
            .arg(&f)
            .arg("-o")
            .arg(&obj)
            .arg("--overwrite")
            .output()
            .expect("run");
        assert!(
            replaced.status.success(),
            "{}",
            String::from_utf8_lossy(&replaced.stderr)
        );
    }
}

/// Minimal layout 2 `.loc` bytes (the same as in the loc tests).
pub fn v2_bytes(texts: &[&str]) -> Vec<u8> {
    let mut area = Vec::new();
    let mut desc = Vec::new();
    for t in texts {
        desc.push((t.encode_utf16().count() as u64, area.len() as u64));
        let mut s: Vec<u8> = t.encode_utf16().flat_map(u16::to_le_bytes).collect();
        s.extend_from_slice(&[0, 0]);
        while !s.len().is_multiple_of(8) {
            s.push(0);
        }
        area.extend_from_slice(&s);
    }
    let mut out = Vec::new();
    out.extend_from_slice(&0x2689_119Fu64.to_le_bytes());
    out.extend_from_slice(&((texts.len() * 2) as u64).to_le_bytes());
    for (l, o) in desc {
        out.extend_from_slice(&l.to_le_bytes());
        out.extend_from_slice(&o.to_le_bytes());
    }
    out.extend_from_slice(&[0u8; 12]);
    out.extend_from_slice(&area);
    out
}

#[test]
fn extract_all_writes_files_and_manifest() {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("adv-extract-all-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let pak = dir.join("t.pak");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&pak).expect("create"));
    zip.start_file("a/b.txt", zip::write::SimpleFileOptions::default())
        .expect("start");
    zip.write_all(b"hello").expect("write");
    zip.finish().expect("finish");
    let out = dir.join("out");
    let run = || {
        adv()
            .arg("extract-all")
            .arg(&pak)
            .arg("-o")
            .arg(&out)
            .status()
            .expect("run")
    };
    assert!(run().success());
    assert_eq!(
        std::fs::read(out.join("files/a/b.txt")).expect("file"),
        b"hello"
    );
    let manifest = std::fs::read_to_string(out.join("manifest.json")).expect("manifest");
    assert!(manifest.contains("\"name\":\"a/b.txt\""));
    let packed = dir.join("new.pak");
    let pack = || {
        adv()
            .arg("pack")
            .arg(&out)
            .arg("--source")
            .arg(&pak)
            .arg("-o")
            .arg(&packed)
            .status()
            .expect("run")
    };
    assert!(pack().success());
    assert_eq!(
        std::fs::read(&packed).expect("packed"),
        std::fs::read(&pak).expect("pak")
    );
    // never overwrites
    assert!(!pack().success());
    // an existing output folder is never reused
    assert!(!run().success());
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn verify_roundtrip_reports_clean_and_dirty_cycles() {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("adv-roundtrip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let pak = dir.join("t.pak");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&pak).expect("create"));
    zip.start_file("a/b.txt", zip::write::SimpleFileOptions::default())
        .expect("start");
    zip.write_all(b"hello").expect("write");
    zip.finish().expect("finish");
    let run = |extra: &[&str]| {
        let mut cmd = adv();
        cmd.arg("verify-roundtrip").arg(&pak);
        for e in extra {
            cmd.arg(e);
        }
        cmd.output().expect("run")
    };
    // a clean cycle exits 0 and says so
    let out = run(&[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("Round trip OK"),
        "unexpected output: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    // the original is never modified and the temp folder is cleaned up
    let before = std::fs::read(&pak).expect("read");
    assert!(run(&[]).status.success());
    assert_eq!(std::fs::read(&pak).expect("read"), before);
    // --keep writes the work files under the given folder and they stay after a clean run
    let kept = dir.join("kept");
    let out = run(&["--keep", kept.to_str().expect("utf8")]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    let work = stdout
        .lines()
        .find_map(|l| l.strip_prefix("Work files kept: "))
        .expect("work path printed");
    assert!(
        std::fs::metadata(work).is_ok(),
        "kept folder missing: {work}"
    );
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn verify_roundtrip_reports_a_structural_difference() {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("adv-roundtrip-dirty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let pak = dir.join("t.pak");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&pak).expect("create"));
    zip.start_file("a/b.txt", zip::write::SimpleFileOptions::default())
        .expect("start");
    zip.write_all(b"hello").expect("write");
    zip.finish().expect("finish");
    // corrupt a field the readers tolerate but `pack` rebuilds: the size of the central
    // directory in the end record; the round trip must differ and say where
    let mut bytes = std::fs::read(&pak).expect("read");
    let patch = bytes.len() - 22 + 12;
    bytes[patch..patch + 4].copy_from_slice(&0u32.to_le_bytes());
    std::fs::write(&pak, bytes).expect("write");
    let out = adv()
        .arg("verify-roundtrip")
        .arg(&pak)
        .output()
        .expect("run");
    assert_eq!(
        out.status.code(),
        Some(2),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Round trip DIFFERS"), "{stdout}");
    assert!(stdout.contains("central directory"), "{stdout}");
    assert!(stdout.contains("no entry content differs"), "{stdout}");
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn verify_roundtrip_reports_an_incomplete_cycle() {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("adv-roundtrip-incomplete-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let pak = dir.join("t.pak");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&pak).expect("create"));
    zip.start_file(
        "a/b.txt",
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
    )
    .expect("start");
    zip.write_all(b"hello").expect("write");
    zip.finish().expect("finish");
    // break the stored data: extract fails on the CRC, so the cycle cannot complete
    let mut bytes = std::fs::read(&pak).expect("read");
    let data = bytes
        .windows(5)
        .position(|w| w == b"hello")
        .expect("payload");
    bytes[data] ^= 0xFF;
    std::fs::write(&pak, bytes).expect("write");
    let out = adv()
        .arg("verify-roundtrip")
        .arg(&pak)
        .output()
        .expect("run");
    assert_eq!(
        out.status.code(),
        Some(2),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Round trip INCOMPLETE"), "{stdout}");
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn verify_roundtrip_hard_error_points_at_the_work_files() {
    let dir = std::env::temp_dir().join(format!("adv-roundtrip-error-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let pak = dir.join("t.dat");
    std::fs::write(&pak, b"junk, not an archive").expect("write");
    let out = adv()
        .arg("verify-roundtrip")
        .arg(&pak)
        .output()
        .expect("run");
    assert_eq!(out.status.code(), Some(1), "a hard error exits 1");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Work files kept"), "{stdout}");
    let work = stdout
        .lines()
        .find_map(|l| l.strip_prefix("Work files kept: "))
        .expect("work path printed");
    assert!(
        std::fs::metadata(work).is_ok(),
        "kept folder missing: {work}"
    );
    std::fs::remove_dir_all(work).expect("cleanup");
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

mod version_diff {
    use std::process::Command;

    fn adv() -> Command {
        Command::new(env!("CARGO_BIN_EXE_adv"))
    }

    fn text(s: &str) -> Vec<u8> {
        let mut v = u32::try_from(s.len()).expect("len").to_le_bytes().to_vec();
        v.extend(s.as_bytes());
        v
    }

    /// A `ver3` file (plain manifest, 4 byte checksums) with the given files in `/bin/`.
    fn ver3(version: &str, files: &[(&str, u32)]) -> Vec<u8> {
        let mut rec = text("/bin/");
        rec.extend(u32::try_from(files.len()).expect("count").to_le_bytes());
        for (name, size) in files {
            rec.extend(text(name));
            rec.extend(size.to_le_bytes());
            rec.extend([1, 2, 3, 4, 1]);
        }
        let mut f = 0x1511u32.to_le_bytes().to_vec();
        f.extend(0x952c_20b0u32.to_le_bytes());
        f.extend(5u32.to_le_bytes());
        f.extend(b"ver3");
        f.extend(text(version));
        f.extend((u32::try_from(rec.len()).expect("len") + 4).to_le_bytes());
        f.extend(rec);
        f
    }

    #[test]
    fn lists_added_removed_and_changed_files() {
        let dir = tempfile::tempdir().expect("tmp");
        let a = dir.path().join("a.version");
        let b = dir.path().join("b.version");
        std::fs::write(
            &a,
            ver3("1.0.0.1", &[("keep", 1), ("gone", 2), ("size", 3)]),
        )
        .expect("a");
        std::fs::write(&b, ver3("1.0.0.2", &[("keep", 1), ("new", 5), ("size", 9)])).expect("b");
        let out = adv()
            .arg("version-diff")
            .arg(&a)
            .arg(&b)
            .output()
            .expect("run");
        assert!(out.status.success());
        let s = String::from_utf8_lossy(&out.stdout);
        assert!(
            s.contains("A: 1.0.0.1 (ver3)") && s.contains("B: 1.0.0.2 (ver3)"),
            "{s}"
        );
        assert!(s.contains("Added: 1\n+ /bin/new"), "{s}");
        assert!(s.contains("Removed: 1\n- /bin/gone"), "{s}");
        assert!(s.contains("Changed: 1\n~ /bin/size"), "{s}");
    }

    #[test]
    fn missing_or_damaged_files_are_errors() {
        let dir = tempfile::tempdir().expect("tmp");
        let good = dir.path().join("good.version");
        std::fs::write(&good, ver3("1.0.0.1", &[("a", 1)])).expect("good");
        let bad = dir.path().join("bad.version");
        std::fs::write(&bad, b"not a version file at all").expect("bad");
        for other in [dir.path().join("missing.version"), bad] {
            let out = adv()
                .arg("version-diff")
                .arg(&good)
                .arg(&other)
                .output()
                .expect("run");
            assert!(!out.status.success());
            assert!(!String::from_utf8_lossy(&out.stderr).is_empty());
        }
    }
}

mod docs_match_the_binary {
    use std::collections::BTreeSet;
    use std::process::Command;

    fn adv() -> Command {
        Command::new(env!("CARGO_BIN_EXE_adv"))
    }

    /// The command words of every `adv ...` in a heading of docs/CLI.md, for example `["loc", "dump"]`.
    fn documented() -> BTreeSet<Vec<String>> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/CLI.md");
        let doc = std::fs::read_to_string(path).expect("docs/CLI.md");
        let mut out = BTreeSet::new();
        for line in doc.lines().filter(|l| l.starts_with("##")) {
            for part in line.split('`').skip(1).step_by(2) {
                let Some(rest) = part.strip_prefix("adv ") else {
                    continue;
                };
                let words: Vec<String> = rest
                    .split_whitespace()
                    .take_while(|w| w.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
                    .map(str::to_owned)
                    .collect();
                if !words.is_empty() {
                    out.insert(words);
                }
            }
        }
        out
    }

    #[test]
    fn every_documented_command_exists() {
        let docs = documented();
        assert!(docs.len() >= 15, "found only {docs:?}");
        for words in docs {
            let out = adv().args(&words).arg("--help").output().expect("run");
            assert!(
                out.status.success(),
                "`adv {}` is documented but has no --help",
                words.join(" ")
            );
            assert!(
                String::from_utf8_lossy(&out.stdout).contains("Usage"),
                "adv {}",
                words.join(" ")
            );
        }
    }

    #[test]
    fn every_command_of_the_binary_is_documented() {
        let out = adv().arg("--help").output().expect("run");
        let help = String::from_utf8_lossy(&out.stdout).into_owned();
        let docs: BTreeSet<String> = documented().into_iter().map(|w| w[0].clone()).collect();
        let listed = help
            .lines()
            .skip_while(|l| !l.starts_with("Commands:"))
            .skip(1)
            .take_while(|l| l.starts_with("  "))
            .filter_map(|l| l.split_whitespace().next());
        for name in listed.filter(|n| *n != "help") {
            assert!(docs.contains(name), "`adv {name}` is not in docs/CLI.md");
        }
    }
}

mod client_diff {
    use std::io::Write;
    use std::path::Path;
    use std::process::Command;

    fn adv() -> Command {
        Command::new(env!("CARGO_BIN_EXE_adv"))
    }

    fn pak(path: &Path, files: &[(&str, &[u8])]) {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        let mut zw = zip::ZipWriter::new(std::fs::File::create(path).expect("create"));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, data) in files {
            zw.start_file(*name, opts).expect("start");
            zw.write_all(data).expect("write");
        }
        zw.finish().expect("finish");
    }

    fn run(args: &[&str]) -> (i32, String) {
        let o = adv().args(args).output().expect("run");
        (
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stdout).into_owned(),
        )
    }

    #[test]
    fn two_client_folders_are_compared_by_their_archives() {
        let dir = tempfile::tempdir().expect("tmp");
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        pak(&a.join("data/Packs/Same.pak"), &[("x.txt", b"1")]);
        pak(&b.join("data/Packs/Same.pak"), &[("x.txt", b"1")]);
        pak(
            &a.join("data/Packs/Edit.pak"),
            &[("k.txt", b"1"), ("gone.txt", b"2"), ("c.txt", b"abc")],
        );
        pak(
            &b.join("data/Packs/Edit.pak"),
            &[("k.txt", b"1"), ("new.txt", b"3"), ("c.txt", b"abcdef")],
        );
        pak(&a.join("data/Packs/Old.pak"), &[("o.txt", b"1")]);
        pak(&b.join("data/Packs/New.PAK"), &[("n.txt", b"1")]);
        let (code, text) = run(&[
            "diff",
            a.to_str().expect("a"),
            b.to_str().expect("b"),
            "--paths",
        ]);
        assert_eq!(code, 0, "{text}");
        assert!(text.contains("~ data/Packs/Edit.pak  (+1 -1 ~1)"), "{text}");
        assert!(
            text.contains("    + new.txt")
                && text.contains("    - gone.txt")
                && text.contains("    ~ c.txt"),
            "{text}"
        );
        assert!(!text.contains("Same.pak  ("), "{text}");
        assert!(
            text.contains("Archives only in A: 1\n- data/Packs/Old.pak"),
            "{text}"
        );
        assert!(
            text.contains("Archives only in B: 1\n+ data/Packs/New.PAK"),
            "{text}"
        );
        assert!(text.contains("Archives changed: 1"), "{text}");
    }

    #[test]
    fn two_single_paks_are_compared_whatever_they_are_called() {
        let dir = tempfile::tempdir().expect("tmp");
        let (a, b) = (dir.path().join("one.pak"), dir.path().join("two.pak"));
        pak(&a, &[("f.txt", b"1")]);
        pak(&b, &[("f.txt", b"1"), ("g.txt", b"2")]);
        let (code, text) = run(&["diff", a.to_str().expect("a"), b.to_str().expect("b")]);
        assert_eq!(code, 0, "{text}");
        assert!(text.contains("~ one.pak / two.pak  (+1 -0 ~0)"), "{text}");
    }

    #[test]
    fn the_file_list_can_be_cut_and_identical_clients_are_quiet() {
        let dir = tempfile::tempdir().expect("tmp");
        let (a, b) = (dir.path().join("a.pak"), dir.path().join("b.pak"));
        pak(&a, &[("f.txt", b"1")]);
        let many: Vec<(String, Vec<u8>)> =
            (0..5).map(|i| (format!("n{i}.txt"), vec![b'x'])).collect();
        let mut files: Vec<(&str, &[u8])> = vec![("f.txt", b"1")];
        files.extend(many.iter().map(|(n, d)| (n.as_str(), d.as_slice())));
        pak(&b, &files);
        let (_, text) = run(&[
            "diff",
            a.to_str().expect("a"),
            b.to_str().expect("b"),
            "--paths",
            "--limit",
            "2",
        ]);
        assert_eq!(text.matches("    + n").count(), 2, "{text}");
        assert!(text.contains("raise --limit"), "{text}");
        let (code, same) = run(&["diff", a.to_str().expect("a"), a.to_str().expect("a")]);
        assert_eq!(code, 0);
        assert!(same.contains("Archives changed: 0"), "{same}");
    }

    #[test]
    fn parts_of_an_archive_count_as_one_unless_told_otherwise() {
        let dir = tempfile::tempdir().expect("tmp");
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        // The update moved `y.txt` of Big.pak into the part Big_1.pak.
        pak(
            &a.join("data/Packs/Big.pak"),
            &[("x.txt", b"1"), ("y.txt", b"2")],
        );
        pak(&b.join("data/Packs/Big.pak"), &[("x.txt", b"1")]);
        pak(&b.join("data/Packs/Big_1.pak"), &[("y.txt", b"2")]);
        // A name with digits that is not a part stays itself.
        pak(
            &a.join("data/Packs/Kania_AL1.Client.pak"),
            &[("k.txt", b"1")],
        );
        pak(
            &b.join("data/Packs/Kania_AL1.Client.pak"),
            &[("k.txt", b"1")],
        );
        let (a, b) = (a.to_str().expect("a"), b.to_str().expect("b"));
        let (code, text) = run(&["diff", a, b]);
        assert_eq!(code, 0, "{text}");
        assert!(
            text.contains("Archives only in A: 0") && text.contains("Archives only in B: 0"),
            "{text}"
        );
        assert!(text.contains("Archives changed: 0"), "{text}");
        let (_, each) = run(&["diff", a, b, "--per-archive"]);
        assert!(each.contains("~ data/Packs/Big.pak  (+0 -1 ~0)"), "{each}");
        assert!(
            each.contains("Archives only in B: 1\n+ data/Packs/Big_1.pak"),
            "{each}"
        );
    }

    #[test]
    fn a_missing_folder_is_an_error() {
        let o = adv()
            .args(["diff", "/no/such/dir-a", "/no/such/dir-b"])
            .output()
            .expect("run");
        assert_eq!(o.status.code(), Some(1));
    }
}

#[test]
fn diff_sums_lists_only_the_files_that_differ() {
    let (a, b) = (
        tempfile::tempdir().expect("a"),
        tempfile::tempdir().expect("b"),
    );
    std::fs::write(a.path().join("same.pak"), b"abcd").expect("w");
    std::fs::write(b.path().join("same.pak"), b"abcd").expect("w");
    std::fs::write(a.path().join("x.pak"), b"abcd").expect("w");
    std::fs::write(b.path().join("x.pak"), b"abce").expect("w");
    std::fs::write(a.path().join("big.pak"), b"1").expect("w");
    std::fs::write(b.path().join("big.pak"), b"12").expect("w");
    std::fs::write(b.path().join("new.pak"), b"n").expect("w");
    let out = adv()
        .args(["diff", "--sums"])
        .arg(a.path())
        .arg(b.path())
        .output()
        .expect("run");
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("~ x.pak  sha256"), "{text}");
    assert!(text.contains("~ big.pak  size 1 -> 2 B"), "{text}");
    assert!(!text.contains("~ same.pak"), "{text}");
    assert!(text.contains("+ new.pak"), "{text}");
    assert!(text.contains("same: 1, different: 2"), "{text}");
}

/// `tex import` rebuilds both files of a texture with the original's levels.
#[test]
fn tex_import_writes_the_levels_of_the_original() {
    use adv_core::texencode::write_levels;
    use adv_core::texture::{Level, write_png};
    let dir = tempfile::tempdir().expect("tmp");
    let at = |n: &str| dir.path().join(n);
    let level = |id: i32, n: usize| Level {
        id,
        data: vec![0; n],
    };
    // 16x16 DXT1: level 0 in .hi.bin, levels 1 and 2 in .bin.
    let small = write_levels(&[level(1, 32), level(2, 8)]).expect("bin");
    std::fs::write(at("t.(Texture).bin"), small).expect("write");
    let large = write_levels(&[level(0, 128)]).expect("bin");
    std::fs::write(at("t.(Texture).hi.bin"), large).expect("write");
    std::fs::write(at("new.png"), write_png(16, 16, &[200; 1024]).expect("png")).expect("write");
    let run = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_adv"))
            .current_dir(dir.path())
            .args(["tex", "import", "new.png", "--like", "t.(Texture).bin"])
            .args(args)
            .output()
            .expect("run")
    };
    assert!(!run(&["-o", "out.bin"]).status.success(), "format unknown");
    assert!(
        !run(&["-o", "out.bin", "--dxt", "5"]).status.success(),
        "wrong format"
    );
    assert!(!at("out.bin").exists());
    let done = run(&["-o", "out.bin", "--dxt", "1"]);
    assert!(done.status.success(), "{done:?}");
    assert!(at("out.bin").is_file() && at("out.hi.bin").is_file());
    assert!(
        !run(&["-o", "out.bin", "--dxt", "1"]).status.success(),
        "no overwrite"
    );
}
