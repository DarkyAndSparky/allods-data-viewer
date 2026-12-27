//! Export for people who work on copies: a file into a work folder, and every stream of a sound
//! bank as WAV or MP3 files in a folder of their own. Nothing is ever replaced: a name that is
//! taken gets `_2`, `_3`, ... and the game files are only read.

use std::path::{Path, PathBuf};

use adv_core::fsb::{parse_bank, unwrap_bank};

use crate::{Session, SessionError};

/// The most streams one export writes (a bank is far smaller; this stops a damaged header).
pub const MAX_STREAMS: usize = 200_000;

/// What one bank export did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BankExport {
    /// The folder the files went to.
    pub folder: PathBuf,
    /// Files written.
    pub written: usize,
    /// Streams that could not be decoded or written, each with the reason.
    pub failed: Vec<String>,
}

/// A name that is safe on Windows and Linux: forbidden characters become `_`, trailing dots and
/// spaces go, reserved device names get a `_` in front, an empty name becomes `fallback`.
#[must_use]
pub fn safe_name(name: &str, fallback: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    s.truncate(s.trim_end_matches(['.', ' ']).len());
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|p| {
            stem.strip_prefix(p)
                .is_some_and(|n| n.len() == 1 && n != "0")
        });
    if reserved {
        s.insert(0, '_');
    }
    if s.is_empty() {
        return fallback.to_owned();
    }
    s.chars().take(120).collect()
}

