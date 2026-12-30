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

/// The most files one folder export writes, and how deep it goes.
pub const MAX_FOLDER_FILES: usize = 200_000;
const MAX_DEPTH: usize = 40;

impl Session {
    /// A texture `.bin` as a DDS file with all its levels (a `.dds` file is returned as stored).
    ///
    /// # Errors
    ///
    /// Fails when the resource is not a block-compressed texture.
    pub fn texture_dds(&self, vpath: &str) -> Result<Vec<u8>, SessionError> {
        let data = self.read(vpath)?;
        if data.starts_with(b"DDS ") {
            return Ok(data);
        }
        let name = vpath.rsplit('/').next().unwrap_or(vpath);
        let known = if name.to_ascii_lowercase().ends_with(".(texture).bin") {
            self.texture_db_size(vpath)
        } else {
            None
        };
        let hi = self.hi_sibling(vpath);
        adv_core::preview::texture_dds(&data, hi.as_deref(), known, &self.limits)
            .map_err(|e| SessionError::Failed(format!("{vpath}: {e}")))
    }

    /// Writes a folder with everything below it (also inside `.pak` archives) into a new folder
    /// `dir/<folder name>_<mode>`, repeating the sub-folders. `mode` is `raw` (every file as stored)
    /// `png` (every texture as a picture) or `dds` (every texture with all its levels), `glb` or `obj` (every model) or `video` (every video as stored); other files are left out. A file that cannot be read
    /// or converted is listed in `failed` and the rest are still written.
    ///
    /// # Errors
    ///
    /// Fails when `mode` is unknown, the folder cannot be listed or the target cannot be made.
    pub fn export_folder(
        &self,
        vpath: &str,
        dir: &Path,
        mode: &str,
    ) -> Result<BankExport, SessionError> {
        if !matches!(
            mode,
            "raw" | "png" | "dds" | "glb" | "obj" | "video" | "avi"
        ) {
            return Err(SessionError::Failed(format!(
                "{vpath}: unknown export mode {mode:?}"
            )));
        }
        let name = vpath.rsplit('/').next().unwrap_or(vpath);
        let root = unique_path(dir, &format!("{}_{mode}", safe_name(name, "folder")));
        std::fs::create_dir_all(&root)
            .map_err(|e| SessionError::Failed(format!("{}: {e}", root.display())))?;
        let mut out = BankExport {
            folder: root.clone(),
            ..BankExport::default()
        };
        let mut seen = 0usize;
        self.export_walk(vpath, &root, mode, 0, &mut seen, &mut out)?;
        Ok(out)
    }

