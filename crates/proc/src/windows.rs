//! The Windows reader. This is the only file of the project with `unsafe`: calls into the
//! system, all of them to look, none to change. A process is opened with query and read access
//! only (`PROCESS_QUERY_INFORMATION | PROCESS_VM_READ`); nothing is written, injected,
//! suspended or debugged.
#![allow(unsafe_code)]

use std::ffi::c_void;

use windows_sys::Wdk::System::Threading::NtQueryInformationThread;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, PROCESSENTRY32W,
    Process32FirstW, Process32NextW, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
    TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
    PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_NOACCESS, PAGE_READONLY, PAGE_READWRITE,
    PAGE_WRITECOPY, VirtualQueryEx,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, OpenThread, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ, THREAD_QUERY_INFORMATION,
};

use crate::{Module, ProcInfo, Region, Thread};

/// `true`: the Windows calls are used.
pub const AVAILABLE: bool = true;

/// What `NtQueryInformationThread(ThreadBasicInformation)` fills in.
#[repr(C)]
struct ThreadBasicInformation {
    exit_status: i32,
    teb_base_address: *mut c_void,
    client_process: *mut c_void,
    client_thread: *mut c_void,
    affinity_mask: usize,
    priority: i32,
    base_priority: i32,
}

/// A handle that is closed when dropped.
struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the handle was returned by the system and is closed only here.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// An open process (query and read access).
pub struct Process {
    pid: u32,
    handle: Owned,
}

impl std::fmt::Debug for Process {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Process({})", self.pid)
    }
}

