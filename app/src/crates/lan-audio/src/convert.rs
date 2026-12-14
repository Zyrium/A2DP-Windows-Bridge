//! Captured frames to the link's s16 stereo.
//!
//! Stereo is sent as it is; mono on both sides; more than two channels are
//! mixed down to stereo by their speakers (the channel mask) with the
//! coefficients of the app's stereo downmix (crate speaker-layout). Float
//! is saturated.

use audio_capture::{Format, SampleFormat};
use speaker_layout::MAX_INPUT;

/// One sample as float in [-1, 1) (integers) or as it is (float)
fn sample_f32(data: &[u8], format: SampleFormat, offset: usize) -> f32 {
    match format {
        SampleFormat::I16 => f32::from(i16::from_le_bytes([data[offset], data[offset + 1]])) / 32_768.0,
        SampleFormat::I32 => {
            let v = i32::from_le_bytes([data[offset], data[offset + 1], data[offset + 2], data[offset + 3]]);
            (f64::from(v) / 2_147_483_648.0) as f32
        }
        SampleFormat::F32 => f32::from_le_bytes([data[offset], data[offset + 1], data[offset + 2], data[offset + 3]]),
    }
}

fn f32_to_i16(v: f32) -> i16 {
    // NaN converts to 0
    (v * 32_768.0).clamp(-32_768.0, 32_767.0) as i16
}

fn sample(data: &[u8], format: SampleFormat, offset: usize) -> i16 {
    match format {
        SampleFormat::I16 => i16::from_le_bytes([data[offset], data[offset + 1]]),
        SampleFormat::I32 => {
            let v = i32::from_le_bytes([data[offset], data[offset + 1], data[offset + 2], data[offset + 3]]);
            (v >> 16) as i16
        }
        SampleFormat::F32 => {
            f32_to_i16(f32::from_le_bytes([data[offset], data[offset + 1], data[offset + 2], data[offset + 3]]))
        }
    }
}

/// Frames of `format` that `data` holds whole
pub(crate) fn whole_frames(data: &[u8], format: Format) -> usize {
    match format.bytes_per_frame() {
        0 => 0,
        n => data.len() / n,
    }
}

/// How a source's channels become stereo: kept for the channel count and
/// mask it was made for, so the capture thread computes it only on a
/// change
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Downmix {
    channels: u16,
    mask: u32,
    gains: [[f32; MAX_INPUT]; 2],
}

impl Downmix {
    pub(crate) fn new(channels: u16, mask: u32) -> Downmix {
        Downmix { channels, mask, gains: speaker_layout::stereo_gains(usize::from(channels), mask) }
    }

    /// Made again if the source changed
    pub(crate) fn follow(&mut self, channels: u16, mask: u32) {
        if (self.channels, self.mask) != (channels, mask) {
            *self = Downmix::new(channels, mask);
        }
    }
}

