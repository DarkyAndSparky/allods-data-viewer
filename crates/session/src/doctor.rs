//! `doctor` — "is this game folder usable" (roadmap D-3, the pattern is DAS-Forge's
//! `runDoctor`): one list of checks that names the fix of every problem. The CLI command
//! (`adv doctor`) and a future Tools-tab "Diagnostics" button call this exact function and
//! format the result their own way.

use crate::Session;
use adv_core::Limits;
use std::path::{Path, PathBuf};

/// Outcome of one check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Everything is in order.
    Ok,
    /// Usable, with a caveat; the message names it.
    Warn,
    /// The folder cannot be used as it is; the message names the fix.
    Fail,
}

impl Status {
    /// Lowercase name, as the CLI and the JSON document print it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Warn => "warn",
            Status::Fail => "fail",
        }
    }
}

/// One check with its outcome and a human message; a `warn` or `fail` message names the fix.
#[derive(Debug, Clone)]
pub struct Check {
    /// Short machine name of the check (`folder`, `packs`, `game-version`, `vgmstream`).
    pub name: &'static str,
    /// Outcome of the check.
    pub status: Status,
    /// Human message; a `warn` or `fail` message names the fix.
    pub message: String,
}

impl Check {
    fn new(name: &'static str, status: Status, message: impl Into<String>) -> Self {
        Self {
            name,
            status,
            message: message.into(),
        }
    }
}

/// The checks of a game folder. `path` may be the client root, `data`, `data/Packs` or a
/// single `.pak` — whatever the viewer itself opens.
#[must_use]
pub fn run(path: &Path) -> Vec<Check> {
    run_with(path, None)
}

/// Like [`run`], and when `manifest` is given, also compares the folder with that checksum manifest
/// (see [`crate::manifest`]); this reads every file, so it is opt-in.
pub fn run_with(path: &Path, manifest: Option<&Path>) -> Vec<Check> {
    let mut out = Vec::new();
    match Session::open(path) {
        Err(e) => {
            out.push(Check::new(
                "folder",
                Status::Fail,
                format!(
                    "{} cannot be opened: {e}; open the folder that holds the game data",
                    path.display()
                ),
            ));
            return out;
        }
        Ok(session) => {
            out.push(Check::new(
                "folder",
                Status::Ok,
                format!("{} opens as game data", path.display()),
            ));
            checks_paks(&session, &mut out);
            checks_game_version(&session, &mut out);
        }
    }
    if let Some(m) = manifest {
        checks_manifest(path, m, &mut out);
    }
    checks_vgmstream(&mut out);
    out
}

fn checks_manifest(root: &Path, manifest: &Path, out: &mut Vec<Check>) {
    let result = std::fs::read_to_string(manifest)
        .map_err(|e| format!("{}: {e}", manifest.display()))
        .and_then(|t| crate::manifest::parse(&t))
        .and_then(|entries| crate::manifest::check(root, &entries));
    out.push(match result {
        Err(e) => Check::new("manifest", Status::Fail, e),
        Ok(r) if r.is_ok() => Check::new(
            "manifest",
            Status::Ok,
            format!("{} files match {}", r.ok, manifest.display()),
        ),
        Ok(r) => Check::new(
            "manifest",
            Status::Fail,
            format!(
                "{} changed, {} missing, {} not in the manifest (first: {})",
                r.changed.len(),
                r.missing.len(),
                r.extra.len(),
                r.changed
                    .iter()
                    .chain(&r.missing)
                    .chain(&r.extra)
                    .next()
                    .map_or("-", String::as_str)
            ),
        ),
    });
}

fn checks_paks(session: &Session, out: &mut Vec<Check>) {
    let mut paks = 0u32;
    let mut zip64 = 0u32;
    let mut stack = vec![session.root().to_path_buf()];
    'outer: while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("pak"))
            {
                paks += 1;
                if probe_zip64(&p) {
                    zip64 += 1;
                }
                if paks > 10_000 {
                    break 'outer;
                }
            }
        }
    }
    if paks == 0 {
        out.push(Check::new(
            "packs",
            Status::Fail,
            "no .pak archives under the opened folder; open the folder that holds them (for example .../Allods Online/data/Packs), or a .pak file directly",
        ));
        return;
    }
    if zip64 > 0 {
        out.push(Check::new(
            "packs",
            Status::Warn,
            format!("{paks} .pak archive(s) found; {zip64} of them are zip64, which the viewer does not read yet, so expect `unsupported: zip64 archive` for those"),
        ));
    } else {
        out.push(Check::new(
            "packs",
            Status::Ok,
            format!("{paks} .pak archive(s) found"),
        ));
    }
}

/// True when the archive needs zip64 (the viewer refuses those).
fn probe_zip64(p: &Path) -> bool {
    let Ok(f) = std::fs::File::open(p) else {
        return false;
    };
    match adv_core::PakArchive::open(std::io::BufReader::new(f), Limits::default()) {
        Err(e) => e.to_string().contains("zip64"),
        _ => false,
    }
}

fn checks_game_version(session: &Session, out: &mut Vec<Check>) {
    match session.game_version() {
        Some(v) => out.push(Check::new(
            "game-version",
            Status::Ok,
            format!("game version {}", v.version),
        )),
        None => out.push(Check::new(
            "game-version",
            Status::Warn,
            "no readable game.version found; the browser still lists and extracts by paths, but the resource database views may be empty",
        )),
    }
}

fn checks_vgmstream(out: &mut Vec<Check>) {
    if let Some(p) = std::env::var_os("ADV_VGMSTREAM") {
        let p = PathBuf::from(p);
        if p.exists() {
            out.push(Check::new(
                "vgmstream",
                Status::Ok,
                format!("ADV_VGMSTREAM points at {}", p.display()),
            ));
            return;
        }
        out.push(Check::new(
            "vgmstream",
            Status::Warn,
            format!("ADV_VGMSTREAM points at {}, which does not exist; fix the path so the fallback audio decoder works", p.display()),
        ));
        return;
    }
    if find_on_path("vgmstream-cli").is_some() {
        out.push(Check::new(
            "vgmstream",
            Status::Ok,
            "vgmstream-cli found on PATH",
        ));
    } else {
        out.push(Check::new(
            "vgmstream",
            Status::Warn,
            "vgmstream-cli not found; the built-in decoders (Vorbis, CELT, IMA ADPCM, PCM) still work, rare FSB4 codecs are decoded with --vgmstream <path> or ADV_VGMSTREAM (https://vgmstream.org)",
        ));
    }
}

/// Looks for `name` (plus the Windows suffix) in the directories of `PATH`.
#[must_use]
fn find_on_path(name: &str) -> Option<PathBuf> {
    let exe = std::env::var_os("PATH")?;
    let exe_name = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    std::env::split_paths(&exe)
        .map(|dir| dir.join(&exe_name))
        .find(|p| p.is_file())
}
