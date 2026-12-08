//! SSC: the Samsung Scalable Codec, in its 24-bit modes the Samsung Seamless
//! Codec (vendor 0x00000075 Samsung, codec 0x0103), the codec of Galaxy
//! phones and Galaxy Buds, encoded by the open-source SSC encoder (crate
//! `ssc-sys`, BSD-3-Clause; issue #700).
//!
//! The stream is stereo in frames of 864 samples per channel at every rate:
//! 44.1 or 48 kHz 16-bit, 48 kHz 24-bit ("HiFi") or 96 kHz 24-bit ("UHQ").
//! 44.1 and 48 kHz share one codec mode, 96 kHz has its own. A frame starts
//! with a 4-byte header that names its bit rate, and its size follows from
//! that: a sink takes the size from the header, so the bit rate may change
//! on every frame with nothing signalled. A media packet is an RTP header
//! and one or two frames back to back, with no media payload header. The RTP
//! timestamp counts the stream's packets from 1 (pipeline's packetizer).
//!
//! Bit rates as a Galaxy phone uses them:
//!
//! | Mode                | Best | Busier link | Frames per packet |
//! |---------------------|------|-------------|-------------------|
//! | 44.1 / 48 kHz, HiFi | 192  | 128, 88     | 1                 |
//! | the same, limited   | 128  | 88          | 1                 |
//! | UHQ 96 kHz          | 584  | 291, 152    | 1, 2, 2           |
//!
//! "Limited" is a sink without the unlimited-bit-rate flag in its codec
//! information ([`PeerParams::ssc_unlimited`]). The phone picks the step
//! from how busy its link is; here ABR does that from the send queue, and
//! without ABR the stream stays at the best step whose packet fits the
//! media payload. Not verified with Galaxy Buds: only with the decoder that
//! comes with the encoder.

use ssc_sys::{FRAME_SAMPLES, SscEnc};

use crate::abr::StallMemory;
use crate::{CodecKind, Encoded, Encoder, EncoderConfig, EncoderDetails, EncoderError, Pcm, PcmFormat};

/// PCM frames of one SSC frame, at every sample rate
pub const FRAME: usize = FRAME_SAMPLES;

/// (bit rate in bps, frames per media packet), lowest first: 44.1 / 48 kHz
const STEPS: [(u32, usize); 3] = [(88_000, 1), (128_000, 1), (192_000, 1)];
/// ... and 96 kHz
const STEPS_96K: [(u32, usize); 3] = [(152_000, 2), (291_000, 2), (584_000, 1)];
/// The best step for a sink without the unlimited-bit-rate flag (44.1 / 48 kHz)
const LIMITED_BITRATE: u32 = 128_000;

/// ABR runs every 100 ms (pipeline ABR_INTERVAL) with the send queue depth
/// in packets (9 to 20 ms each). A queue of this many packets lowers the
/// bit rate by one step ...
const ABR_DOWN_DEPTH: u32 = 3;
/// ... at most every 5 calls (~0.5 s)
const ABR_DOWN_CALLS: u32 = 5;
/// The bit rate goes up one step after this many calls (~3 s) with at most
/// one packet queued throughout
const ABR_UP_CALLS: u32 = 30;
const ABR_UP_DEPTH: u32 = 1;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Step {
    bitrate: u32,
    frame_bytes: usize,
    per_packet: usize,
}

impl Step {
    fn packet_bytes(&self) -> usize {
        self.frame_bytes * self.per_packet
    }
}

#[derive(Debug, Default)]
struct Abr {
    /// Calls since the last step down
    since_down: u32,
    /// Calls in a row with a drained queue
    calm: u32,
    stalls: StallMemory,
}

pub struct SscEncoder {
    enc: SscEnc,
    /// Channels of the input: mono is duplicated, the stream is stereo
    in_channels: usize,
    /// 24-bit input (as I32)
    wide: bool,
    /// The bit rates of this stream, lowest first: `steps[..count]`
    steps: [Step; 3],
    count: usize,
    /// The step encoded now, and the one to switch to at the next packet
    step: usize,
    target: usize,
    /// The first frame of a packet of two, until the second is encoded
    pending: Vec<u8>,
    pending_len: usize,
    /// Mono input repacked as stereo
    stereo16: Vec<i16>,
    stereo32: Vec<i32>,
    abr: Option<Abr>,
}

