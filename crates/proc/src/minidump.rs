//! Writes a Windows minidump (`.dmp`) of what was read, so WinDbg, IDA, x64dbg, Ghidra and
//! similar tools can open it. Three streams: system information, the module list and the
//! memory ranges (the "full memory" `Memory64List` kind). No thread or exception streams: this
//! is a copy of memory for analysis, not a crash report.

use std::io::{self, Write};

use crate::Module;

/// `PROCESSOR_ARCHITECTURE_AMD64`.
pub const ARCH_AMD64: u16 = 9;
/// `PROCESSOR_ARCHITECTURE_INTEL`.
pub const ARCH_X86: u16 = 0;
/// `PROCESSOR_ARCHITECTURE_ARM64`.
pub const ARCH_ARM64: u16 = 12;

const SIGNATURE: u32 = 0x504D_444D; // "MDMP"
const VERSION: u32 = 0xA793;
const STREAM_MODULES: u32 = 4;
const STREAM_SYSTEM: u32 = 7;
const STREAM_MEMORY64: u32 = 9;
const MODULE_LEN: usize = 108;
const CHUNK: usize = 1 << 20;

fn u16le(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn u32le(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn u64le(v: &mut Vec<u8>, x: u64) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn align4(n: usize) -> usize {
    (n + 3) & !3
}

/// Writes the dump. `read(addr, buf)` fills `buf` with the memory at `addr` (zeros where it
/// cannot be read). Returns the size of the file.
///
/// # Errors
/// When writing fails, or a size does not fit the 32-bit fields of the format.
pub fn write_minidump(
    out: &mut dyn Write,
    arch: u16,
    timestamp: u32,
    modules: &[Module],
    ranges: &[(u64, u64)],
    read: &mut dyn FnMut(u64, &mut [u8]),
) -> io::Result<u64> {
    let too_big = || io::Error::new(io::ErrorKind::InvalidInput, "dump layout is too large");
    // Offsets of the parts.
    let dir = 32usize;
    let sys = dir + 3 * 12;
    let modlist = sys + 56;
    let strings = modlist + 4 + MODULE_LEN * modules.len();
    let mut name_rvas = Vec::with_capacity(modules.len());
    let mut str_bytes: Vec<u8> = Vec::new();
    for m in modules {
        name_rvas.push(strings + str_bytes.len());
        let text = if m.path.is_empty() { &m.name } else { &m.path };
        let units: Vec<u16> = text.encode_utf16().collect();
        u32le(&mut str_bytes, (units.len() * 2) as u32);
        for u in &units {
            u16le(&mut str_bytes, *u);
        }
        u16le(&mut str_bytes, 0);
        while !str_bytes.len().is_multiple_of(4) {
            str_bytes.push(0);
        }
    }
    let mem = align4(strings + str_bytes.len());
    let mem_len = 16 + 16 * ranges.len();
    let data = mem + mem_len;
    let rva = |n: usize| u32::try_from(n).map_err(|_| too_big());

    let mut h = Vec::with_capacity(data);
    // Header.
    u32le(&mut h, SIGNATURE);
    u32le(&mut h, VERSION);
    u32le(&mut h, 3);
    u32le(&mut h, rva(dir)?);
    u32le(&mut h, 0);
    u32le(&mut h, timestamp);
    u64le(&mut h, 0);
    // Directory.
    for (kind, len, at) in [
        (STREAM_SYSTEM, 56, sys),
        (STREAM_MODULES, 4 + MODULE_LEN * modules.len(), modlist),
        (STREAM_MEMORY64, mem_len, mem),
    ] {
        u32le(&mut h, kind);
        u32le(&mut h, rva(len)?);
        u32le(&mut h, rva(at)?);
    }
    // System information: architecture, one processor, a Windows NT 10 platform id.
    u16le(&mut h, arch);
    u16le(&mut h, 0);
    u16le(&mut h, 0);
    h.push(1);
    h.push(1);
    for v in [10u32, 0, 0, 2, 0] {
        u32le(&mut h, v);
    }
    u16le(&mut h, 0);
    u16le(&mut h, 0);
    h.extend_from_slice(&[0u8; 24]);
    // Modules.
    u32le(&mut h, modules.len() as u32);
    for (m, name_rva) in modules.iter().zip(&name_rvas) {
        u64le(&mut h, m.base);
        u32le(&mut h, u32::try_from(m.size).map_err(|_| too_big())?);
        u32le(&mut h, 0);
        u32le(&mut h, 0);
        u32le(&mut h, rva(*name_rva)?);
        h.extend_from_slice(&[0u8; 52 + 8 + 8 + 16]);
    }
    h.extend_from_slice(&str_bytes);
    while h.len() < mem {
        h.push(0);
    }
    // Memory64List.
    u64le(&mut h, ranges.len() as u64);
    u64le(&mut h, data as u64);
    for (start, len) in ranges {
        u64le(&mut h, *start);
        u64le(&mut h, *len);
    }
    debug_assert_eq!(h.len(), data);
    out.write_all(&h)?;
    let mut written = h.len() as u64;
    let mut buf = vec![0u8; CHUNK];
    for (start, len) in ranges {
        let mut done = 0u64;
        while done < *len {
            let n = usize::try_from((*len - done).min(CHUNK as u64)).unwrap_or(CHUNK);
            buf[..n].fill(0);
            read(start.wrapping_add(done), &mut buf[..n]);
            out.write_all(&buf[..n])?;
            done += n as u64;
            written += n as u64;
        }
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rd32(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }
    fn rd64(b: &[u8], at: usize) -> u64 {
        u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
    }

    #[test]
    fn layout_is_readable_back() {
        let mods = vec![Module {
            name: "game.exe".into(),
            path: "C:\\Game\\game.exe".into(),
            base: 0x40_0000,
            size: 0x2000,
        }];
        let ranges = [(0x40_0000u64, 8u64), (0x50_0000, 4)];
        let mut file = Vec::new();
        let n = write_minidump(
            &mut file,
            ARCH_AMD64,
            7,
            &mods,
            &ranges,
            &mut |addr, buf| {
                for (i, b) in buf.iter_mut().enumerate() {
                    *b = (addr as u8).wrapping_add(i as u8);
                }
            },
        )
        .unwrap();
        assert_eq!(n as usize, file.len());
        assert_eq!(rd32(&file, 0), 0x504D_444D);
        assert_eq!(rd32(&file, 8), 3);
        // Directory: system, modules, memory.
        let (k0, k1, k2) = (rd32(&file, 32), rd32(&file, 44), rd32(&file, 56));
        assert_eq!((k0, k1, k2), (7, 4, 9));
        let sys = rd32(&file, 32 + 8) as usize;
        assert_eq!(u16::from_le_bytes([file[sys], file[sys + 1]]), ARCH_AMD64);
        let ml = rd32(&file, 44 + 8) as usize;
        assert_eq!(rd32(&file, ml), 1);
        assert_eq!(rd64(&file, ml + 4), 0x40_0000);
        assert_eq!(rd32(&file, ml + 12), 0x2000);
        let name_rva = rd32(&file, ml + 4 + 20) as usize;
        let len = rd32(&file, name_rva) as usize;
        let units: Vec<u16> = file[name_rva + 4..name_rva + 4 + len]
            .chunks(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(String::from_utf16(&units).unwrap(), "C:\\Game\\game.exe");
        let m64 = rd32(&file, 56 + 8) as usize;
        assert_eq!(rd64(&file, m64), 2);
        let base = rd64(&file, m64 + 8) as usize;
        assert_eq!(rd64(&file, m64 + 16), 0x40_0000);
        assert_eq!(rd64(&file, m64 + 24), 8);
        assert_eq!(file[base], 0x00);
        assert_eq!(file[base + 8], 0x00); // second range starts at 0x500000 -> low byte 0
        assert_eq!(file.len(), base + 12);
    }
}
