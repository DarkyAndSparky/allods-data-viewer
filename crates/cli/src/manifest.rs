//! `adv manifest`: checksum manifests of a folder (see `adv_session::manifest`).

use std::io::Write;
use std::path::PathBuf;

use adv_session::manifest;
use clap::Subcommand;
use serde_json::json;

/// Subcommands of `adv manifest`.
#[derive(Subcommand)]
#[allow(missing_docs)]
pub enum ManifestCommand {
    /// Hash every file under a folder (size and SHA-256) and write the list as JSON.
    Create {
        /// The folder to list (a client, `data`, a folder of packs).
        dir: PathBuf,
        /// Where to write the manifest. Keep it outside the folder or it will be listed itself on the next run.
        #[arg(short, long)]
        output: PathBuf,
        /// Replace the output file if it exists.
        #[arg(long)]
        overwrite: bool,
    },
    /// Compare a folder with a manifest: changed, missing and extra files. Nothing is modified.
    Check {
        /// The folder to check.
        dir: PathBuf,
        /// The manifest written by `adv manifest create`.
        manifest: PathBuf,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
}

/// Runs a manifest command; the result is the exit code (`1` when the folder differs).
pub fn run_manifest(command: ManifestCommand, out: &mut dyn Write) -> Result<u8, String> {
    match command {
        ManifestCommand::Create {
            dir,
            output,
            overwrite,
        } => {
            if output.exists() && !overwrite {
                return Err(format!(
                    "{} exists; pass --overwrite to replace it",
                    output.display()
                ));
            }
            let entries = manifest::create(&dir)?;
            std::fs::write(&output, manifest::to_json(&entries))
                .map_err(|e| format!("{}: {e}", output.display()))?;
            let bytes: u64 = entries.iter().map(|e| e.size).sum();
            writeln!(
                out,
                "{} files, {bytes} bytes -> {}",
                entries.len(),
                output.display()
            )
            .map_err(|e| e.to_string())?;
            Ok(0)
        }
        ManifestCommand::Check {
            dir,
            manifest: file,
            json,
        } => {
            let text =
                std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let report = manifest::check(&dir, &manifest::parse(&text)?)?;
            if json {
                let doc = json!({"schema": 1, "ok": report.ok, "changed": report.changed, "missing": report.missing, "extra": report.extra, "match": report.is_ok()});
                writeln!(
                    out,
                    "{}",
                    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?
                )
                .map_err(|e| e.to_string())?;
            } else {
                for (label, list) in [
                    ("changed", &report.changed),
                    ("missing", &report.missing),
                    ("extra", &report.extra),
                ] {
                    for p in list {
                        writeln!(out, "{label:<8} {p}").map_err(|e| e.to_string())?;
                    }
                }
                let verdict = if report.is_ok() {
                    "all files match"
                } else {
                    "the folder differs from the manifest"
                };
                writeln!(
                    out,
                    "{} ok, {} changed, {} missing, {} extra: {verdict}",
                    report.ok,
                    report.changed.len(),
                    report.missing.len(),
                    report.extra.len()
                )
                .map_err(|e| e.to_string())?;
            }
            Ok(u8::from(!report.is_ok()))
        }
    }
}
