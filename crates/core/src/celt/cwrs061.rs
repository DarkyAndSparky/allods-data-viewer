//! Pulse combinatorics of **libcelt 0.6.1** (`cwrs.c`): the pieces that differ from the
//! 0.11 code of [`super::cwrs`] — the exact `log2_frac` rounding, `fits_in32` and the
//! recursive `get_required_bits` / `decode_pulses` splitting for `(n, k)` pairs that do
//! not fit in 32 bits. Without the split the U-row overflows `u32` and the wide bands
//! decode to garbage.

use super::cwrs::EcRead;

/// `log2_frac` of celt-0.6.1 `cwrs.c`. The 0.11 version rounds the shifted value up;
/// this one keeps the remainder bits, so the two produce different results.
#[must_use]
pub fn log2_frac061(mut val: u32, mut frac: i32) -> i32 {
    let mut l = (32 - val.leading_zeros()) as i32;
    if val & val.wrapping_sub(1) != 0 {
        // Round-up shift that cannot overflow: val = (val>>s) + (val & (mask + (mask>>s))).
        if l > 16 {
            let s = (l - 16) as u32;
            let mask = (1u32 << s).wrapping_sub(1);
            val = (val >> s).wrapping_add(val & mask.wrapping_add(mask >> s));
        } else {
            val <<= 16 - l;
        }
        l = (l - 1) << frac;
        // Always at least one iteration (the rounding above may adjust the integer part).
        loop {
            let b = (val >> 16) as i32;
            l += b << frac;
            val = val.wrapping_add(b as u32) >> b;
            val = (val.wrapping_mul(val).wrapping_add(0x7FFF)) >> 15;
            if frac == 0 {
                break;
            }
            frac -= 1;
        }
        l + i32::from(val > 0x8000)
    } else {
        (l - 1) << frac
    }
}

/// `fits_in32` (cwrs.c:326): does V(n, k) fit a 32-bit index?
#[must_use]
pub fn fits_in32(n: usize, k: usize) -> bool {
    const MAX_N: [i32; 15] = [
        32767, 32767, 32767, 1476, 283, 109, 60, 40, 29, 24, 20, 18, 16, 14, 13,
    ];
    const MAX_K: [i32; 15] = [
        32767, 32767, 32767, 32767, 1172, 238, 95, 53, 36, 27, 22, 18, 16, 15, 13,
    ];
    let n = n.min(0x7FFF);
    let k = k.min(0x7FFF);
    if n >= 14 {
        if k >= 14 { false } else { n as i32 <= MAX_N[k] }
    } else {
        k as i32 <= MAX_K[n]
    }
}

/// Next row of the recurrence `u[i][j] = u[i-1][j] + u[i][j-1] + u[i-1][j-1]`.
fn unext(u: &mut [u32], len: usize, mut ui0: u32) {
    let mut j = 1;
    while j < len {
        let ui1 = u[j].wrapping_add(u[j - 1]).wrapping_add(ui0);
        u[j - 1] = ui0;
        ui0 = ui1;
        j += 1;
    }
    u[j - 1] = ui0;
}

/// Previous row of the same recurrence.
fn uprev(u: &mut [u32], n: usize, mut ui0: u32) {
    let mut j = 1;
    while j < n {
        let ui1 = u[j].wrapping_sub(u[j - 1]).wrapping_sub(ui0);
        u[j - 1] = ui0;
        ui0 = ui1;
        j += 1;
    }
    u[j - 1] = ui0;
}

/// V(n, k) and the U(n, 0..=k+1) row in `u` (which must hold k + 2 values); n >= 2, k > 0.
fn ncwrs_urow(n: usize, k: usize, u: &mut [u32]) -> u32 {
    let len = k + 2;
    u[0] = 0;
    u[1] = 1;
    for (kk, v) in u.iter_mut().enumerate().take(len).skip(2) {
        *v = ((kk as u32) << 1) - 1;
    }
    for _ in 2..n {
        unext(&mut u[1..], k + 1, 1);
    }
    u[k].wrapping_add(u[k + 1])
}

