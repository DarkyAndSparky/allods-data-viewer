//! `adv proc`: a read-only look at the memory of a running process (the game client, to
//! analyse its data formats). Nothing is written into a process, nothing is injected, no
//! debugger is attached and no thread is stopped; results are copies in files of our own.

use std::io::Write;
use std::path::PathBuf;

use adv_proc::{Module, Process, Region};
use clap::Subcommand;

/// Subcommands of `adv proc`.
#[derive(Subcommand)]
#[allow(missing_docs)]
pub enum ProcCommand {
    /// List the running processes.
    List {
        /// Only the names that contain this text (any case).
        #[arg(long)]
        name: Option<String>,
    },
    /// The programs and libraries loaded into a process, with address and size.
    Modules {
        /// The process id (see `adv proc list`).
        pid: u32,
    },
    /// The memory regions of a process with their protection (`rwx`).
    Regions {
        pid: u32,
        /// Only regions that can be read.
        #[arg(long)]
        readable: bool,
    },
    /// The threads of a process with their stack limits (when known).
    Threads { pid: u32 },
    /// Print memory as a hex dump.
    Read {
        pid: u32,
        /// Address, `0x1000` or decimal.
        address: String,
        /// How many bytes (default 256, at most 65536).
        #[arg(default_value_t = 256)]
        size: usize,
    },
    /// Copy memory to a file: one module, an address range or all readable memory; as raw
    /// bytes or as a minidump (`.dmp`) that WinDbg, IDA, x64dbg or Ghidra can open.
    Dump {
        pid: u32,
        /// A module by name (as in `adv proc modules`).
        #[arg(long)]
        module: Option<String>,
        /// Start of a range (with `--size`).
        #[arg(long)]
        address: Option<String>,
        #[arg(long)]
        size: Option<String>,
        /// Every readable region.
        #[arg(long)]
        all: bool,
        /// Write a minidump (modules and memory ranges) instead of raw bytes.
        #[arg(long)]
        minidump: bool,
        /// The file; default: `proc_PID_what.bin` (or `.dmp`) in the work folder.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Replace an existing file.
        #[arg(long)]
        overwrite: bool,
        /// Refuse to copy more than this many MiB.
        #[arg(long, default_value_t = 2048)]
        limit_mib: u64,
    },
    /// Find text in memory (ASCII and UTF-16): names, paths, messages of the client.
    Strings {
        pid: u32,
        /// Only inside this module.
        #[arg(long)]
        module: Option<String>,
        /// Shortest string, in characters.
        #[arg(long, default_value_t = 6)]
        min_len: usize,
        /// Only strings that contain this text (any case).
        #[arg(long)]
        grep: Option<String>,
        /// Stop after this many.
        #[arg(long, default_value_t = 200)]
        limit: usize,
    },
    /// Stack of a thread as `module+offset` values that point into code (a scan, not an exact
    /// unwind: nothing is stopped, so old values show too).
    Stack {
        pid: u32,
        /// The thread id (default: the first thread whose stack is known).
        #[arg(long)]
        tid: Option<u32>,
        /// Word size of the process: 4 or 8 (default: the size of this program).
        #[arg(long)]
        ptr_size: Option<usize>,
        /// Show at most this many values.
        #[arg(long, default_value_t = 64)]
        limit: usize,
    },
}

fn not_available() -> String {
    "reading the memory of a process is not available on this system".into()
}

fn find_module<'a>(mods: &'a [Module], name: &str) -> Result<&'a Module, String> {
    let l = name.to_lowercase();
    mods.iter()
        .find(|m| m.name.to_lowercase() == l)
        .or_else(|| mods.iter().find(|m| m.name.to_lowercase().contains(&l)))
        .ok_or_else(|| format!("no module named {name:?}; see `adv proc modules`"))
}

/// Runs `adv proc ...`.
///
/// # Errors
/// A message for the user.
pub fn run_proc(cmd: ProcCommand, out: &mut dyn Write) -> Result<u8, String> {
    if !adv_proc::AVAILABLE {
        return Err(not_available());
    }
    match cmd {
        ProcCommand::List { name } => list(name, out),
        ProcCommand::Modules { pid } => modules(pid, out),
        ProcCommand::Regions { pid, readable } => regions(pid, readable, out),
        ProcCommand::Threads { pid } => threads(pid, out),
        ProcCommand::Read { pid, address, size } => read(pid, &address, size, out),
        ProcCommand::Dump { .. } => dump(cmd, out),
        ProcCommand::Strings {
            pid,
            module,
            min_len,
            grep,
            limit,
        } => strings(pid, module, min_len, grep, limit, out),
        ProcCommand::Stack {
            pid,
            tid,
            ptr_size,
            limit,
        } => stack(pid, tid, ptr_size, limit, out),
    }
}