/// `dir/name`, or `dir/name_2.ext`, `name_3.ext`, ... for the first one that does not exist.
#[must_use]
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (2..)
        .map(|n| dir.join(format!("{stem}_{n}{ext}")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

impl Session {
    /// Writes the file as it is stored into `dir` (created when missing) under its own name, or a
    /// numbered one when that exists; returns the path written.
    ///
    /// # Errors
    ///
    /// Fails when the resource cannot be read or the file cannot be written.
    pub fn copy_out(&self, vpath: &str, dir: &Path) -> Result<PathBuf, SessionError> {
        let data = self.read(vpath)?;
        std::fs::create_dir_all(dir)
            .map_err(|e| SessionError::Failed(format!("{}: {e}", dir.display())))?;
        let name = safe_name(vpath.rsplit('/').next().unwrap_or(vpath), "file");
        let dest = unique_path(dir, &name);
        std::fs::write(&dest, data)
            .map_err(|e| SessionError::Failed(format!("{}: {e}", dest.display())))?;
        Ok(dest)
    }

    /// Writes every stream of a sound bank into a new folder `dir/<bank name>_wav` (or `_mp3`);
    /// `format` is `wav`, `mp3` or `ogg`. The bank is read and parsed once. A stream that cannot be
    /// converted is listed in `failed` and the rest are still written.
    ///
    /// # Errors
    ///
    /// Fails when the bank cannot be read or parsed, `format` is unknown, or the folder cannot be made.
    pub fn export_bank(
        &self,
        vpath: &str,
        dir: &Path,
        format: &str,
    ) -> Result<BankExport, SessionError> {
        let fail = |m: String| SessionError::Failed(format!("{vpath}: {m}"));
        if !matches!(format, "wav" | "mp3" | "ogg") {
            return Err(fail(format!("unknown sound format {format:?}")));
        }
        let data = self.read(vpath)?;
        let raw = unwrap_bank(std::io::Cursor::new(&data), &self.limits)
            .map_err(|e| fail(e.to_string()))?;
        let bank = parse_bank(&raw, &self.limits).map_err(|e| fail(e.to_string()))?;
        let bank_name = vpath.rsplit('/').next().unwrap_or(vpath);
        let stem = bank_name.rsplit_once('.').map_or(bank_name, |(s, _)| s);
        let folder = unique_path(dir, &format!("{}_{format}", safe_name(stem, "bank")));
        std::fs::create_dir_all(&folder)
            .map_err(|e| SessionError::Failed(format!("{}: {e}", folder.display())))?;
        let names: Vec<String> = match self.preview(vpath, adv_core::preview::Options::default())? {
            adv_core::preview::Preview::Audio { streams } => {
                streams.into_iter().map(|s| s.name).collect()
            }
            _ => Vec::new(),
        };
        let mut out = BankExport {
            folder: folder.clone(),
            ..BankExport::default()
        };
        for i in 0..bank.streams.len().min(MAX_STREAMS) {
            let label = names.get(i).map_or("", String::as_str);
            let file = safe_name(label, &format!("stream_{}", i + 1));
            let bytes = match format {
                "wav" => bank
                    .decode(&raw, i)
                    .map(|p| p.to_wav())
                    .map_err(|e| e.to_string()),
                "ogg" => bank.to_ogg(&raw, i).map_err(|e| e.to_string()),
                _ => {
                    adv_core::preview::audio_mp3(&data, i, &self.limits).map_err(|e| e.to_string())
                }
            };
            match bytes {
                Ok(b) => {
                    let dest = unique_path(&folder, &format!("{file}.{format}"));
                    match std::fs::write(&dest, b) {
                        Ok(()) => out.written += 1,
                        Err(e) => out.failed.push(format!("{}: {e}", dest.display())),
                    }
                }
                Err(e) => out.failed.push(format!("#{} {file}: {e}", i + 1)),
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_and_unique() {
        assert_eq!(safe_name("a/b:c*.wav", "x"), "a_b_c_.wav");
        assert_eq!(safe_name("CON.txt", "x"), "_CON.txt");
        assert_eq!(safe_name("com1", "x"), "_com1");
        assert_eq!(safe_name("com0", "x"), "com0");
        assert_eq!(safe_name("  ..", "x"), "x");
        assert_eq!(safe_name("", "x"), "x");
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::write(dir.path().join("a.txt"), b"1").expect("write");
        assert_eq!(unique_path(dir.path(), "a.txt"), dir.path().join("a_2.txt"));
        std::fs::write(dir.path().join("a_2.txt"), b"1").expect("write");
        assert_eq!(unique_path(dir.path(), "a.txt"), dir.path().join("a_3.txt"));
        assert_eq!(unique_path(dir.path(), "b"), dir.path().join("b"));
    }

    /// A one-stream FSB4 bank: mono 44.1 kHz 16-bit PCM, three samples.
    fn pcm_bank() -> Vec<u8> {
        let data: Vec<u8> = [1i16, -2, 3].iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut d = b"FSB4".to_vec();
        for v in [1u32, 80, data.len() as u32, 0x0004_0000, 0x20] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        d.extend_from_slice(&[0; 8 + 16]);
        let mut h = vec![0u8; 80];
        h[0..2].copy_from_slice(&80u16.to_le_bytes());
        h[2..7].copy_from_slice(b"voice");
        h[32..36].copy_from_slice(&3u32.to_le_bytes());
        h[36..40].copy_from_slice(&(data.len() as u32).to_le_bytes());
        h[48..52].copy_from_slice(&0x30u32.to_le_bytes());
        h[52..56].copy_from_slice(&44_100i32.to_le_bytes());
        h[62..64].copy_from_slice(&1u16.to_le_bytes());
        d.extend_from_slice(&h);
        d.extend_from_slice(&data);
        d
    }

    #[test]
    fn a_bank_goes_to_a_folder_of_wav_files_and_a_file_is_copied_without_replacing() {
        let root = tempfile::tempdir().expect("tmp");
        std::fs::write(root.path().join("Voice.fsb"), pcm_bank()).expect("write");
        let session = Session::open(root.path()).expect("open");
        let work = tempfile::tempdir().expect("tmp");
        let r = session
            .export_bank("Voice.fsb", work.path(), "wav")
            .expect("export");
        assert_eq!((r.written, r.failed.len()), (1, 0), "{r:?}");
        assert_eq!(r.folder, work.path().join("Voice_wav"));
        let wav = std::fs::read(r.folder.join("voice.wav")).expect("wav");
        assert_eq!(&wav[..4], b"RIFF");
        // a second export does not touch the first folder
        let again = session
            .export_bank("Voice.fsb", work.path(), "wav")
            .expect("export");
        assert_eq!(again.folder, work.path().join("Voice_wav_2"));
        assert!(
            session
                .export_bank("Voice.fsb", work.path(), "ogg")
                .is_err()
        );

        let a = session.copy_out("Voice.fsb", work.path()).expect("copy");
        let b = session.copy_out("Voice.fsb", work.path()).expect("copy");
        assert_eq!(a, work.path().join("Voice.fsb"));
        assert_eq!(b, work.path().join("Voice_2.fsb"));
        assert_eq!(std::fs::read(&a).expect("read"), pcm_bank());
    }
}