/// Combination number `i` of `k` pulses over `n` positions as signed values.
fn cwrsi(n: usize, mut k: usize, mut i: u32, y: &mut [i32], u: &mut [u32]) {
    for yv in y.iter_mut().take(n) {
        let p = u[k + 1];
        let s = i >= p;
        if s {
            i -= p;
        }
        let mut yj = k;
        let mut p = u[k];
        while p > i && k > 0 {
            k -= 1;
            p = u[k];
        }
        i = i.wrapping_sub(p);
        yj -= k;
        let v = yj as i32;
        *yv = if s { -v } else { v };
        uprev(u, k + 2, 0);
    }
}

/// `get_required_bits` (cwrs.c) with the recursive splitting for oversized (n, maxk).
/// The C juggles three buffers for cache-friendliness; a plain recursion is equivalent.
#[must_use]
pub fn get_required_bits061(n: usize, maxk: usize, frac: i32) -> Vec<i16> {
    let mut out = vec![0i16; maxk + 1];
    build_required_bits(&mut out, n, maxk, frac);
    out
}

/// The direct U-row fill used whenever V(n, maxk-1) fits in 32 bits.
fn fill_direct(out: &mut [i16], n: usize, maxk: usize, frac: i32) {
    out[0] = 0;
    if maxk <= 1 {
        return;
    }
    // The C fills bits[k] for k < maxk and leaves bits[maxk] uninitialised (in practice
    // zero pages of a fresh allocation, and `bits2pulses` reads it in its tie-break);
    // we mirror that by leaving the zeroed entry in place.
    let mut u = vec![0u32; maxk + 2];
    ncwrs_urow(n, maxk - 1, &mut u);
    for k in 1..maxk {
        out[k] = log2_frac061(u[k].wrapping_add(u[k + 1]), frac) as i16;
    }
}

fn build_required_bits(out: &mut [i16], n: usize, maxk: usize, frac: i32) {
    if maxk == 0 {
        return;
    }
    if fits_in32(n, maxk - 1) {
        fill_direct(out, n, maxk, frac);
        return;
    }
    // Split into halves like the decoder does and take the worst split point.
    let n1 = n >> 1;
    let n2 = (n + 1) >> 1;
    let left = get_required_bits061(n1, maxk, frac);
    let right = get_required_bits061(n2, maxk, frac);
    for k in (0..maxk).rev() {
        if fits_in32(n, k) {
            let (head, _) = out.split_at_mut(k + 1);
            build_required_bits(head, n, k + 1, frac);
            break;
        }
        let mut worst = 0i16;
        for i in 0..=k {
            worst = worst.max(left[i].saturating_add(right[k - i]));
        }
        out[k] = log2_frac061((k + 1) as u32, frac) as i16 + worst;
    }
}

/// `decode_pulses` (cwrs.c) with the fits_in32 recursion.
pub fn decode_pulses061<T: EcRead>(y: &mut [i32], n: usize, k: usize, dec: &mut T) {
    for v in y.iter_mut().take(n) {
        *v = 0;
    }
    if k == 0 || n == 0 || y.len() < n {
        return;
    }
    if fits_in32(n, k) {
        decode_pulses32(y, n, k, dec);
    } else {
        let count = dec.ec_uint((k + 1) as u32) as usize;
        let split = (n + 1) >> 1;
        decode_pulses061(y, split, count, dec);
        decode_pulses061(&mut y[split..], n - split, k - count, dec);
    }
}

// --- dedicated small-N decoders (cwrs.c): their enumeration order differs from the
// --- generic U-row one, which is exactly why the C keeps cwrsi2..cwrsi5.

