//! Mode computation for libcelt 0.6.1 (ported from `modes.c` of libcelt-0.6.1).
//!
//! The mode tables are computed at runtime from `Fs` and `frame_size`, not from static
//! tables like 0.11. For the Allods FSB4 CELT banks: Fs = 44100, frame_size = 512,
//! giving `nbShortMdcts = 4`, `overlap = 128`, `res = 43`, `nbEBands = 25`.

/// Critical band edges in Hz (from Bark frequency scale, modes.c:96).
const BARK_FREQ: [i32; 26] = [
    0, 100, 200, 300, 400, 510, 630, 770, 920, 1080, 1270, 1480, 1720, 2000, 2320, 2700, 3150,
    3700, 4400, 5300, 6400, 7700, 9500, 12000, 15500, 20000,
];

/// Pitch band edges in Hz (modes.c:104).
const PITCH_FREQ: [i32; 9] = [0, 345, 689, 1034, 1378, 2067, 3273, 5340, 6374];

/// The per-critical-band allocation matrix (modes.c:114), 12 rate rows × 25 bark bands.
const BAND_ALLOCATION: [i32; 300] = [
    // 0
    4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 1
    2, 2, 1, 1, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 2
    2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 4, 5, 7, 7, 7, 5, 4, 0, 0, 0, 0, 0, 0, // 3
    2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3, 5, 6, 8, 8, 8, 6, 5, 4, 0, 0, 0, 0, 0, // 4
    3, 2, 2, 2, 3, 4, 4, 4, 4, 4, 4, 4, 6, 7, 9, 9, 9, 7, 6, 5, 5, 5, 0, 0, 0, // 5
    3, 3, 3, 4, 4, 5, 6, 6, 6, 6, 6, 7, 7, 9, 10, 10, 10, 9, 6, 5, 5, 5, 5, 1, 0, // 6
    4, 3, 3, 4, 6, 7, 7, 7, 7, 7, 8, 9, 9, 9, 11, 10, 10, 9, 9, 8, 11, 10, 10, 1, 0, // 7
    5, 5, 5, 6, 7, 7, 7, 7, 8, 8, 9, 10, 10, 12, 12, 11, 11, 17, 12, 15, 15, 20, 18, 10, 1,
    // 8
    6, 7, 7, 7, 8, 8, 8, 8, 9, 10, 11, 12, 14, 17, 18, 21, 22, 27, 29, 39, 37, 38, 40, 35, 1,
    // 9
    7, 7, 7, 8, 8, 8, 10, 10, 10, 13, 14, 18, 20, 24, 28, 32, 32, 35, 38, 38, 42, 50, 59, 54, 31,
    // 10
    8, 8, 8, 8, 8, 9, 10, 12, 14, 20, 22, 25, 28, 30, 35, 42, 46, 50, 55, 60, 62, 62, 72, 82, 62,
    // 11
    9, 9, 9, 10, 12, 13, 15, 18, 22, 30, 32, 35, 40, 45, 55, 62, 66, 70, 85, 90, 92, 92, 92, 102,
    92,
];

/// Energy prediction means (quant_bands.c:47, float build).
const E_MEANS: [f32; 24] = [
    7.5, -1.33, -2.0, -0.42, 0.17, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
];

const BARK_BANDS: usize = 25;
const PBANDS: usize = 8;
const BITALLOC_SIZE: usize = 12;
const MIN_BINS: i32 = 3;

/// The computed mode parameters for one `Fs × frame_size` combination.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct Mode061 {
    pub fs: i32,
    pub frame_size: i32,
    pub overlap: usize,
    pub short_mdct_size: usize,
    pub nb_short_mdcts: usize,
    pub mdct_size: usize,
    pub nb_ebands: usize,
    pub e_bands: Vec<i32>,
    pub nb_pbands: usize,
    pub p_bands: Vec<i32>,
    pub pitch_end: i32,
    pub e_pred_coef: f32,
    pub alloc_vectors: Vec<i32>,
    pub window: Vec<f32>,
    pub res: i32,
}

