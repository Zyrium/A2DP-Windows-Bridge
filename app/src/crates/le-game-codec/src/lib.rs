//! The vendor game codec of LE Audio gaming dongles and headsets
//! (Codec ID FF 0A00 0200), joint stereo: "Game Mode (vendor codec,
//! experimental)" in BlueCaster. EXPERIMENTAL (BlueCaster's `le-game-codec`
//! feature, on by default): an encoder written from the frames a reference
//! gaming dongle sends (firmware updated 2026-12-07), not from a
//! specification; see LEGAL.md for how. Its analysis filters were measured
//! from the dongle's frames of known one-channel noise (the L and R
//! measurements agree to about -70 dB in bands 0-2); real headphones
//! (MR268, BNC500) play it.
//!
//! Frame (SDU): 5 ms at 48 kHz = 5 blocks of 41 bytes, 48 samples per
//! channel each, 328 kbit/s for both channels. Block: 16-bit sync EE 10;
//! 4-bit F (per subband M/S flags, MSB = subband 0: set -> A = M = (L+R)/2,
//! B = S = (L-R)/2; clear -> A = L, B = R); 8 scale factor nibbles A0..A3
//! B0..B3 (2^sf full scale, 0 = no bits); 12 steps of 23 bits, step s from
//! bit 52 + 23 s, fields A0..A3 B0..B3 with the widths of [`allocate`],
//! offset binary with a level at zero (value = (field - 2^(w-1) + 1) /
//! 2^(w-1) * 2^sf: measured against known noise, both forms), spare bits
//! 0101...; silence: a zero header and steps 011 x 7 + 01 (zero codes).
//!
//! [`tuning`]: developer A/B switches (the earlier quantiser and filters).
//!
//! [`decoder`]: the matching decoder, for tests and developer tools.
//! [`mono`]: the one-channel frames for earbuds of one channel each
//! (108 bytes per 6.25 ms), encoder and decoder.

#![forbid(unsafe_code)]

pub mod decoder;
pub mod mic;
pub mod mono;
pub mod tuning;

/// Bytes of a block
pub const BLOCK_BYTES: usize = 41;
/// Samples per channel of a block
pub const BLOCK_SAMPLES: usize = 48;
/// Blocks of the 5 ms frame the reference dongle sends (205 bytes)
pub const FRAME_BLOCKS: usize = 5;

/// Steps (subband samples) of a block
pub(crate) const STEPS: usize = 12;
const STEP_BITS: usize = 23;
/// Taps of the measured analysis filters
const TAPS: usize = 44;
/// Taps of the earlier fitted filters ([`tuning`])
const TAPS_FITTED: usize = 36;
const CAP: i32 = 13;
const OFF: [i32; 4] = [-1, 1, 1, 2];
/// Round-robin order of the bit fill: A0 B0 A1 B1 A2 B2 A3 B3
const ORDER: [usize; 8] = [0, 4, 1, 5, 2, 6, 3, 7];
const SILENCE_WIDTHS: [u8; 8] = [3, 3, 3, 3, 3, 3, 3, 2];