/// `isqrt32` (cwrs.c:147).
fn isqrt32(mut val: u32) -> u32 {
    let mut g: u32 = 0;
    let mut bshift = ((32 - val.leading_zeros()) as i32 - 1) >> 1;
    let mut b: u32 = 1 << bshift;
    loop {
        let t = ((g << 1) + b) << bshift;
        if t <= val {
            g += b;
            val -= t;
        }
        b >>= 1;
        bshift -= 1;
        if bshift < 0 {
            break;
        }
    }
    g
}

fn ucwrs2(k: u32) -> u32 {
    if k != 0 { k + (k - 1) } else { 0 }
}

fn ncwrs2(k: i32) -> u32 {
    if k != 0 { 4 * k as u32 } else { 1 }
}

fn ucwrs3(k: u32) -> u32 {
    if k != 0 {
        (2 * k - 2).wrapping_mul(k) + 1
    } else {
        0
    }
}

fn ncwrs3(k: i32) -> u32 {
    if k != 0 {
        2u32.wrapping_mul(2u32.wrapping_mul(k as u32).wrapping_mul(k as u32) + 1)
    } else {
        1
    }
}

fn ucwrs4(k: i32) -> u32 {
    // imusdiv32odd(2k, (2k-3)k+4, 3, 1): the quotient is exact, so a plain division
    // of (a*b - 1) by 3 in 64-bit reproduces the modular-inverse trick.
    if k != 0 {
        let a = 2 * k as i64;
        let b = (2 * k - 3) as i64 * k as i64 + 4;
        (((a * b - 1) / 3) as u64) as u32
    } else {
        0
    }
}

fn ncwrs4(k: i32) -> u32 {
    if k != 0 {
        (((k as i64 * k as i64 + 2) * k as i64 / 3) as u32) << 3
    } else {
        1
    }
}

fn ucwrs5(k: i32) -> u32 {
    if k != 0 {
        (((((k - 2) as i64 * k as i64 + 5) * k as i64 - 4) * k as i64 / 3) << 1) as u32 + 1
    } else {
        0
    }
}

fn ncwrs5(k: i32) -> u32 {
    if k != 0 {
        (((k as i64 * k as i64 + 5) * k as i64 * k as i64 / 3) << 2) as u32 + 2
    } else {
        1
    }
}

/// `_y[0] = yj + s ^ s` with s = -1 or 0 (the sign trick of cwrs.c).
fn sign_apply(yj: i32, neg: bool) -> i32 {
    let sv = if neg { -1 } else { 0 };
    (yj + sv) ^ sv
}

fn cwrsi1(k: usize, i: u32, y: &mut [i32]) {
    y[0] = sign_apply(k as i32, i != 0);
}

fn cwrsi2(mut k: usize, mut i: u32, y: &mut [i32]) {
    let p = ucwrs2(k as u32 + 1);
    let s = i >= p;
    if s {
        i -= p;
    }
    let mut yj = k;
    k = ((i + 1) >> 1) as usize;
    let p2 = ucwrs2(k as u32);
    i -= p2;
    yj -= k;
    y[0] = sign_apply(yj as i32, s);
    cwrsi1(k, i, &mut y[1..]);
}

fn cwrsi3(mut k: usize, mut i: u32, y: &mut [i32]) {
    let p = ucwrs3(k as u32 + 1);
    let s = i >= p;
    if s {
        i -= p;
    }
    let mut yj = k;
    k = if i > 0 {
        ((isqrt32(2 * i - 1) + 1) >> 1) as usize
    } else {
        0
    };
    let p2 = ucwrs3(k as u32);
    i -= p2;
    yj -= k;
    y[0] = sign_apply(yj as i32, s);
    cwrsi2(k, i, &mut y[1..]);
}

