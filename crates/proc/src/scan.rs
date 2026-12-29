//! Searching copied memory: text strings, and values on a stack that point into code.

use crate::{Module, Region, module_at};

/// Longest string reported (longer runs are cut).
pub const MAX_STRING: usize = 1024;

/// One string found in memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Address of its first byte.
    pub addr: u64,
    /// UTF-16 (little endian) rather than one byte per character.
    pub wide: bool,
    /// The text.
    pub text: String,
}

fn printable(b: u8) -> bool {
    (0x20..0x7f).contains(&b) || b == b'\t'
}

/// Finds runs of printable ASCII and of UTF-16LE (ASCII letters with a zero byte after each)
/// of at least `min_len` characters in `buf`, whose first byte is at `base`. `f` gets each one
/// and returns `false` to stop. Only strings that start before `report_until` (an offset in
/// `buf`) are reported, so windows that overlap do not report a string twice.
pub fn scan_strings(
    buf: &[u8],
    base: u64,
    min_len: usize,
    report_until: usize,
    f: &mut dyn FnMut(Found) -> bool,
) {
    let min_len = min_len.max(1);
    // One byte per character.
    let mut i = 0;
    while i < buf.len() {
        if printable(buf[i]) {
            let s = i;
            while i < buf.len() && printable(buf[i]) && i - s < MAX_STRING {
                i += 1;
            }
            if i - s >= min_len && s < report_until {
                let text = String::from_utf8_lossy(&buf[s..i]).into_owned();
                if !f(Found {
                    addr: base + s as u64,
                    wide: false,
                    text,
                }) {
                    return;
                }
            }
        } else {
            i += 1;
        }
    }
    // Two bytes per character.
    let mut i = 0;
    while i + 1 < buf.len() {
        if printable(buf[i]) && buf[i + 1] == 0 {
            let s = i;
            let mut text = String::new();
            while i + 1 < buf.len()
                && printable(buf[i])
                && buf[i + 1] == 0
                && text.len() < MAX_STRING
            {
                text.push(buf[i] as char);
                i += 2;
            }
            if text.len() >= min_len
                && s < report_until
                && !f(Found {
                    addr: base + s as u64,
                    wide: true,
                    text,
                })
            {
                return;
            }
        } else {
            i += 1;
        }
    }
}

/// A word on the stack that looks like a return address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackHit {
    /// Address of the stack slot.
    pub slot: u64,
    /// The value stored there.
    pub value: u64,
    /// The module it points into.
    pub module: String,
    /// Offset from the start of that module.
    pub offset: u64,
}

/// Looks through a copy of a stack (`bytes` start at `base`, words are `ptr` bytes: 4 or 8)
/// for values that point into executable memory of a module. This is a scan, not an unwind:
/// old values that were never cleaned up show up too, so read it as "who probably called
/// whom", from the lowest address (the newest) up.
#[must_use]
pub fn scan_stack(
    bytes: &[u8],
    base: u64,
    ptr: usize,
    modules: &[Module],
    regions: &[Region],
) -> Vec<StackHit> {
    let ptr = if ptr == 4 { 4 } else { 8 };
    let mut out = Vec::new();
    let mut i = (base.wrapping_neg() & (ptr as u64 - 1)) as usize; // first aligned slot
    while i + ptr <= bytes.len() {
        let value = if ptr == 8 {
            u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap_or([0; 8]))
        } else {
            u64::from(u32::from_le_bytes(
                bytes[i..i + 4].try_into().unwrap_or([0; 4]),
            ))
        };
        if value != 0
            && let Some(m) = module_at(modules, value)
            && regions
                .iter()
                .any(|r| r.exec && value >= r.start && value < r.end())
        {
            out.push(StackHit {
                slot: base + i as u64,
                value,
                module: m.name.clone(),
                offset: value - m.base,
            });
        }
        i += ptr;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(buf: &[u8], min: usize) -> Vec<Found> {
        let mut v = Vec::new();
        scan_strings(buf, 0x1000, min, buf.len(), &mut |f| {
            v.push(f);
            true
        });
        v
    }

    #[test]
    fn ascii_and_wide_strings() {
        let mut b = vec![0u8, 1, 2];
        b.extend_from_slice(b"Hello world");
        b.extend_from_slice(&[0, 0xff]);
        for c in "Wide".encode_utf16() {
            b.extend_from_slice(&c.to_le_bytes());
        }
        b.extend_from_slice(&[0, 0, 5]);
        let f = all(&b, 4);
        assert_eq!(f[0].text, "Hello world");
        assert_eq!(f[0].addr, 0x1003);
        assert!(!f[0].wide);
        assert!(f.iter().any(|x| x.wide && x.text == "Wide"));
        assert!(all(&b, 20).is_empty());
    }

    #[test]
    fn stops_when_asked_and_skips_after_report_until() {
        let b = b"aaaa\0bbbb\0cccc";
        let mut n = 0;
        scan_strings(b, 0, 4, b.len(), &mut |_| {
            n += 1;
            false
        });
        assert_eq!(n, 1);
        let mut seen = Vec::new();
        scan_strings(b, 0, 4, 5, &mut |f| {
            seen.push(f.text);
            true
        });
        assert_eq!(seen, ["aaaa"]);
    }

    #[test]
    fn stack_words_into_code() {
        let modules = vec![Module {
            name: "game.exe".into(),
            path: String::new(),
            base: 0x40_0000,
            size: 0x1000,
        }];
        let regions = vec![
            Region {
                start: 0x40_0000,
                size: 0x800,
                read: true,
                write: false,
                exec: true,
                label: String::new(),
            },
            Region {
                start: 0x40_0800,
                size: 0x800,
                read: true,
                write: true,
                exec: false,
                label: String::new(),
            },
        ];
        let mut stack = Vec::new();
        for v in [0u64, 0x40_0123, 0x40_0900, 0x7fff_0000, 0x40_07ff] {
            stack.extend_from_slice(&v.to_le_bytes());
        }
        let hits = scan_stack(&stack, 0x1_0000, 8, &modules, &regions);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].slot, 0x1_0008);
        assert_eq!(hits[0].module, "game.exe");
        assert_eq!(hits[0].offset, 0x123);
        assert_eq!(hits[1].offset, 0x7ff);
        // 32-bit words.
        let mut s32 = Vec::new();
        for v in [0x40_0010u32, 5] {
            s32.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(scan_stack(&s32, 0x2000, 4, &modules, &regions).len(), 1);
    }
}
