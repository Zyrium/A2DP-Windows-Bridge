//! The A2DP sink tool's receive side (developer mode): what a phone or
//! another PC sends to BlueCaster, depacketized and decoded into
//! interleaved 16-bit stereo PCM.
//!
//! Each codec's packets as Android, PipeWire and BlueCaster's own source
//! send them (tools/a2dp_decode reads the same):
//!
//! | Codec | RTP | Media payload |
//! |:--|:--|:--|
//! | SBC, SBC XQ | yes | 1-byte header (frame count), SBC frames |
//! | FastStream | no | SBC frames, each padded to an even length |
//! | AAC | yes | LATM (MCP1, the StreamMuxConfig in band) |
//! | aptX, aptX LL | no | aptX (4 bytes per 4 stereo samples) |
//! | aptX HD | yes | aptX HD (6 bytes per 4 stereo samples) |
//! | Opus, Opus 05 | yes | 1-byte header (frame count 1), one Opus packet |
//! | SSC | yes | one or two frames, each with its own header |
//!
//! LDAC, LHDC V5 and aptX Adaptive are not here: there is no decoder for
//! them, and the tool offers no endpoint for them.

use codec::CodecKind;

mod format;

pub use format::{StreamFormat, stream_format};

/// What [`Decoder`] counted so far
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DecodeStats {
    pub packets: u64,
    /// Codec frames decoded
    pub frames: u64,
    /// Samples per channel decoded
    pub samples: u64,
    /// Packets missing between two that arrived (RTP sequence numbers;
    /// codecs without RTP: none counted)
    pub lost: u64,
    /// Packets or frames the decoder refused
    pub errors: u64,
    /// Media payload bytes
    pub bytes: u64,
}

enum Inner {
    Sbc(btstack_sys::sbc_decoder::SbcDecoder),
    Aac(fdkaac_sys::Decoder),
    Aptx(openaptx_sys::AptxContext),
    Opus(opus_sys::OpusDec),
    Ssc(ssc_sys::SscDec),
}

/// Decodes one configured stream
pub struct Decoder {
    format: StreamFormat,
    inner: Inner,
    last_seq: Option<u16>,
    stats: DecodeStats,
    /// Decoder output before it becomes stereo
    pcm: Vec<i16>,
    aptx_out: Vec<u8>,
}

/// The largest Opus frame: 120 ms at 48 kHz
const OPUS_MAX_SAMPLES: usize = 5760;
/// AAC-LC: 1024 samples, up to 2 channels (a generous buffer for others)
const AAC_MAX_SAMPLES: usize = 8 * 2048;

impl Decoder {
    pub fn new(format: &StreamFormat) -> Result<Decoder, String> {
        let inner = match format.kind {
            CodecKind::Sbc | CodecKind::SbcXq | CodecKind::FastStream => {
                Inner::Sbc(btstack_sys::sbc_decoder::SbcDecoder::new(u32::from(format.channels)))
            }
            CodecKind::Aac => Inner::Aac(
                fdkaac_sys::Decoder::open(fdkaac_sys::ffi::TT_MP4_LATM_MCP1, 1)
                    .ok_or("the AAC decoder did not open")?,
            ),
            CodecKind::Aptx | CodecKind::AptxLl | CodecKind::AptxHd => Inner::Aptx(
                openaptx_sys::AptxContext::new(format.kind == CodecKind::AptxHd)
                    .ok_or("the aptX decoder did not open")?,
            ),
            CodecKind::Opus | CodecKind::Opus05 => Inner::Opus(
                opus_sys::OpusDec::new(48_000, u32::from(format.channels))
                    .map_err(|e| format!("the Opus decoder did not open ({e})"))?,
            ),
            CodecKind::Ssc => Inner::Ssc(
                ssc_sys::SscDec::new(format.rate).ok_or_else(|| format!("no SSC decoder for {} Hz", format.rate))?,
            ),
            other => return Err(format!("{other} has no decoder")),
        };
        Ok(Decoder {
            format: format.clone(),
            inner,
            last_seq: None,
            stats: DecodeStats::default(),
            pcm: Vec::new(),
            aptx_out: Vec::new(),
        })
    }

    pub fn format(&self) -> &StreamFormat {
        &self.format
    }

    pub fn stats(&self) -> DecodeStats {
        self.stats
    }