fn utf16(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn last_error() -> String {
    std::io::Error::last_os_error().to_string()
}

fn snapshot(flags: u32, pid: u32) -> Result<Owned, String> {
    // SAFETY: plain system call; the result is checked before use.
    let h = unsafe { CreateToolhelp32Snapshot(flags, pid) };
    if h == INVALID_HANDLE_VALUE || h.is_null() {
        Err(last_error())
    } else {
        Ok(Owned(h))
    }
}

/// Lists the processes.
///
/// # Errors
/// When the snapshot cannot be taken.
pub fn processes() -> Result<Vec<ProcInfo>, String> {
    let snap = snapshot(TH32CS_SNAPPROCESS, 0)?;
    // SAFETY: the entry is plain data; `dwSize` is set as the API demands.
    let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut out = Vec::new();
    // SAFETY: `snap.0` is a live snapshot and `e` is a valid entry.
    let mut ok = unsafe { Process32FirstW(snap.0, &mut e) };
    while ok != 0 {
        out.push(ProcInfo {
            pid: e.th32ProcessID,
            name: utf16(&e.szExeFile),
        });
        // SAFETY: as above.
        ok = unsafe { Process32NextW(snap.0, &mut e) };
    }
    out.sort_by_key(|p| p.pid);
    Ok(out)
}

fn region_from(mbi: &MEMORY_BASIC_INFORMATION) -> Region {
    let p = mbi.Protect;
    let readable = mbi.State == MEM_COMMIT
        && p & PAGE_GUARD == 0
        && p & PAGE_NOACCESS == 0
        && p != 0
        && p & (PAGE_READONLY
            | PAGE_READWRITE
            | PAGE_WRITECOPY
            | PAGE_EXECUTE_READ
            | PAGE_EXECUTE_READWRITE
            | PAGE_EXECUTE_WRITECOPY)
            != 0;
    Region {
        start: mbi.BaseAddress as usize as u64,
        size: mbi.RegionSize as u64,
        read: readable,
        write: readable
            && p & (PAGE_READWRITE
                | PAGE_WRITECOPY
                | PAGE_EXECUTE_READWRITE
                | PAGE_EXECUTE_WRITECOPY)
                != 0,
        exec: mbi.State == MEM_COMMIT
            && p & (PAGE_EXECUTE
                | PAGE_EXECUTE_READ
                | PAGE_EXECUTE_READWRITE
                | PAGE_EXECUTE_WRITECOPY)
                != 0,
        label: String::new(),
    }
}

impl Process {
    /// Opens a process for reading.
    ///
    /// # Errors
    /// When the process does not exist or access is denied (a protected process, or one of a
    /// higher privilege: run the program as administrator).
    pub fn open(pid: u32) -> Result<Self, String> {
        // SAFETY: plain system call; the handle is checked and owned afterwards.
        let h = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid) };
        if h.is_null() {
            return Err(format!("process {pid}: {}", last_error()));
        }
        Ok(Self {
            pid,
            handle: Owned(h),
        })
    }

    /// The memory regions that are committed, in address order.
    ///
    /// # Errors
    /// Never in practice; kept for the same shape as other systems.
    pub fn regions(&self) -> Result<Vec<Region>, String> {
        let modules = self.modules().unwrap_or_default();
        let mut out: Vec<Region> = Vec::new();
        let mut addr: usize = 0;
        loop {
            // SAFETY: plain data, filled by the call below.
            let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            // SAFETY: valid handle, valid buffer and its true size.
            let got = unsafe {
                VirtualQueryEx(
                    self.handle.0,
                    addr as *const c_void,
                    &mut mbi,
                    std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                )
            };
            if got == 0 || mbi.RegionSize == 0 {
                break;
            }
            if mbi.State == MEM_COMMIT {
                let mut r = region_from(&mbi);
                if let Some(m) = crate::module_at(&modules, r.start) {
                    r.label.clone_from(&m.name);
                }
                out.push(r);
            }
            let Some(next) = (mbi.BaseAddress as usize).checked_add(mbi.RegionSize) else {
                break;
            };
            if next <= addr {
                break;
            }
            addr = next;
        }
        Ok(out)
    }

    /// The loaded modules (also the 32-bit ones of a 32-bit process).
    ///
    /// # Errors
    /// When the snapshot cannot be taken (for example a 32-bit program asking about a 64-bit
    /// process).
    pub fn modules(&self) -> Result<Vec<Module>, String> {
        let snap = snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, self.pid)?;
        // SAFETY: plain data; `dwSize` is set as the API demands.
        let mut e: MODULEENTRY32W = unsafe { std::mem::zeroed() };
        e.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
        let mut out = Vec::new();
        // SAFETY: live snapshot, valid entry.
        let mut ok = unsafe { Module32FirstW(snap.0, &mut e) };
        while ok != 0 {
            out.push(Module {
                name: utf16(&e.szModule),
                path: utf16(&e.szExePath),
                base: e.modBaseAddr as usize as u64,
                size: u64::from(e.modBaseSize),
            });
            // SAFETY: as above.
            ok = unsafe { Module32NextW(snap.0, &mut e) };
        }
        out.sort_by_key(|m| m.base);
        Ok(out)
    }

    /// The threads, with the stack limits taken from each thread's environment block.
    ///
    /// # Errors
    /// When the snapshot cannot be taken.
    pub fn threads(&self) -> Result<Vec<Thread>, String> {
        let snap = snapshot(TH32CS_SNAPTHREAD, 0)?;
        // SAFETY: plain data; `dwSize` is set as the API demands.
        let mut e: THREADENTRY32 = unsafe { std::mem::zeroed() };
        e.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut out = Vec::new();
        // SAFETY: live snapshot, valid entry.
        let mut ok = unsafe { Thread32First(snap.0, &mut e) };
        while ok != 0 {
            if e.th32OwnerProcessID == self.pid {
                out.push(Thread {
                    tid: e.th32ThreadID,
                    stack: self.stack_of(e.th32ThreadID),
                });
            }
            // SAFETY: as above.
            ok = unsafe { Thread32Next(snap.0, &mut e) };
        }
        out.sort_by_key(|t| t.tid);
        Ok(out)
    }

    /// Stack limits of a thread: the pointers 1 and 2 of its `NT_TIB` (StackBase is the high
    /// end, StackLimit the low end). `None` when the thread cannot be queried.
    fn stack_of(&self, tid: u32) -> Option<(u64, u64)> {
        // SAFETY: plain system call; the handle is checked and owned afterwards.
        let th = unsafe { OpenThread(THREAD_QUERY_INFORMATION, 0, tid) };
        if th.is_null() {
            return None;
        }
        let th = Owned(th);
        // SAFETY: plain data, filled by the call below.
        let mut info: ThreadBasicInformation = unsafe { std::mem::zeroed() };
        let mut ret = 0u32;
        // SAFETY: valid handle; the buffer and its size match class 0 (ThreadBasicInformation).
        let status = unsafe {
            NtQueryInformationThread(
                th.0,
                0,
                (&raw mut info).cast::<c_void>(),
                std::mem::size_of::<ThreadBasicInformation>() as u32,
                &mut ret,
            )
        };
        if status < 0 || info.teb_base_address.is_null() {
            return None;
        }
        let word = std::mem::size_of::<usize>();
        let mut tib = [0u8; 4 * std::mem::size_of::<usize>()];
        let n = self
            .read_at(info.teb_base_address as usize as u64, &mut tib)
            .ok()?;
        if n < 3 * word {
            return None;
        }
        let at = |i: usize| {
            let mut w = [0u8; 8];
            w[..word].copy_from_slice(&tib[i * word..(i + 1) * word]);
            u64::from_le_bytes(w)
        };
        let (high, low) = (at(1), at(2));
        (low < high).then_some((low, high))
    }

    /// Reads memory at `addr`; the number of bytes read can be less than asked.
    ///
    /// # Errors
    /// When nothing can be read there.
    pub fn read_at(&self, addr: u64, buf: &mut [u8]) -> Result<usize, String> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut got = 0usize;
        // SAFETY: valid handle; `buf` is writable for `buf.len()` bytes; the process memory is
        // only read.
        let ok = unsafe {
            ReadProcessMemory(
                self.handle.0,
                addr as usize as *const c_void,
                buf.as_mut_ptr().cast::<c_void>(),
                buf.len(),
                &mut got,
            )
        };
        if got > 0 {
            Ok(got)
        } else if ok == 0 {
            Err(format!("{addr:#x}: {}", last_error()))
        } else {
            Ok(0)
        }
    }
}