/// The analysis filters measured from the reference dongle (2026-12-07: 2 minutes of
/// white noise on one channel at a time, L and R fitted apart and averaged),
/// in the codec's subband units: band k's value n is sum over t of
/// ANALYSIS[k][t] * x[4n + 3 - t] (x: PCM, full scale 1.0). The dongle's
/// filters reach 2 samples ahead of its grid: here they start at t = 0, so
/// the input is taken 2 samples later than the dongle takes it.
#[allow(clippy::excessive_precision)]
#[rustfmt::skip]
const ANALYSIS: [[f32; TAPS]; 4] = [
    [1.973715370e+00, 4.591531920e+00, -3.317793654e+00, -3.641819453e-01, 1.536893939e+00, 1.579453214e+00, -1.436587900e+00, 9.975414421e+00, 6.513656676e+01, 1.707848097e+02, 2.759895967e+02, 2.778245425e+02, 1.350301094e+02, -5.522512223e+00, 1.752023797e+02, 9.588141729e+02, 2.296847522e+03, 3.687135263e+03, 4.395090866e+03, 3.930966081e+03, 2.413953269e+03, 5.324184738e+02, -8.847618136e+02, -1.372686271e+03, -1.046302616e+03, -3.972982535e+02, 9.998061321e+01, 2.564720004e+02, 1.671556444e+02, 3.027622682e+01, -3.597004064e+01, -2.941848575e+01, -5.028467608e+00, 6.651849845e+00, 8.804406330e+00, 6.077992505e-01, -5.359084493e-01, -9.415032694e-01, -1.152055727e+00, 2.521337985e-01, 2.579204478e-02, -1.518257691e-01, -3.140906562e-02, 3.996486806e-02],
    [-1.580204426e+00, -4.356879759e+00, 2.638408698e+00, -6.972036101e-01, 2.691536145e+00, 4.892045399e+00, -3.506849278e+00, 1.372558293e+01, -5.500735881e-01, -1.576710360e+02, -1.974799872e+02, 1.363882930e+02, 2.702585648e+02, -1.275035028e+01, 4.736813066e+02, 1.415820177e+03, -5.242920783e+01, -3.428669553e+03, -3.130999850e+03, 1.976525689e+03, 4.837713347e+03, 1.550698701e+03, -2.381822873e+03, -2.030009187e+03, 2.048236088e+01, 3.665392130e+02, -6.886020692e+01, 1.318948453e+02, 3.345560538e+02, 8.622556319e+01, -9.417760687e+01, -4.416014943e+01, 9.489063473e-01, -7.042046762e+00, -6.177130521e+00, 8.537705452e-01, -8.173235240e-01, -2.561287661e+00, -2.937319951e+00, 4.208360798e-01, -1.000078637e-02, -2.941818981e-01, -1.129351631e-01, 2.223041945e-01],
    [-9.886139188e-01, -2.975173037e+00, 8.698773006e-01, 1.588452725e-01, -4.012270051e+00, -3.846069072e+00, 7.545502707e-01, 2.588483857e+00, 7.050313132e+01, -1.569247308e+02, -3.291025224e+01, 3.085665130e+02, -1.342734372e+02, 6.763681069e+01, -7.150933245e+02, 3.281531915e+02, 2.179309594e+03, -3.004009412e+03, -9.459468604e+02, 4.749113043e+03, -2.464349606e+03, -2.491933392e+03, 3.170632793e+03, -2.796094636e+02, -1.092392742e+03, 3.692685044e+02, -1.824898072e+01, 2.772226375e+02, -1.363602053e+02, -1.643408283e+02, 1.350960113e+02, -6.794252388e+00, -7.495013727e+00, -4.601341680e-01, -6.793748024e+00, 3.138078523e+00, -1.410018168e-02, 3.350252888e+00, 4.320876797e+00, -3.802064632e-01, 1.767032636e-01, 7.822289402e-02, -4.060434842e-01, 8.758392404e-01],
    [-4.314080847e+01, 4.722510364e+01, -5.203469308e+01, 5.474794663e+01, -5.602972030e+01, 4.974904438e+01, -5.622050338e+01, 7.394776167e+01, -1.173869818e+02, 1.479982962e+02, -9.418198027e+01, -7.805528966e+01, 2.682116964e+02, -2.398259614e+02, -2.077806534e+02, 1.008216043e+03, -1.754815984e+03, 1.888450595e+03, -1.097538836e+03, -3.975493561e+02, 1.912779583e+03, -2.730122459e+03, 2.551264324e+03, -1.657065941e+03, 6.428421485e+02, 2.083278800e+00, -1.521210833e+02, -1.925596191e-01, 1.770353128e+02, -2.286073799e+02, 1.711794019e+02, -9.326659567e+01, 4.874053400e+01, -3.977949866e+01, 4.371207302e+01, -4.411529771e+01, 4.216408192e+01, -3.854987074e+01, 4.618279236e+01, -4.064506729e+01, 3.896682544e+01, -3.854370348e+01, 3.586970583e+01, -3.578984810e+01],
];

/// The earlier least-squares fit (about -42 dB stopband), for A/B tests
/// ([`tuning`]): band k's value n is sum over t of ANALYSIS_FITTED[k][t] *
/// x[4n + 3 - t]
#[allow(clippy::excessive_precision)]
#[rustfmt::skip]
const ANALYSIS_FITTED: [[f32; TAPS_FITTED]; 4] = [
    [0.000000000e+00, -5.674457312e-01, 2.384978507e-01, 4.221474490e+00, -2.603671887e+00, -1.464792972e+00, 6.100373061e+01, 1.688668291e+02, 2.502529732e+02, 2.360210951e+02, 7.367948054e+01, -2.137669569e+01, 2.071369956e+02, 9.559856166e+02, 2.222681040e+03, 3.478469877e+03, 4.105508526e+03, 3.659660916e+03, 2.251182604e+03, 5.226511986e+02, -7.722798314e+02, -1.241954847e+03, -9.448803757e+02, -3.711135347e+02, 7.122355003e+01, 2.361857212e+02, 1.225115348e+02, -2.203952129e+01, -9.940599591e+01, -8.517421507e+01, -2.808910345e+01, -9.039904737e-01, -1.056909180e+00, 8.358764787e-02, 4.482280077e-01, 0.000000000e+00],
    [0.000000000e+00, 5.674457312e-01, -2.384978507e-01, -5.257553623e+00, 3.039136694e+00, 1.011850441e+01, -6.615523312e+01, -1.863811566e+02, -1.312487390e+02, 1.462580297e+02, 2.401014955e+02, 2.966722416e+01, 4.196630667e+02, 1.193284908e+03, -9.798361357e+01, -3.043858029e+03, -2.742790201e+03, 1.771821731e+03, 4.304595728e+03, 1.425101829e+03, -2.078708888e+03, -1.844286683e+03, -7.626554914e+01, 3.076359675e+02, 2.651798310e+01, 1.488643397e+02, 2.823571115e+02, 1.308207853e+02, -5.604453158e+01, -8.338431928e+01, -2.541218307e+01, -1.056610210e+00, -1.875312879e+00, 8.358764787e-02, 4.482280077e-01, 0.000000000e+00],
    [0.000000000e+00, -5.674457312e-01, 1.449310416e-01, 5.289165649e+00, -1.968906935e+01, -6.073304640e+00, 9.775632775e+01, -1.070843171e+02, -5.912199472e+01, 1.788872606e+02, -2.307914290e+01, 4.897805722e+01, -7.038474222e+02, 4.858069030e+02, 1.726155007e+03, -2.635227422e+03, -6.363578906e+02, 3.908443880e+03, -2.032459177e+03, -2.121045392e+03, 2.616650851e+03, -1.120537556e+02, -9.904324911e+02, 3.257026069e+02, 1.009752848e+01, 1.490397578e+02, -1.011120456e+02, -9.053469575e+01, 1.374509766e+02, -4.219330639e+01, -2.074918080e+01, 1.247451098e+01, -1.855436551e+00, 1.574965032e-01, 4.482280077e-01, 0.000000000e+00],
    [0.000000000e+00, 5.674457312e-01, -1.449310416e-01, -4.253086516e+00, 1.942444488e+01, -2.638126075e+00, -6.204833520e+01, 1.171599633e+02, -8.854128198e+01, -3.251574612e+01, 2.353901008e+02, -2.181412113e+02, -3.807318984e+01, 6.177452223e+02, -1.200763831e+03, 1.340326047e+03, -8.199822660e+02, -2.500802973e+02, 1.339425644e+03, -1.904830878e+03, 1.717008038e+03, -1.035966480e+03, 2.439029244e+02, 1.683866048e+02, -2.582303401e+02, 8.867946591e+01, 1.003850369e+02, -1.446145446e+02, 1.026366553e+02, -1.915400759e+01, -2.338980969e+01, 1.276207828e+01, -1.037032852e+00, 1.574965032e-01, 4.482280077e-01, 0.000000000e+00],
];

