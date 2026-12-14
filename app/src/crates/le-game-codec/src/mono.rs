//! The one-channel game codec frames for earbuds that take one channel per
//! ASE (true wireless, e.g. Creative's Aurvana Ace 3): what the reference dongle
//! streams when the headset's game codec record lists one channel. One
//! frame (SDU) per earbud and 6.25 ms: 108 bytes = 3 blocks of 36 bytes,
//! 300 samples on average. SDUs alternate between blocks of 12 steps
//! (288 samples) and of 13 steps (312 samples), each step 8 samples.
//!
//! Block: EE, then 0x04 | parity (bit 0: 0 = 12 steps of 20 bits, 1 = 13
//! steps of 18 bits and 6 zero bits at the end); 8 scale factor nibbles
//! (band 0 first, value full scale 2^sf); the steps from bit 48, fields of
//! bands 0..7 with the widths of [`allocate`]; offset binary as the stereo
//! frames (value = (field - 2^(w-1) + 1) / 2^(w-1) * 2^sf, a level at zero:
//! measured against known noise). A band with scale factor 0 that gets bits
//! sends the code of zero (0111...).
//!
//! The filter bank is an 8-band cosine-modulated bank with a 128-tap
//! prototype: the one in the aptx-adaptive crate's encoder (vendored there
//! from AKS-Logic/aptx-adaptive-linux, MIT; its constants are copied
//! below), which the dongle's frames matched (see LEGAL.md). The bit
//! allocation is that crate's allocate() for one 8-band channel with this
//! codec's own band offsets, fitted to the dongle's frames.

use std::sync::OnceLock;

use crate::{Bits, quantise};

/// Bytes of a block
pub const BLOCK_BYTES: usize = 36;
/// Bytes of a frame (one SDU of one earbud)
pub const FRAME_BYTES: usize = 108;
/// Blocks of a frame
pub const FRAME_BLOCKS: usize = 3;
/// SDU interval (us)
pub const FRAME_US: u32 = 6250;
/// Samples a frame covers on average (288 and 312 in turn)
pub const FRAME_SAMPLES: usize = 300;

pub(crate) const BANDS: usize = 8;
pub(crate) const TAPS: usize = 128;
/// The codec's subband units per unit of the float bank's output
pub(crate) const GAIN: f32 = 172.0;
/// The band offsets of the bit need (sf - offset)
const OFF: [i32; BANDS] = [-3, 1, 1, 1, 1, 1, 2, 3];
const CAP: i32 = 16;

// PROTO, FRONTEND and DCT: from the aptx-adaptive crate's tables,
// Copyright (c) 2026 Prateek Mittal (AKS-Logic), MIT licence (see
// app/src/crates/aptx-adaptive/LICENSE)

/// The prototype of the 8-band cosine-modulated filter bank (128 taps)
#[rustfmt::skip]
const PROTO: [i32; 128] = [
    25743, 16212, 58634, 172606, -237613, -137987, -17161, -49777,
    -270220, -333917, -174505, -222375, -306126, -410676, -353456, -522492,
    385152, 284853, 263198, 193456, 36660, -288679, -704658, -1547597,
    -2346437, -3296165, -4704533, -6288511, -8266559, -10087236, -11792264, -12964578,
    13460406, 12905146, 10747750, 6756165, 618678, -7799605, -18425671, -31031210,
    -45057512, -59704379, -73943587, -86427484, -95597641, -99834347, -97422102, -86745540,
    66418803, 35376872, -7030774, -60866567, -125600473, -200043418, -282360823, -370140784,
    -460456299, -550037577, -635416540, -713112759, -779838882, -832685635, -869303484, -888037318,
    888037318, 869303484, 832685635, 779838882, 713112759, 635416540, 550037577, 460456299,
    370140784, 282360823, 200043418, 125600473, 60866567, 7030774, -35376872, -66418803,
    86745540, 97422102, 99834347, 95597641, 86427484, 73943587, 59704379, 45057512,
    31031210, 18425671, 7799605, -618678, -6756165, -10747750, -12905146, -13460406,
    12964578, 11792264, 10087236, 8266559, 6288511, 4704533, 3296165, 2346437,
    1547597, 704658, 288679, -36660, -193456, -263198, -284853, -385152,
    522492, 353456, 410676, 306126, 222375, 174505, 333917, 270220,
    49777, 17161, 137987, 237613, -172606, -58634, -16212, -25743,
];
/// One input butterfly of the bank
type Butterfly = ([usize; 2], [usize; 2], usize, i64, usize, i64);

/// The bank's input butterflies: (add pair, sub pair, diff output, diff constant, sum output, sum constant)
#[rustfmt::skip]
const FRONTEND: [Butterfly; 4] = [
    ([8, 15], [7, 0], 4, 297678104, 0, 3022376512),
    ([9, 14], [6, 1], 3, 881594710, 7, 2906228278),
    ([10, 13], [5, 2], 5, 1431632125, 1, 2678395321),
    ([11, 12], [4, 3], 2, 1926652721, 6, 2347633133),
];
/// The bank's DCT constants K1..K7 (Q31)
const DCT: [i64; 7] = [2106220352, 1193077992, -1785567394, -418953274, 1984016189, -821806411, 1518500251];