    fn export_walk(
        &self,
        vpath: &str,
        target: &Path,
        mode: &str,
        depth: usize,
        seen: &mut usize,
        out: &mut BankExport,
    ) -> Result<(), SessionError> {
        if depth > MAX_DEPTH {
            out.failed
                .push(format!("{vpath}: folders are nested too deep"));
            return Ok(());
        }
        for item in self.list(vpath)? {
            if *seen >= MAX_FOLDER_FILES {
                out.failed
                    .push(format!("{vpath}: stopped after {MAX_FOLDER_FILES} files"));
                return Ok(());
            }
            let child = if vpath.is_empty() {
                item.name.clone()
            } else {
                format!("{vpath}/{}", item.name)
            };
            if item.is_dir {
                let sub = target.join(safe_name(&item.name, "folder"));
                if let Err(e) = self.export_walk(&child, &sub, mode, depth + 1, seen, out) {
                    out.failed.push(format!("{child}: {e}"));
                }
                continue;
            }
            let wanted = match mode {
                "raw" => None,
                "glb" | "obj" => Some(adv_core::browse::FileKind::Model),
                "video" | "avi" => Some(adv_core::browse::FileKind::Video),
                _ => Some(adv_core::browse::FileKind::Texture),
            };
            if wanted.is_some_and(|k| item.kind != k) {
                continue;
            }
            *seen += 1;
            let one = std::fs::create_dir_all(target)
                .map_err(|e| SessionError::Failed(format!("{}: {e}", target.display())))
                .and_then(|()| {
                    if mode == "raw" || mode == "video" {
                        self.copy_out(&child, target).map(|_| ())
                    } else if mode == "avi" {
                        let stem = item.name.rsplit_once('.').map_or(&*item.name, |(s, _)| s);
                        let dest =
                            unique_path(target, &format!("{}.avi", safe_name(stem, "video")));
                        self.video_avi(&child, &dest).map(|_| ())
                    } else if mode == "glb" || mode == "obj" {
                        let stem = item.name.rsplit_once('.').map_or(&*item.name, |(s, _)| s);
                        let stem = stem.split(".(").next().unwrap_or(stem);
                        let dest =
                            unique_path(target, &format!("{}.{mode}", safe_name(stem, "model")));
                        let bytes = if mode == "glb" {
                            self.glb(&child)
                        } else {
                            self.obj(&child).map(String::into_bytes)
                        };
                        bytes.and_then(|b| {
                            std::fs::write(&dest, b).map_err(|e| {
                                SessionError::Failed(format!("{}: {e}", dest.display()))
                            })
                        })
                    } else if mode == "dds" {
                        self.texture_dds(&child).and_then(|bytes| {
                            let stem = item.name.rsplit_once('.').map_or(&*item.name, |(s, _)| s);
                            let stem = stem.strip_suffix(".(texture)").unwrap_or(stem);
                            let dest =
                                unique_path(target, &format!("{}.dds", safe_name(stem, "texture")));
                            std::fs::write(&dest, bytes).map_err(|e| {
                                SessionError::Failed(format!("{}: {e}", dest.display()))
                            })
                        })
                    } else {
                        match self.preview(&child, adv_core::preview::Options::default())? {
                            adv_core::preview::Preview::Image { png, .. } => {
                                let stem =
                                    item.name.rsplit_once('.').map_or(&*item.name, |(s, _)| s);
                                let dest = unique_path(
                                    target,
                                    &format!("{}.png", safe_name(stem, "texture")),
                                );
                                std::fs::write(&dest, png).map_err(|e| {
                                    SessionError::Failed(format!("{}: {e}", dest.display()))
                                })
                            }
                            _ => Err(SessionError::Failed("not a picture".to_owned())),
                        }
                    }
                });
            match one {
                Ok(()) => out.written += 1,
                Err(e) => out.failed.push(format!("{child}: {e}")),
            }
        }
        Ok(())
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

    #[test]
    fn folders_export_with_their_sub_folders() {
        let src = tempfile::tempdir().expect("tmp");
        let out = tempfile::tempdir().expect("tmp");
        std::fs::create_dir_all(src.path().join("a/b")).expect("mkdir");
        std::fs::write(src.path().join("a/one.txt"), b"1").expect("write");
        std::fs::write(src.path().join("a/b/two.txt"), b"22").expect("write");
        let session = Session::open(src.path()).expect("open");
        let r = session
            .export_folder("a", out.path(), "raw")
            .expect("export");
        assert_eq!(r.written, 2, "{:?}", r.failed);
        assert!(r.folder.join("one.txt").is_file());
        assert!(r.folder.join("b/two.txt").is_file());
        let r = session
            .export_folder("a", out.path(), "png")
            .expect("export");
        assert_eq!(r.written, 0);
        assert!(session.export_folder("a", out.path(), "zip").is_err());
        std::fs::write(src.path().join("a/clip.ogv"), b"OggS").expect("write");
        for mode in ["glb", "obj"] {
            assert_eq!(
                session
                    .export_folder("a", out.path(), mode)
                    .expect(mode)
                    .written,
                0
            );
        }
        let v = session
            .export_folder("a", out.path(), "video")
            .expect("video");
        assert_eq!(v.written, 1, "{:?}", v.failed);
        assert!(v.folder.join("clip.ogv").is_file());
        assert_eq!(
            session
                .export_folder("a", out.path(), "dds")
                .expect("dds")
                .written,
            0
        );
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
                .export_bank("Voice.fsb", work.path(), "flac")
                .is_err()
        );
        let ogg = session
            .export_bank("Voice.fsb", work.path(), "ogg")
            .expect("ogg");
        assert_eq!(
            (ogg.written, ogg.failed.len()),
            (0, 1),
            "PCM banks have no Ogg form"
        );

        let a = session.copy_out("Voice.fsb", work.path()).expect("copy");
        let b = session.copy_out("Voice.fsb", work.path()).expect("copy");
        assert_eq!(a, work.path().join("Voice.fsb"));
        assert_eq!(b, work.path().join("Voice_2.fsb"));
        assert_eq!(std::fs::read(&a).expect("read"), pcm_bank());
    }
}