impl SscEncoder {
    pub fn new(config: &EncoderConfig) -> Result<SscEncoder, EncoderError> {
        let kind = CodecKind::Ssc;
        let unsupported = |what: String| EncoderError::Unsupported { codec: kind, what };
        let uhq = match config.sample_rate {
            44100 | 48000 => false,
            96000 => true,
            r => return Err(unsupported(format!("sample rate {r} Hz (44100, 48000 or 96000)"))),
        };
        if !matches!(config.channels, 1 | 2) {
            return Err(unsupported(format!("{} channels", config.channels)));
        }
        let wide = match (config.sample_rate, config.bits_per_sample) {
            (44100 | 48000, 16) => false,
            (48000 | 96000, 24) => true,
            (r, b) => return Err(unsupported(format!("{b}-bit PCM at {r} Hz"))),
        };

        // The steps whose packet fits the media payload
        let mut steps = [Step::default(); 3];
        let mut count = 0;
        for (bitrate, per_packet) in if uhq { STEPS_96K } else { STEPS } {
            if !uhq && !config.peer.ssc_unlimited && bitrate > LIMITED_BITRATE {
                continue;
            }
            let frame_bytes = ssc_sys::frame_bytes(config.sample_rate, bitrate)
                .ok_or_else(|| EncoderError::Init { codec: kind, what: format!("no frame size for {bitrate} bps") })?;
            let step = Step { bitrate, frame_bytes, per_packet };
            if step.packet_bytes() <= usize::from(config.mtu) {
                steps[count] = step;
                count += 1;
            } else {
                tracing::info!(
                    "SSC: {} kbps left out, its {}-byte packet does not fit the {}-byte media payload",
                    bitrate / 1000,
                    step.packet_bytes(),
                    config.mtu
                );
            }
        }
        if count == 0 {
            return Err(unsupported(format!("media MTU {}", config.mtu)));
        }

        let enc =
            SscEnc::new(config.sample_rate).map_err(|e| EncoderError::Init { codec: kind, what: e.to_string() })?;
        let top = count - 1;
        let mono = config.channels == 1;
        tracing::info!(
            "SSC: initialized (rate={}, {}-bit, ch=2{}, {} kbps in {}-byte frames, {} per packet, steps {:?} kbps, \
             unlimited={}, abr={})",
            config.sample_rate,
            config.bits_per_sample,
            if mono { " from mono" } else { "" },
            steps[top].bitrate / 1000,
            steps[top].frame_bytes,
            steps[top].per_packet,
            steps[..count].iter().map(|s| s.bitrate / 1000).collect::<Vec<_>>(),
            config.peer.ssc_unlimited,
            config.abr
        );
        Ok(SscEncoder {
            enc,
            in_channels: config.channels as usize,
            wide,
            steps,
            count,
            step: top,
            target: top,
            pending: vec![0; steps[..count].iter().map(|s| s.frame_bytes).max().unwrap_or(0)],
            pending_len: 0,
            stereo16: if mono && !wide { vec![0; FRAME * 2] } else { Vec::new() },
            stereo32: if mono && wide { vec![0; FRAME * 2] } else { Vec::new() },
            abr: config.abr.then(Abr::default),
        })
    }

    fn top(&self) -> usize {
        self.count - 1
    }

    /// The bit rate from the next packet on
    fn request(&mut self, step: usize, why: std::fmt::Arguments<'_>) {
        tracing::debug!(
            "SSC: {} -> {} kbps ({why})",
            self.steps[self.target].bitrate / 1000,
            self.steps[step].bitrate / 1000
        );
        self.target = step;
    }

