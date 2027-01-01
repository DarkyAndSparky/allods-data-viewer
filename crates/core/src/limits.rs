//! Safety limits applied to every untrusted input.
//!
//! The defaults are a proposal from `docs/SECURITY-AND-QUALITY.md` and have not been
//! tuned on the full set of game archives yet.

/// One mebibyte.
const MIB: u64 = 1024 * 1024;
/// One gibibyte.
const GIB: u64 = 1024 * MIB;

/// Upper bounds for sizes and counts read from files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Maximum number of entries in one archive.
    pub max_entries: u64,
    /// Maximum length of an entry path in bytes.
    pub max_path_len: usize,
    /// Maximum size of one entry after the ZIP layer.
    pub max_entry_size: u64,
    /// Maximum size of one entry after the extra zlib layer.
    pub max_inflated_size: u64,
    /// Maximum ratio of unpacked to packed size for entries larger than
    /// [`Limits::ratio_floor`] (archive bomb guard).
    pub max_ratio: u64,
    /// Entries up to this size are exempt from the ratio check.
    pub ratio_floor: u64,
    /// Maximum number of pointer-fix entries in one pack database (8 bytes in Bits32/V2 x86, 16 in V2 x64).
    pub max_fixes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_entries: 10_000_000,
            max_path_len: 1024,
            max_entry_size: 2 * GIB,
            max_inflated_size: GIB,
            max_ratio: 2000,
            ratio_floor: MIB,
            // The 7.0 pack fix block holds 6 527 459 entries; this leaves room for growth.
            max_fixes: 16_000_000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_cover_known_samples() {
        let limits = Limits::default();
        // The largest inflated .loc seen so far is 71 577 688 bytes.
        assert!(limits.max_inflated_size > 71_577_688);
        assert!(limits.max_path_len >= 255);
        assert!(limits.max_fixes >= 6_527_459);
    }
}
