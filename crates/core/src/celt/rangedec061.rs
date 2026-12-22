//! Range decoder of **libcelt 0.6.1** (`rangedec.c` of celt-0.6.1).
//!
//! Two differences from the 0.11 decoder of [`super::rangedec`] matter here: the raw-bit
//! reader (`ec_dec_bits`) runs through the same arithmetic decoder instead of an end
//! window, and `ec_dec_tell` counts bytes from the buffer position. The range coder
//! constants (`EC_CODE_EXTRA = 7`) are identical between the versions.

const SYM_BITS: u32 = 8;
const SYM_MAX: u32 = (1 << SYM_BITS) - 1;
const CODE_BITS: u32 = 32;
const CODE_TOP: u32 = 1 << (CODE_BITS - 1);
const CODE_BOT: u32 = CODE_TOP >> SYM_BITS;
const CODE_EXTRA: u32 = (CODE_BITS - 2) % SYM_BITS + 1;
const CODE_MASK: u32 = u32::MAX;
const UNIT_BITS: u32 = 8;

/// Reads symbols from one CELT 0.6.1 frame. Reading past the end yields zero bytes.
pub struct RangeDecoder061<'a> {
    buf: &'a [u8],
    /// Bytes consumed so far (`ec_byte_bytes`).
    pos: usize,
    rem: u32,
    rng: u32,
    dif: u32,
    nrm: u32,
}

fn ilog(v: u32) -> i32 {
    (32 - v.leading_zeros()) as i32
}

impl<'a> RangeDecoder061<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        let mut d = Self {
            buf,
            pos: 0,
            rem: 0,
            rng: 0,
            dif: 0,
            nrm: 0,
        };
        d.rem = d.dec_in();
        d.rng = 1 << CODE_EXTRA;
        d.dif = d.rng - (d.rem >> (SYM_BITS - CODE_EXTRA));
        d.normalize();
        d
    }

    fn dec_in(&mut self) -> u32 {
        let ret = self.buf.get(self.pos).copied().unwrap_or(0);
        self.pos += 1;
        u32::from(ret)
    }

    fn normalize(&mut self) {
        while self.rng <= CODE_BOT {
            self.rng <<= SYM_BITS;
            // Use up the remaining bits of the last symbol, then the next one.
            let mut sym = (self.rem << CODE_EXTRA) & SYM_MAX;
            self.rem = self.dec_in();
            sym |= self.rem >> (SYM_BITS - CODE_EXTRA);
            self.dif = ((self.dif << SYM_BITS).wrapping_sub(sym)) & CODE_MASK;
            // `dif ^= dif & (dif-1) & TOP` — clears the top bit when it overflows.
            self.dif ^= self.dif & self.dif.wrapping_sub(1) & CODE_TOP;
        }
    }

    /// `ec_decode`: uniform symbol from `ft` totals.
    pub fn decode(&mut self, ft: u32) -> u32 {
        self.nrm = self.rng / ft;
        let s = (self.dif.wrapping_sub(1)) / self.nrm;
        ft - (s + 1).min(ft)
    }

    /// `ec_decode_bin`: uniform symbol of `2^bits` values.
    pub fn decode_bin(&mut self, bits: u32) -> u32 {
        let ft = 1u32.checked_shl(bits).unwrap_or(0);
        self.nrm = self.rng >> bits;
        let s = (self.dif.wrapping_sub(1)) / self.nrm;
        ft - (s + 1).min(ft)
    }

    /// `ec_dec_update`.
    pub fn update(&mut self, fl: u32, fh: u32, ft: u32) {
        let s = self.nrm.wrapping_mul(ft - fh);
        self.dif = self.dif.wrapping_sub(s);
        self.rng = if fl > 0 {
            self.nrm.wrapping_mul(fh - fl)
        } else {
            self.rng.wrapping_sub(s)
        };
        self.normalize();
    }

    /// `ec_dec_bits`: `ftb` raw bits through the arithmetic decoder (celt.c uses this for
    /// flags, fine energy bits and transient/pitch escapes).
    pub fn bits(&mut self, mut ftb: u32) -> u32 {
        let mut t = 0u32;
        while ftb > UNIT_BITS {
            let s = self.decode_bin(UNIT_BITS);
            self.update(s, s + 1, 1 << UNIT_BITS);
            t = t << UNIT_BITS | s;
            ftb -= UNIT_BITS;
        }
        let s = self.decode_bin(ftb);
        self.update(s, s + 1, 1u32.checked_shl(ftb).unwrap_or(0));
        t << ftb | s
    }

    /// `ec_dec_uint` with a `ft`-valued alphabet.
    pub fn uint(&mut self, ft: u32) -> u32 {
        if ft < 2 {
            return 0;
        }
        let ft1 = ft - 1;
        let mut ftb = ilog(ft1) as u32;
        if ftb > UNIT_BITS {
            ftb -= UNIT_BITS;
            let top = (ft1 >> ftb) + 1;
            let s = self.decode(top);
            self.update(s, s + 1, top);
            // C: `t=t<<EC_UNIT_BITS|s` (t was 0, so t = s), then `t = t<<ftb | bits`.
            let t = (s << ftb) | self.bits(ftb);
            if t > ft1 {
                return ft1;
            }
            t
        } else {
            let s = self.decode(ft);
            self.update(s, s + 1, ft);
            s
        }
    }

    /// `ec_dec_tell` in `1 / 2^b` bit units (counts consumed bytes, not an internal counter).
    pub fn tell(&self, b: u32) -> i32 {
        let mut nbits = (self.pos as i32 - 4) * (SYM_BITS as i32) + CODE_BITS as i32;
        let mut l = ilog(self.rng);
        let mut r = self.rng >> (l - 16);
        nbits <<= b;
        for _ in 0..b {
            r = (r.wrapping_mul(r)) >> 15;
            let bit = (r >> 16) as i32;
            l = (l << 1) | bit;
            r >>= bit;
        }
        nbits - l
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh decoder over an all-zero packet still yields in-range symbols and tell
    /// counts that track consumption.
    #[test]
    fn zero_packet_decodes_in_range() {
        let mut d = RangeDecoder061::new(&[0u8; 64]);
        assert_eq!(d.bits(2), 0);
        assert_eq!(d.uint(1 << 14), 0);
        let t4 = d.tell(4);
        assert!(t4 > 0);
        // Every symbol decode must leave the range in a consistent state.
        for _ in 0..32 {
            let v = d.uint(65535);
            assert!(v < 65535);
        }
    }

    /// Tell grows monotonically with consumption.
    #[test]
    fn tell_tracks_consumption() {
        let mut d = RangeDecoder061::new(&[0xa5u8; 256]);
        let t0 = d.tell(0);
        for _ in 0..40 {
            d.uint(1000);
        }
        let t1 = d.tell(0);
        assert!(t1 > t0 + 100, "tell went {t0} -> {t1}");
    }
}