    /// Encodes one frame at the current step into `out`
    fn encode_frame(&mut self, pcm: Pcm<'_>, to_pending: bool, out: &mut [u8]) -> Result<usize, EncoderError> {
        let bitrate = self.steps[self.step].bitrate;
        let mono = self.in_channels == 1;
        let out = if to_pending { &mut self.pending[..] } else { out };
        let n = match pcm {
            Pcm::I16(samples) if mono => {
                for (dst, &s) in self.stereo16.as_chunks_mut::<2>().0.iter_mut().zip(samples) {
                    *dst = [s, s];
                }
                self.enc.encode(&self.stereo16, bitrate, out)
            }
            Pcm::I16(samples) => self.enc.encode(samples, bitrate, out),
            Pcm::I32(samples) if mono => {
                for (dst, &s) in self.stereo32.as_chunks_mut::<2>().0.iter_mut().zip(samples) {
                    *dst = [s, s];
                }
                self.enc.encode_i32(&self.stereo32, bitrate, out)
            }
            Pcm::I32(samples) => self.enc.encode_i32(samples, bitrate, out),
        };
        n.map_err(|e| EncoderError::Encode { codec: CodecKind::Ssc, what: e.to_string() })
    }
}

impl Encoder for SscEncoder {
    fn kind(&self) -> CodecKind {
        CodecKind::Ssc
    }

    fn pcm_format(&self) -> PcmFormat {
        if self.wide { PcmFormat::I32 } else { PcmFormat::I16 }
    }

    /// One SSC frame per call: 9 ms at 96 kHz, 18 ms at 48 kHz, 19.6 ms at
    /// 44.1 kHz
    fn pcm_frames_per_encode(&self) -> usize {
        FRAME
    }

    fn max_output_bytes(&self) -> usize {
        self.steps[..self.count].iter().map(Step::packet_bytes).max().unwrap_or(0)
    }

    /// A whole media payload: one frame, or at the steps that send two per
    /// packet nothing for the first frame and both for the second
    fn encode(&mut self, pcm: Pcm<'_>, out: &mut [u8]) -> Result<Encoded, EncoderError> {
        match (pcm, self.wide) {
            (Pcm::I16(_), false) | (Pcm::I32(_), true) => {}
            _ => {
                let what = format!("input is not {}-bit PCM", if self.wide { 24 } else { 16 });
                return Err(EncoderError::Encode { codec: CodecKind::Ssc, what });
            }
        }
        let expected = FRAME * self.in_channels;
        if pcm.samples() != expected {
            return Err(EncoderError::InputLength { expected, got: pcm.samples() });
        }
        // The bit rate changes between packets, never inside one
        if self.pending_len == 0 {
            self.step = self.target;
        }
        let step = self.steps[self.step];
        if out.len() < step.packet_bytes() {
            return Err(EncoderError::OutputTooSmall { have: out.len(), need: step.packet_bytes() });
        }
        if step.per_packet == 1 {
            let n = self.encode_frame(pcm, false, out)?;
            return Ok(Encoded { bytes: n, frames: 1 });
        }
        if self.pending_len == 0 {
            self.pending_len = self.encode_frame(pcm, true, out)?;
            return Ok(Encoded::default());
        }
        let first = std::mem::take(&mut self.pending_len);
        out[..first].copy_from_slice(&self.pending[..first]);
        let n = self.encode_frame(pcm, false, &mut out[first..])?;
        Ok(Encoded { bytes: first + n, frames: 2 })
    }

    /// The codec's name for the bit rate (192 for a frame of 192 kbps at
    /// 44.1 kHz; the same frame at 48 kHz takes 9 % more on the air)
    fn bitrate_kbps(&self) -> u32 {
        self.steps[self.step].bitrate / 1000
    }

    fn abr_adjust(&mut self, queue_depth: u32) {
        let (current, top) = (self.target, self.top());
        let Some(abr) = self.abr.as_mut() else { return };
        abr.since_down = abr.since_down.saturating_add(1);
        abr.calm = if queue_depth <= ABR_UP_DEPTH { abr.calm + 1 } else { 0 };
        if queue_depth >= ABR_DOWN_DEPTH {
            if abr.since_down >= ABR_DOWN_CALLS && current > 0 {
                abr.since_down = 0;
                abr.calm = 0;
                abr.stalls.stepped_down("SSC", current as u8);
                self.request(current - 1, format_args!("queue {queue_depth}"));
            }
            return;
        }
        abr.stalls.tick("SSC", current as u8, abr.calm, ABR_UP_CALLS);
        if current >= top {
            return;
        }
        let wait = abr.stalls.wait(current as u8, current as u8 + 1, ABR_UP_CALLS);
        if abr.calm >= wait {
            abr.calm = 0;
            self.request(current + 1, format_args!("queue at most {ABR_UP_DEPTH} for {wait} rounds"));
        }
    }

