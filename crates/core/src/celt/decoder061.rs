//! Native Rust decoder for **libcelt 0.6.1** bitstreams (used by FSB4 CELT banks in
//! Allods Online 2.0 / 3.0, extradata `0x8000_0009`).
//!
//! Ported from the float build of `libcelt-0.6.1` (all bit-macro identities collapse to
//! plain float arithmetic): `rate.c` (`compute_allocation`, `bits2pulses`), `laplace.c`
//! (`ec_laplace_decode_start`), `quant_bands.c` (`unquant_coarse/fine_energy`,
//! `unquant_energy_finalise`), `vq.c` (`alg_unquant`, `mix_pitch_and_residual`,
//! `intra_fold`, `renormalise_vector`), `bands.c` (`unquant_bands[_stereo]`,
//! `stereo_band_mix`, band energies), `mdct.c` (`mdct_forward`/`mdct_backward` via the
//! shared [`Mdct`]) and the decoder loop of `celt.c` (`celt_decode_float`,
//! `compute_inv_mdcts`, `compute_mdcts`, `deemphasis`).

use std::sync::OnceLock;

use super::cwrs061::{decode_pulses061, get_required_bits061, log2_frac061};
use super::mdct::{Cpx, Mdct, ifft};
use super::mode061::{self, Mode061};
use super::rangedec061::RangeDecoder061;

const MAX_PULSES: usize = 128;
const LOG_MAX_PULSES: usize = 7;
const BITRES: i32 = 4;
const MAX_PERIOD: usize = 1024;
const DECODE_BUFFER_SIZE: usize = 2048;
const EPSILON: f32 = 1e-15;
const Q15ONE: f32 = 1.0;
const PREEMPH: f32 = 0.8;

/// `transientWindow` of celt.c:57 (float build).
const TRANSIENT_WINDOW: [f32; 16] = [
    0.008_513_5,
    0.033_763_9,
    0.074_891_4,
    0.130_495_5,
    0.198_682_7,
    0.277_130_8,
    0.363_168_5,
    0.453_865_8,
    0.546_134_2,
    0.636_831_5,
    0.722_869_2,
    0.801_317_3,
    0.869_504_5,
    0.925_108_6,
    0.966_236_1,
    0.991_486_5,
];

// ---------------------------------------------------------------------------
// rate.c / rate.h
// ---------------------------------------------------------------------------

/// `m->bits`: per band, the bits required for `pulses = 0..MAX_PULSES` (1/16-bit units).
struct AllocCache061 {
    bits: Vec<Vec<i16>>,
}

impl AllocCache061 {
    fn build(mode: &Mode061, channels: usize) -> Self {
        let mut bits: Vec<Vec<i16>> = Vec::with_capacity(mode.nb_ebands);
        let mut prev_n: Option<usize> = None;
        for i in 0..mode.nb_ebands {
            let n = channels * (mode.e_bands[i + 1] - mode.e_bands[i]) as usize;
            if prev_n == Some(n) && mode.e_bands[i] < mode.pitch_end {
                let prev = bits[i - 1].clone();
                bits.push(prev);
            } else {
                bits.push(get_required_bits061(n, MAX_PULSES - 1, BITRES));
                prev_n = Some(n);
            }
        }
        Self { bits }
    }
}

