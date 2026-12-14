//! The game codec's microphone frames (the headset's source ASE next to
//! Game Mode): 16 kHz, one channel, one frame per SDU, measured on real
//! headsets 2026-12-11. Two forms, as the sink's:
//!
//! - next to joint stereo: 5 ms SDUs of 40 bytes, EE 01, 10 steps of 27
//!   bits (80 samples);
//! - next to the earbuds' form: 6.25 ms SDUs of 50 bytes alternating EE 03
//!   (13 steps of 27 bits, even SDU numbers) and EE 02 (12 steps of 29
//!   bits): 25 steps, 200 samples, every 12.5 ms.
//!
//! A frame: EE 0x, then 8 scale factor nibbles (band 0 first, value full
//! scale 2^sf; 8 uniform bands of 1 kHz), then the steps from bit 48
//! (fields of bands 0..7, the widths of [`allocate`]; offset binary as the
//! other forms, value = (field - 2^(w-1) + 1) / 2^(w-1) * 2^sf), the rest
//! zero bits. The filter bank is the one-channel form's (mono.rs); the
//! allocation is that form's rule with the step's pool and the band offsets
//! [`OFF`], fitted to the bit-change maps of test tones (600 ... 5400 Hz
//! decode on their frequencies in both forms).

use crate::mono::{BANDS, GAIN, TAPS, allocate_pool, bank};

/// Sampling rate (Hz)
pub const SAMPLE_RATE: u32 = 16000;
/// The joint form's SDU interval (us) and frame bytes
pub const JOINT_US: u32 = 5000;
pub const JOINT_BYTES: usize = 40;
/// The earbuds' form's SDU interval (us) and frame bytes
pub const TWS_US: u32 = 6250;
pub const TWS_BYTES: usize = 50;
/// The most steps of a frame (8 samples each)
const MAX_STEPS: usize = 13;
/// The most samples a decoder gives per SDU (6.25 ms)
pub const MAX_SAMPLES: usize = 100;
/// The band offsets of the bit need
const OFF: [i32; BANDS] = [-1, 1, 1, 1, 1, 1, 1, 3];

/// Field widths of a step of `pool` bits for the 8 scale factors
pub fn allocate(sf: &[u8; BANDS], pool: i32) -> [u8; BANDS] {
    allocate_pool(sf, pool, &OFF)
}

/// Steps and bits of a step of a frame by its second byte
fn layout(len: usize, kind: u8) -> Option<(usize, usize)> {
    match (len, kind) {
        (JOINT_BYTES, 0x01) => Some((10, 27)),
        (TWS_BYTES, 0x03) => Some((13, 27)),
        (TWS_BYTES, 0x02) => Some((12, 29)),
        _ => None,
    }
}