    /// Decodes one media packet as it arrived; appends interleaved stereo
    /// samples at [`StreamFormat::rate`] to `out`
    pub fn decode(&mut self, packet: &[u8], out: &mut Vec<i16>) {
        self.stats.packets += 1;
        let payload = if self.format.has_rtp() {
            match rtp_payload(packet) {
                Some((seq, payload)) => {
                    if let Some(last) = self.last_seq {
                        let gap = seq.wrapping_sub(last).wrapping_sub(1);
                        // A large jump is a restart, not a loss
                        if gap > 0 && gap < 1000 {
                            self.stats.lost += u64::from(gap);
                        }
                    }
                    self.last_seq = Some(seq);
                    payload
                }
                None => {
                    self.stats.errors += 1;
                    return;
                }
            }
        } else {
            packet
        };
        self.stats.bytes += payload.len() as u64;
        match self.format.kind {
            CodecKind::Sbc | CodecKind::SbcXq => self.decode_sbc(payload, out),
            CodecKind::FastStream => self.decode_faststream(payload, out),
            CodecKind::Aac => self.decode_aac(payload, out),
            CodecKind::Aptx | CodecKind::AptxLl | CodecKind::AptxHd => self.decode_aptx(payload, out),
            CodecKind::Opus | CodecKind::Opus05 => self.decode_opus(payload, out),
            CodecKind::Ssc => self.decode_ssc(payload, out),
            _ => {}
        }
    }

    fn decode_sbc(&mut self, payload: &[u8], out: &mut Vec<i16>) {
        // The media payload header: fragmented (bit 7) is not used by any
        // source this tool knows
        let Some((&header, mut frames)) = payload.split_first() else { return };
        if header & 0x80 != 0 {
            self.stats.errors += 1;
            return;
        }
        while !frames.is_empty() {
            match self.sbc_frame(frames, out) {
                Some(n) => frames = &frames[n..],
                None => break,
            }
        }
    }

    /// One SBC frame at the start of `data` into `out`; its length
    fn sbc_frame(&mut self, data: &[u8], out: &mut Vec<i16>) -> Option<usize> {
        let Inner::Sbc(dec) = &mut self.inner else { return None };
        let mut pcm = [0i16; btstack_sys::sbc_decoder::SBC_MAX_FRAME_SAMPLES];
        match dec.decode(data, &mut pcm) {
            Ok(f) => {
                let ch = f.channels.max(1) as usize;
                emit(&mut self.stats, &pcm[..f.samples * ch], ch, out);
                Some(f.bytes)
            }
            Err(_) => {
                self.stats.errors += 1;
                None
            }
        }
    }

    /// FastStream: SBC frames without a header, each padded with a zero
    /// byte to an even length
    fn decode_faststream(&mut self, mut payload: &[u8], out: &mut Vec<i16>) {
        while !payload.is_empty() {
            let Some(n) = self.sbc_frame(payload, out) else { break };
            let padded = if n % 2 == 1 && payload.get(n) == Some(&0) { n + 1 } else { n };
            payload = &payload[padded.min(payload.len())..];
        }
    }

    fn decode_aac(&mut self, payload: &[u8], out: &mut Vec<i16>) {
        let Decoder { inner: Inner::Aac(dec), stats, pcm, .. } = self else { return };
        if dec.fill(payload).is_err() {
            stats.errors += 1;
            return;
        }
        pcm.resize(AAC_MAX_SAMPLES, 0);
        loop {
            match dec.decode_frame(pcm, 0) {
                Ok(()) => {
                    let Some(info) = dec.stream_info() else { break };
                    let (n, ch) = (info.frame_size.max(0) as usize, info.num_channels.max(1) as usize);
                    emit(stats, &pcm[..(n * ch).min(pcm.len())], ch, out);
                }
                Err(e) if e.0 == fdkaac_sys::ffi::AAC_DEC_NOT_ENOUGH_BITS => break,
                Err(_) => {
                    // Before the first StreamMuxConfig nothing decodes: not
                    // counted as an error then
                    if stats.frames > 0 {
                        stats.errors += 1;
                    }
                    break;
                }
            }
        }
    }