/// The slice level of the allocation: bands whose need is at
/// least two above it get need - level bits to start with
fn slice_level(pool: i32, need: &[i32; 8], maxb: &[i32; 8], top: i32) -> i32 {
    let mut level = top + 1;
    let mut acc = 0;
    let mut prev = 0;
    let mut cnt;
    loop {
        cnt = need
            .iter()
            .zip(maxb)
            .map(|(&n, &mb)| if n == level { 2 } else { i32::from(n > level && mb + level - 1 > n) })
            .sum::<i32>();
        acc += prev;
        if cnt + acc >= pool || level <= -30 {
            break;
        }
        prev = cnt;
        level -= 1;
    }
    acc += cnt;
    if acc == pool { level - 2 } else { level - 1 }
}

/// Bits per band from the slice level, then round-robin (interleaved order)
/// up to the pool, then trimmed from the end of the order if over it
fn distribute(pool: i32, need: &[i32; 8], maxb: &[i32; 8], sl: i32) -> [i32; 8] {
    let mut out = [0i32; 8];
    for i in 0..8 {
        if maxb[i] > 0 && need[i] >= sl + 2 {
            out[i] = (need[i] - sl).min(maxb[i]);
        }
    }
    let mut tot: i32 = out.iter().sum();
    for _ in 0..200 {
        if tot >= pool {
            break;
        }
        let mut moved = false;
        for &i in &ORDER {
            if out[i] > 1 && maxb[i] > out[i] {
                out[i] += 1;
                tot += 1;
                moved = true;
            } else if out[i] == 0 && maxb[i] > 0 && need[i] >= sl && pool - tot >= 2 {
                out[i] = 2;
                tot += 2;
                moved = true;
            }
            if tot >= pool {
                break;
            }
        }
        if !moved {
            break;
        }
    }
    while tot > pool {
        let mut moved = false;
        for &i in ORDER.iter().rev() {
            if out[i] > 2 {
                out[i] -= 1;
                tot -= 1;
                moved = true;
            }
            if tot <= pool {
                break;
            }
        }
        if !moved {
            break;
        }
    }
    out
}

/// Field widths (bits) of a step for the 8 scale factors (A0..A3 B0..B3)
pub fn allocate(sf: &[u8; 8]) -> [u8; 8] {
    if sf.iter().all(|&s| s == 0) {
        return SILENCE_WIDTHS;
    }
    let need: [i32; 8] =
        std::array::from_fn(|i| if sf[i] > 0 { (i32::from(sf[i]) - OFF[i % 4] + 1) >> 1 } else { -99 });
    let maxb: [i32; 8] = std::array::from_fn(|i| if sf[i] > 0 { CAP } else { 0 });
    let top = need.iter().copied().max().unwrap_or(-99);
    let sl = slice_level(STEP_BITS as i32, &need, &maxb, top);
    let mut out = distribute(STEP_BITS as i32, &need, &maxb, sl);
    // A band one bit above the slice takes 1 bit from the band before it
    for i in 1..8 {
        if out[i] == 0 && maxb[i] > 0 && need[i] >= sl && out[i - 1] > 1 {
            out[i - 1] -= 1;
            out[i] = 1;
        }
    }
    out.map(|w| w as u8)
}

/// Scale factor of a subband's 12 values: the smallest sf with peak below
/// 2^sf (0 when the peak is under 1: no bits)
fn scale_factor(v: impl Iterator<Item = f32>) -> u8 {
    let peak = v.fold(0f32, |m, x| m.max(x.abs()));
    if peak < 1.0 { 0 } else { peak.log2().ceil().min(15.0) as u8 }
}