fn cwrsi4(mut k: usize, mut i: u32, y: &mut [i32]) {
    let p0 = ucwrs4(k as i32 + 1);
    let s = i >= p0;
    if s {
        i -= p0;
    }
    let mut yj = k;
    let (mut kl, mut kr) = (0usize, k);
    let mut p;
    loop {
        k = (kl + kr) >> 1;
        p = ucwrs4(k as i32);
        if p < i {
            if k >= kr {
                break;
            }
            kl = k + 1;
        } else if p > i {
            kr = k - 1;
        } else {
            break;
        }
    }
    i -= p;
    yj -= k;
    y[0] = sign_apply(yj as i32, s);
    cwrsi3(k, i, &mut y[1..]);
}

fn cwrsi5(mut k: usize, mut i: u32, y: &mut [i32]) {
    let p0 = ucwrs5(k as i32 + 1);
    let s = i >= p0;
    if s {
        i -= p0;
    }
    let mut yj = k;
    let (mut kl, mut kr) = (0usize, k);
    let mut p;
    loop {
        k = (kl + kr) >> 1;
        p = ucwrs5(k as i32);
        if p < i {
            if k >= kr {
                break;
            }
            kl = k + 1;
        } else if p > i {
            kr = k - 1;
        } else {
            break;
        }
    }
    i -= p;
    yj -= k;
    y[0] = sign_apply(yj as i32, s);
    cwrsi4(k, i, &mut y[1..]);
}

fn decode_pulses32<T: EcRead>(y: &mut [i32], n: usize, k: usize, dec: &mut T) {
    if k == 0 {
        return;
    }
    match n {
        1 => {
            cwrsi1(k, dec.ec_bits(1), y);
        }
        2 => {
            cwrsi2(k, dec.ec_uint(ncwrs2(k as i32)), y);
        }
        3 => {
            cwrsi3(k, dec.ec_uint(ncwrs3(k as i32)), y);
        }
        4 => {
            cwrsi4(k, dec.ec_uint(ncwrs4(k as i32)), y);
        }
        5 => {
            cwrsi5(k, dec.ec_uint(ncwrs5(k as i32)), y);
        }
        _ => {
            let mut u = vec![0u32; k + 2];
            let nc = ncwrs_urow(n, k, &mut u);
            let i = dec.ec_uint(nc);
            cwrsi(n, k, i, y, &mut u);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log2_frac061_known_values() {
        // Exact powers of two need no rounding: log2_frac(2^k, f) = k << f.
        assert_eq!(log2_frac061(1, 4), 0);
        assert_eq!(log2_frac061(2, 4), 1 << 4);
        assert_eq!(log2_frac061(64, 4), 6 << 4);
        // The C's approximation biases upward: log2_frac061(3, 4) = 26 (not 25.36).
        assert_eq!(log2_frac061(3, 4), 26);
    }

    #[test]
    fn fits_in32_boundaries() {
        assert!(fits_in32(3, 127), "maxK[3] = 32767");
        assert!(fits_in32(8, 36), "maxK[8] = 36");
        assert!(!fits_in32(8, 37));
        assert!(fits_in32(13, 13), "maxN[13] = 13 boundary");
        assert!(!fits_in32(14, 14));
        assert!(
            !fits_in32(120, 127),
            "wide band with many pulses must split"
        );
    }

    /// For (n, k) pairs that fit in 32 bits the cache must be monotonic; the split branch
    /// of the C is a worst-case bound and may dip slightly right after the fits boundary,
    /// which the bisection of `bits2pulses` tolerates (the reference has the same shape).
    #[test]
    fn required_bits_monotonic() {
        for n in [2usize, 3, 7, 16, 40, 120, 186] {
            let bits = get_required_bits061(n, 127, 4);
            assert!(bits[1] > 0);
            assert!(bits[126] > 0);
            let direct = fits_in32(n, 126);
            for k in 1..bits.len() - 2 {
                assert!(
                    bits[k + 1] >= bits[k] || !direct,
                    "n={n}: bits[{k}]={} > bits[{}]={}",
                    bits[k],
                    k + 1,
                    bits[k + 1]
                );
            }
        }
    }
}
