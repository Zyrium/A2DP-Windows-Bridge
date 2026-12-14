//! The Samsung Scalable Codec (SSC) encoder: an open-source C99 encoder
//! (BSD-3-Clause, with parts adapted from libopus 1.1's CELT layer), built
//! from the git submodule extern/ssc-enc.
//!
//! [`ffi`] has hand-written declarations matching include/ssc_encoder.h.
//! [`SscEnc`] owns the encoder and checks slice lengths, so that callers
//! need no `unsafe`. Feature `decoder` adds [`SscDec`], the decoder copy the
//! encoder's own tests use, for round-trip tests.

use std::fmt;
use std::ptr::NonNull;

/// Samples per channel of one SSC frame, at every sample rate
pub const FRAME_SAMPLES: usize = 864;
/// The largest frame: 886 kbps in the 44.1 / 48 kHz mode
pub const MAX_FRAME_BYTES: usize = 2172;

/// Declarations from include/ssc_encoder.h
#[allow(non_camel_case_types)]
pub mod ffi {
    use std::ffi::{c_int, c_uint};
    use std::marker::{PhantomData, PhantomPinned};

    /// `ssc_encoder` (opaque)
    #[repr(C)]
    pub struct ssc_encoder {
        _data: (),
        _marker: PhantomData<(*mut u8, PhantomPinned)>,
    }

    pub const SSC_ENC_ERR_ARG: c_int = -1;
    pub const SSC_ENC_ERR_BITRATE: c_int = -2;
    pub const SSC_ENC_ERR_BUFFER: c_int = -3;
    pub const SSC_ENC_ERR_INTERNAL: c_int = -4;

    unsafe extern "C" {
        pub fn ssc_encoder_create(sample_rate: c_int) -> *mut ssc_encoder;
        pub fn ssc_encoder_destroy(enc: *mut ssc_encoder);
        pub fn ssc_encoder_reset(enc: *mut ssc_encoder);
        pub fn ssc_encoder_size() -> c_int;
        pub fn ssc_encoder_frame_bytes(sample_rate: c_int, bitrate: c_int) -> c_int;
        pub fn ssc_encoder_bitrate(bitrate_or_code: c_int) -> c_int;
        pub fn ssc_encode(
            enc: *mut ssc_encoder,
            pcm: *const i16,
            bitrate: c_int,
            flags: c_uint,
            out: *mut u8,
            max_bytes: c_int,
        ) -> c_int;
        pub fn ssc_encode_s32(
            enc: *mut ssc_encoder,
            pcm: *const i32,
            bits_per_sample: c_int,
            bitrate: c_int,
            flags: c_uint,
            out: *mut u8,
            max_bytes: c_int,
        ) -> c_int;
    }

    /// Declarations from tests/decoder/ssc_decoder.h
    #[cfg(feature = "decoder")]
    pub mod decoder {
        use std::ffi::c_int;
        use std::marker::{PhantomData, PhantomPinned};

        /// `ssc_decoder` (opaque)
        #[repr(C)]
        pub struct ssc_decoder {
            _data: (),
            _marker: PhantomData<(*mut u8, PhantomPinned)>,
        }

        unsafe extern "C" {
            pub fn ssc_decoder_create(sample_rate: c_int) -> *mut ssc_decoder;
            pub fn ssc_decoder_destroy(dec: *mut ssc_decoder);
            pub fn ssc_decode(dec: *mut ssc_decoder, frame: *const u8, len: c_int, pcm: *mut i16) -> c_int;
            pub fn ssc_frame_bytes(frame: *const u8, avail: c_int, sample_rate: c_int) -> c_int;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The encoder could not be created: a sample rate other than 44100 /
    /// 48000 / 96000, or out of memory
    Create,
    /// The input is not one frame of interleaved stereo samples
    InputLength,
    /// An `SSC_ENC_ERR_*` code
    Ssc(i32),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Error::Create => f.write_str("SSC encoder: unsupported sample rate or out of memory"),
            Error::InputLength => f.write_str("SSC encoder: the input is not one stereo frame"),
            Error::Ssc(code) => {
                let what = match code {
                    ffi::SSC_ENC_ERR_ARG => "bad argument",
                    ffi::SSC_ENC_ERR_BITRATE => "unsupported bit rate",
                    ffi::SSC_ENC_ERR_BUFFER => "output buffer too small",
                    ffi::SSC_ENC_ERR_INTERNAL => "internal error",
                    _ => "failure",
                };
                write!(f, "SSC encoder: {what} ({code})")
            }
        }
    }
}

impl std::error::Error for Error {}

fn check(ret: i32) -> Result<usize, Error> {
    usize::try_from(ret).map_err(|_| Error::Ssc(ret))
}

/// An SSC encoder (ssc_encoder_create), freed on drop
pub struct SscEnc {
    handle: NonNull<ffi::ssc_encoder>,
}

// SAFETY: the encoder is plain heap memory owned by this value, with no
// thread affinity or global state; moving it to another thread is fine. It
// is not Sync; &mut self on every mutating call keeps calls on one thread at
// a time.
unsafe impl Send for SscEnc {}