/// Steps of a block and bits of a step for a block's parity
fn shape(long: bool) -> (usize, usize) {
    if long { (13, 18) } else { (12, 20) }
}

/// The bank's impulse responses: a step's band k = sum over t of
/// BANK[k][t] * x[newest - t] (float model of the integer bank, PCM
/// full scale 1.0)
pub(crate) fn bank() -> &'static [[f32; TAPS]; BANDS] {
    static BANK: OnceLock<[[f32; TAPS]; BANDS]> = OnceLock::new();
    BANK.get_or_init(|| {
        let mut g = [[0f32; TAPS]; BANDS];
        for t in 0..TAPS {
            let mut hist = [0f64; TAPS];
            hist[t] = 1.0;
            for (k, y) in bank_block(&hist).iter().enumerate() {
                g[k][t] = *y as f32;
            }
        }
        g
    })
}

/// One block of the bank on its history (hist[0] newest), in float
#[allow(clippy::many_single_char_names)]
fn bank_block(hist: &[f64; TAPS]) -> [f64; BANDS] {
    let q31 = |v: i64| v as f64 / 2f64.powi(31);
    let mut u = [0f64; 16];
    for (i, u) in u.iter_mut().enumerate() {
        *u = -(i..TAPS).step_by(16).map(|m| f64::from(PROTO[m]) * hist[m]).sum::<f64>() / 2f64.powi(26);
    }
    let mut o = [0f64; BANDS];
    for &(add, sub, diff_out, diff_const, sum_out, sum_const) in &FRONTEND {
        let pos = u[add[0]] + u[add[1]];
        let neg = u[sub[0]] - u[sub[1]];
        o[diff_out] = (pos - neg) * q31(diff_const);
        o[sum_out] = (pos + neg) * q31(sum_const);
    }
    let [k1, k2, k3, k4, k5, k6, k7] = DCT.map(q31);
    let [x0, x1, x2, x3, x4, x5, x6, x7] = o;
    let (s04, s26, s15, s37) = (x0 + x4, x2 + x6, x1 + x5, x3 + x7);
    let (a, b, c, d) = ((x0 - x4) * k1, (x1 - x5) * k2, (x3 - x7) * k3, (x2 - x6) * k4);
    let (ad, bc, s0, s1) = (a + d, b + c, s04 + s26, s15 + s37);
    let (y0, y1) = (s0 + s1, ad + bc);
    let (g, h) = ((s04 - s26) * k5, (s15 - s37) * k6);
    let (y2, y4) = (g + h, (s0 - s1) * k7);
    let (e, f) = ((a - d) * k5, (b - c) * k6);
    let ef = e + f;
    let y3 = ef + (ef - y1);
    let i = (ad - bc) * k7;
    let y5 = i + (i - y3);
    let l = (g - h) * k7;
    let y6 = l + (l - y2);
    let j = (e - f) * k7;
    let t = j + (j - ef);
    let y7 = t + (t - y5);
    let mut y = [y0 / 2.0, y1, y2, y3, y4, y5, y6, y7];
    for k in 1..BANDS {
        y[k] -= y[k - 1];
    }
    y
}

/// The slice level (aptx-adaptive's slice())
fn slice_level(pool: i32, need: &[i32; BANDS], top: i32) -> i32 {
    let mut level = top + 1;
    if top <= -12 {
        return if pool == 0 { level - 1 } else { level };
    }
    let (mut acc, mut prev) = (0, 0);
    let cnt = loop {
        let cnt: i32 =
            need.iter().map(|&n| if n == level { 2 } else { i32::from(n > level && CAP + level - 1 > n) }).sum();
        acc += prev;
        if cnt + acc >= pool || level <= -10 {
            break cnt;
        }
        prev = cnt;
        level -= 1;
    };
    acc += cnt;
    if acc == pool { level - 2 } else { level - 1 }
}

/// Field widths of a step for the 8 scale factors; `long`: a block of 13
/// steps (18 bits each), else 12 steps of 20 bits
pub fn allocate(sf: &[u8; BANDS], long: bool) -> [u8; BANDS] {
    if sf.iter().all(|&s| s == 0) {
        return if long { [3, 3, 2, 2, 2, 2, 2, 2] } else { [3, 3, 3, 3, 2, 2, 2, 2] };
    }
    allocate_pool(sf, shape(long).1 as i32, &OFF)
}