/// The field of value `v` (scale factor `sf` > 0, `w` bits): levels at
/// (m / 2^(w-1)) * 2^sf for m = -2^(w-1) + 1 ..= 2^(w-1), field = m +
/// 2^(w-1) - 1, the nearest level. The earlier floor quantiser ([`tuning`])
/// took the level below and was half a step low on average.
pub(crate) fn quantise(v: f32, sf: u8, w: u8) -> u32 {
    let half = 1i32 << (w - 1);
    let x = v / (1u32 << sf) as f32 * half as f32;
    if tuning::floor_quantiser() {
        return (x.floor() as i32).clamp(-half, half - 1).wrapping_add(half) as u32;
    }
    ((x.round() as i32).clamp(-half + 1, half) + half - 1) as u32
}

/// MSB-first bit writer over a block
pub(crate) struct Bits<'a> {
    pub(crate) out: &'a mut [u8],
    pub(crate) pos: usize,
}

impl Bits<'_> {
    pub(crate) fn put(&mut self, value: u32, width: usize) {
        for b in (0..width).rev() {
            if value >> b & 1 != 0 {
                self.out[self.pos >> 3] |= 0x80 >> (self.pos & 7);
            }
            self.pos += 1;
        }
    }
}

/// Streaming joint-stereo encoder: 48 samples per channel make a
/// 41-byte block
#[derive(Clone)]
pub struct Encoder {
    /// Per channel: the last TAPS - 1 input samples, oldest first
    hist: [[f32; TAPS - 1]; 2],
}

impl Default for Encoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Encoder {
    pub fn new() -> Encoder {
        Encoder { hist: [[0.0; TAPS - 1]; 2] }
    }

    /// The 4 subbands of one channel's 48 new samples: [step][band]
    fn analysis(&mut self, ch: usize, x: &[f32]) -> [[f32; 4]; STEPS] {
        let mut buf = [0f32; TAPS - 1 + BLOCK_SAMPLES];
        buf[..TAPS - 1].copy_from_slice(&self.hist[ch]);
        buf[TAPS - 1..].copy_from_slice(&x[..BLOCK_SAMPLES]);
        let fitted = tuning::fitted_filters();
        let mut out = [[0f32; 4]; STEPS];
        for (n, row) in out.iter_mut().enumerate() {
            // the newest sample of value n: x[4n + 3]
            let newest = TAPS - 1 + 4 * n + 3;
            for (k, v) in row.iter_mut().enumerate() {
                let h: &[f32] = if fitted { &ANALYSIS_FITTED[k] } else { &ANALYSIS[k] };
                *v = h.iter().enumerate().map(|(t, &h)| h * buf[newest - t]).sum();
            }
        }
        self.hist[ch].copy_from_slice(&buf[BLOCK_SAMPLES..]);
        out
    }

    /// One block from 48 samples per channel (full scale 1.0)
    pub fn encode_block(&mut self, left: &[f32], right: &[f32], out: &mut [u8]) {
        let l = self.analysis(0, left);
        let r = self.analysis(1, right);
        let sf_of = |v: &[[f32; 4]; STEPS], k: usize| scale_factor(v.iter().map(|s| s[k]));
        // A and B per step: A0..A3 B0..B3
        let mut v = [[0f32; 8]; STEPS];
        let mut flags = 0u32;
        for k in 0..4 {
            let mid: [f32; STEPS] = std::array::from_fn(|n| (l[n][k] + r[n][k]) / 2.0);
            let side: [f32; STEPS] = std::array::from_fn(|n| (l[n][k] - r[n][k]) / 2.0);
            let ms = scale_factor(mid.iter().copied()) + scale_factor(side.iter().copied());
            let joint = ms < sf_of(&l, k) + sf_of(&r, k);
            if joint {
                flags |= 1 << (3 - k);
            }
            for n in 0..STEPS {
                (v[n][k], v[n][4 + k]) = if joint { (mid[n], side[n]) } else { (l[n][k], r[n][k]) };
            }
        }
        let sf: [u8; 8] = std::array::from_fn(|i| scale_factor(v.iter().map(|s| s[i])));
        let silent = sf.iter().all(|&s| s == 0);
        let out = &mut out[..BLOCK_BYTES];
        out.fill(0);
        let mut bits = Bits { out, pos: 0 };
        bits.put(0xEE10, 16);
        bits.put(if silent { 0 } else { flags }, 4);
        for &s in &sf {
            bits.put(u32::from(s), 4);
        }
        let widths = allocate(&sf);
        for step in v.iter() {
            let start = bits.pos;
            if silent {
                for _ in 0..7 {
                    bits.put(0b011, 3);
                }
                bits.put(0b01, 2);
                continue;
            }
            for (i, &w) in widths.iter().enumerate() {
                if w == 0 || sf[i] == 0 {
                    continue;
                }
                bits.put(quantise(step[i], sf[i], w), usize::from(w));
            }
            // spare bits: 0101...
            let mut b = 0;
            while bits.pos < start + STEP_BITS {
                bits.put(b, 1);
                b ^= 1;
            }
        }
    }