#[inline(never)]
fn list(name: Option<String>, out: &mut dyn Write) -> Result<u8, String> {
    let q = name.map(|n| n.to_lowercase());
    for p in adv_proc::processes()? {
        if q.as_ref().is_none_or(|q| p.name.to_lowercase().contains(q)) {
            say!(out, "{}\t{}", p.pid, p.name);
        }
    }
    Ok(0)
}

#[inline(never)]
fn modules(pid: u32, out: &mut dyn Write) -> Result<u8, String> {
    for m in Process::open(pid)?.modules()? {
        say!(
            out,
            "{:#018x}\t{:#x}\t{}\t{}",
            m.base,
            m.size,
            m.name,
            m.path
        );
    }
    Ok(0)
}

#[inline(never)]
fn regions(pid: u32, readable: bool, out: &mut dyn Write) -> Result<u8, String> {
    for r in Process::open(pid)?.regions()? {
        if !readable || r.read {
            say!(
                out,
                "{:#018x}\t{:#x}\t{}\t{}",
                r.start,
                r.size,
                r.perms(),
                r.label
            );
        }
    }
    Ok(0)
}

#[inline(never)]
fn threads(pid: u32, out: &mut dyn Write) -> Result<u8, String> {
    for t in Process::open(pid)?.threads()? {
        match t.stack {
            Some((lo, hi)) => say!(out, "{}\tstack {lo:#x}-{hi:#x}\t{:#x}", t.tid, hi - lo),
            None => say!(out, "{}\tstack unknown", t.tid),
        }
    }
    Ok(0)
}

fn hex_lines(bytes: &[u8], base: u64, out: &mut dyn Write) {
    for (i, row) in bytes.chunks(16).enumerate() {
        let mut hex = String::new();
        for k in 0..16 {
            match row.get(k) {
                Some(b) => hex.push_str(&format!("{b:02x} ")),
                None => hex.push_str("   "),
            }
        }
        let text: String = row
            .iter()
            .map(|&b| {
                if (0x20..0x7f).contains(&b) {
                    b as char
                } else {
                    '.'
                }
            })
            .collect();
        say!(out, "{:#018x}  {hex} {text}", base + (i * 16) as u64);
    }
}

#[inline(never)]
fn read(pid: u32, address: &str, size: usize, out: &mut dyn Write) -> Result<u8, String> {
    let addr = adv_proc::parse_number(address)?;
    let p = Process::open(pid)?;
    let (bytes, _) = adv_proc::read_padded(&p, addr, size, 65536)?;
    hex_lines(&bytes, addr, out);
    Ok(0)
}

/// What `adv proc dump` copies: a name for the file and the ranges.
fn dump_plan(
    p: &Process,
    module: Option<&str>,
    address: Option<&str>,
    size: Option<&str>,
    all: bool,
) -> Result<(String, Vec<(u64, u64)>), String> {
    match (module, address, all) {
        (Some(m), None, false) => {
            let mods = p.modules()?;
            let m = find_module(&mods, m)?;
            let name = m
                .name
                .replace(|c: char| !c.is_alphanumeric() && c != '.', "_");
            Ok((name, vec![(m.base, m.size)]))
        }
        (None, Some(a), false) => {
            let a = adv_proc::parse_number(a)?;
            let n = adv_proc::parse_number(size.ok_or("--address needs --size")?)?;
            Ok((format!("{a:x}"), vec![(a, n)]))
        }
        (None, None, true) => {
            let ranges = p
                .regions()?
                .iter()
                .filter(|r| r.read)
                .map(|r| (r.start, r.size))
                .collect();
            Ok(("all".into(), ranges))
        }
        _ => Err("pick one of --module NAME, --address A --size N, or --all".into()),
    }
}

