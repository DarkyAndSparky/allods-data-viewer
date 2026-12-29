//! A read-only look at the memory of a running process, to analyse data formats.
//!
//! Nothing here writes to a process, injects code, attaches a debugger or suspends a thread:
//! a process is opened for query and read only, and its memory is copied out. On Windows the
//! calls are `OpenProcess`, `ReadProcessMemory`, `VirtualQueryEx` and the tool-help snapshots;
//! on Linux (also for a Wine process) the files of `/proc` are read. On other systems
//! [`AVAILABLE`] is `false`.
//!
//! The platform part gives [`Process`]; everything else (the minidump writer, the string scan,
//! the stack scan) is plain code over bytes and is tested on its own.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as sys;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as sys;

#[cfg(not(any(target_os = "linux", windows)))]
mod other;
#[cfg(not(any(target_os = "linux", windows)))]
use other as sys;

pub mod minidump;
pub mod scan;

pub use sys::{AVAILABLE, Process, processes};

/// One running process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcInfo {
    /// The process id.
    pub pid: u32,
    /// The name of the program (the file name of the executable).
    pub name: String,
}

/// A program or library loaded into a process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    /// File name, as `game.exe`.
    pub name: String,
    /// Full path (may be empty).
    pub path: String,
    /// Address of the first byte.
    pub base: u64,
    /// Size in bytes.
    pub size: u64,
}

/// A run of pages with the same protection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    /// Address of the first byte.
    pub start: u64,
    /// Size in bytes.
    pub size: u64,
    /// Can be read.
    pub read: bool,
    /// Can be written (by the process).
    pub write: bool,
    /// Holds code.
    pub exec: bool,
    /// The file it is mapped from, or a label such as `[stack]`; empty for plain memory.
    pub label: String,
}

impl Region {
    /// `rwx` letters as in `/proc/PID/maps`.
    #[must_use]
    pub fn perms(&self) -> String {
        format!(
            "{}{}{}",
            if self.read { 'r' } else { '-' },
            if self.write { 'w' } else { '-' },
            if self.exec { 'x' } else { '-' }
        )
    }

    /// One past the last byte.
    #[must_use]
    pub fn end(&self) -> u64 {
        self.start.saturating_add(self.size)
    }
}

/// A thread of a process, with its stack when that is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    /// The thread id.
    pub tid: u32,
    /// Lowest and highest address of the stack.
    pub stack: Option<(u64, u64)>,
}

/// Reads `len` bytes at `addr`. Pages that cannot be read become zero bytes; the second value
/// is how many bytes were really read.
///
/// # Errors
/// When the first page cannot be read either, or `len` is more than `max`.
pub fn read_padded(
    p: &Process,
    addr: u64,
    len: usize,
    max: usize,
) -> Result<(Vec<u8>, usize), String> {
    if len > max {
        return Err(format!("{len} bytes is more than the limit of {max}"));
    }
    let mut buf = vec![0u8; len];
    let mut ok = 0usize;
    let mut off = 0usize;
    while off < len {
        let a = addr.wrapping_add(off as u64);
        match p.read_at(a, &mut buf[off..]) {
            Ok(n) if n > 0 => {
                ok += n;
                off += n;
            }
            _ => {
                // Skip the unreadable page, so one bad page does not hide its neighbours.
                off += (0x1000 - (a & 0xfff) as usize).min(len - off);
            }
        }
    }
    if ok == 0 && len > 0 {
        return Err(format!("{addr:#x}: memory cannot be read"));
    }
    Ok((buf, ok))
}

/// Finds the module that holds `addr`.
#[must_use]
pub fn module_at(modules: &[Module], addr: u64) -> Option<&Module> {
    modules
        .iter()
        .find(|m| addr >= m.base && addr < m.base.saturating_add(m.size))
}

/// Parses `0x1000`, `1000h`-less hexadecimal or decimal numbers of the command line.
///
/// # Errors
/// A message when the text is not a number.
pub fn parse_number(text: &str) -> Result<u64, String> {
    let t = text.trim().replace('_', "");
    let r = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u64::from_str_radix(h, 16)
    } else {
        t.parse::<u64>()
    };
    r.map_err(|_| format!("{text:?} is not a number (use 4096 or 0x1000)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(parse_number("0x10").unwrap(), 16);
        assert_eq!(parse_number("4_096").unwrap(), 4096);
        assert!(parse_number("zz").is_err());
    }

    #[test]
    fn module_lookup() {
        let m = vec![Module {
            name: "a.dll".into(),
            path: String::new(),
            base: 0x1000,
            size: 0x100,
        }];
        assert!(module_at(&m, 0x10ff).is_some());
        assert!(module_at(&m, 0x1100).is_none());
    }

    #[test]
    fn region_perms() {
        let r = Region {
            start: 0,
            size: 16,
            read: true,
            write: false,
            exec: true,
            label: String::new(),
        };
        assert_eq!(r.perms(), "r-x");
        assert_eq!(r.end(), 16);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn reads_its_own_memory() {
        static MARK: [u8; 16] = *b"adv-proc-marker!";
        let me = Process::open(std::process::id()).unwrap();
        let (bytes, ok) = read_padded(&me, MARK.as_ptr() as u64, 16, 1 << 20).unwrap();
        assert_eq!(&bytes, &MARK);
        assert_eq!(ok, 16);
        // The static is inside a mapped region of this very program.
        let regions = me.regions().unwrap();
        let a = MARK.as_ptr() as u64;
        assert!(
            regions
                .iter()
                .any(|r| a >= r.start && a < r.end() && r.read)
        );
        let mods = me.modules().unwrap();
        assert!(module_at(&mods, a).is_some());
        assert!(
            me.threads()
                .unwrap()
                .iter()
                .any(|t| t.tid == std::process::id())
        );
        let list = processes().unwrap();
        assert!(list.iter().any(|p| p.pid == std::process::id()));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unreadable_memory_is_zero_filled() {
        let me = Process::open(std::process::id()).unwrap();
        // Page zero is never mapped.
        assert!(read_padded(&me, 0, 64, 1 << 20).is_err());
        assert!(read_padded(&me, 0, 1 << 21, 1 << 20).is_err());
    }
}