/// Port of `compute_ebands` (modes.c:131).
fn compute_ebands(fs: i32, frame_size: i32) -> (Vec<i32>, usize) {
    let res = (fs + frame_size) / (2 * frame_size);
    let min_width = MIN_BINS * res;

    let mut nbark: i32 = 1;
    while (nbark as usize) < BARK_BANDS {
        if BARK_FREQ[nbark as usize + 1] * 2 >= fs {
            break;
        }
        nbark += 1;
    }

    let mut lin: i32 = 0;
    while (lin as usize) < nbark as usize {
        if BARK_FREQ[lin as usize + 1] - BARK_FREQ[lin as usize] >= min_width {
            break;
        }
        lin += 1;
    }

    let low = (BARK_FREQ[lin as usize] / res + (MIN_BINS - 1)) / MIN_BINS;
    let high = nbark - lin;
    let nb = (low + high) as usize;
    let mut e = vec![0i32; nb + 2];

    for i in 0..low as usize {
        e[i] = MIN_BINS * i as i32;
    }
    for i in 0..high as usize {
        e[i + low as usize] = (BARK_FREQ[lin as usize + i] + res / 2) / res;
    }
    for i in 0..nb {
        let min = MIN_BINS * i as i32;
        if e[i] < min {
            e[i] = min;
        }
    }
    e[nb] = (BARK_FREQ[nbark as usize] + res / 2) / res;
    e[nb + 1] = frame_size;
    if e[nb] > e[nb + 1] {
        e[nb] = e[nb + 1];
    }
    if std::env::var("ADV_DEBUG_MODE061").is_ok() {
        eprintln!(
            "nbark={}, lin={}, low={}, high={}, nb={}",
            nbark, lin, low, high, nb
        );
        eprintln!("eBands: {:?}", &e[..nb + 2]);
    }
    (e, nb)
}

/// Port of `compute_pbands` (modes.c:~180).
fn compute_pbands(e_bands: &[i32], res: i32) -> (Vec<i32>, i32) {
    let mut p = vec![0i32; PBANDS + 2];
    for i in 0..PBANDS + 1 {
        p[i] = (PITCH_FREQ[i] + res / 2) / res;
        if p[i] < e_bands[i] {
            p[i] = e_bands[i];
        }
    }
    p[PBANDS + 1] = e_bands[e_bands.len() - 1];

    for i in 1..PBANDS + 1 {
        let mut j = 0;
        while j < e_bands.len() - 1 && !(e_bands[j] <= p[i] && e_bands[j + 1] > p[i]) {
            j += 1;
        }
        if e_bands[j] != p[i] {
            if p[i] - e_bands[j] < e_bands[j + 1] - p[i] && e_bands[j] != p[i - 1] {
                p[i] = e_bands[j];
            } else {
                p[i] = e_bands[j + 1];
            }
        }
    }
    let pitch_end = p[PBANDS];
    (p, pitch_end)
}

/// Port of `compute_allocation_table` (modes.c:210).
fn compute_allocation_table(
    e_bands: &[i32],
    nb_ebands: usize,
    res: i32,
    mdct_size: usize,
    channels: usize,
    fs: i32,
) -> Vec<i32> {
    let mut nbark = 1;
    while nbark < BARK_BANDS {
        if BARK_FREQ[nbark + 1] * 2 >= fs {
            break;
        }
        nbark += 1;
    }
    let mut alloc_vectors = vec![0i32; BITALLOC_SIZE * nb_ebands];
    for i in 0..BITALLOC_SIZE {
        let mut current: i32 = 0;
        let mut eband = 0;
        for j in 0..nbark {
            let edge = e_bands[eband + 1] * res;
            let alloc = BAND_ALLOCATION[i * BARK_BANDS + j];
            let alloc = alloc * channels as i32 * mdct_size as i32;
            if edge < BARK_FREQ[j + 1] {
                let num = alloc * (edge - BARK_FREQ[j]);
                let den = BARK_FREQ[j + 1] - BARK_FREQ[j];
                let low = (num + den / 2) / den;
                alloc_vectors[i * nb_ebands + eband] = (current + low + 128) / 256;
                current = 0;
                eband += 1;
                current += alloc - low;
            } else {
                current += alloc;
            }
        }
        alloc_vectors[i * nb_ebands + eband] = (current + 128) / 256;
    }
    alloc_vectors
}