impl SscEnc {
    /// An encoder for 44100, 48000 (the same codec mode) or 96000 Hz
    pub fn new(sample_rate: u32) -> Result<SscEnc, Error> {
        let rate = i32::try_from(sample_rate).map_err(|_| Error::Create)?;
        // SAFETY: plain argument; returns an owned encoder or NULL
        let raw = unsafe { ffi::ssc_encoder_create(rate) };
        NonNull::new(raw).map(|handle| SscEnc { handle }).ok_or(Error::Create)
    }

    /// Encodes one frame of [`FRAME_SAMPLES`] interleaved stereo samples at
    /// `bitrate` (bps, one of the codec's 14; it may change on every frame).
    /// Returns the bytes written: the whole frame, 4-byte header included.
    pub fn encode(&mut self, pcm: &[i16], bitrate: u32, out: &mut [u8]) -> Result<usize, Error> {
        if pcm.len() != FRAME_SAMPLES * 2 {
            return Err(Error::InputLength);
        }
        // SAFETY: the encoder is valid (owned by self). It reads
        // FRAME_SAMPLES * 2 samples from pcm (length checked above) and
        // writes a frame to out only after checking it fits max_bytes.
        check(unsafe {
            ffi::ssc_encode(self.handle.as_ptr(), pcm.as_ptr(), bitrate as i32, 0, out.as_mut_ptr(), len_arg(out))
        })
    }

    /// [`Self::encode`] for samples wider than 16 bits: 32-bit signed,
    /// MSB-aligned (the encoder keeps the top 24 bits)
    pub fn encode_i32(&mut self, pcm: &[i32], bitrate: u32, out: &mut [u8]) -> Result<usize, Error> {
        if pcm.len() != FRAME_SAMPLES * 2 {
            return Err(Error::InputLength);
        }
        // SAFETY: as encode; 32 significant bits is within the 16..=32 the
        // encoder takes
        check(unsafe {
            ffi::ssc_encode_s32(
                self.handle.as_ptr(),
                pcm.as_ptr(),
                32,
                bitrate as i32,
                0,
                out.as_mut_ptr(),
                len_arg(out),
            )
        })
    }

    /// Clears the history and restarts the frame sequence counter
    pub fn reset(&mut self) {
        // SAFETY: the encoder is valid (owned by self)
        unsafe { ffi::ssc_encoder_reset(self.handle.as_ptr()) }
    }
}

impl Drop for SscEnc {
    fn drop(&mut self) {
        // SAFETY: the encoder came from ssc_encoder_create and is owned by
        // self; nothing uses it after this
        unsafe { ffi::ssc_encoder_destroy(self.handle.as_ptr()) }
    }
}

fn len_arg(out: &[u8]) -> i32 {
    out.len().min(i32::MAX as usize) as i32
}

/// Bytes of one frame, header included, at `bitrate` (bps) in the codec mode
/// of `sample_rate`; None for a bit rate or sample rate the codec has not
pub fn frame_bytes(sample_rate: u32, bitrate: u32) -> Option<usize> {
    let (rate, bitrate) = (i32::try_from(sample_rate).ok()?, i32::try_from(bitrate).ok()?);
    // SAFETY: plain arguments, a table lookup
    let n = unsafe { ffi::ssc_encoder_frame_bytes(rate, bitrate) };
    usize::try_from(n).ok().filter(|&n| n > 0)
}

/// Bytes one encoder allocates (ssc_encoder_size)
pub fn encoder_size() -> usize {
    // SAFETY: no arguments, returns a constant
    usize::try_from(unsafe { ffi::ssc_encoder_size() }).unwrap_or(0)
}

/// An SSC decoder (the copy in extern/ssc-enc/tests/decoder), freed on drop
#[cfg(feature = "decoder")]
pub struct SscDec {
    handle: NonNull<ffi::decoder::ssc_decoder>,
    sample_rate: i32,
}

// SAFETY: as SscEnc: the decoder's state is a heap block owned by this
// value (the decoder keeps no global state), so it may move to another
// thread; &mut self keeps calls on one thread at a time
#[cfg(feature = "decoder")]
unsafe impl Send for SscDec {}

#[cfg(feature = "decoder")]
impl SscDec {
    /// A decoder for 44100, 48000 or 96000 Hz; None for another rate
    pub fn new(sample_rate: u32) -> Option<SscDec> {
        let sample_rate = i32::try_from(sample_rate).ok()?;
        // SAFETY: plain argument; returns an owned decoder or NULL
        let raw = unsafe { ffi::decoder::ssc_decoder_create(sample_rate) };
        NonNull::new(raw).map(|handle| SscDec { handle, sample_rate })
    }

    /// Bytes of the frame at the start of `data`, from its header; None for
    /// an invalid header
    pub fn frame_bytes(&self, data: &[u8]) -> Option<usize> {
        // SAFETY: the decoder reads at most `avail` bytes of data
        let n = unsafe { ffi::decoder::ssc_frame_bytes(data.as_ptr(), len_arg(data), self.sample_rate) };
        usize::try_from(n).ok().filter(|&n| n > 0)
    }

