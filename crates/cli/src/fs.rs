//! `adv fs`: the basic folder commands of a shell (list, make a folder, move or rename, copy),
//! so the console of the desktop app can do them on both Windows and Linux. Nothing is deleted
//! and nothing existing is replaced unless `--overwrite` is given.

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::Subcommand;

/// Subcommands of `adv fs`.
#[derive(Subcommand)]
#[allow(missing_docs)]
pub enum FsCommand {
    /// List a folder: folders first, then files with their sizes.
    Ls {
        /// The folder to list (default: the current one).
        dir: Option<PathBuf>,
    },
    /// Create a folder (and the missing folders above it).
    Mkdir {
        /// The folder to create.
        dir: PathBuf,
    },
    /// Move or rename a file or a folder.
    Mv {
        /// What to move.
        from: PathBuf,
        /// The new path; an existing folder receives the item under its own name.
        to: PathBuf,
        /// Replace an existing file.
        #[arg(long)]
        overwrite: bool,
    },
    /// Copy a file, or a folder with everything in it.
    Cp {
        /// What to copy.
        from: PathBuf,
        /// The new path; an existing folder receives the copy under the same name.
        to: PathBuf,
        /// Replace existing files.
        #[arg(long)]
        overwrite: bool,
    },
}

fn at(path: &Path, e: &dyn std::fmt::Display) -> String {
    format!("{}: {e}", path.display())
}

/// An existing folder receives the item under its own name.
fn target(from: &Path, to: &Path) -> Result<PathBuf, String> {
    if to.is_dir() {
        let name = from
            .file_name()
            .ok_or_else(|| at(from, &"has no name to move"))?;
        Ok(to.join(name))
    } else {
        Ok(to.to_path_buf())
    }
}

fn copy_tree(from: &Path, to: &Path, overwrite: bool, n: &mut u64) -> Result<(), String> {
    if from.is_dir() {
        if to.starts_with(from) {
            return Err(at(to, &"is inside the folder being copied"));
        }
        std::fs::create_dir_all(to).map_err(|e| at(to, &e))?;
        for entry in std::fs::read_dir(from).map_err(|e| at(from, &e))? {
            let entry = entry.map_err(|e| at(from, &e))?;
            copy_tree(&entry.path(), &to.join(entry.file_name()), overwrite, n)?;
        }
        return Ok(());
    }
    if to.exists() && !overwrite {
        return Err(at(to, &"exists; pass --overwrite to replace it"));
    }
    std::fs::copy(from, to).map_err(|e| at(to, &e))?;
    *n += 1;
    Ok(())
}

/// Runs a folder command; the result is the exit code.
pub fn run_fs(command: FsCommand, out: &mut dyn Write) -> Result<u8, String> {
    let io = |e: std::io::Error| e.to_string();
    match command {
        FsCommand::Ls { dir } => {
            let dir = dir.unwrap_or_else(|| PathBuf::from("."));
            let mut rows: Vec<(bool, String, u64)> = Vec::new();
            for entry in std::fs::read_dir(&dir).map_err(|e| at(&dir, &e))? {
                let entry = entry.map_err(|e| at(&dir, &e))?;
                let meta = entry.metadata().map_err(|e| at(&entry.path(), &e))?;
                rows.push((
                    meta.is_dir(),
                    entry.file_name().to_string_lossy().into_owned(),
                    meta.len(),
                ));
            }
            rows.sort_by(|a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
            });
            for (is_dir, name, size) in &rows {
                if *is_dir {
                    writeln!(out, "{:>14}  {name}/", "<DIR>").map_err(io)?;
                } else {
                    writeln!(out, "{size:>14}  {name}").map_err(io)?;
                }
            }
            let folders = rows.iter().filter(|r| r.0).count();
            writeln!(out, "{folders} folders, {} files", rows.len() - folders).map_err(io)?;
            Ok(0)
        }
        FsCommand::Mkdir { dir } => {
            std::fs::create_dir_all(&dir).map_err(|e| at(&dir, &e))?;
            writeln!(out, "{}", dir.display()).map_err(io)?;
            Ok(0)
        }
        FsCommand::Mv {
            from,
            to,
            overwrite,
        } => {
            if !from.exists() {
                return Err(at(&from, &"does not exist"));
            }
            let to = target(&from, &to)?;
            if to.exists() && (!overwrite || to.is_dir()) {
                return Err(at(&to, &"exists; pass --overwrite to replace a file"));
            }
            if to.starts_with(&from) && to != from {
                return Err(at(&to, &"is inside the item being moved"));
            }
            if std::fs::rename(&from, &to).is_err() {
                // another drive: copy, then remove the source only after the copy succeeded
                let mut n = 0;
                copy_tree(&from, &to, overwrite, &mut n)?;
                if from.is_dir() {
                    std::fs::remove_dir_all(&from).map_err(|e| at(&from, &e))?;
                } else {
                    std::fs::remove_file(&from).map_err(|e| at(&from, &e))?;
                }
            }
            writeln!(out, "{} -> {}", from.display(), to.display()).map_err(io)?;
            Ok(0)
        }
        FsCommand::Cp {
            from,
            to,
            overwrite,
        } => {
            if !from.exists() {
                return Err(at(&from, &"does not exist"));
            }
            let to = target(&from, &to)?;
            let mut n = 0;
            copy_tree(&from, &to, overwrite, &mut n)?;
            writeln!(out, "{n} files -> {}", to.display()).map_err(io)?;
            Ok(0)
        }
    }
}