/// The allocation for a pool of bits per step and the band offsets of the
/// bit need (one channel; the microphone's form uses it with its own pool
/// and offsets); scale factors all 0 are left to the caller
pub(crate) fn allocate_pool(sf: &[u8; BANDS], pool: i32, off: &[i32; BANDS]) -> [u8; BANDS] {
    let need: [i32; BANDS] = std::array::from_fn(|i| {
        let d = i32::from(sf[i]) - off[i];
        match (sf[i], d) {
            (0, _) => -5,
            (_, 1..) => (d + 1) >> 1,
            _ => d,
        }
    });
    let sl = slice_level(pool, &need, need.iter().copied().max().unwrap_or(0).max(0));
    let mut out = [0i32; BANDS];
    for i in 0..BANDS {
        if need[i] >= sl + 2 {
            out[i] = (need[i] - sl).min(CAP);
        }
    }
    let mut tot: i32 = out.iter().sum();
    // Fill: a band already in gets a bit, one just under the slice two
    if tot < pool {
        for i in 0..BANDS {
            if out[i] > 1 && CAP > out[i] {
                out[i] += 1;
                tot += 1;
            } else if need[i] == sl + 1 && pool > tot + 1 {
                out[i] = 2;
                tot += 2;
            }
            if tot >= pool {
                break;
            }
        }
    }
    // Then round robin, bands without bits taking two (zero codes)
    if tot < pool {
        for i in (0..BANDS).cycle().take(32) {
            if out[i] > 1 && CAP > out[i] {
                out[i] += 1;
                tot += 1;
            } else if out[i] == 0 {
                out[i] = 2;
                tot += 2;
            }
            if tot >= pool {
                break;
            }
        }
    }
    if tot > pool {
        for i in (0..BANDS).rev() {
            if out[i] > 2 {
                out[i] -= 1;
                tot -= 1;
            }
            if tot <= pool {
                break;
            }
        }
    }
    out.map(|w| w as u8)
}

fn scale_factor(v: impl Iterator<Item = f32>) -> u8 {
    let peak = v.fold(0f32, |m, x| m.max(x.abs()));
    if peak < 1.0 { 0 } else { peak.log2().ceil().min(15.0) as u8 }
}

/// One block of `v` (its steps' band values) into `out` (36 bytes)
fn encode_block(v: &[[f32; BANDS]], long: bool, out: &mut [u8]) {
    let (steps, step_bits) = shape(long);
    let sf: [u8; BANDS] = std::array::from_fn(|k| scale_factor(v[..steps].iter().map(|s| s[k])));
    let out = &mut out[..BLOCK_BYTES];
    out.fill(0);
    let mut bits = Bits { out, pos: 0 };
    bits.put(0xEE, 8);
    bits.put(0x04 | u32::from(long), 8);
    for &s in &sf {
        bits.put(u32::from(s), 4);
    }
    let widths = allocate(&sf, long);
    for step in &v[..steps] {
        let start = bits.pos;
        for k in 0..BANDS {
            let w = widths[k];
            if w == 0 {
                continue;
            }
            // scale factor 0: the code of zero
            let field = if sf[k] == 0 { (1u32 << (w - 1)) - 1 } else { quantise(step[k], sf[k], w) };
            bits.put(field, usize::from(w));
        }
        debug_assert_eq!(bits.pos - start, step_bits);
    }
}

/// Streaming encoder of one channel: 300 samples in, a 108-byte frame out
#[derive(Clone)]
pub struct Encoder {
    /// Input not yet encoded, after the bank's history (TAPS - 1 samples)
    buf: Vec<f32>,
    /// The next frame's blocks have 13 steps
    long: bool,
}

impl Default for Encoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Encoder {
    pub fn new() -> Encoder {
        // Everything the encode thread needs, now: the bank's table, and
        // room for the history, what a 12-step frame left over and a frame
        // of input (a 13-step frame takes 312 samples)
        bank();
        let mut buf = Vec::with_capacity(TAPS - 1 + 2 * FRAME_BLOCKS * 13 * 8);
        buf.resize(TAPS - 1, 0.0);
        Encoder { buf, long: false }
    }

    /// Takes `x` (300 samples per frame, full scale 1.0) and writes the next
    /// frame (108 bytes): 288 or 312 samples in turn, the rest kept for the
    /// next one. Short of samples (never with 300 per call), the frame is
    /// encoded with zeros in place of the missing ones.
    pub fn encode(&mut self, x: &[f32], out: &mut [u8]) {
        self.buf.extend_from_slice(x);
        let (steps, _) = shape(self.long);
        let n = FRAME_BLOCKS * steps * 8;
        if self.buf.len() < TAPS - 1 + n {
            self.buf.resize(TAPS - 1 + n, 0.0);
        }
        let g = bank();
        let mut v = [[0f32; BANDS]; 13];
        for b in 0..FRAME_BLOCKS {
            for (s, row) in v.iter_mut().enumerate().take(steps) {
                let newest = TAPS - 1 + (b * steps + s) * 8 + 7;
                for (k, r) in row.iter_mut().enumerate() {
                    *r = GAIN * g[k].iter().enumerate().map(|(t, &h)| h * self.buf[newest - t]).sum::<f32>();
                }
            }
            encode_block(&v, self.long, &mut out[b * BLOCK_BYTES..(b + 1) * BLOCK_BYTES]);
        }
        self.buf.drain(..n);
        self.long = !self.long;
    }
}

/// A frame of digital silence (the first of a stream: 12-step blocks)
pub fn silence_frame() -> Vec<u8> {
    let mut out = vec![0u8; FRAME_BYTES];
    for b in out.chunks_mut(BLOCK_BYTES) {
        encode_block(&[[0.0; BANDS]; 13], false, b);
    }
    out
}