/// Computes the mode for one `Fs × frame_size × channels` combination
/// (ported from `celt_mode_create`, modes.c:257).
///
/// # Errors
/// Fails for unsupported frame sizes.
pub fn create(fs: i32, channels: usize, frame_size: i32) -> Result<Mode061, String> {
    if !(64..=1024).contains(&frame_size) || frame_size % 2 != 0 {
        return Err(format!("frame_size {frame_size} not in 64..1024 even"));
    }
    let res = (fs + frame_size) / (2 * frame_size);
    let (e_bands, nb_ebands) = compute_ebands(fs, frame_size);
    let (p_bands, pitch_end) = compute_pbands(&e_bands, res);
    let e_pred_coef = 0.8f32;

    let nb_short_mdcts = if frame_size > 640 && frame_size % 16 == 0 {
        8
    } else if frame_size > 384 && frame_size % 8 == 0 {
        4
    } else if frame_size > 384 && frame_size % 10 == 0 {
        5
    } else if frame_size > 256 && frame_size % 6 == 0 {
        3
    } else if frame_size > 256 && frame_size % 8 == 0 {
        4
    } else if frame_size > 64 && frame_size % 4 == 0 {
        2
    } else if frame_size > 128 && frame_size % 6 == 0 {
        3
    } else {
        1
    };

    let overlap = if nb_short_mdcts > 1 {
        ((frame_size / nb_short_mdcts) >> 2) << 2
    } else {
        (frame_size >> 3) << 2
    } as usize;

    let alloc_vectors =
        compute_allocation_table(&e_bands, nb_ebands, res, frame_size as usize, channels, fs);

    let overlap = overlap as i32;
    let mut window = vec![0f32; overlap as usize];
    for (i, w) in window.iter_mut().enumerate() {
        let a = (i as f32 + 0.5) / overlap as f32;
        *w = (0.5 * std::f32::consts::PI * (0.5 * std::f32::consts::PI * a).sin().powi(2)).sin();
    }

    Ok(Mode061 {
        fs,
        frame_size,
        overlap: overlap as usize,
        short_mdct_size: (frame_size / nb_short_mdcts) as usize,
        nb_short_mdcts: nb_short_mdcts as usize,
        mdct_size: frame_size as usize,
        nb_ebands,
        e_bands,
        nb_pbands: PBANDS,
        p_bands,
        pitch_end,
        e_pred_coef,
        alloc_vectors,
        window,
        res,
    })
}

/// The energy prediction means (quant_bands.c:47).
#[must_use]
pub fn e_means() -> &'static [f32; 24] {
    &E_MEANS
}

/// Computes the Laplace probability table for coarse energy (quant_bands.c:71).
/// Returns `prob[2*nbEBands]` for inter (first half) and `prob[2*nbEBands]` for intra (second half).
#[must_use]
pub fn compute_prob(nb_ebands: usize) -> Vec<i32> {
    let mut prob = vec![0i32; 2 * nb_ebands * 2];
    for i in 0..nb_ebands {
        let decay = 6000 - (i as i32) * 200;
        prob[2 * i] = decay;
        prob[2 * i + 1] = laplace_start_freq(decay);
        let decay_i = 9000 - (i as i32) * 240;
        prob[2 * nb_ebands + 2 * i] = decay_i;
        prob[2 * nb_ebands + 2 * i + 1] = laplace_start_freq(decay_i);
    }
    prob
}

/// `ec_laplace_get_start_freq` from laplace.c:40.
fn laplace_start_freq(decay: i32) -> i32 {
    let mut fs = (32768i64 * (16384 - decay) as i64 / (16384 + decay) as i64) as i32;
    fs -= fs & 1;
    fs
}