    /// Decodes one frame into [`FRAME_SAMPLES`] interleaved stereo samples;
    /// false for a frame the decoder refuses (`pcm` is then silence)
    pub fn decode(&mut self, frame: &[u8], pcm: &mut [i16; FRAME_SAMPLES * 2]) -> bool {
        // SAFETY: the decoder is valid (owned by self); it reads frame.len()
        // bytes and writes FRAME_SAMPLES * 2 samples, the length of pcm
        let n =
            unsafe { ffi::decoder::ssc_decode(self.handle.as_ptr(), frame.as_ptr(), len_arg(frame), pcm.as_mut_ptr()) };
        n == FRAME_SAMPLES as i32
    }
}

#[cfg(feature = "decoder")]
impl Drop for SscDec {
    fn drop(&mut self) {
        // SAFETY: the decoder came from ssc_decoder_create and is owned by
        // self
        unsafe { ffi::decoder::ssc_decoder_destroy(self.handle.as_ptr()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_sizes_are_the_codecs() {
        // 44.1 and 48 kHz share one mode
        assert_eq!(frame_bytes(44100, 192_000), Some(484));
        assert_eq!(frame_bytes(48000, 192_000), Some(484));
        assert_eq!(frame_bytes(44100, 88_000), Some(224));
        assert_eq!(frame_bytes(44100, 886_000), Some(MAX_FRAME_BYTES));
        assert_eq!(frame_bytes(96000, 584_000), Some(660));
        assert_eq!(frame_bytes(96000, 152_000), Some(174));
        assert_eq!(frame_bytes(44100, 200_000), None);
        assert_eq!(frame_bytes(32000, 192_000), None);
        assert!(encoder_size() > 0);
    }

    #[test]
    fn creates_only_the_codecs_rates() {
        for rate in [44100, 48000, 96000] {
            assert!(SscEnc::new(rate).is_ok(), "{rate}");
        }
        for rate in [0, 32000, 88200, 192_000] {
            assert_eq!(SscEnc::new(rate).err(), Some(Error::Create), "{rate}");
        }
    }

    #[test]
    fn encodes_whole_frames_only() {
        let mut enc = SscEnc::new(44100).unwrap();
        let pcm = [0i16; FRAME_SAMPLES * 2];
        let mut out = [0u8; MAX_FRAME_BYTES];
        assert_eq!(enc.encode(&pcm, 192_000, &mut out), Ok(484));
        // The header: FF Fx, then the bit rate's code in the low bits
        assert_eq!(out[0], 0xFF);
        assert_eq!(enc.encode(&pcm, 88_000, &mut out), Ok(224));
        // A short input is rejected, not over-read; so is a short output
        assert_eq!(enc.encode(&pcm[..100], 192_000, &mut out), Err(Error::InputLength));
        assert_eq!(enc.encode(&pcm, 192_000, &mut out[..100]), Err(Error::Ssc(ffi::SSC_ENC_ERR_BUFFER)));
        assert_eq!(enc.encode(&pcm, 200_000, &mut out), Err(Error::Ssc(ffi::SSC_ENC_ERR_BITRATE)));
        let wide = [0i32; FRAME_SAMPLES * 2];
        assert_eq!(enc.encode_i32(&wide, 192_000, &mut out), Ok(484));
        assert_eq!(enc.encode_i32(&wide[..2], 192_000, &mut out), Err(Error::InputLength));
        enc.reset();
        assert_eq!(enc.encode(&pcm, 192_000, &mut out), Ok(484));
    }

    #[cfg(feature = "decoder")]
    #[test]
    fn round_trip() {
        for (rate, bitrate, wide) in [(44100, 192_000, false), (48000, 192_000, true), (96000, 584_000, true)] {
            let mut enc = SscEnc::new(rate).unwrap();
            let mut dec = SscDec::new(rate).unwrap();
            let tone = |i: usize| {
                (f64::sin(i as f64 * 2.0 * std::f64::consts::PI * 1000.0 / f64::from(rate)) * 16000.0) as i16
            };
            let mut frame = [0u8; MAX_FRAME_BYTES];
            let mut out = [0i16; FRAME_SAMPLES * 2];
            let mut peak = 0;
            for f in 0..10 {
                let pcm: Vec<i16> = (0..FRAME_SAMPLES).flat_map(|i| [tone(f * FRAME_SAMPLES + i); 2]).collect();
                let n = if wide {
                    let pcm: Vec<i32> = pcm.iter().map(|&s| i32::from(s) << 16).collect();
                    enc.encode_i32(&pcm, bitrate, &mut frame).unwrap()
                } else {
                    enc.encode(&pcm, bitrate, &mut frame).unwrap()
                };
                assert_eq!(Some(n), frame_bytes(rate, bitrate));
                assert_eq!(dec.frame_bytes(&frame[..n]), Some(n));
                assert!(dec.decode(&frame[..n], &mut out), "{rate} Hz frame {f}");
                peak = out.iter().map(|s| s.unsigned_abs()).max().unwrap();
            }
            assert!((14000..18000).contains(&peak), "{rate} Hz: {peak}");
        }
    }
}