    fn decode_aptx(&mut self, payload: &[u8], out: &mut Vec<i16>) {
        let Decoder { inner: Inner::Aptx(dec), stats, pcm, aptx_out, .. } = self else { return };
        let group = openaptx_sys::encoded_group_bytes(dec.is_hd());
        // Whole groups only. aptX HD: a remainder is taken off the start, as
        // a source that puts a byte in front of its frames sends it (a USB
        // dongle: 0x00, then 576 bytes); trimmed off the end, every group
        // after it would be shifted and fail the parity check. aptX and aptX
        // LL (no RTP header): no such source is known, so the end as before.
        let remainder = payload.len() % group;
        let mut input = if dec.is_hd() { &payload[remainder..] } else { &payload[..payload.len() - remainder] };
        if input.is_empty() {
            return;
        }
        aptx_out.resize((input.len() / group + 1) * openaptx_sys::PCM_GROUP_BYTES, 0);
        let mut written_total = 0;
        while !input.is_empty() {
            let (consumed, written) = dec.decode(input, &mut aptx_out[written_total..]);
            written_total += written;
            if consumed >= input.len() {
                break;
            }
            // A parity error: start again after the group that failed
            stats.errors += 1;
            dec.reset();
            input = &input[(consumed + group).min(input.len())..];
        }
        // Packed 24-bit little-endian, left then right: the upper 16 bits
        pcm.clear();
        pcm.extend(aptx_out[..written_total].as_chunks::<3>().0.iter().map(|s| i16::from_le_bytes([s[1], s[2]])));
        if pcm.len() >= 2 {
            emit(stats, pcm, 2, out);
        }
    }

    fn decode_opus(&mut self, payload: &[u8], out: &mut Vec<i16>) {
        let ch = usize::from(self.format.channels.max(1));
        let Decoder { inner: Inner::Opus(dec), stats, pcm, .. } = self else { return };
        // 1-byte header: fragmentation bits 7..5 (not used), frame count
        let Some((&header, packet)) = payload.split_first() else { return };
        if header & 0xE0 != 0 || packet.is_empty() {
            stats.errors += 1;
            return;
        }
        pcm.resize(OPUS_MAX_SAMPLES * ch, 0);
        match dec.decode(packet, pcm) {
            Ok(n) => emit(stats, &pcm[..n * ch], ch, out),
            Err(_) => stats.errors += 1,
        }
    }

    fn decode_ssc(&mut self, mut payload: &[u8], out: &mut Vec<i16>) {
        let Decoder { inner: Inner::Ssc(dec), stats, .. } = self else { return };
        let mut pcm = [0i16; ssc_sys::FRAME_SAMPLES * 2];
        while !payload.is_empty() {
            let Some(n) = dec.frame_bytes(payload).filter(|&n| n <= payload.len()) else {
                stats.errors += 1;
                return;
            };
            if !dec.decode(&payload[..n], &mut pcm) {
                stats.errors += 1;
                return;
            }
            emit(stats, &pcm, 2, out);
            payload = &payload[n..];
        }
    }
}

/// One decoded frame (`channels` interleaved) into `out` as stereo
fn emit(stats: &mut DecodeStats, pcm: &[i16], channels: usize, out: &mut Vec<i16>) {
    stereo_into(pcm, channels, out);
    stats.samples += (pcm.len() / channels.max(1)) as u64;
    stats.frames += 1;
}

/// The RTP header's sequence number and the payload after the header
/// (CSRCs, extension and padding taken off)
pub fn rtp_payload(p: &[u8]) -> Option<(u16, &[u8])> {
    if p.len() < 12 || p[0] >> 6 != 2 {
        return None;
    }
    let mut header = 12 + 4 * usize::from(p[0] & 0x0F);
    if p[0] & 0x10 != 0 {
        let ext = p.get(header + 2..header + 4)?;
        header += 4 + 4 * usize::from(u16::from_be_bytes([ext[0], ext[1]]));
    }
    let padding = if p[0] & 0x20 != 0 { usize::from(*p.last()?) } else { 0 };
    if header + padding > p.len() {
        return None;
    }
    Some((u16::from_be_bytes([p[2], p[3]]), &p[header..p.len() - padding]))
}

/// Interleaved samples of `channels` into stereo: mono to both sides, the
/// first two of more
fn stereo_into(pcm: &[i16], channels: usize, out: &mut Vec<i16>) {
    match channels {
        0 => {}
        1 => out.extend(pcm.iter().flat_map(|&s| [s, s])),
        2 => out.extend_from_slice(pcm),
        n => out.extend(pcm.chunks_exact(n).flat_map(|f| [f[0], f[1]])),
    }
}

#[cfg(test)]
mod tests;