    /// A frame of `left.len() / 48` blocks (240 samples: the 205-byte SDU)
    pub fn encode(&mut self, left: &[f32], right: &[f32], out: &mut [u8]) {
        let blocks = (left.len().min(right.len()) / BLOCK_SAMPLES).min(out.len() / BLOCK_BYTES);
        for b in 0..blocks {
            let s = b * BLOCK_SAMPLES..(b + 1) * BLOCK_SAMPLES;
            self.encode_block(&left[s.clone()], &right[s], &mut out[b * BLOCK_BYTES..(b + 1) * BLOCK_BYTES]);
        }
    }
}

/// A frame of digital silence (`blocks` blocks)
pub fn silence_frame(blocks: usize) -> Vec<u8> {
    let mut out = vec![0u8; blocks * BLOCK_BYTES];
    let zeros = [0f32; BLOCK_SAMPLES];
    let mut enc = Encoder::new();
    for b in out.chunks_mut(BLOCK_BYTES) {
        enc.encode_block(&zeros, &zeros, b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (scale factors, widths) from the Python reference (alloc6)
    #[rustfmt::skip]
    const ALLOC_CASES: [([u8; 8], [u8; 8]); 121] = [
        ([15, 11, 13, 11, 0, 0, 11, 13], [6, 3, 4, 3, 0, 0, 3, 4]),
        ([15, 0, 7, 2, 1, 1, 13, 15], [8, 0, 2, 0, 2, 0, 5, 6]),
        ([15, 0, 0, 13, 15, 5, 9, 2], [8, 0, 0, 5, 6, 1, 3, 0]),
        ([2, 3, 5, 3, 0, 7, 5, 9], [4, 2, 3, 2, 0, 4, 3, 5]),
        ([2, 13, 5, 5, 13, 0, 3, 15], [2, 6, 1, 1, 7, 0, 0, 6]),
        ([3, 15, 3, 15, 9, 13, 0, 3], [2, 5, 1, 6, 4, 5, 0, 0]),
        ([7, 15, 9, 3, 13, 8, 5, 7], [3, 6, 2, 1, 6, 2, 1, 2]),
        ([1, 15, 9, 1, 0, 11, 13, 1], [0, 8, 3, 1, 0, 5, 5, 1]),
        ([13, 0, 15, 7, 7, 15, 2, 2], [6, 0, 6, 2, 3, 5, 1, 0]),
        ([13, 0, 11, 5, 0, 12, 3, 11], [7, 0, 4, 1, 0, 5, 1, 5]),
        ([9, 14, 3, 0, 3, 1, 2, 11], [6, 7, 1, 0, 2, 1, 0, 6]),
        ([0, 3, 2, 3, 1, 2, 11, 2], [0, 3, 3, 3, 4, 3, 6, 1]),
        ([2, 7, 2, 9, 0, 8, 2, 5], [3, 4, 2, 5, 0, 5, 2, 2]),
        ([11, 11, 0, 2, 9, 13, 9, 11], [5, 4, 0, 0, 4, 5, 2, 3]),
        ([15, 7, 2, 1, 15, 7, 0, 1], [9, 2, 1, 0, 8, 3, 0, 0]),
        ([13, 4, 13, 11, 11, 0, 15, 1], [5, 1, 4, 3, 5, 0, 5, 0]),
        ([6, 2, 2, 5, 7, 0, 11, 13], [4, 1, 0, 2, 5, 0, 5, 6]),
        ([4, 11, 9, 13, 1, 9, 0, 5], [3, 5, 4, 5, 2, 4, 0, 0]),
        ([9, 0, 1, 3, 0, 11, 0, 13], [7, 0, 0, 2, 0, 7, 0, 7]),
        ([2, 9, 9, 2, 3, 6, 1, 7], [3, 5, 4, 1, 3, 3, 1, 3]),
        ([2, 2, 0, 4, 11, 1, 7, 0], [4, 3, 0, 2, 8, 2, 4, 0]),
        ([15, 1, 11, 7, 5, 5, 11, 0], [8, 0, 4, 2, 3, 2, 4, 0]),
        ([3, 0, 2, 3, 3, 1, 1, 15], [4, 0, 3, 2, 4, 1, 1, 8]),
        ([1, 11, 5, 0, 1, 0, 0, 3], [4, 8, 4, 0, 4, 0, 0, 3]),
        ([2, 0, 5, 13, 8, 0, 2, 5], [3, 0, 3, 7, 6, 0, 2, 2]),
        ([3, 11, 3, 15, 5, 3, 0, 11], [3, 4, 1, 7, 2, 1, 0, 5]),
        ([2, 3, 15, 9, 7, 9, 2, 15], [1, 1, 6, 3, 3, 2, 1, 6]),
        ([1, 0, 3, 0, 7, 9, 3, 1], [3, 0, 3, 0, 6, 6, 3, 2]),
        ([3, 5, 10, 3, 1, 7, 3, 2], [4, 3, 6, 2, 2, 4, 1, 1]),
        ([0, 0, 13, 0, 15, 13, 4, 13], [0, 0, 5, 0, 8, 4, 1, 5]),
        ([9, 13, 0, 11, 11, 11, 13, 0], [4, 4, 0, 3, 5, 3, 4, 0]),
        ([15, 7, 0, 5, 12, 11, 0, 15], [7, 2, 0, 0, 6, 3, 0, 5]),
        ([9, 11, 2, 0, 9, 0, 2, 2], [7, 6, 2, 0, 6, 0, 1, 1]),
        ([9, 7, 15, 0, 15, 13, 3, 3], [4, 2, 5, 0, 7, 5, 0, 0]),
        ([9, 3, 3, 15, 11, 9, 0, 6], [5, 1, 1, 6, 6, 4, 0, 0]),
        ([9, 9, 11, 14, 12, 2, 0, 11], [4, 3, 3, 4, 6, 0, 0, 3]),
        ([13, 11, 0, 2, 9, 1, 9, 7], [7, 5, 0, 0, 5, 0, 4, 2]),
        ([5, 0, 0, 5, 0, 6, 3, 0], [7, 0, 0, 5, 0, 7, 4, 0]),
        ([2, 7, 0, 0, 3, 1, 3, 5], [5, 5, 0, 0, 4, 2, 3, 4]),
        ([7, 12, 6, 0, 13, 1, 3, 11], [4, 6, 2, 0, 7, 0, 0, 4]),
        ([5, 3, 15, 15, 9, 7, 15, 2], [2, 0, 5, 5, 4, 2, 5, 0]),
        ([11, 5, 14, 11, 0, 11, 2, 13], [5, 2, 5, 3, 0, 4, 0, 4]),
        ([7, 11, 3, 0, 13, 4, 11, 2], [4, 4, 1, 0, 7, 2, 4, 1]),
        ([12, 9, 3, 0, 7, 9, 15, 7], [6, 2, 1, 0, 3, 3, 6, 2]),
        ([14, 7, 2, 11, 3, 14, 0, 1], [8, 2, 1, 4, 2, 6, 0, 0]),
        ([9, 8, 7, 0, 3, 13, 3, 13], [5, 4, 2, 0, 2, 4, 1, 5]),
        ([9, 5, 2, 2, 0, 9, 2, 15], [6, 3, 1, 1, 0, 4, 1, 7]),
        ([2, 5, 0, 7, 7, 3, 11, 9], [3, 3, 0, 3, 4, 1, 5, 4]),
        ([2, 2, 3, 13, 1, 15, 15, 13], [0, 0, 0, 4, 1, 7, 6, 5]),
        ([2, 13, 0, 1, 5, 0, 10, 15], [2, 6, 0, 0, 3, 0, 5, 7]),
        ([0, 7, 5, 0, 3, 7, 3, 2], [0, 5, 4, 0, 4, 5, 3, 2]),
        ([3, 7, 9, 11, 6, 9, 7, 15], [0, 2, 3, 4, 3, 3, 2, 6]),
        ([0, 0, 0, 10, 5, 1, 5, 9], [0, 0, 0, 6, 5, 2, 4, 6]),
        ([15, 2, 2, 9, 12, 7, 1, 5], [8, 1, 1, 3, 7, 3, 0, 0]),
        ([9, 1, 5, 14, 13, 2, 1, 0], [5, 1, 3, 6, 7, 1, 0, 0]),
        ([11, 7, 2, 0, 7, 9, 1, 13], [6, 2, 1, 0, 4, 3, 1, 6]),
        ([11, 15, 3, 13, 3, 2, 1, 1], [7, 6, 1, 6, 2, 1, 0, 0]),
        ([6, 7, 2, 2, 0, 0, 9, 7], [6, 5, 2, 1, 0, 0, 5, 4]),
        ([1, 7, 2, 13, 0, 1, 3, 15], [2, 4, 2, 6, 0, 1, 1, 7]),
        ([13, 5, 5, 0, 3, 15, 0, 7], [7, 2, 2, 0, 2, 7, 0, 3]),
        ([3, 0, 11, 7, 7, 1, 0, 7], [4, 0, 6, 4, 4, 1, 0, 4]),
        ([3, 7, 9, 5, 0, 11, 7, 2], [3, 4, 5, 2, 0, 6, 2, 1]),
        ([1, 0, 5, 1, 0, 15, 7, 13], [2, 0, 2, 1, 0, 8, 4, 6]),
        ([1, 3, 1, 3, 2, 0, 15, 13], [2, 2, 1, 1, 3, 0, 8, 6]),
        ([13, 1, 2, 13, 9, 2, 11, 5], [7, 0, 0, 5, 5, 2, 3, 1]),
        ([2, 11, 15, 5, 13, 15, 15, 13], [0, 3, 4, 0, 5, 4, 4, 3]),
        ([5, 9, 0, 9, 9, 9, 9, 0], [3, 4, 0, 3, 5, 4, 4, 0]),
        ([0, 11, 0, 1, 5, 11, 11, 4], [0, 6, 0, 0, 5, 6, 5, 1]),
        ([13, 0, 9, 1, 2, 5, 3, 13], [8, 0, 3, 1, 3, 1, 1, 6]),
        ([1, 9, 3, 2, 0, 7, 3, 7], [3, 6, 2, 1, 0, 5, 2, 4]),
        ([0, 0, 5, 14, 13, 0, 11, 7], [0, 0, 2, 6, 7, 0, 5, 3]),
        ([7, 4, 0, 1, 0, 11, 15, 10], [5, 2, 0, 0, 0, 5, 7, 4]),
        ([2, 13, 7, 0, 2, 0, 0, 3], [4, 8, 5, 0, 4, 0, 0, 2]),
        ([2, 3, 2, 9, 0, 7, 9, 15], [3, 1, 1, 4, 0, 3, 4, 7]),
        ([3, 3, 1, 11, 14, 11, 2, 0], [2, 1, 0, 5, 9, 5, 1, 0]),
        ([7, 1, 0, 11, 2, 2, 15, 15], [4, 0, 0, 4, 1, 1, 7, 6]),
        ([11, 3, 9, 0, 7, 9, 15, 2], [5, 1, 3, 0, 4, 4, 6, 0]),
        ([15, 5, 8, 3, 15, 11, 9, 2], [7, 2, 2, 0, 7, 3, 2, 0]),
        ([1, 2, 2, 10, 7, 2, 15, 15], [0, 0, 0, 4, 4, 1, 7, 7]),
        ([0, 13, 7, 3, 7, 0, 1, 0], [0, 8, 5, 2, 6, 0, 2, 0]),
        ([1, 1, 0, 15, 0, 0, 11, 11], [2, 1, 0, 8, 0, 0, 6, 6]),
        ([7, 2, 0, 15, 15, 9, 0, 15], [3, 0, 0, 5, 7, 3, 0, 5]),
        ([7, 5, 3, 5, 15, 0, 0, 0], [6, 3, 2, 3, 9, 0, 0, 0]),
        ([11, 0, 3, 0, 3, 0, 9, 1], [8, 0, 3, 0, 4, 0, 6, 2]),
        ([11, 1, 2, 7, 0, 2, 11, 15], [6, 1, 0, 3, 0, 0, 6, 7]),
        ([7, 2, 15, 2, 7, 5, 15, 9], [3, 1, 6, 0, 3, 1, 6, 3]),
        ([13, 5, 11, 9, 5, 9, 3, 1], [7, 2, 4, 3, 3, 3, 1, 0]),
        ([2, 3, 13, 1, 10, 5, 5, 8], [2, 1, 5, 1, 7, 2, 2, 3]),
        ([0, 15, 7, 1, 3, 2, 0, 7], [0, 9, 3, 1, 4, 2, 0, 4]),
        ([7, 11, 9, 1, 7, 2, 13, 13], [3, 4, 3, 0, 2, 1, 5, 5]),
        ([2, 15, 7, 15, 7, 15, 7, 7], [2, 5, 1, 6, 3, 5, 1, 0]),
        ([3, 9, 13, 5, 10, 7, 0, 11], [2, 4, 4, 1, 6, 2, 0, 4]),
        ([2, 0, 9, 9, 15, 5, 7, 9], [2, 0, 3, 3, 8, 2, 2, 3]),
        ([7, 0, 13, 0, 7, 0, 7, 15], [4, 0, 6, 0, 4, 0, 3, 6]),
        ([2, 7, 7, 12, 1, 0, 15, 15], [2, 3, 2, 3, 1, 0, 6, 6]),
        ([1, 15, 7, 3, 15, 9, 2, 7], [2, 6, 1, 1, 8, 2, 1, 2]),
        ([5, 3, 15, 9, 13, 15, 4, 12], [2, 0, 5, 2, 6, 4, 1, 3]),
        ([5, 1, 5, 0, 2, 9, 0, 2], [5, 2, 4, 0, 4, 6, 0, 2]),
        ([1, 7, 1, 13, 2, 11, 3, 2], [2, 4, 2, 6, 3, 5, 1, 0]),
        ([9, 0, 3, 1, 11, 9, 15, 1], [6, 0, 0, 0, 6, 4, 6, 1]),
        ([0, 5, 13, 3, 5, 15, 15, 15], [0, 2, 4, 0, 2, 5, 5, 5]),
        ([15, 5, 0, 9, 1, 7, 5, 15], [8, 2, 0, 3, 2, 1, 1, 6]),
        ([11, 2, 5, 11, 3, 9, 11, 11], [5, 1, 0, 4, 2, 3, 4, 4]),
        ([0, 5, 1, 15, 0, 11, 1, 0], [0, 4, 2, 8, 0, 7, 2, 0]),
        ([9, 15, 11, 12, 15, 13, 2, 15], [3, 4, 2, 2, 5, 3, 0, 4]),
        ([1, 1, 13, 15, 1, 11, 3, 0], [1, 1, 6, 7, 2, 5, 1, 0]),
        ([15, 0, 11, 0, 7, 7, 0, 13], [8, 0, 4, 0, 4, 2, 0, 5]),
        ([4, 7, 0, 2, 0, 0, 0, 2], [8, 7, 0, 4, 0, 0, 0, 4]),
        ([9, 13, 1, 11, 1, 0, 11, 9], [5, 5, 0, 4, 2, 0, 4, 3]),
        ([1, 0, 15, 13, 3, 13, 9, 5], [2, 0, 6, 5, 2, 5, 2, 1]),
        ([9, 1, 0, 15, 7, 9, 10, 0], [5, 0, 0, 6, 4, 4, 4, 0]),
        ([13, 13, 0, 13, 13, 2, 15, 2], [5, 4, 0, 4, 5, 0, 5, 0]),
        ([0, 3, 13, 1, 1, 13, 11, 9], [0, 0, 5, 1, 2, 6, 5, 4]),
        ([11, 7, 2, 0, 9, 3, 0, 9], [7, 3, 1, 0, 6, 2, 0, 4]),
        ([5, 2, 11, 10, 13, 2, 1, 3], [4, 2, 5, 4, 7, 1, 0, 0]),
        ([7, 1, 9, 0, 9, 1, 0, 11], [5, 1, 5, 0, 5, 1, 0, 6]),
        ([2, 15, 2, 3, 9, 13, 8, 5], [2, 6, 1, 0, 5, 6, 2, 1]),
        ([0, 0, 9, 0, 12, 2, 13, 0], [0, 0, 5, 0, 9, 2, 7, 0]),
        ([7, 1, 2, 7, 3, 1, 0, 0], [7, 2, 3, 5, 4, 2, 0, 0]),
        ([15, 9, 1, 0, 9, 9, 0, 5], [8, 3, 1, 0, 5, 4, 0, 2]),
        ([0, 0, 0, 0, 0, 0, 0, 0], [3, 3, 3, 3, 3, 3, 3, 2]),
    ];

    #[test]
    fn allocation_matches_the_reference() {
        for (sf, widths) in ALLOC_CASES {
            assert_eq!(allocate(&sf), widths, "sf {sf:?}");
        }
    }

    /// SNR (dB) of `got` against `want` delayed by the codec, best lag
    fn snr(want: &[f32], got: &[f32]) -> f64 {
        (0..200)
            .map(|lag| {
                let n = got.len() - lag;
                let skip = 2000;
                let (mut s, mut e) = (0f64, 0f64);
                for i in skip..n.min(want.len()) {
                    let w = f64::from(want[i]);
                    s += w * w;
                    e += (w - f64::from(got[i + lag])).powi(2);
                }
                10.0 * (s / e).log10()
            })
            .fold(f64::MIN, f64::max)
    }

    fn sine(hz: f32, amp: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| amp * (2.0 * std::f32::consts::PI * hz * i as f32 / 48000.0).sin()).collect()
    }

    fn encode_all(l: &[f32], r: &[f32]) -> Vec<u8> {
        let mut enc = Encoder::new();
        let frames = l.len() / (FRAME_BLOCKS * BLOCK_SAMPLES);
        let mut out = vec![0u8; frames * FRAME_BLOCKS * BLOCK_BYTES];
        let n = FRAME_BLOCKS * BLOCK_SAMPLES;
        for f in 0..frames {
            let o = f * FRAME_BLOCKS * BLOCK_BYTES;
            enc.encode(&l[f * n..(f + 1) * n], &r[f * n..(f + 1) * n], &mut out[o..o + FRAME_BLOCKS * BLOCK_BYTES]);
        }
        out
    }

    #[test]
    fn tones_come_back_through_the_decoder() {
        let n = 48000;
        // away from the band edges (6, 12, 18 kHz), where the fitted
        // filters alias most (a 5.5 kHz tone: 19 dB)
        for hz in [440.0, 1000.0, 3000.0, 9000.0, 14000.0] {
            let l = sine(hz, 0.5, n);
            let r = sine(hz * 1.1, 0.25, n);
            let (mut dl, mut dr) = (Vec::new(), Vec::new());
            assert_eq!(decoder::Decoder::new().decode(&encode_all(&l, &r), &mut dl, &mut dr), 0);
            let (sl, sr) = (snr(&l, &dl), snr(&r, &dr));
            assert!(sl > 20.0 && sr > 20.0, "{hz} Hz: {sl:.1} / {sr:.1} dB");
        }
    }

    #[test]
    fn mid_side_for_a_centred_signal() {
        let x = sine(1000.0, 0.5, 2400);
        let frames = encode_all(&x, &x);
        // band 0 joint: F's MSB set, side scale factor (B0) zero
        let b = &frames[4 * BLOCK_BYTES..];
        assert_eq!(b[2] >> 4 & 8, 8);
        assert_eq!(b[4] & 0x0F, 0, "B0 = side");
    }

    #[test]
    fn silence_is_the_dongles_silent_block() {
        let f = silence_frame(FRAME_BLOCKS);
        assert_eq!(f.len(), 205);
        // sync, F and the scale factors zero (bits 16-51)
        assert_eq!(&f[..6], &[0xEE, 0x10, 0, 0, 0, 0]);
        assert_eq!(f[6] >> 4, 0);
        // step 0 from bit 52: 011 011 011 011 011 011 011 01
        let b = &f[..BLOCK_BYTES];
        let take =
            |pos: usize, w: usize| (pos..pos + w).fold(0u32, |v, p| v << 1 | u32::from(b[p >> 3] >> (7 - (p & 7)) & 1));
        assert_eq!(take(52, 23), u32::from_str_radix("01101101101101101101101", 2).unwrap());
        assert_eq!(take(52 + 23 * 11, 23), u32::from_str_radix("01101101101101101101101", 2).unwrap());
    }
}