/// The band values of one frame ([step][band], codec units) and its steps;
/// None without the sync bytes or of another size
pub fn frame_subbands(f: &[u8]) -> Option<(usize, [[f32; BANDS]; MAX_STEPS])> {
    if f.len() < 2 || f[0] != 0xEE {
        return None;
    }
    let (steps, pool) = layout(f.len(), f[1])?;
    let take = |pos: usize, w: usize| -> u32 {
        (pos..pos + w).fold(0, |v, p| v << 1 | u32::from(f[p >> 3] >> (7 - (p & 7)) & 1))
    };
    let sf: [u8; BANDS] = std::array::from_fn(|i| take(16 + 4 * i, 4) as u8);
    let mut out = [[0f32; BANDS]; MAX_STEPS];
    if sf.iter().all(|&s| s == 0) {
        return Some((steps, out));
    }
    let widths = allocate(&sf, pool as i32);
    for (s, row) in out.iter_mut().take(steps).enumerate() {
        let mut pos = 48 + pool * s;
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
    Some((steps, out))
}

/// Streaming decoder of the microphone's frames; no allocation per frame.
/// The earbuds' form gives 104 and 96 samples by turns: a short queue
/// (4 samples of delay) evens them to 100 per SDU.
#[derive(Clone)]
pub struct Decoder {
    /// Output being summed: the 128 samples up to the newest step's
    acc: [f32; TAPS],
    /// Samples per SDU (80 or 100)
    samples: usize,
    /// Decoded samples not given yet
    queue: [f32; 2 * MAX_STEPS * BANDS],
    queued: usize,
    /// The last frame's steps (a lost frame of the earbuds' form takes the
    /// other count)
    last_steps: usize,
}

impl Decoder {
    /// The decoder for an SDU interval (`JOINT_US` or `TWS_US`); None for
    /// another
    pub fn new(frame_us: u32) -> Option<Decoder> {
        let (samples, queued, last_steps) = match frame_us {
            JOINT_US => (80, 0, 10),
            TWS_US => (100, 4, 12),
            _ => return None,
        };
        Some(Decoder { acc: [0.0; TAPS], samples, queue: [0.0; 2 * MAX_STEPS * BANDS], queued, last_steps })
    }

    /// Samples per SDU
    pub fn samples(&self) -> usize {
        self.samples
    }

    /// Decodes `frame` into `out` ([`Decoder::samples`] samples, full scale
    /// 1.0, 128 samples of delay); None (a lost SDU) or a frame it cannot
    /// read decodes as silence. False when the frame was not read.
    pub fn decode(&mut self, frame: Option<&[u8]>, out: &mut [f32]) -> bool {
        let v = frame.and_then(frame_subbands);
        let read = v.is_some();
        let (steps, v) = v.unwrap_or_else(|| {
            let steps = match self.samples {
                80 => 10,
                _ if self.last_steps == 13 => 12,
                _ => 13,
            };
            (steps, [[0.0; BANDS]; MAX_STEPS])
        });
        self.last_steps = steps;
        let g = bank();
        for row in v.iter().take(steps) {
            if self.queued + BANDS > self.queue.len() {
                // never with the frames' order: drop the oldest step
                self.queue.copy_within(BANDS..self.queued, 0);
                self.queued -= BANDS;
            }
            self.queue[self.queued..self.queued + BANDS].copy_from_slice(&self.acc[..BANDS]);
            self.queued += BANDS;
            self.acc.copy_within(BANDS.., 0);
            self.acc[TAPS - BANDS..].fill(0.0);
            // the bank is orthogonal: synthesis = its transpose / 1024
            for (t, a) in self.acc.iter_mut().rev().enumerate() {
                *a += (0..BANDS).map(|k| row[k] * g[k][t]).sum::<f32>() / (GAIN * 1024.0);
            }
        }
        let n = out.len().min(self.samples);
        let given = n.min(self.queued);
        out[..given].copy_from_slice(&self.queue[..given]);
        out[given..].fill(0.0);
        self.queue.copy_within(given..self.queued, 0);
        self.queued -= given;
        read
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_allocation_matches_the_widths_measured_on_real_frames() {
        // (scale factors, widths): bit-change maps of test tones and the
        // zero codes of speech frames
        let cases: [([u8; 8], [u8; 8]); 9] = [
            ([9, 6, 1, 1, 0, 0, 0, 0], [10, 8, 5, 4, 0, 0, 0, 0]),
            ([8, 11, 5, 2, 2, 1, 1, 1], [8, 7, 4, 3, 3, 2, 0, 0]),
            ([3, 4, 10, 7, 1, 0, 0, 0], [5, 5, 8, 6, 3, 0, 0, 0]),
            ([4, 3, 8, 11, 5, 0, 1, 0], [5, 3, 6, 7, 4, 0, 2, 0]),
            ([4, 3, 2, 2, 8, 5, 0, 0], [6, 4, 4, 3, 6, 4, 0, 0]),
            ([4, 3, 2, 1, 4, 7, 1, 0], [6, 4, 4, 2, 4, 5, 2, 0]),
            ([2, 0, 0, 0, 0, 0, 0, 0], [10, 3, 3, 3, 2, 2, 2, 2]),
            ([1, 0, 0, 0, 0, 0, 0, 0], [9, 3, 3, 3, 3, 2, 2, 2]),
            ([2, 0, 1, 0, 0, 0, 0, 0], [10, 2, 7, 2, 2, 2, 2, 0]),
        ];
        for (sf, w) in cases {
            assert_eq!(allocate(&sf, 27), w, "{sf:?}");
            assert_eq!(w.iter().map(|&x| usize::from(x)).sum::<usize>(), 27);
        }
    }

    #[test]
    fn a_frame_decodes_to_80_samples_and_a_lost_one_to_silence() {
        let mut d = Decoder::new(JOINT_US).unwrap();
        let mut out = [1f32; 80];
        assert!(!d.decode(None, &mut out));
        assert!(out.iter().all(|&x| x == 0.0));
        // A real frame of a 1400 Hz tone (sf 8 b 5 2 2 1 1 1)
        let mut f = [0x55u8; JOINT_BYTES];
        f[..6].copy_from_slice(&[0xEE, 0x01, 0x8B, 0x52, 0x21, 0x11]);
        assert!(d.decode(Some(&f), &mut out));
        assert!(!d.decode(Some(&f[..39]), &mut out));
    }

    #[test]
    fn the_earbuds_form_alternates_13_and_12_steps_into_100_samples() {
        assert_eq!(layout(TWS_BYTES, 0x03), Some((13, 27)));
        assert_eq!(layout(TWS_BYTES, 0x02), Some((12, 29)));
        // all bits used but the last (13 x 27) and the last 4 (12 x 29)
        assert_eq!(48 + 13 * 27 + 1, TWS_BYTES * 8);
        assert_eq!(48 + 12 * 29 + 4, TWS_BYTES * 8);
        let mut d = Decoder::new(TWS_US).unwrap();
        assert_eq!(d.samples(), 100);
        let frame = |kind: u8| {
            let mut f = [0x5Au8; TWS_BYTES];
            f[..6].copy_from_slice(&[0xEE, kind, 0x86, 0x21, 0x11, 0x10]);
            f
        };
        let mut out = [0f32; 100];
        let mut sound = false;
        for i in 0..40 {
            let f = frame(if i % 2 == 0 { 3 } else { 2 });
            // a lost SDU now and then keeps the count
            let read = d.decode((i % 7 != 5).then_some(&f[..]), &mut out);
            assert_eq!(read, i % 7 != 5);
            assert!(d.queued <= 8, "{}", d.queued);
            sound |= out.iter().any(|&x| x != 0.0);
        }
        assert!(sound);
        assert!(Decoder::new(7500).is_none());
    }
}