    fn abr_active(&self) -> bool {
        self.abr.is_some()
    }

    /// Back to the best step, the codec's history cleared
    fn abr_reset(&mut self) {
        if let Some(abr) = self.abr.as_mut() {
            *abr = Abr::default();
            self.target = self.count - 1;
        }
        self.pending_len = 0;
        self.enc.reset();
    }

    fn reduce(&mut self, on: bool) -> bool {
        if self.abr.is_some() || self.count < 2 {
            return false;
        }
        let step = if on { 0 } else { self.top() };
        if step != self.target {
            self.request(step, format_args!("the link carries {}", if on { "less" } else { "enough again" }));
        }
        true
    }

    fn details(&self) -> EncoderDetails {
        EncoderDetails { frame_bytes: Some(self.steps[self.step].frame_bytes as u32), ..Default::default() }
    }
}

/// The bit rate (bps) a stream at `sample_rate` runs at on a clear link, for
/// a media payload that takes its packet
pub fn best_bitrate(sample_rate: u32, unlimited: bool) -> u32 {
    match sample_rate {
        96000 => STEPS_96K[2].0,
        _ if unlimited => STEPS[2].0,
        _ => LIMITED_BITRATE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PeerParams, Quality};

    fn config(sample_rate: u32, bits: u8, mtu: u16, unlimited: bool, abr: bool) -> EncoderConfig {
        EncoderConfig {
            sample_rate,
            channels: 2,
            quality: Quality::High,
            mtu,
            bits_per_sample: bits,
            abr,
            peer: PeerParams { ssc_unlimited: unlimited, ..Default::default() },
        }
    }

    fn kbps(e: &SscEncoder) -> Vec<u32> {
        e.steps[..e.count].iter().map(|s| s.bitrate / 1000).collect()
    }

    #[test]
    fn steps_by_mode_flag_and_payload() {
        let e = SscEncoder::new(&config(44100, 16, 660, true, false)).unwrap();
        assert_eq!((kbps(&e), e.bitrate_kbps(), e.max_output_bytes()), (vec![88, 128, 192], 192, 484));
        assert_eq!(e.pcm_format(), PcmFormat::I16);
        // Without the unlimited flag: 128 kbps at most
        let e = SscEncoder::new(&config(48000, 16, 660, false, false)).unwrap();
        assert_eq!((kbps(&e), e.bitrate_kbps()), (vec![88, 128], 128));
        // HiFi: 24-bit as I32
        let e = SscEncoder::new(&config(48000, 24, 660, true, false)).unwrap();
        assert_eq!((e.bitrate_kbps(), e.pcm_format()), (192, PcmFormat::I32));
        // UHQ: 584 kbps is one 660-byte frame, 291 kbps two of 330
        let e = SscEncoder::new(&config(96000, 24, 660, false, false)).unwrap();
        assert_eq!((kbps(&e), e.bitrate_kbps(), e.max_output_bytes()), (vec![152, 291, 584], 584, 660));
        // A payload below 660 bytes carries only 152 kbps (two frames of 174)
        let e = SscEncoder::new(&config(96000, 24, 659, true, false)).unwrap();
        assert_eq!((kbps(&e), e.max_output_bytes()), (vec![152], 348));
        assert_eq!(best_bitrate(96000, false), 584_000);
        assert_eq!((best_bitrate(44100, true), best_bitrate(48000, false)), (192_000, 128_000));
    }

    #[test]
    fn rejects_what_ssc_does_not_carry() {
        let unsupported = |c: EncoderConfig| matches!(SscEncoder::new(&c), Err(EncoderError::Unsupported { .. }));
        assert!(unsupported(config(88200, 24, 660, true, false)));
        assert!(unsupported(config(44100, 24, 660, true, false)));
        assert!(unsupported(config(96000, 16, 660, true, false)));
        assert!(unsupported(config(44100, 16, 200, true, false)));
        assert!(unsupported(EncoderConfig { channels: 3, ..config(44100, 16, 660, true, false) }));
    }

    #[test]
    fn two_frames_per_packet_at_the_lower_uhq_steps() {
        let mut e = SscEncoder::new(&config(96000, 24, 660, true, false)).unwrap();
        let pcm = vec![0i32; FRAME * 2];
        let mut out = vec![0u8; e.max_output_bytes()];
        assert_eq!(e.encode(Pcm::I32(&pcm), &mut out).unwrap(), Encoded { bytes: 660, frames: 1 });
        // The link carries less: 152 kbps, two 174-byte frames per packet
        assert!(e.reduce(true));
        assert_eq!(e.encode(Pcm::I32(&pcm), &mut out).unwrap(), Encoded::default());
        assert_eq!(e.bitrate_kbps(), 152);
        // Back to 584 kbps asked for inside a packet: its second frame first
        assert!(e.reduce(false));
        assert_eq!(e.encode(Pcm::I32(&pcm), &mut out).unwrap(), Encoded { bytes: 348, frames: 2 });
        assert_eq!((out[0], out[174]), (0xFF, 0xFF));
        assert_eq!(e.encode(Pcm::I32(&pcm), &mut out).unwrap(), Encoded { bytes: 660, frames: 1 });
        // Wrong input: the other format, a short frame, a short buffer
        assert!(e.encode(Pcm::I16(&[0; FRAME * 2]), &mut out).is_err());
        assert!(matches!(e.encode(Pcm::I32(&pcm[..10]), &mut out), Err(EncoderError::InputLength { .. })));
        assert!(matches!(e.encode(Pcm::I32(&pcm), &mut out[..100]), Err(EncoderError::OutputTooSmall { .. })));
    }

    #[test]
    fn mono_input_is_a_stereo_stream() {
        for (rate, bits) in [(44100, 16), (48000, 24)] {
            let mut e =
                SscEncoder::new(&EncoderConfig { channels: 1, ..config(rate, bits, 660, true, false) }).unwrap();
            let mut out = vec![0u8; e.max_output_bytes()];
            let r = if bits == 16 {
                e.encode(Pcm::I16(&[0; FRAME]), &mut out)
            } else {
                e.encode(Pcm::I32(&[0; FRAME]), &mut out)
            };
            assert_eq!(r.unwrap(), Encoded { bytes: 484, frames: 1 });
        }
    }

    #[test]
    fn abr_follows_the_send_queue() {
        let mut e = SscEncoder::new(&config(44100, 16, 660, true, true)).unwrap();
        assert!(e.abr_active());
        // ABR does the reducing itself
        assert!(!e.reduce(true));
        let pcm = [0i16; FRAME * 2];
        let mut out = vec![0u8; e.max_output_bytes()];
        let mut rate = |e: &mut SscEncoder| {
            e.encode(Pcm::I16(&pcm), &mut out).unwrap();
            e.bitrate_kbps()
        };
        // A backed-up queue: one step down every 5 calls, to the lowest
        for _ in 0..ABR_DOWN_CALLS {
            e.abr_adjust(ABR_DOWN_DEPTH);
        }
        assert_eq!(rate(&mut e), 128);
        for _ in 0..ABR_DOWN_CALLS * 3 {
            e.abr_adjust(ABR_DOWN_DEPTH);
        }
        assert_eq!(rate(&mut e), 88);
        // A drained queue: up again, never above the best step
        for _ in 0..crate::abr::STALL_MAX_TICKS * 4 {
            e.abr_adjust(0);
        }
        assert_eq!(rate(&mut e), 192);
        // A new link starts at the best step
        for _ in 0..ABR_DOWN_CALLS {
            e.abr_adjust(ABR_DOWN_DEPTH);
        }
        assert_eq!(rate(&mut e), 128);
        e.abr_reset();
        assert_eq!(rate(&mut e), 192);
        // Without ABR the queue changes nothing
        let mut fixed = SscEncoder::new(&config(44100, 16, 660, true, false)).unwrap();
        for _ in 0..100 {
            fixed.abr_adjust(10);
        }
        assert_eq!(rate(&mut fixed), 192);
    }
}