/// The flag table for `decode_flags` (celt.c:435).
/// Each entry: `{flag_bits, intra, pitch, short, fold}`.
const FLAGLIST: [(i32, bool, bool, bool, bool); 8] = [
    (0, false, false, false, true),  // FOLD
    (1, false, true, false, true),   // PITCH|FOLD
    (8, false, false, false, false), // NONE
    (9, false, false, true, true),   // SHORT|FOLD
    (10, false, true, false, false), // PITCH
    (11, true, false, false, false), // INTRA
    (6, true, false, false, true),   // INTRA|FOLD
    (7, true, false, true, true),    // INTRA|SHORT|FOLD
];

/// `decode_flags` from celt.c:469. Returns `(intra_ener, has_pitch, short_blocks, has_fold)`.
pub fn decode_flags(read_bits: &mut dyn FnMut(u32) -> u32) -> (bool, bool, bool, bool) {
    let mut flag_bits = read_bits(2) as i32;
    if flag_bits == 2 {
        flag_bits = (flag_bits << 2) | read_bits(2) as i32;
    } else if flag_bits == 3 {
        flag_bits = (flag_bits << 1) | read_bits(1) as i32;
    }
    for &(bits, intra, pitch, short, fold) in &FLAGLIST {
        if flag_bits == bits {
            return (intra, pitch, short, fold);
        }
    }
    // unreachable in valid streams; return safe defaults
    (false, false, false, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Allods FSB4 CELT banks use Fs=44100, frame_size=512, mono or stereo.
    #[test]
    fn mode_44100_512_has_expected_parameters() {
        let mode = create(44100, 1, 512).expect("mode");
        assert_eq!(mode.nb_short_mdcts, 4, "frame>384 && frame%8==0 -> 4");
        assert_eq!(mode.overlap, 128, "(512/4 >> 2) << 2 = 128");
        assert_eq!(mode.short_mdct_size, 128, "512/4 = 128");
        assert_eq!(mode.mdct_size, 512);
        assert_eq!(
            mode.nb_ebands, 24,
            "computed from bark bands at Fs=44100 (low=5, high=19)"
        );
        assert_eq!(mode.nb_pbands, 8);
        assert_eq!(mode.e_pred_coef, 0.8);
        // Band edges must be monotonically non-decreasing up to the last two entries
        for i in 1..mode.nb_ebands {
            assert!(
                mode.e_bands[i] >= mode.e_bands[i - 1],
                "eBands[{i}] = {} < eBands[{}] = {}",
                i,
                i - 1,
                mode.e_bands[i - 1]
            );
        }
        // Last entry is frame_size
        assert_eq!(*mode.e_bands.last().unwrap(), 512);
        assert!(*mode.p_bands.last().unwrap() <= 512);
    }

    /// The window is the sin(.5*pi*sin^2) form from modes.c:396.
    #[test]
    fn window_is_zero_at_edges_and_half_at_middle() {
        let mode = create(44100, 1, 512).expect("mode");
        assert!(
            mode.window[0].abs() < 0.01,
            "window[0] = {}",
            mode.window[0]
        );
        let mid = mode.overlap / 2;
        assert!(
            mode.window[mid] > 0.7 && mode.window[mid] < 1.0,
            "window[mid] = {}",
            mode.window[mid]
        );
    }

    /// decode_flags reads 2/4/3 bits and maps through the flaglist.
    #[test]
    fn decode_flags_matches_the_flag_table() {
        // flag_bits = 0 → FOLD only
        let mut bits = |_: u32| 0u32;
        let (intra, pitch, short, fold) = decode_flags(&mut bits);
        assert!(!intra && !pitch && !short && fold);

        // flag_bits = 8 (binary 1000) → NONE: read 2 bits (=10), then 2 bits (=00)
        let seq = [2u32, 0u32];
        let mut idx = 0;
        let mut bits = |_: u32| {
            let v = seq[idx];
            idx += 1;
            v
        };
        let (intra, pitch, short, fold) = decode_flags(&mut bits);
        assert!(!intra && !pitch && !short && !fold);
    }
}
