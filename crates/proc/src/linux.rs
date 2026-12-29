//! The Linux reader: `/proc` files only (std, no `unsafe`). Works for Wine processes too.

use std::fs::File;
use std::os::unix::fs::FileExt;

use crate::{Module, ProcInfo, Region, Thread};

/// `true`: `/proc` is read.
pub const AVAILABLE: bool = true;

/// An open process: its `/proc/PID/mem` file, opened for reading only.
#[derive(Debug)]
pub struct Process {
    pid: u32,
    mem: File,
}

/// Lists the processes by the folders of `/proc`.
///
/// # Errors
/// When `/proc` cannot be read.
pub fn processes() -> Result<Vec<ProcInfo>, String> {
    let mut out = Vec::new();
    for e in std::fs::read_dir("/proc").map_err(|e| format!("/proc: {e}"))? {
        let Ok(e) = e else { continue };
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let name = std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .map(|s| s.trim_end().to_string())
            .unwrap_or_default();
        out.push(ProcInfo { pid, name });
    }
    out.sort_by_key(|p| p.pid);
    Ok(out)
}

/// Takes five blank-separated words off the front of a `maps` line; the rest is the label.
fn split5(line: &str) -> Option<([&str; 5], &str)> {
    let mut rest = line;
    let mut words = [""; 5];
    for w in &mut words {
        rest = rest.trim_start();
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        if end == 0 {
            return None;
        }
        *w = &rest[..end];
        rest = &rest[end..];
    }
    Some((words, rest.trim()))
}

/// Reads the text of `/proc/PID/maps`.
pub(crate) fn parse_maps(text: &str) -> Vec<Region> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(([range, perms, ..], label)) = split5(line) else {
            continue;
        };
        let Some((a, b)) = range.split_once('-') else {
            continue;
        };
        let (Ok(start), Ok(end)) = (u64::from_str_radix(a, 16), u64::from_str_radix(b, 16)) else {
            continue;
        };
        let p = perms.as_bytes();
        if p.len() < 3 {
            continue;
        }
        out.push(Region {
            start,
            size: end.saturating_sub(start),
            read: p[0] == b'r',
            write: p[1] == b'w',
            exec: p[2] == b'x',
            label: label.to_string(),
        });
    }
    out
}

impl Process {
    /// Opens a process for reading.
    ///
    /// # Errors
    /// When the process does not exist or may not be read (another user, or `ptrace_scope`).
    pub fn open(pid: u32) -> Result<Self, String> {
        let path = format!("/proc/{pid}/mem");
        let mem = File::open(&path).map_err(|e| {
            format!(
                "process {pid}: {e} (reading another process needs the same user and, on many \
                 systems, `kernel.yama.ptrace_scope=0` or root)"
            )
        })?;
        Ok(Self { pid, mem })
    }

    /// The memory regions, in address order.
    ///
    /// # Errors
    /// When the `maps` file cannot be read.
    pub fn regions(&self) -> Result<Vec<Region>, String> {
        let text = std::fs::read_to_string(format!("/proc/{}/maps", self.pid))
            .map_err(|e| format!("process {}: {e}", self.pid))?;
        Ok(parse_maps(&text))
    }

    /// The loaded programs and libraries: every file with an executable mapping, from its
    /// first to its last byte.
    ///
    /// # Errors
    /// When the `maps` file cannot be read.
    pub fn modules(&self) -> Result<Vec<Module>, String> {
        let mut out: Vec<Module> = Vec::new();
        let regions = self.regions()?;
        let code: Vec<&str> = regions
            .iter()
            .filter(|r| r.exec && r.label.starts_with('/'))
            .map(|r| r.label.as_str())
            .collect();
        for r in &regions {
            if !r.label.starts_with('/') || !code.contains(&r.label.as_str()) {
                continue;
            }
            if let Some(m) = out.iter_mut().find(|m| m.path == r.label) {
                m.base = m.base.min(r.start);
                m.size = m.size.max(r.end() - m.base);
            } else {
                let name = r.label.rsplit('/').next().unwrap_or(&r.label).to_string();
                out.push(Module {
                    name,
                    path: r.label.clone(),
                    base: r.start,
                    size: r.size,
                });
            }
        }
        out.sort_by_key(|m| m.base);
        Ok(out)
    }

    /// The threads; the stack is known for the main thread only (the `[stack]` mapping).
    ///
    /// # Errors
    /// When the `task` folder cannot be read.
    pub fn threads(&self) -> Result<Vec<Thread>, String> {
        let stack = self
            .regions()?
            .into_iter()
            .find(|r| r.label == "[stack]")
            .map(|r| (r.start, r.end()));
        let mut out = Vec::new();
        for e in std::fs::read_dir(format!("/proc/{}/task", self.pid))
            .map_err(|e| format!("process {}: {e}", self.pid))?
        {
            let Ok(e) = e else { continue };
            if let Some(tid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) {
                out.push(Thread {
                    tid,
                    stack: if tid == self.pid { stack } else { None },
                });
            }
        }
        out.sort_by_key(|t| t.tid);
        Ok(out)
    }

    /// Reads memory at `addr`; the number of bytes read can be less than asked.
    ///
    /// # Errors
    /// When nothing can be read there.
    pub fn read_at(&self, addr: u64, buf: &mut [u8]) -> Result<usize, String> {
        if buf.is_empty() {
            return Ok(0);
        }
        self.mem
            .read_at(buf, addr)
            .map_err(|e| format!("{addr:#x}: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_lines() {
        let text = "00400000-0040b000 r-xp 00000000 08:01 1234 /usr/bin/my prog\n\
                    7ffc1000-7ffc2000 rw-p 00000000 00:00 0   [stack]\n\
                    7f000000-7f001000 ---p 00000000 00:00 0\n";
        let r = parse_maps(text);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].label, "/usr/bin/my prog");
        assert_eq!(r[0].perms(), "r-x");
        assert_eq!(r[0].size, 0xb000);
        assert_eq!(r[1].label, "[stack]");
        assert_eq!(r[1].perms(), "rw-");
        assert_eq!(r[2].label, "");
        assert_eq!(r[2].perms(), "---");
    }
}
