//! The work folder of the command line and the console: where results go when no output path
//! is given. Order: the environment variable `ADV_WORK_DIR`, the path saved by `adv work set`
//! in the file `adv-work.txt` next to the program, and last the folder `adv-output` next to the
//! program. `ADV_WORK_FILE` names another settings file (used by tests).

use std::io::Write;
use std::path::PathBuf;

use clap::Subcommand;

/// Subcommands of `adv work`.
#[derive(Subcommand)]
#[allow(missing_docs)]
pub enum WorkCommand {
    /// Show the work folder and where it comes from.
    Show,
    /// Save a folder as the default work folder (also: `adv work default PATH`).
    #[command(alias = "default")]
    Set {
        /// The folder; it is made when a command first writes there.
        path: PathBuf,
    },
    /// Forget the saved folder; the folder next to the program is used again.
    Clear,
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn settings_file() -> PathBuf {
    std::env::var_os("ADV_WORK_FILE")
        .filter(|v| !v.is_empty())
        .map_or_else(|| exe_dir().join("adv-work.txt"), PathBuf::from)
}

/// The work folder and a word naming where it came from (`env`, `saved`, `default`).
#[must_use]
pub fn work_dir() -> (PathBuf, &'static str) {
    if let Some(v) = std::env::var_os("ADV_WORK_DIR").filter(|v| !v.is_empty()) {
        return (PathBuf::from(v), "env");
    }
    if let Ok(text) = std::fs::read_to_string(settings_file()) {
        let line = text.lines().next().unwrap_or("").trim();
        if !line.is_empty() {
            return (PathBuf::from(line), "saved");
        }
    }
    (exe_dir().join("adv-output"), "default")
}

/// Runs `adv work`.
///
/// # Errors
/// A message when the settings file cannot be written.
pub fn run_work(command: Option<WorkCommand>, out: &mut dyn Write) -> Result<u8, String> {
    let w = |e: std::io::Error| e.to_string();
    match command.unwrap_or(WorkCommand::Show) {
        WorkCommand::Show => {
            let (dir, from) = work_dir();
            writeln!(out, "{} ({from})", dir.display()).map_err(w)?;
        }
        WorkCommand::Set { path } => {
            let abs = std::path::absolute(&path).unwrap_or(path);
            let file = settings_file();
            std::fs::write(&file, format!("{}\n", abs.display()))
                .map_err(|e| format!("{}: {e}", file.display()))?;
            writeln!(out, "Work folder: {}", abs.display()).map_err(w)?;
        }
        WorkCommand::Clear => {
            let file = settings_file();
            if file.exists() {
                std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            }
            writeln!(out, "Work folder: {} (default)", work_dir().0.display()).map_err(w)?;
        }
    }
    Ok(0)
}