#[inline(never)]
fn dump(cmd: ProcCommand, out: &mut dyn Write) -> Result<u8, String> {
    let ProcCommand::Dump {
        pid,
        module,
        address,
        size,
        all,
        minidump,
        output,
        overwrite,
        limit_mib,
    } = cmd
    else {
        return Err("internal: not a dump".into());
    };
    let p = Process::open(pid)?;
    let (what, ranges) = dump_plan(
        &p,
        module.as_deref(),
        address.as_deref(),
        size.as_deref(),
        all,
    )?;
    let total: u64 = ranges.iter().map(|r| r.1).sum();
    if total > limit_mib.saturating_mul(1 << 20) {
        return Err(format!(
            "{} MiB is more than --limit-mib {limit_mib}",
            total >> 20
        ));
    }
    let path = output.unwrap_or_else(|| {
        let ext = if minidump { "dmp" } else { "bin" };
        crate::work::work_dir()
            .0
            .join(format!("proc_{pid}_{what}.{ext}"))
    });
    crate::refuse_existing(&path, overwrite)?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let file = std::fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut w = std::io::BufWriter::new(file);
    let mut unread = 0u64;
    let mut reader =
        |addr: u64, buf: &mut [u8]| match adv_proc::read_padded(&p, addr, buf.len(), usize::MAX) {
            Ok((b, ok)) => {
                buf.copy_from_slice(&b);
                unread += (buf.len() - ok) as u64;
            }
            Err(_) => unread += buf.len() as u64,
        };
    let written = if minidump {
        let mods = p.modules()?;
        let arch = if cfg!(target_arch = "x86") {
            adv_proc::minidump::ARCH_X86
        } else if cfg!(target_arch = "aarch64") {
            adv_proc::minidump::ARCH_ARM64
        } else {
            adv_proc::minidump::ARCH_AMD64
        };
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as u32);
        adv_proc::minidump::write_minidump(&mut w, arch, stamp, &mods, &ranges, &mut reader)
    } else {
        let mut n = 0u64;
        let mut buf = vec![0u8; 1 << 20];
        let mut res = Ok(0u64);
        'ranges: for (start, len) in &ranges {
            let mut done = 0u64;
            while done < *len {
                let k = usize::try_from((*len - done).min(buf.len() as u64)).unwrap_or(buf.len());
                reader(start + done, &mut buf[..k]);
                if let Err(e) = w.write_all(&buf[..k]) {
                    res = Err(e);
                    break 'ranges;
                }
                done += k as u64;
                n += k as u64;
            }
        }
        res.map(|_| n)
    }
    .map_err(|e| format!("{}: {e}", path.display()))?;
    w.flush().map_err(|e| format!("{}: {e}", path.display()))?;
    say!(
        out,
        "{}: {written} bytes, {} range(s), {unread} bytes could not be read (zeros)",
        path.display(),
        ranges.len()
    );
    Ok(0)
}

/// Windows of memory for the string scan: size and the part that is not reported again.
const WINDOW: usize = 16 << 20;
const OVERLAP: usize = 4096;

#[inline(never)]
fn strings(
    pid: u32,
    module: Option<String>,
    min_len: usize,
    grep: Option<String>,
    limit: usize,
    out: &mut dyn Write,
) -> Result<u8, String> {
    let p = Process::open(pid)?;
    let regions: Vec<Region> = match &module {
        Some(name) => {
            let mods = p.modules()?;
            let m = find_module(&mods, name)?;
            vec![Region {
                start: m.base,
                size: m.size,
                read: true,
                write: false,
                exec: false,
                label: m.name.clone(),
            }]
        }
        None => p.regions()?.into_iter().filter(|r| r.read).collect(),
    };
    let needle = grep.map(|g| g.to_lowercase());
    let mut shown = 0usize;
    'regions: for r in &regions {
        let mut at = 0u64;
        while at < r.size {
            let len = usize::try_from((r.size - at).min(WINDOW as u64)).unwrap_or(WINDOW);
            let Ok((buf, _)) = adv_proc::read_padded(&p, r.start + at, len, usize::MAX) else {
                at += len as u64;
                continue;
            };
            let last = at + len as u64 >= r.size;
            let until = if last {
                len
            } else {
                len.saturating_sub(OVERLAP)
            };
            let mut stop = false;
            adv_proc::scan::scan_strings(&buf, r.start + at, min_len, until, &mut |f| {
                if needle
                    .as_ref()
                    .is_some_and(|n| !f.text.to_lowercase().contains(n))
                {
                    return true;
                }
                say!(
                    out,
                    "{:#018x}\t{}\t{}",
                    f.addr,
                    if f.wide { "w" } else { "a" },
                    f.text
                );
                shown += 1;
                stop = shown >= limit;
                !stop
            });
            if stop {
                break 'regions;
            }
            at += until.max(1) as u64;
        }
    }
    if shown == 0 {
        say!(out, "no strings found");
    }
    Ok(0)
}

#[inline(never)]
fn stack(
    pid: u32,
    tid: Option<u32>,
    ptr_size: Option<usize>,
    limit: usize,
    out: &mut dyn Write,
) -> Result<u8, String> {
    let p = Process::open(pid)?;
    let threads = p.threads()?;
    let t = threads
        .iter()
        .find(|t| tid.is_none_or(|id| t.tid == id) && t.stack.is_some())
        .ok_or("no thread with a known stack (give --tid, see `adv proc threads`)")?;
    let (lo, hi) = t.stack.ok_or("stack unknown")?;
    let len = usize::try_from(hi - lo).map_err(|_| "stack is too large")?;
    let (bytes, _) = adv_proc::read_padded(&p, lo, len, 256 << 20)?;
    let ptr = ptr_size.unwrap_or(std::mem::size_of::<usize>());
    if ptr != 4 && ptr != 8 {
        return Err("--ptr-size is 4 or 8".into());
    }
    let hits = adv_proc::scan::scan_stack(&bytes, lo, ptr, &p.modules()?, &p.regions()?);
    say!(out, "thread {} stack {lo:#x}-{hi:#x}", t.tid);
    for h in hits.iter().take(limit) {
        say!(
            out,
            "{:#018x}\t{:#x}\t{}+{:#x}",
            h.slot,
            h.value,
            h.module,
            h.offset
        );
    }
    if hits.is_empty() {
        say!(out, "no values that point into code");
    }
    Ok(0)
}