/// The band values of one block: [step][band] and the step count; None
/// without the sync byte
pub fn block_subbands(b: &[u8]) -> Option<([[f32; BANDS]; 13], usize)> {
    if b.len() < BLOCK_BYTES || b[0] != 0xEE || b[1] & 0xFE != 0x04 {
        return None;
    }
    let take = |pos: usize, w: usize| -> u32 {
        (pos..pos + w).fold(0, |v, p| v << 1 | u32::from(b[p >> 3] >> (7 - (p & 7)) & 1))
    };
    let long = b[1] & 1 != 0;
    let (steps, step_bits) = shape(long);
    let sf: [u8; BANDS] = std::array::from_fn(|i| take(16 + 4 * i, 4) as u8);
    let widths = allocate(&sf, long);
    let mut out = [[0f32; BANDS]; 13];
    for (s, row) in out.iter_mut().enumerate().take(steps) {
        let mut pos = 48 + step_bits * s;
        for k in 0..BANDS {
            let w = usize::from(widths[k]);
            if w == 0 {
                continue;
            }
            if sf[k] > 0 {
                let half = (1u32 << (w - 1)) as f32;
                row[k] = (take(pos, w) as f32 - half + 1.0) / half * (1u32 << sf[k]) as f32;
            }
            pos += w;
        }
    }
    Some((out, steps))
}

