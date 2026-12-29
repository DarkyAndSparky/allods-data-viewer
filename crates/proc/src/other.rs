//! Systems without a process reader: everything reports "not available".

use crate::{Module, ProcInfo, Region, Thread};

/// `false`: this system has no process reader.
pub const AVAILABLE: bool = false;

const NO: &str = "reading the memory of a process is not available on this system";

/// An open process (never made here).
#[derive(Debug)]
pub struct Process;

/// Lists the processes.
///
/// # Errors
/// Always: not available.
pub fn processes() -> Result<Vec<ProcInfo>, String> {
    Err(NO.into())
}

impl Process {
    /// Opens a process for reading.
    ///
    /// # Errors
    /// Always: not available.
    pub fn open(_pid: u32) -> Result<Self, String> {
        Err(NO.into())
    }
    /// The loaded modules.
    ///
    /// # Errors
    /// Always: not available.
    pub fn modules(&self) -> Result<Vec<Module>, String> {
        Err(NO.into())
    }
    /// The memory regions.
    ///
    /// # Errors
    /// Always: not available.
    pub fn regions(&self) -> Result<Vec<Region>, String> {
        Err(NO.into())
    }
    /// The threads.
    ///
    /// # Errors
    /// Always: not available.
    pub fn threads(&self) -> Result<Vec<Thread>, String> {
        Err(NO.into())
    }
    /// Reads memory.
    ///
    /// # Errors
    /// Always: not available.
    pub fn read_at(&self, _addr: u64, _buf: &mut [u8]) -> Result<usize, String> {
        Err(NO.into())
    }
}