/// Frame `index` of `data` as s16 stereo. `index` must be below
/// [`whole_frames`]; `mix` must be made for `format`'s channels.
pub(crate) fn frame(data: &[u8], format: Format, index: usize, mix: &Downmix) -> [i16; 2] {
    let bytes = format.sample_format.bytes_per_sample();
    let base = index * format.bytes_per_frame();
    match format.channels {
        1 => {
            let s = sample(data, format.sample_format, base);
            [s, s]
        }
        2 => [sample(data, format.sample_format, base), sample(data, format.sample_format, base + bytes)],
        n => {
            let mut ch = [0.0f32; MAX_INPUT];
            let used = usize::from(n).min(MAX_INPUT);
            for (c, v) in ch[..used].iter_mut().enumerate() {
                *v = sample_f32(data, format.sample_format, base + c * bytes);
            }
            let (l, r) = speaker_layout::apply(&mix.gains, &ch[..used]);
            [f32_to_i16(l), f32_to_i16(r)]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use speaker_layout::MINUS_3DB;

    fn fmt(channels: u16, sample_format: SampleFormat) -> Format {
        Format { sample_rate: 48_000, channels, sample_format }
    }

    fn all(data: &[u8], format: Format, mask: u32) -> Vec<[i16; 2]> {
        let mix = Downmix::new(format.channels, mask);
        (0..whole_frames(data, format)).map(|i| frame(data, format, i, &mix)).collect()
    }

    fn f32_bytes(v: &[f32]) -> Vec<u8> {
        v.iter().flat_map(|s| s.to_le_bytes()).collect()
    }

    #[test]
    fn i16_stereo_as_is() {
        let data: Vec<u8> = [1i16, -2, i16::MAX, i16::MIN].iter().flat_map(|s| s.to_le_bytes()).collect();
        assert_eq!(all(&data, fmt(2, SampleFormat::I16), 0), vec![[1, -2], [i16::MAX, i16::MIN]]);
        // Whatever the mask says
        assert_eq!(all(&data, fmt(2, SampleFormat::I16), 0x30), vec![[1, -2], [i16::MAX, i16::MIN]]);
    }

    #[test]
    fn i32_takes_the_top_bits() {
        let data: Vec<u8> =
            [0x1234_5678i32, -65_536, i32::MAX, i32::MIN].iter().flat_map(|s| s.to_le_bytes()).collect();
        assert_eq!(all(&data, fmt(2, SampleFormat::I32), 0), vec![[0x1234, -1], [i16::MAX, i16::MIN]]);
    }

    #[test]
    fn f32_scaled_and_saturated() {
        let data = f32_bytes(&[0.5, -0.5, 1.0, -1.0, 2.0, -2.0, f32::NAN, f32::INFINITY]);
        assert_eq!(
            all(&data, fmt(2, SampleFormat::F32), 0),
            vec![[16_384, -16_384], [32_767, -32_768], [32_767, -32_768], [0, 32_767]]
        );
    }

    #[test]
    fn mono_duplicated() {
        let data = f32_bytes(&[0.25, -1.0]);
        assert_eq!(all(&data, fmt(1, SampleFormat::F32), 0), vec![[8_192, 8_192], [-32_768, -32_768]]);
    }

    /// 5.1 and 7.1, by their masks, against the app's stereo downmix
    /// coefficients (speaker_layout::stereo_gains, which pipeline's tests
    /// pin to its own downmix)
    #[test]
    fn surround_is_mixed_down_by_the_mask() {
        let v = [0.1f32, 0.2, 0.3, 0.4, 0.05, 0.06, 0.07, 0.08];
        let expect = |l: f32, r: f32| [f32_to_i16(l), f32_to_i16(r)];
        // 5.1 (FL FR FC LFE BL BR) and 5.1 side (FL FR FC LFE SL SR): the same
        for mask in [0x3F, 0x60F, 0] {
            let got = all(&f32_bytes(&v[..6]), fmt(6, SampleFormat::F32), mask);
            let l = 0.1 + MINUS_3DB * 0.3 + 0.5 * 0.4 + MINUS_3DB * 0.05;
            let r = 0.2 + MINUS_3DB * 0.3 + 0.5 * 0.4 + MINUS_3DB * 0.06;
            assert_eq!(got, vec![expect(l, r)], "mask 0x{mask:x}");
        }
        // 7.1 (FL FR FC LFE BL BR SL SR)
        let got = all(&f32_bytes(&v), fmt(8, SampleFormat::F32), 0x63F);
        let l = 0.1 + MINUS_3DB * 0.3 + 0.5 * 0.4 + MINUS_3DB * (0.05 + 0.07);
        let r = 0.2 + MINUS_3DB * 0.3 + 0.5 * 0.4 + MINUS_3DB * (0.06 + 0.08);
        assert_eq!(got, vec![expect(l, r)]);
        // Four channels with a mask other than quad's (FL FR FC BC): each
        // channel by its speaker, not by its position
        let got = all(&f32_bytes(&[0.0, 0.0, 0.5, 0.4]), fmt(4, SampleFormat::F32), 0x107);
        assert_eq!(got, vec![expect(MINUS_3DB * 0.5 + 0.5 * 0.4, MINUS_3DB * 0.5 + 0.5 * 0.4)]);
        // Loud surround saturates, never wraps
        let got = all(&f32_bytes(&[1.0; 6]), fmt(6, SampleFormat::F32), 0x3F);
        assert_eq!(got, vec![[32_767, 32_767]]);
        // Integer surround the same as float
        let ints: Vec<u8> = v[..6].iter().flat_map(|x| ((x * 32_768.0) as i16).to_le_bytes()).collect();
        let a = all(&ints, fmt(6, SampleFormat::I16), 0x3F)[0];
        let b = all(&f32_bytes(&v[..6]), fmt(6, SampleFormat::F32), 0x3F)[0];
        assert!((i32::from(a[0]) - i32::from(b[0])).abs() <= 2 && (i32::from(a[1]) - i32::from(b[1])).abs() <= 2);
    }

    #[test]
    fn the_mix_follows_the_source() {
        let mut m = Downmix::new(2, 0);
        m.follow(6, 0x60F);
        assert_eq!(m, Downmix::new(6, 0x60F));
    }

    #[test]
    fn partial_and_empty() {
        // A trailing partial frame is not read; no channels means no frames
        assert_eq!(whole_frames(&[0u8; 7], fmt(2, SampleFormat::I16)), 1);
        assert_eq!(whole_frames(&[0u8; 8], fmt(0, SampleFormat::I16)), 0);
    }
}