/// Streaming decoder of one channel's frames (tests and developer tools)
#[derive(Clone)]
pub struct Decoder {
    /// Output being summed: the 128 samples up to the newest step's
    acc: [f32; TAPS],
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Decoder {
    pub fn new() -> Decoder {
        Decoder { acc: [0.0; TAPS] }
    }

    /// Decodes `frame` and appends its samples (full scale 1.0, 128
    /// samples of delay) to `out`; a block without the sync byte decodes
    /// as 12 silent steps, the count of such blocks is returned
    pub fn decode(&mut self, frame: &[u8], out: &mut Vec<f32>) -> usize {
        let g = bank();
        let mut bad = 0;
        for b in frame.chunks(BLOCK_BYTES) {
            let (v, steps) = block_subbands(b).unwrap_or_else(|| {
                bad += 1;
                ([[0.0; BANDS]; 13], 12)
            });
            for row in &v[..steps] {
                out.extend_from_slice(&self.acc[..8]);
                self.acc.copy_within(8.., 0);
                self.acc[TAPS - 8..].fill(0.0);
                // the bank is orthogonal: synthesis = its transpose / 1024
                for (t, a) in self.acc.iter_mut().rev().enumerate() {
                    *a += (0..BANDS).map(|k| row[k] * g[k][t]).sum::<f32>() / (GAIN * 1024.0);
                }
            }
        }
        bad
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (scale factors, 13-step block, widths) from the Python model fitted
    /// to the dongle's frames
    #[rustfmt::skip]
    const ALLOC_CASES: [([u8; 8], u8, [u8; 8]); 134] = [
        ([5, 1, 7, 15, 0, 0, 11, 0], 0, [5, 0, 3, 7, 0, 0, 5, 0]),
        ([5, 1, 7, 15, 0, 0, 11, 0], 1, [4, 0, 3, 7, 0, 0, 4, 0]),
        ([5, 13, 0, 11, 2, 0, 0, 7], 0, [5, 7, 0, 6, 0, 0, 0, 2]),
        ([5, 13, 0, 11, 2, 0, 0, 7], 1, [5, 6, 0, 5, 0, 0, 0, 2]),
        ([7, 0, 2, 0, 11, 7, 0, 13], 0, [6, 0, 0, 0, 6, 3, 0, 5]),
        ([7, 0, 2, 0, 11, 7, 0, 13], 1, [5, 0, 0, 0, 5, 3, 0, 5]),
        ([0, 2, 15, 15, 13, 0, 13, 13], 0, [0, 0, 5, 5, 4, 0, 4, 2]),
        ([0, 2, 15, 15, 13, 0, 13, 13], 1, [0, 0, 5, 5, 3, 0, 3, 2]),
        ([7, 0, 2, 0, 11, 1, 3, 7], 0, [7, 0, 2, 0, 6, 0, 2, 3]),
        ([7, 0, 2, 0, 11, 1, 3, 7], 1, [6, 0, 2, 0, 6, 0, 2, 2]),
        ([1, 11, 0, 13, 3, 11, 15, 1], 0, [0, 5, 0, 5, 0, 4, 6, 0]),
        ([1, 11, 0, 13, 3, 11, 15, 1], 1, [0, 4, 0, 5, 0, 4, 5, 0]),
        ([0, 13, 13, 15, 2, 5, 0, 11], 0, [0, 6, 5, 6, 0, 0, 0, 3]),
        ([0, 13, 13, 15, 2, 5, 0, 11], 1, [0, 5, 5, 6, 0, 0, 0, 2]),
        ([0, 13, 0, 13, 2, 9, 15, 11], 0, [0, 5, 0, 5, 0, 3, 5, 2]),
        ([0, 13, 0, 13, 2, 9, 15, 11], 1, [0, 5, 0, 4, 0, 2, 5, 2]),
        ([7, 5, 9, 13, 9, 5, 3, 2], 0, [5, 2, 4, 6, 3, 0, 0, 0]),
        ([7, 5, 9, 13, 9, 5, 3, 2], 1, [5, 2, 3, 5, 3, 0, 0, 0]),
        ([1, 2, 0, 13, 3, 11, 9, 5], 0, [3, 2, 0, 6, 0, 5, 4, 0]),
        ([1, 2, 0, 13, 3, 11, 9, 5], 1, [3, 0, 0, 6, 0, 5, 4, 0]),
        ([9, 3, 13, 0, 0, 11, 7, 1], 0, [6, 0, 6, 0, 0, 5, 3, 0]),
        ([9, 3, 13, 0, 0, 11, 7, 1], 1, [6, 0, 6, 0, 0, 4, 2, 0]),
        ([5, 1, 9, 7, 0, 15, 0, 11], 0, [4, 0, 4, 3, 0, 6, 0, 3]),
        ([5, 1, 9, 7, 0, 15, 0, 11], 1, [4, 0, 3, 2, 0, 6, 0, 3]),
        ([13, 5, 5, 5, 13, 9, 13, 9], 0, [7, 0, 0, 0, 5, 3, 5, 0]),
        ([13, 5, 5, 5, 13, 9, 13, 9], 1, [7, 0, 0, 0, 5, 2, 4, 0]),
        ([0, 0, 3, 9, 15, 0, 0, 3], 0, [0, 0, 3, 6, 9, 0, 0, 2]),
        ([0, 0, 3, 9, 15, 0, 0, 3], 1, [0, 0, 3, 6, 9, 0, 0, 0]),
        ([15, 13, 15, 9, 3, 7, 15, 5], 0, [7, 4, 5, 0, 0, 0, 4, 0]),
        ([15, 13, 15, 9, 3, 7, 15, 5], 1, [7, 3, 4, 0, 0, 0, 4, 0]),
        ([0, 9, 5, 1, 13, 0, 9, 0], 0, [0, 5, 3, 0, 7, 0, 5, 0]),
        ([0, 9, 5, 1, 13, 0, 9, 0], 1, [0, 5, 3, 0, 6, 0, 4, 0]),
        ([2, 3, 1, 2, 7, 7, 9, 0], 0, [4, 2, 0, 2, 4, 4, 4, 0]),
        ([2, 3, 1, 2, 7, 7, 9, 0], 1, [4, 2, 0, 2, 3, 3, 4, 0]),
        ([1, 9, 7, 11, 3, 1, 7, 11], 0, [2, 4, 3, 5, 0, 0, 3, 3]),
        ([1, 9, 7, 11, 3, 1, 7, 11], 1, [2, 4, 3, 4, 0, 0, 2, 3]),
        ([3, 7, 5, 15, 7, 2, 1, 0], 0, [4, 4, 2, 7, 3, 0, 0, 0]),
        ([3, 7, 5, 15, 7, 2, 1, 0], 1, [3, 3, 2, 7, 3, 0, 0, 0]),
        ([1, 1, 2, 15, 2, 0, 9, 13], 0, [3, 0, 0, 8, 0, 0, 4, 5]),
        ([1, 1, 2, 15, 2, 0, 9, 13], 1, [2, 0, 0, 7, 0, 0, 4, 5]),
        ([1, 3, 3, 0, 1, 7, 11, 5], 0, [4, 2, 2, 0, 0, 4, 6, 2]),
        ([1, 3, 3, 0, 1, 7, 11, 5], 1, [4, 2, 2, 0, 0, 4, 6, 0]),
        ([13, 13, 5, 1, 11, 13, 15, 15], 0, [5, 3, 0, 0, 2, 3, 4, 3]),
        ([13, 13, 5, 1, 11, 13, 15, 15], 1, [5, 3, 0, 0, 2, 3, 3, 2]),
        ([0, 9, 15, 11, 7, 7, 7, 7], 0, [0, 4, 6, 4, 2, 2, 2, 0]),
        ([0, 9, 15, 11, 7, 7, 7, 7], 1, [2, 3, 6, 3, 2, 2, 0, 0]),
        ([0, 9, 15, 7, 0, 2, 0, 2], 0, [0, 6, 8, 4, 0, 2, 0, 0]),
        ([0, 9, 15, 7, 0, 2, 0, 2], 1, [2, 5, 8, 3, 0, 0, 0, 0]),
        ([9, 1, 0, 5, 13, 0, 0, 0], 0, [8, 2, 0, 3, 7, 0, 0, 0]),
        ([9, 1, 0, 5, 13, 0, 0, 0], 1, [8, 0, 0, 3, 7, 0, 0, 0]),
        ([13, 1, 11, 0, 5, 13, 0, 0], 0, [8, 0, 5, 0, 2, 5, 0, 0]),
        ([13, 1, 11, 0, 5, 13, 0, 0], 1, [8, 0, 5, 0, 0, 5, 0, 0]),
        ([2, 13, 7, 1, 15, 3, 5, 13], 0, [3, 5, 2, 0, 6, 0, 0, 4]),
        ([2, 13, 7, 1, 15, 3, 5, 13], 1, [2, 5, 2, 0, 6, 0, 0, 3]),
        ([5, 9, 0, 0, 9, 9, 9, 9], 0, [4, 4, 0, 0, 4, 3, 3, 2]),
        ([5, 9, 0, 0, 9, 9, 9, 9], 1, [4, 3, 0, 0, 3, 3, 3, 2]),
        ([3, 0, 1, 0, 5, 3, 9, 1], 0, [5, 0, 2, 0, 4, 3, 6, 0]),
        ([3, 0, 1, 0, 5, 3, 9, 1], 1, [5, 0, 2, 0, 4, 2, 5, 0]),
        ([11, 0, 2, 11, 5, 1, 11, 0], 0, [8, 0, 0, 5, 2, 0, 5, 0]),
        ([11, 0, 2, 11, 5, 1, 11, 0], 1, [7, 0, 0, 5, 2, 0, 4, 0]),
        ([11, 3, 15, 0, 3, 11, 5, 1], 0, [8, 0, 7, 0, 0, 5, 0, 0]),
        ([11, 3, 15, 0, 3, 11, 5, 1], 1, [7, 0, 7, 0, 0, 4, 0, 0]),
        ([5, 2, 11, 11, 11, 5, 15, 2], 0, [3, 0, 4, 4, 4, 0, 5, 0]),
        ([5, 2, 11, 11, 11, 5, 15, 2], 1, [3, 0, 4, 3, 3, 0, 5, 0]),
        ([13, 2, 2, 7, 2, 2, 11, 9], 0, [9, 0, 0, 3, 0, 0, 5, 3]),
        ([13, 2, 2, 7, 2, 2, 11, 9], 1, [8, 0, 0, 3, 0, 0, 5, 2]),
        ([5, 0, 0, 3, 9, 3, 2, 13], 0, [5, 0, 0, 2, 5, 2, 0, 6]),
        ([5, 0, 0, 3, 9, 3, 2, 13], 1, [5, 0, 0, 2, 5, 0, 0, 6]),
        ([5, 9, 5, 5, 0, 2, 0, 2], 0, [6, 6, 3, 3, 0, 2, 0, 0]),
        ([5, 9, 5, 5, 0, 2, 0, 2], 1, [5, 5, 3, 3, 0, 2, 0, 0]),
        ([9, 2, 5, 2, 9, 13, 13, 0], 0, [6, 0, 0, 0, 4, 5, 5, 0]),
        ([9, 2, 5, 2, 9, 13, 13, 0], 1, [5, 0, 0, 0, 3, 5, 5, 0]),
        ([9, 15, 5, 15, 0, 15, 0, 7], 0, [5, 5, 0, 5, 0, 5, 0, 0]),
        ([9, 15, 5, 15, 0, 15, 0, 7], 1, [4, 5, 0, 5, 0, 4, 0, 0]),
        ([2, 9, 1, 7, 15, 5, 0, 7], 0, [4, 4, 0, 3, 7, 2, 0, 0]),
        ([2, 9, 1, 7, 15, 5, 0, 7], 1, [4, 4, 0, 3, 7, 0, 0, 0]),
        ([9, 7, 0, 1, 1, 1, 0, 1], 0, [9, 5, 0, 2, 2, 2, 0, 0]),
        ([9, 7, 0, 1, 1, 1, 0, 1], 1, [9, 5, 0, 2, 2, 0, 0, 0]),
        ([13, 9, 15, 1, 13, 13, 9, 15], 0, [6, 0, 5, 0, 3, 3, 0, 3]),
        ([13, 9, 15, 1, 13, 13, 9, 15], 1, [5, 0, 4, 0, 3, 3, 0, 3]),
        ([5, 1, 11, 11, 1, 0, 0, 15], 0, [4, 0, 5, 5, 0, 0, 0, 6]),
        ([5, 1, 11, 11, 1, 0, 0, 15], 1, [4, 0, 5, 4, 0, 0, 0, 5]),
        ([0, 11, 1, 7, 2, 2, 0, 3], 0, [0, 7, 2, 5, 3, 3, 0, 0]),
        ([0, 11, 1, 7, 2, 2, 0, 3], 1, [0, 7, 2, 5, 2, 2, 0, 0]),
        ([2, 3, 11, 2, 13, 5, 3, 11], 0, [3, 0, 5, 0, 6, 2, 0, 4]),
        ([2, 3, 11, 2, 13, 5, 3, 11], 1, [3, 0, 5, 0, 6, 0, 0, 4]),
        ([7, 1, 0, 5, 9, 15, 13, 11], 0, [4, 0, 0, 0, 3, 6, 5, 2]),
        ([7, 1, 0, 5, 9, 15, 13, 11], 1, [4, 0, 0, 0, 3, 5, 4, 2]),
        ([7, 11, 1, 11, 1, 11, 11, 0], 0, [4, 4, 0, 4, 0, 4, 4, 0]),
        ([7, 11, 1, 11, 1, 11, 11, 0], 1, [4, 4, 0, 4, 0, 3, 3, 0]),
        ([9, 1, 13, 0, 1, 1, 1, 9], 0, [8, 0, 8, 0, 0, 0, 0, 4]),
        ([9, 1, 13, 0, 1, 1, 1, 9], 1, [7, 0, 7, 0, 0, 0, 0, 4]),
        ([13, 0, 11, 0, 5, 15, 11, 11], 0, [7, 0, 3, 0, 0, 5, 3, 2]),
        ([13, 0, 11, 0, 5, 15, 11, 11], 1, [7, 0, 3, 0, 0, 5, 3, 0]),
        ([11, 9, 0, 11, 0, 2, 2, 3], 0, [9, 5, 0, 6, 0, 0, 0, 0]),
        ([11, 9, 0, 11, 0, 2, 2, 3], 1, [8, 5, 0, 5, 0, 0, 0, 0]),
        ([0, 0, 11, 9, 11, 0, 0, 9], 0, [0, 0, 6, 5, 6, 0, 0, 3]),
        ([0, 0, 11, 9, 11, 0, 0, 9], 1, [0, 0, 6, 4, 5, 0, 0, 3]),
        ([5, 13, 11, 13, 11, 2, 3, 9], 0, [3, 5, 4, 5, 3, 0, 0, 0]),
        ([5, 13, 11, 13, 11, 2, 3, 9], 1, [3, 5, 3, 4, 3, 0, 0, 0]),
        ([11, 11, 9, 11, 2, 11, 3, 11], 0, [6, 4, 2, 3, 0, 3, 0, 2]),
        ([11, 11, 9, 11, 2, 11, 3, 11], 1, [5, 3, 2, 3, 0, 3, 0, 2]),
        ([2, 9, 1, 7, 0, 7, 9, 5], 0, [4, 5, 0, 4, 0, 3, 4, 0]),
        ([2, 9, 1, 7, 0, 7, 9, 5], 1, [4, 4, 0, 3, 0, 3, 4, 0]),
        ([0, 15, 2, 7, 0, 2, 15, 3], 0, [0, 8, 2, 3, 0, 0, 7, 0]),
        ([0, 15, 2, 7, 0, 2, 15, 3], 1, [0, 8, 0, 3, 0, 0, 7, 0]),
        ([0, 1, 15, 15, 5, 1, 3, 1], 0, [2, 0, 8, 8, 2, 0, 0, 0]),
        ([0, 1, 15, 15, 5, 1, 3, 1], 1, [0, 0, 8, 8, 2, 0, 0, 0]),
        ([9, 2, 0, 7, 9, 1, 15, 2], 0, [6, 0, 0, 3, 4, 0, 7, 0]),
        ([9, 2, 0, 7, 9, 1, 15, 2], 1, [6, 0, 0, 3, 3, 0, 6, 0]),
        ([1, 7, 11, 7, 5, 7, 2, 5], 0, [3, 4, 5, 3, 2, 3, 0, 0]),
        ([1, 7, 11, 7, 5, 7, 2, 5], 1, [2, 3, 5, 3, 2, 3, 0, 0]),
        ([5, 0, 5, 0, 5, 11, 9, 9], 0, [4, 0, 2, 0, 2, 5, 4, 3]),
        ([5, 0, 5, 0, 5, 11, 9, 9], 1, [4, 0, 2, 0, 2, 5, 3, 2]),
        ([0, 7, 5, 11, 13, 3, 11, 0], 0, [0, 3, 2, 5, 6, 0, 4, 0]),
        ([0, 7, 5, 11, 13, 3, 11, 0], 1, [0, 3, 2, 4, 5, 0, 4, 0]),
        ([0, 2, 0, 0, 3, 3, 0, 1], 0, [0, 6, 0, 0, 6, 6, 0, 2]),
        ([0, 2, 0, 0, 3, 3, 0, 1], 1, [0, 6, 0, 0, 5, 5, 0, 2]),
        ([3, 1, 7, 15, 3, 7, 1, 11], 0, [3, 0, 3, 7, 0, 3, 0, 4]),
        ([3, 1, 7, 15, 3, 7, 1, 11], 1, [3, 0, 3, 7, 0, 2, 0, 3]),
        ([0, 0, 0, 0, 0, 0, 0, 0], 0, [3, 3, 3, 3, 2, 2, 2, 2]),
        ([0, 0, 0, 0, 0, 0, 0, 0], 1, [3, 3, 2, 2, 2, 2, 2, 2]),
        ([11, 11, 11, 11, 11, 11, 10, 10], 0, [5, 3, 3, 3, 3, 3, 0, 0]),
        ([11, 11, 11, 11, 11, 11, 10, 10], 1, [5, 3, 3, 3, 2, 2, 0, 0]),
        ([12, 8, 4, 2, 2, 2, 2, 2], 0, [10, 5, 3, 2, 0, 0, 0, 0]),
        ([12, 8, 4, 2, 2, 2, 2, 2], 1, [10, 5, 3, 0, 0, 0, 0, 0]),
        ([8, 5, 0, 0, 0, 0, 0, 0], 0, [12, 8, 0, 0, 0, 0, 0, 0]),
        ([8, 5, 0, 0, 0, 0, 0, 0], 1, [11, 7, 0, 0, 0, 0, 0, 0]),
        ([0, 0, 0, 0, 0, 0, 7, 7], 0, [2, 0, 0, 0, 0, 0, 10, 8]),
        ([0, 0, 0, 0, 0, 0, 7, 7], 1, [0, 0, 0, 0, 0, 0, 10, 8]),
        ([0, 0, 0, 0, 0, 0, 6, 6], 0, [2, 2, 0, 0, 0, 0, 8, 8]),
        ([0, 0, 0, 0, 0, 0, 6, 6], 1, [2, 0, 0, 0, 0, 0, 8, 8]),
        ([0, 0, 10, 9, 0, 0, 0, 0], 0, [0, 0, 11, 9, 0, 0, 0, 0]),
        ([0, 0, 10, 9, 0, 0, 0, 0], 1, [0, 0, 10, 8, 0, 0, 0, 0]),
    ];

    #[test]
    fn allocation_matches_the_reference() {
        for (sf, long, widths) in ALLOC_CASES {
            assert_eq!(allocate(&sf, long == 1), widths, "sf {sf:?} long {long}");
            let (_, bits) = shape(long == 1);
            assert_eq!(widths.iter().map(|&w| usize::from(w)).sum::<usize>(), bits, "sf {sf:?}");
        }
    }

    fn sine(hz: f32, amp: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| amp * (2.0 * std::f32::consts::PI * hz * i as f32 / 48000.0).sin()).collect()
    }

    /// Encodes and decodes `x` (a multiple of 300 samples)
    fn round_trip(x: &[f32]) -> Vec<f32> {
        let (mut enc, mut dec) = (Encoder::new(), Decoder::new());
        let mut frame = [0u8; FRAME_BYTES];
        let mut out = Vec::new();
        for chunk in x.as_chunks::<FRAME_SAMPLES>().0 {
            enc.encode(chunk, &mut frame);
            assert_eq!(dec.decode(&frame, &mut out), 0);
        }
        out
    }

    fn snr(want: &[f32], got: &[f32], lag: usize) -> f64 {
        let (mut s, mut e) = (0f64, 0f64);
        for i in 4000..want.len().min(got.len() - lag) - 1000 {
            let w = f64::from(want[i]);
            s += w * w;
            e += (w - f64::from(got[i + lag])).powi(2);
        }
        10.0 * (s / e).log10()
    }

    #[test]
    fn the_bank_reconstructs_perfectly() {
        // the bank and its transpose: 127 samples of delay
        let x = sine(1234.5, 0.5, 6000);
        let g = bank();
        let mut out = vec![0f32; 6000 + TAPS];
        for m in 0..6000 / 8 {
            let newest = 8 * m + 7;
            for gk in g {
                let y: f32 = (0..TAPS).filter(|&t| t <= newest).map(|t| gk[t] * x[newest - t]).sum();
                for (t, &h) in gk.iter().enumerate() {
                    out[newest + TAPS - 1 - t] += y * h / 1024.0;
                }
            }
        }
        assert!(snr(&x, &out, TAPS - 1) > 90.0);
    }

    #[test]
    fn tones_come_back_through_the_decoder() {
        for hz in [440.0, 1500.0, 4500.0, 7500.0, 10500.0, 13500.0, 16500.0, 19500.0] {
            for amp in [0.5, 0.05] {
                let x = sine(hz, amp, 48000);
                let y = round_trip(&x);
                // delay: 128 samples
                let r = snr(&x, &y, TAPS);
                assert!(r > 35.0, "{hz} Hz {amp}: {r:.1} dB");
            }
        }
    }

    #[test]
    fn frames_alternate_12_and_13_steps() {
        let mut enc = Encoder::new();
        let mut frame = [0u8; FRAME_BYTES];
        let x = sine(1000.0, 0.3, FRAME_SAMPLES);
        for n in 0..4 {
            enc.encode(&x, &mut frame);
            for b in 0..FRAME_BLOCKS {
                assert_eq!(&frame[b * BLOCK_BYTES..b * BLOCK_BYTES + 2], &[0xEE, 0x04 | (n & 1)]);
            }
            // a 13-step block ends with 6 zero bits
            if n & 1 == 1 {
                assert_eq!(frame[BLOCK_BYTES - 1] & 0x3F, 0);
            }
        }
        // nothing left over after a 12- and a 13-step frame
        assert_eq!(enc.buf.len(), TAPS - 1);
    }

    #[test]
    fn silence_is_the_dongles_silent_block() {
        let f = silence_frame();
        assert_eq!(f.len(), FRAME_BYTES);
        assert_eq!(&f[..6], &[0xEE, 0x04, 0, 0, 0, 0]);
        // step 0: 011 011 011 011 01 01 01 01
        assert_eq!(&f[6..9], &[0b0110_1101, 0b1011_0101, 0b0101_0110]);
    }
}