fn bits2pulses(cache: &[i16], bits: i32) -> i32 {
    let mut lo = 0usize;
    let mut hi = MAX_PULSES - 1;
    for _ in 0..LOG_MAX_PULSES {
        let mid = (lo + hi) >> 1;
        if i32::from(cache[mid]) >= bits {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    if bits - i32::from(cache[lo]) <= i32::from(cache[hi]) - bits {
        lo as i32
    } else {
        hi as i32
    }
}

fn pulses2bits(cache: &[i16], pulses: i32) -> i32 {
    let idx = pulses.clamp(0, (MAX_PULSES - 1) as i32) as usize;
    i32::from(cache[idx])
}

/// `interp_bits2pulses` (rate.c:74).
#[allow(clippy::too_many_arguments)]
fn interp_bits2pulses(
    mode: &Mode061,
    channels: usize,
    bits1: &[i32],
    bits2: &[i32],
    total: i32,
    bits: &mut [i32],
    ebits: &mut [i32],
    fine_priority: &mut [i32],
) {
    let len = mode.nb_ebands;
    let c = channels as i32;
    let mut lo = 0i32;
    let mut hi = 1i32 << BITRES;
    while hi - lo != 1 {
        let mid = (lo + hi) >> 1;
        let mut psum = 0i32;
        for j in 0..len {
            psum += ((1 << BITRES) - mid) * bits1[j] + mid * bits2[j];
        }
        if psum > (total << BITRES) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let mut psum = 0i32;
    for j in 0..len {
        bits[j] = ((1 << BITRES) - lo) * bits1[j] + lo * bits2[j];
        psum += bits[j];
    }
    if std::env::var("ADV_DEBUG_CELT061").is_ok() {
        eprintln!(
            "alloc: lo={lo} hi={hi} psum={psum} total16={} bits[0..6]={:?} b1_0={} b2_0={}",
            total << BITRES,
            &bits[..6],
            bits1[0],
            bits2[0]
        );
    }
    {
        let left = (total << BITRES) - psum;
        let perband = left / len as i32;
        for b in bits.iter_mut().take(len) {
            *b += perband;
        }
        let rem = (left - len as i32 * perband).max(0) as usize;
        for b in bits.iter_mut().take(rem.min(len)) {
            *b += 1;
        }
    }
    for j in 0..len {
        let n = mode.e_bands[j + 1] - mode.e_bands[j];
        let d = (c * n) << BITRES;
        let offset = 50 - log2_frac061(n as u32, 4);
        let offset = (bits[j] - offset * n * c).max(0);
        ebits[j] = (2 * offset + d) / (2 * d);
        fine_priority[j] = i32::from(ebits[j] * d >= offset);

        if c * ebits[j] > (bits[j] >> BITRES) {
            ebits[j] = (bits[j] / c) >> BITRES;
        }
        if ebits[j] > 7 {
            ebits[j] = 7;
        }
        bits[j] -= (c * ebits[j]) << BITRES;
        if bits[j] < 0 {
            bits[j] = 0;
        }
    }
}

/// `compute_allocation` (rate.c:146) with `offsets` always zero on decode.
fn compute_allocation(
    mode: &Mode061,
    channels: usize,
    total: i32,
    pulses: &mut [i32],
    ebits: &mut [i32],
    fine_priority: &mut [i32],
) {
    let len = mode.nb_ebands;
    let nb_alloc = mode.alloc_vectors.len() / len;
    let mut bits1 = vec![0i32; len];
    let mut bits2 = vec![0i32; len];

    let mut lo = 0usize;
    let mut hi = nb_alloc - 1;
    while hi - lo != 1 {
        let mut psum = 0i32;
        let mid = (lo + hi) >> 1;
        for j in 0..len {
            bits1[j] = (mode.alloc_vectors[mid * len + j] << BITRES).max(0);
            psum += bits1[j];
        }
        if psum > (total << BITRES) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    for j in 0..len {
        bits1[j] = mode.alloc_vectors[lo * len + j].max(0);
        bits2[j] = mode.alloc_vectors[hi * len + j].max(0);
    }
    interp_bits2pulses(
        mode,
        channels,
        &bits1,
        &bits2,
        total,
        pulses,
        ebits,
        fine_priority,
    );
}

// ---------------------------------------------------------------------------
// laplace.c
// ---------------------------------------------------------------------------

/// `ec_laplace_decode_start` (laplace.c:76).
fn laplace_decode_start(dec: &mut RangeDecoder061, decay: i32, mut fs: i32) -> i32 {
    let mut val = 0i32;
    let mut fl = 0i32;
    let ft: u32 = 32768;
    let mut fh = fs;
    let fm = dec.decode(ft) as i32;
    while fm >= fh && fs != 0 {
        fl = fh;
        fs = (fs.wrapping_mul(decay)) >> 14;
        if fs == 0 && fh + 2 <= ft as i32 {
            fs = 1;
        }
        fh += fs * 2;
        val += 1;
    }
    if fl > 0 {
        if fm >= fl + fs {
            val = -val;
            fl += fs;
        } else {
            fh -= fs;
        }
    }
    if fl == fh {
        fl -= 1;
    }
    dec.update(fl.max(0) as u32, fh.max(0) as u32, ft);
    val
}

// ---------------------------------------------------------------------------
// quant_bands.c
// ---------------------------------------------------------------------------

/// `log2Amp` (quant_bands.h:46): float build shifts are identities, so `exp2(lg)`.
fn log2_amp(lg: f32) -> f32 {
    lg.exp2()
}

/// `unquant_coarse_energy` (quant_bands.c:222).
fn unquant_coarse_energy(
    mode: &Mode061,
    prob: &[i32],
    dec: &mut RangeDecoder061,
    old_band_e: &mut [f32],
    intra: bool,
    channels: usize,
    budget: i32,
) {
    let c_count = channels;
    let coef = if intra { 0.0 } else { mode.e_pred_coef };
    let beta = 0.8 * coef;
    let prob = if intra {
        &prob[2 * mode.nb_ebands..]
    } else {
        prob
    };
    let means = mode061::e_means();
    let mut prev = [0.0f32; 2];
    let bits = dec.tell(0);
    let debug = std::env::var("ADV_DEBUG_CELT061").is_ok();
    let mut qis = Vec::new();
    for i in 0..mode.nb_ebands {
        let mean = (1.0 - coef) * means[i];
        for c in 0..c_count {
            let idx = i + c * mode.nb_ebands;
            let qi = if dec.tell(0) - bits > budget {
                -1
            } else {
                laplace_decode_start(dec, prob[2 * i], prob[2 * i + 1])
            };
            if debug {
                qis.push(qi);
            }
            let q = qi as f32;
            old_band_e[idx] = coef * old_band_e[idx] + (mean + prev[c] + q);
            prev[c] = mean + prev[c] + (1.0 - beta) * q;
        }
    }
    if debug {
        eprintln!("qi={qis:?}");
    }
}

/// `unquant_fine_energy` (quant_bands.c:266).
fn unquant_fine_energy(
    mode: &Mode061,
    dec: &mut RangeDecoder061,
    old_band_e: &mut [f32],
    band_e: &mut [f32],
    fine_quant: &[i32],
    channels: usize,
) {
    for i in 0..mode.nb_ebands {
        if fine_quant[i] <= 0 {
            continue;
        }
        for c in 0..channels {
            let idx = i + c * mode.nb_ebands;
            let q2 = dec.bits(fine_quant[i] as u32) as f32;
            let offset = (q2 + 0.5) / (1u32 << fine_quant[i] as u32) as f32 - 0.5;
            old_band_e[idx] += offset;
        }
    }
    for idx in 0..channels * mode.nb_ebands {
        band_e[idx] = log2_amp(old_band_e[idx]);
    }
}

/// `unquant_energy_finalise` (quant_bands.c:293).
#[allow(clippy::too_many_arguments)]
fn unquant_energy_finalise(
    mode: &Mode061,
    dec: &mut RangeDecoder061,
    old_band_e: &mut [f32],
    band_e: &mut [f32],
    fine_quant: &[i32],
    fine_priority: &[i32],
    mut bits_left: i32,
    channels: usize,
) {
    for prio in 0..2 {
        let mut i = 0usize;
        while i < mode.nb_ebands && bits_left >= channels as i32 {
            if fine_quant[i] < 7 && fine_priority[i] == prio {
                for c in 0..channels {
                    let idx = i + c * mode.nb_ebands;
                    let q2 = dec.bits(1) as f32;
                    let offset = (q2 - 0.5) / (1u32 << (fine_quant[i] as u32 + 1)) as f32;
                    old_band_e[idx] += offset;
                    bits_left -= 1;
                }
            }
            i += 1;
        }
    }
    for idx in 0..channels * mode.nb_ebands {
        band_e[idx] = log2_amp(old_band_e[idx]);
        if old_band_e[idx] < -7.0 {
            old_band_e[idx] = -7.0;
        }
    }
}

// ---------------------------------------------------------------------------
// vq.c and mathops.h
// ---------------------------------------------------------------------------

/// `bitexact_cos` (mathops.h:86), integer-exact.
fn bitexact_cos(x: i32) -> i32 {
    let tmp = ((4096 + x * x) >> 13).min(32767);
    let x2 = tmp;
    // FRAC_MUL16(a,b) = (16384 + a*b) >> 15
    let frac_mul = |a: i32, b: i32| (16384 + a * b) >> 15;
    let mut res = (32767 - x2) + frac_mul(x2, -7651 + frac_mul(x2, 8277 + frac_mul(-626, x2)));
    if res > 32766 {
        res = 32766;
    }
    1 + res
}

/// `mix_pitch_and_residual` (vq.c, float build): `g = (sqrt(Ryp^2 + Ryy - Rpp*Ryy)-Ryp)/Ryy`.
fn mix_pitch_and_residual(iy: &[i32], x: &mut [f32], n: usize, p: &[f32]) {
    let mut rpp = 0.0f32;
    let mut ryp = 0.0f32;
    let mut ryy = 0.0f32;
    let mut y = vec![0.0f32; n];
    for i in 0..n {
        let pi = p[i];
        let yi = iy[i] as f32;
        rpp += pi * pi;
        y[i] = yi;
        ryp += yi * pi;
        ryy += yi * yi;
    }
    let g = if ryy > EPSILON {
        let disc = (ryp * ryp + ryy - rpp * ryy).max(0.0);
        (disc.sqrt() - ryp) / ryy
    } else {
        0.0
    };
    for i in 0..n {
        x[i] = p[i] + y[i] * g;
    }
}

/// `alg_unquant` (vq.c:300).
fn alg_unquant(x: &mut [f32], n: usize, k: i32, p: &[f32], dec: &mut RangeDecoder061) {
    let mut iy = vec![0i32; n];
    decode_pulses061(&mut iy, n, k.max(0) as usize, dec);
    if std::env::var("ADV_DEBUG_CELT061").is_ok() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static FRAME: AtomicUsize = AtomicUsize::new(0);
        static IY: AtomicUsize = AtomicUsize::new(0);
        // frame boundaries are tracked by decode_frame; approximate: reset when a new
        // stream decode begins is not needed for a single fresh probe
        let f = FRAME.load(Ordering::Relaxed);
        let c = IY.fetch_add(1, Ordering::Relaxed);
        if f == 0 && c < 6 {
            eprintln!("R iy{} K={} N={} iy={:?}", c, k, n, &iy[..n.min(iy.len())]);
        }
        if c >= 24 {
            FRAME.fetch_add(1, Ordering::Relaxed);
            IY.store(0, Ordering::Relaxed);
        }
    }
    mix_pitch_and_residual(&iy, x, n, p);
}

/// `renormalise_vector` (vq.c:318), float build.
fn renormalise_vector(x: &mut [f32], value: f32, n: usize, stride: usize) {
    let mut e = EPSILON;
    for i in 0..n {
        let v = x[i * stride];
        e += v * v;
    }
    let g = value / e.sqrt();
    for i in 0..n {
        x[i * stride] *= g;
    }
}

/// `fold` (vq.c:352).
fn fold(n: usize, y: &[f32], p: &mut [f32], n0: usize, b: usize, channels: usize) {
    let id = (n0 * channels) % (channels * b);
    if id + channels * n > n0 * channels {
        for v in p.iter_mut().take(channels * n) {
            *v = 0.0;
        }
    } else {
        p[..channels * n].copy_from_slice(&y[id..id + channels * n]);
    }
}

/// `intra_fold` (vq.c:373).
fn intra_fold(
    n: usize,
    pulses: &[i32],
    y: &[f32],
    p: &mut [f32],
    n0: usize,
    b: usize,
    channels: usize,
) {
    fold(n, y, p, n0, b, channels);
    for c in 0..channels {
        let k = pulses.get(c).copied().unwrap_or(0);
        let pred_gain = if k == 0 {
            Q15ONE
        } else {
            (n as f32) / ((n as i32 + 2 * k * (k + 1)) as f32)
        };
        renormalise_vector(&mut p[c..], pred_gain, n, channels);
    }
}

// ---------------------------------------------------------------------------
// bands.c
// ---------------------------------------------------------------------------

/// `compute_band_energies` (bands.c:~110): `bank = EPSILON + sqrt(sum of squares)`, planar input.
fn compute_band_energies(mode: &Mode061, freq: &[f32], band_e: &mut [f32], channels: usize) {
    for c in 0..channels {
        for i in 0..mode.nb_ebands {
            let start = mode.e_bands[i] as usize;
            let end = mode.e_bands[i + 1] as usize;
            let mut sum = 0.0f32;
            for j in start..end {
                let v = freq[j + c * mode.mdct_size];
                sum += v * v;
            }
            band_e[i + c * mode.nb_ebands] = EPSILON + sum.sqrt();
        }
    }
}

/// `normalise_bands`: `X = freq / bank` (interleaved output, planar input).
fn normalise_bands(mode: &Mode061, freq: &[f32], x: &mut [f32], bank: &[f32], channels: usize) {
    for c in 0..channels {
        for i in 0..mode.nb_ebands {
            let e = bank[i + c * mode.nb_ebands];
            let g = 1.0 / e;
            for j in mode.e_bands[i] as usize..mode.e_bands[i + 1] as usize {
                x[j * channels + c] = freq[j + c * mode.mdct_size] * g;
            }
        }
    }
}

/// `denormalise_bands` (bands.c:~120): `freq = X * bank` (interleaved input, planar output).
fn denormalise_bands(mode: &Mode061, x: &[f32], freq: &mut [f32], bank: &[f32], channels: usize) {
    for c in 0..channels {
        for i in 0..mode.nb_ebands {
            let g = bank[i + c * mode.nb_ebands];
            for j in mode.e_bands[i] as usize..mode.e_bands[i + 1] as usize {
                freq[j + c * mode.mdct_size] = x[j * channels + c] * g;
            }
        }
        for j in mode.e_bands[mode.nb_ebands] as usize..mode.e_bands[mode.nb_ebands + 1] as usize {
            freq[j + c * mode.mdct_size] = 0.0;
        }
    }
}

/// `interleave` (bands.c:292): planar halves → LRLR pairs.
fn interleave(x: &mut [f32]) {
    let n = x.len();
    let tmp: Vec<f32> = x.to_vec();
    for i in 0..n >> 1 {
        x[i << 1] = tmp[i];
        x[(i << 1) + 1] = tmp[i + (n >> 1)];
    }
}

/// `deinterleave` (bands.c:309): LRLR pairs → planar halves.
fn deinterleave(x: &mut [f32]) {
    let n = x.len();
    let tmp: Vec<f32> = x.to_vec();
    for i in 0..n >> 1 {
        x[i] = tmp[i << 1];
        x[i + (n >> 1)] = tmp[(i << 1) + 1];
    }
}

/// `stereo_band_mix` (bands.c:257), float build.
// The C uses the literal QCONST16(.70711f, 14), not exactly FRAC_1_SQRT_2.
#[allow(clippy::approx_constant)]
fn stereo_band_mix(
    mode: &Mode061,
    x: &mut [f32],
    bank: &[f32],
    stereo_mode: bool,
    band_id: usize,
    dir: f32,
) {
    let i = band_id;
    // QCONST16(.70711f, 14) of the C source
    let (a1, a2) = if !stereo_mode {
        (0.707_11_f32, dir * 0.707_11_f32)
    } else {
        let left = bank[i];
        let right = bank[i + mode.nb_ebands];
        let norm = EPSILON + (EPSILON + left * left + right * right).sqrt();
        (left / norm, dir * right / norm)
    };
    let n = (mode.e_bands[i + 1] - mode.e_bands[i]) as usize;
    // `x` here is the band slice (the callers deinterleave/interleave in place), so the
    // loop runs over local indices even though the C indexes the full spectrum.
    for jj in 0..n {
        let l = x[jj * 2];
        let r = x[jj * 2 + 1];
        x[jj * 2] = a1 * l + a2 * r;
        x[jj * 2 + 1] = a1 * r - a2 * l;
    }
}

/// `unquant_bands` (bands.c:676) — mono; `X`/`P` are interleaved (for C=1: planar).
#[allow(clippy::too_many_arguments)]
fn unquant_bands(
    mode: &Mode061,
    cache: &AllocCache061,
    dec: &mut RangeDecoder061,
    x: &mut [f32],
    p: &mut [f32],
    pitch_used: bool,
    pgains: &mut [f32],
    band_e: &[f32],
    pulses: &[i32],
    short_blocks: bool,
    has_fold: bool,
    total_bits: i32,
) {
    let b_blocks = if short_blocks { mode.nb_short_mdcts } else { 1 };
    let mut norm = vec![0.0f32; mode.e_bands[mode.nb_ebands + 1] as usize];
    let mut balance = 0i32;
    let mut pband: isize = -1;

    for i in 0..mode.nb_ebands {
        let n = (mode.e_bands[i + 1] - mode.e_bands[i]) as usize;
        let tell = dec.tell(BITRES as u32);
        if i != 0 {
            balance -= tell;
        }
        let mut remaining_bits = (total_bits << BITRES) - tell - 1;
        let mut curr_balance = (mode.nb_ebands - i) as i32;
        curr_balance = curr_balance.min(3);
        let curr_balance = balance / curr_balance;
        let mut q = bits2pulses(&cache.bits[i], pulses[i] + curr_balance);
        let mut curr_bits = pulses2bits(&cache.bits[i], q);
        remaining_bits -= curr_bits;
        while remaining_bits < 0 && q > 0 {
            remaining_bits += curr_bits;
            q -= 1;
            curr_bits = pulses2bits(&cache.bits[i], q);
            remaining_bits -= curr_bits;
        }
        balance += pulses[i] + tell;

        let n_scale = (n as f32).sqrt();
        let e0 = mode.e_bands[i] as usize;

        // If pitch is in use and this eBand begins a pitch band, decode the pitch gain flag
        if pitch_used
            && mode.e_bands[i] < mode.pitch_end
            && mode.e_bands[i] == mode.p_bands[(pband + 1) as usize]
        {
            pband += 1;
            if remaining_bits >= 1 << BITRES {
                let enabled = dec.bits(1);
                balance += 1 << BITRES;
                pgains[pband as usize] = if enabled != 0 { 0.9 } else { 0.0 };
            }
        }

        // If pitch isn't available, use intra-frame prediction
        let range = e0..(e0 + n);
        if (mode.e_bands[i] >= mode.pitch_end && has_fold) || q <= 0 {
            intra_fold(n, &[q], &norm, &mut p[e0..e0 + n], e0, b_blocks, 1);
        } else if pitch_used && mode.e_bands[i] < mode.pitch_end {
            let gain = pgains[pband as usize];
            for j in range.clone() {
                p[j] *= gain;
            }
        } else {
            for j in range.clone() {
                p[j] = 0.0;
            }
        }

        if q > 0 {
            alg_unquant(&mut x[e0..e0 + n], n, q, &p[e0..e0 + n], dec);
        } else {
            x[e0..e0 + n].copy_from_slice(&p[e0..e0 + n]);
        }
        for j in range {
            norm[j] = n_scale * x[j];
        }
    }
    let _ = band_e;
}

/// `unquant_bands_stereo` (bands.c:769) — stereo; `X`/`P` interleaved.
#[allow(clippy::too_many_arguments)]
fn unquant_bands_stereo(
    mode: &Mode061,
    cache: &AllocCache061,
    dec: &mut RangeDecoder061,
    x: &mut [f32],
    p: &mut [f32],
    pitch_used: bool,
    pgains: &mut [f32],
    band_e: &[f32],
    pulses: &[i32],
    short_blocks: bool,
    has_fold: bool,
    total_bits: i32,
) {
    let b_blocks = if short_blocks { mode.nb_short_mdcts } else { 1 };
    let mut norm = vec![0.0f32; 2 * mode.e_bands[mode.nb_ebands + 1] as usize];
    let mut balance = 0i32;
    let mut pband: isize = -1;

    for i in 0..mode.nb_ebands {
        let n = (mode.e_bands[i + 1] - mode.e_bands[i]) as usize;
        let tell = dec.tell(BITRES as u32);
        if i != 0 {
            balance -= tell;
        }
        let mut remaining_bits = (total_bits << BITRES) - tell - 1;
        let mut curr_balance = (mode.nb_ebands - i) as i32;
        curr_balance = curr_balance.min(3);
        let curr_balance = balance / curr_balance;
        let mut b = (remaining_bits + 1).min(pulses[i] + curr_balance);
        if b < 0 {
            b = 0;
        }

        let mut qb =
            (b - 2 * (n as i32 - 1) * (40 - log2_frac061(n as u32, 4))) / (32 * (n as i32 - 1));
        qb = qb.min((b >> BITRES) - 1);
        qb = qb.min(14);
        qb = qb.max(0);
        let qalloc = log2_frac061((1u32 << qb) + 1, 4);
        let itheta = if qb == 0 {
            0
        } else {
            let shift = 14 - qb;
            (dec.uint((1u32 << qb) + 1) as i32) << shift
        };
        let (imid, iside, delta) = if itheta == 0 {
            (32767i32, 0i32, -10000i32)
        } else if itheta == 16384 {
            (0, 32767, 10000)
        } else {
            let imid = bitexact_cos(itheta);
            let iside = bitexact_cos(16384 - itheta);
            (
                imid,
                iside,
                ((n as i32 - 1) * (log2_frac061(iside as u32, 6) - log2_frac061(imid as u32, 6)))
                    >> 2,
            )
        };
        let mut mbits = (b - qalloc / 2 - delta) / 2;
        if mbits > b - qalloc {
            mbits = b - qalloc;
        }
        if mbits < 0 {
            mbits = 0;
        }
        let sbits = b - qalloc - mbits;
        let mut q1 = bits2pulses(&cache.bits[i], mbits);
        let mut q2 = bits2pulses(&cache.bits[i], sbits);
        let mut curr_bits =
            pulses2bits(&cache.bits[i], q1) + pulses2bits(&cache.bits[i], q2) + qalloc;
        remaining_bits -= curr_bits;
        while remaining_bits < 0 && (q1 > 0 || q2 > 0) {
            remaining_bits += curr_bits;
            if q1 > q2 {
                q1 -= 1;
            } else {
                q2 -= 1;
            }
            curr_bits = pulses2bits(&cache.bits[i], q1) + pulses2bits(&cache.bits[i], q2) + qalloc;
            remaining_bits -= curr_bits;
        }
        balance += pulses[i] + tell;

        let n_scale = (n as f32).sqrt();
        let e0 = mode.e_bands[i] as usize;
        let c0 = 2 * e0;

        // If pitch is in use and this eBand begins a pitch band, decode the pitch gain flag
        if pitch_used
            && mode.e_bands[i] < mode.pitch_end
            && mode.e_bands[i] == mode.p_bands[(pband + 1) as usize]
        {
            pband += 1;
            if remaining_bits >= 1 << BITRES {
                let enabled = dec.bits(1);
                balance += 1 << BITRES;
                pgains[pband as usize] = if enabled != 0 { 0.9 } else { 0.0 };
            }
        }

        // If pitch isn't available, use intra-frame prediction
        if (mode.e_bands[i] >= mode.pitch_end && has_fold) || (q1 + q2) <= 0 {
            let ks = [q1, q2];
            intra_fold(n, &ks, &norm, &mut p[c0..c0 + 2 * n], e0, b_blocks, 2);
            deinterleave(&mut p[c0..c0 + 2 * n]);
        } else if pitch_used && mode.e_bands[i] < mode.pitch_end {
            stereo_band_mix(mode, &mut p[c0..c0 + 2 * n], band_e, qb == 0, i, 1.0);
            renormalise_vector(&mut p[c0..c0 + 2 * n], Q15ONE, n, 2);
            renormalise_vector(&mut p[c0 + 1..c0 + 2 * n], Q15ONE, n, 2);
            deinterleave(&mut p[c0..c0 + 2 * n]);
            let gain = pgains[pband as usize];
            for pj in &mut p[c0..c0 + 2 * n] {
                *pj *= gain;
            }
        } else {
            for pj in &mut p[c0..c0 + 2 * n] {
                *pj = 0.0;
            }
        }
        deinterleave(&mut x[c0..c0 + 2 * n]);
        if q1 > 0 {
            alg_unquant(&mut x[c0..c0 + n], n, q1, &p[c0..c0 + n], dec);
        } else {
            x[c0..c0 + n].copy_from_slice(&p[c0..c0 + n]);
        }
        if q2 > 0 {
            alg_unquant(
                &mut x[c0 + n..c0 + 2 * n],
                n,
                q2,
                &p[c0 + n..c0 + 2 * n],
                dec,
            );
        } else {
            for v in &mut x[c0 + n..c0 + 2 * n] {
                *v = 0.0;
            }
        }
        let mid = imid as f32 / 32768.0;
        let side = iside as f32 / 32768.0;
        for c in 0..2 {
            for (j, norm_v) in norm[2 * e0..2 * (e0 + n)]
                .iter_mut()
                .skip(c)
                .step_by(2)
                .enumerate()
            {
                *norm_v = n_scale * x[c0 + c * n + j];
            }
        }
        for j in 0..n {
            x[c0 + j] *= mid;
            x[c0 + n + j] *= side;
        }
        interleave(&mut x[c0..c0 + 2 * n]);
        stereo_band_mix(mode, &mut x[c0..c0 + 2 * n], band_e, false, i, -1.0);
        renormalise_vector(&mut x[c0..c0 + 2 * n], Q15ONE, n, 2);
        renormalise_vector(&mut x[c0 + 1..c0 + 2 * n], Q15ONE, n, 2);
    }
}

// ---------------------------------------------------------------------------
// mdct.c: forward transform (0.6.1), through the shared [`Mdct`] tables.
// ---------------------------------------------------------------------------

/// `mdct_forward` (mdct.c) for the full-size (non-short) transform. `inp` holds at least
/// `n2 + overlap / 2` samples of the (interleaved-by-caller) signal; writes `n2` coefficients.
fn mdct_forward061(mdct: &Mdct, inp: &[f32], window: &[f32], overlap: usize, out: &mut [f32]) {
    let n = mdct.size();
    let n2 = n >> 1;
    let n4 = n >> 2;
    let mut f = vec![0.0f32; n2];

    // Window, shuffle, fold
    {
        let mut xp1 = (overlap >> 1) as isize;
        let mut xp2 = (n2 - 1 + (overlap >> 1)) as isize;
        let mut yp = 0usize;
        let mut wp1 = (overlap >> 1) as isize;
        let mut wp2 = (overlap >> 1) as isize - 1;
        let mut i = 0usize;
        while i < overlap >> 2 {
            f[yp] = window[wp2 as usize] * inp[(xp1 + n2 as isize) as usize]
                + window[wp1 as usize] * inp[xp2 as usize];
            f[yp + 1] = window[wp1 as usize] * inp[xp1 as usize]
                - window[wp2 as usize] * inp[(xp2 - n2 as isize) as usize];
            yp += 2;
            xp1 += 2;
            xp2 -= 2;
            wp1 += 2;
            wp2 -= 2;
            i += 1;
        }
        while i < n4 - (overlap >> 2) {
            f[yp] = inp[xp2 as usize];
            f[yp + 1] = inp[xp1 as usize];
            yp += 2;
            xp1 += 2;
            xp2 -= 2;
            i += 1;
        }
        wp1 = 0;
        wp2 = overlap as isize - 1;
        while i < n4 {
            f[yp] = -window[wp1 as usize] * inp[(xp1 - n2 as isize) as usize]
                + window[wp2 as usize] * inp[xp2 as usize];
            f[yp + 1] = window[wp2 as usize] * inp[xp1 as usize]
                + window[wp1 as usize] * inp[(xp2 + n2 as isize) as usize];
            yp += 2;
            xp1 += 2;
            xp2 -= 2;
            wp1 += 2;
            wp2 -= 2;
            i += 1;
        }
    }
    // Pre-rotation. The C code walks the advancing trig table (`t[0]`, `t[N4]`); this
    // port uses the static table with the same substitution as the backward transform:
    // `t[0] -> trig[i]`, `t[N4] -> -trig[N4 - i]`.
    {
        for (i, t) in (0..n4).enumerate() {
            let (re, im) = (f[2 * i], f[2 * i + 1]);
            let (c0, cn) = (mdct.trig_at(t), -mdct.trig_at(n4 - i));
            f[2 * i] = -re * c0 + im * cn;
            f[2 * i + 1] = -im * c0 - re * cn;
            let _ = t;
        }
    }
    // N/4 complex forward FFT = conj(ifft(conj(x))) (kiss forward is unnormalised too).
    {
        let mut in_c: Vec<Cpx> = f.chunks(2).map(|p| Cpx { r: p[0], i: -p[1] }).collect();
        let mut out_c = vec![Cpx::default(); n4];
        ifft(&in_c, &mut out_c, mdct.tw_table(), 1);
        for (dst, src) in f.chunks_mut(2).zip(out_c.iter()) {
            dst[0] = src.r;
            dst[1] = -src.i;
        }
        let _ = &mut in_c;
    }
    // Post-rotate
    {
        let mut yp1 = 0usize;
        let mut yp2 = n2 as isize - 1;
        for (t, i) in (0..n4).enumerate() {
            let (re, im) = (f[2 * i], f[2 * i + 1]);
            let (c0, cn) = (mdct.trig_at(t), -mdct.trig_at(n4 - i));
            out[yp1] = -im * cn + re * c0;
            out[yp2 as usize] = -re * cn - im * c0;
            yp1 += 2;
            yp2 -= 2;
            let _ = t;
        }
    }
}

// ---------------------------------------------------------------------------
// celt.c: decoder
// ---------------------------------------------------------------------------

/// Cached mode + alloc cache for mono (C=1) and stereo (C=2) at Fs=44100, frame=512.
struct ModeBundle {
    mode_mono: Mode061,
    mode_stereo: Mode061,
    /// `mode->bits` of celt.c is built once with C=1 even for stereo modes
    /// (modes.c:404 `compute_alloc_cache(mode, 1)`), so a single cache serves both.
    cache: AllocCache061,
    prob: Vec<i32>,
    mdct: Mdct,
    mdct_short: Mdct,
}

fn bundle() -> &'static ModeBundle {
    static BUNDLE: OnceLock<ModeBundle> = OnceLock::new();
    BUNDLE.get_or_init(|| {
        let mode_mono = mode061::create(44100, 1, 512).expect("valid 44100/512 mono mode");
        let mode_stereo = mode061::create(44100, 2, 512).expect("valid 44100/512 stereo mode");
        let cache = AllocCache061::build(&mode_mono, 1);
        let prob = mode061::compute_prob(mode_mono.nb_ebands);
        let mdct = Mdct::new(2 * 512, 0);
        let mdct_short = Mdct::new(2 * 128, 0);
        ModeBundle {
            mode_mono,
            mode_stereo,
            cache,
            prob,
            mdct,
            mdct_short,
        }
    })
}

/// Stateful native libcelt 0.6.1 decoder for one FSB4 CELT stream.
pub struct Decoder061 {
    channels: usize,
    /// `decode_mem` of celt.c: `C * (DECODE_BUFFER_SIZE + overlap)` interleaved samples.
    decode_mem: Vec<f32>,
    old_band_e: Vec<f32>,
    preemph_mem: Vec<f32>,
}

impl Decoder061 {
    /// Creates a new decoder for `channels` (1 or 2) at 44100 Hz, 512-sample frames.
    #[must_use]
    pub fn new(channels: usize) -> Self {
        let c = channels.clamp(1, 2);
        let nb_ebands = bundle().mode_mono.nb_ebands;
        let overlap = bundle().mode_mono.overlap;
        Self {
            channels: c,
            decode_mem: vec![0.0f32; c * (DECODE_BUFFER_SIZE + overlap)],
            old_band_e: vec![0.0f32; c * nb_ebands],
            preemph_mem: vec![0.0f32; c],
        }
    }

    /// Decodes one CELT 0.6.1 packet into interleaved PCM f32 samples (`512 * channels`).
    pub fn decode_frame(&mut self, data: &[u8]) -> Vec<f32> {
        let b = bundle();
        let mode = if self.channels == 1 {
            &b.mode_mono
        } else {
            &b.mode_stereo
        };
        let cache = &b.cache;
        let c = self.channels;
        let n = mode.mdct_size;
        let overlap = mode.overlap;
        let n4 = (n - overlap) / 2;
        let len = data.len();
        if len == 0 {
            return vec![0.0f32; n * c];
        }

        let mut dec = RangeDecoder061::new(data);
        let (intra_ener, has_pitch, short_blocks, has_fold) =
            mode061::decode_flags(&mut |bits| dec.bits(bits));

        // Transient parameters (celt.c:~1310)
        let mut transient_time: i64 = -1;
        let mut transient_shift: u32 = 0;
        let mut mdct_weight_shift: u32 = 0;
        let mut mdct_weight_pos: usize = 0;
        if short_blocks {
            transient_shift = dec.bits(2);
            if transient_shift == 3 {
                transient_time = i64::from(dec.uint((n + overlap) as u32));
            } else {
                mdct_weight_shift = transient_shift;
                if mdct_weight_shift > 0 && mode.nb_short_mdcts > 2 {
                    mdct_weight_pos = dec.uint((mode.nb_short_mdcts - 1) as u32) as usize;
                }
                transient_shift = 0;
                transient_time = 0;
            }
        }

        // Pitch index
        let pitch_index = if has_pitch {
            dec.uint((MAX_PERIOD - (2 * n - 2 * n4)) as u32) as usize
        } else {
            0
        };

        // Coarse energy
        let budget = (len as i32) * 8 / 3;
        let mut band_e = vec![0.0f32; c * mode.nb_ebands];
        unquant_coarse_energy(
            mode,
            &b.prob,
            &mut dec,
            &mut self.old_band_e,
            intra_ener,
            c,
            budget,
        );

        // Bit allocation
        let mut bits = (len as i32) * 8 - dec.tell(0) - 1;
        if has_pitch {
            bits -= mode.nb_pbands as i32;
        }
        if bits < 0 {
            bits = 0;
        }
        let mut pulses = vec![0i32; mode.nb_ebands];
        let mut fine_quant = vec![0i32; mode.nb_ebands];
        let mut fine_priority = vec![0i32; mode.nb_ebands];
        compute_allocation(
            mode,
            c,
            bits,
            &mut pulses,
            &mut fine_quant,
            &mut fine_priority,
        );

        // Fine energy
        unquant_fine_energy(
            mode,
            &mut dec,
            &mut self.old_band_e,
            &mut band_e,
            &fine_quant,
            c,
        );

        // Pitch MDCT (celt.c:~1355)
        let mut p_buf = vec![0.0f32; c * n];
        if has_pitch {
            let mut freq = vec![0.0f32; c * n];
            compute_mdcts(
                mode,
                &b.mdct,
                &self.decode_mem,
                (DECODE_BUFFER_SIZE - MAX_PERIOD) + pitch_index,
                &mut freq,
                c,
            );
            let mut band_ep = vec![0.0f32; c * mode.nb_ebands];
            compute_band_energies(mode, &freq, &mut band_ep, c);
            normalise_bands(mode, &freq, &mut p_buf, &band_ep, c);
        }

        // Decode fixed codebook and merge with pitch
        let mut x_buf = vec![0.0f32; c * n];
        let total_bits = (len as i32) * 8;
        let mut pgains = vec![0.0f32; mode.nb_pbands];
        if c == 1 {
            unquant_bands(
                mode,
                cache,
                &mut dec,
                &mut x_buf,
                &mut p_buf,
                has_pitch,
                &mut pgains,
                &band_e,
                &pulses,
                short_blocks,
                has_fold,
                total_bits,
            );
        } else {
            unquant_bands_stereo(
                mode,
                cache,
                &mut dec,
                &mut x_buf,
                &mut p_buf,
                has_pitch,
                &mut pgains,
                &band_e,
                &pulses,
                short_blocks,
                has_fold,
                total_bits,
            );
        }

        // Finalise energy
        let bits_left = total_bits - dec.tell(0);
        unquant_energy_finalise(
            mode,
            &mut dec,
            &mut self.old_band_e,
            &mut band_e,
            &fine_quant,
            &fine_priority,
            bits_left,
            c,
        );

        // Synthesis
        let mut freq = vec![0.0f32; c * n];
        denormalise_bands(mode, &x_buf, &mut freq, &band_e, c);

        // Move the decode buffer one frame further (celt.c:1404, a plain memmove).
        self.decode_mem
            .copy_within(c * n..c * (DECODE_BUFFER_SIZE + overlap), 0);

        // mdct_weight_shift (celt.c:~1408)
        if mdct_weight_shift > 0 {
            let scale = (1u32 << mdct_weight_shift) as f32;
            for ch in 0..c {
                let mut m = mdct_weight_pos + 1;
                while m < mode.nb_short_mdcts {
                    let mut i = m + ch * n;
                    while i < (ch + 1) * n {
                        freq[i] *= scale;
                        i += mode.nb_short_mdcts;
                    }
                    m += 1;
                }
            }
        }

        // Inverse MDCTs into the decode buffer (out_mem = decode_mem + DBS - MAX_PERIOD)
        let out_base = c * (DECODE_BUFFER_SIZE - MAX_PERIOD);
        compute_inv_mdcts(
            mode,
            &b.mdct,
            &b.mdct_short,
            short_blocks,
            &freq,
            transient_time,
            transient_shift,
            &mut self.decode_mem,
            out_base,
            c,
        );

        // Deemphasis and output (celt.c:~1420)
        let mut out_pcm = vec![0.0f32; n * c];
        let om = out_base + c * (MAX_PERIOD - n);
        for j in 0..n {
            for ch in 0..c {
                let tmp = self.decode_mem[om + c * j + ch] + PREEMPH * self.preemph_mem[ch];
                self.preemph_mem[ch] = tmp;
                // SCALEOUT (arch.h:224): the float build works in the ±32768 scale.
                out_pcm[c * j + ch] = tmp / 32768.0;
            }
        }
        out_pcm
    }
}

/// `compute_mdcts` (celt.c) — forward MDCT of the pitch history, planar output.
fn compute_mdcts(
    mode: &Mode061,
    mdct: &Mdct,
    in_mem: &[f32],
    in_off: usize,
    out: &mut [f32],
    channels: usize,
) {
    let overlap = mode.overlap;
    let n = mode.mdct_size;
    let mut x = vec![0.0f32; n + overlap];
    let mut tmp = vec![0.0f32; n];
    for ch in 0..channels {
        for j in 0..n + overlap {
            x[j] = in_mem
                .get(in_off + j * channels + ch)
                .copied()
                .unwrap_or(0.0);
        }
        mdct_forward061(mdct, &x, &mode.window, overlap, &mut tmp);
        out[ch * n..ch * n + n].copy_from_slice(&tmp);
    }
}

/// `compute_inv_mdcts` (celt.c:346). `out_mem` is the C `st->out_mem`, i.e. the decode
/// buffer viewed from offset `DECODE_BUFFER_SIZE - MAX_PERIOD`; all indexing is the C's
/// per-channel stride (`C * … + ch`).
#[allow(clippy::too_many_arguments)]
fn compute_inv_mdcts(
    mode: &Mode061,
    mdct: &Mdct,
    mdct_short: &Mdct,
    short_blocks: bool,
    freq: &[f32],
    transient_time: i64,
    transient_shift: u32,
    decode_mem: &mut [f32],
    out_base: usize,
    channels: usize,
) {
    let n = mode.mdct_size;
    let overlap = mode.overlap;
    let n4 = (n - overlap) / 2;
    let window = &mode.window;
    let c = channels;

    // out_mem[p] == decode_mem[out_base + p].
    let at = |p: usize| out_base + p;

    for ch in 0..c {
        if transient_shift == 0 && c == 1 && !short_blocks {
            // Simple path: the backward transform OLA-writes straight into out_mem.
            // The C call passes out_mem + C*(MAX_PERIOD-N-N4); this port's `off` is the
            // frame start = that pointer + (n4 - overlap/2) = MAX_PERIOD - N.
            let off = at(c * (MAX_PERIOD - n));
            mdct.backward(freq, decode_mem, off, window, overlap, 0);
        } else {
            let mut x = vec![0.0f32; 2 * n];
            let mut tmp = vec![0.0f32; n];
            if !short_blocks {
                tmp[..n].copy_from_slice(&freq[ch * n..(ch + 1) * n]);
                // The backward's overlap-add region must start from zero (celt.c:359).
                for v in &mut x[n4..n4 + n] {
                    *v = 0.0;
                }
                // C: mdct_backward(main, tmp, x, ...); frame start n4.
                mdct.backward(&tmp[..n], &mut x, n4, window, overlap, 0);
            } else {
                let n2 = mode.short_mdct_size;
                let b_count = mode.nb_short_mdcts;
                for v in &mut x[n4..n4 + n2] {
                    *v = 0.0;
                }
                for bblock in 0..b_count {
                    for j in 0..n2 {
                        tmp[j] = freq[j * b_count + bblock + ch * n];
                    }
                    // C: mdct_backward(shortMdct, tmp, x+N4+N2*b, ...); frame start N4+N2*b.
                    mdct_short.backward(&tmp[..n2], &mut x, n4 + n2 * bblock, window, overlap, 0);
                }
            }
            if transient_shift > 0 {
                for j in 0..16 {
                    let idx = n4 + transient_time as usize + j - 16;
                    x[idx] *= 1.0 + TRANSIENT_WINDOW[j] * (((1u32 << transient_shift) - 1) as f32);
                }
                for j in transient_time as usize..n + overlap {
                    x[n4 + j] *= (1u32 << transient_shift) as f32;
                }
            }
            // Split into out_mem: ADD the first overlap, mirror the last overlap, SET the body.
            for j in 0..overlap {
                decode_mem[at(c * (MAX_PERIOD - n) + c * j + ch)] += x[j + n4];
            }
            for j in 0..overlap {
                decode_mem[at(c * MAX_PERIOD + c * (overlap - j - 1) + ch)] = x[2 * n - j - n4 - 1];
            }
            for j in 0..2 * n4 {
                decode_mem[at(c * (MAX_PERIOD - n) + c * (j + overlap) + ch)] = x[j + n4 + overlap];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoder061_decodes_synthetic_mono_and_stereo_frames() {
        let mut mono = Decoder061::new(1);
        let pkt = [0x00u8, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde];
        let pcm = mono.decode_frame(&pkt);
        assert_eq!(pcm.len(), 512);
        assert!(pcm.iter().all(|s| s.is_finite()));

        let mut stereo = Decoder061::new(2);
        let pcm2 = stereo.decode_frame(&pkt);
        assert_eq!(pcm2.len(), 1024);
        assert!(pcm2.iter().all(|s| s.is_finite()));
    }

    /// Random garbage packets must decode without panicking and stay finite.
    #[test]
    fn damaged_packets_never_panic() {
        let mut seed = 99u32;
        for channels in 1..=2usize {
            let mut d = Decoder061::new(channels);
            for len in [1usize, 2, 3, 7, 24, 55, 232, 240, 600] {
                for rep in 0..4 {
                    let pkt: Vec<u8> = (0..len)
                        .map(|_| {
                            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                            (seed >> 16) as u8
                        })
                        .collect();
                    let pcm = d.decode_frame(&pkt);
                    assert_eq!(pcm.len(), 512 * channels);
                    assert!(pcm.iter().all(|v| v.is_finite()), "non-finite output");
                    let _ = rep;
                }
            }
        }
    }

    /// The forward MDCT paired with the shared backward one must reconstruct the input
    /// (TDAC): on the flat interior the round trip is `x * N/4` with no sign flip; the
    /// constant cancels in `normalise_bands`, so pitch prediction needs no rescaling.
    #[test]
    fn forward_backward_mdct_pair_reconstructs() {
        let mdct = Mdct::new(1024, 0);
        let mode = mode061::create(44100, 1, 512).expect("mode");
        let overlap = mode.overlap;
        let mut x = vec![0.0f32; 512 + overlap];
        let mut seed = 12345u32;
        for v in x.iter_mut() {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let r = ((seed >> 8) & 0xffff) as i32;
            *v = (r - 32768) as f32 / 32768.0;
        }
        let mut coeffs = vec![0.0f32; 512];
        mdct_forward061(&mdct, &x, &mode.window, overlap, &mut coeffs);
        let mut out = vec![0.0f32; 640 + 128];
        mdct.backward(&coeffs, &mut out, 64, &mode.window, overlap, 0);
        let mut worst = 0.0f32;
        for i in overlap..512 {
            let expect = x[i] * 256.0;
            worst = worst.max((out[64 + i] - expect).abs());
        }
        assert!(worst < 0.5, "worst reconstruction error {worst}");
    }
}
