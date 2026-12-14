use super::*;
use codec::sbc::{Allocation, ChannelMode, SbcConfig, SbcFrameEncoder};

/// A stereo tone: `left` Hz on the left, `right` Hz on the right
fn tone(frames: usize, rate: u32, left: f64, right: f64) -> Vec<i16> {
    (0..frames)
        .flat_map(|i| {
            let t = i as f64 / f64::from(rate);
            [left, right].map(|f| ((t * f * std::f64::consts::TAU).sin() * 12_000.0) as i16)
        })
        .collect()
}

/// The strongest of `candidates` (Hz) in one channel of interleaved stereo
fn strongest(pcm: &[i16], channel: usize, rate: u32, candidates: &[f64]) -> f64 {
    let x: Vec<f64> = pcm.as_chunks::<2>().0.iter().map(|f| f64::from(f[channel])).collect();
    let power = |freq: f64| {
        let w = std::f64::consts::TAU * freq / f64::from(rate);
        let (mut re, mut im) = (0.0, 0.0);
        for (n, &v) in x.iter().enumerate() {
            re += v * (w * n as f64).cos();
            im -= v * (w * n as f64).sin();
        }
        re * re + im * im
    };
    candidates.iter().copied().max_by(|a, b| power(*a).total_cmp(&power(*b))).unwrap()
}

fn rtp(seq: u16, payload: &[u8]) -> Vec<u8> {
    let mut p = vec![0x80, 0x60];
    p.extend_from_slice(&seq.to_be_bytes());
    p.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]);
    p.extend_from_slice(payload);
    p
}

#[test]
fn rtp_header_with_csrc_extension_and_padding() {
    assert_eq!(rtp_payload(&rtp(7, &[1, 2, 3])), Some((7, &[1u8, 2, 3][..])));
    // One CSRC, an extension of one word, two bytes of padding
    let p = [0xB1, 0x60, 0, 9, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 0xBE, 0xDE, 0, 1, 2, 2, 2, 2, 5, 6, 0, 2];
    assert_eq!(rtp_payload(&p), Some((9, &[5u8, 6][..])));
    assert_eq!(rtp_payload(&[0x40; 12]), None);
    assert_eq!(rtp_payload(&[0x80; 5]), None);
}

#[test]
fn vendor_formats() {
    let aptx = stream_format(CodecKind::Aptx, 0, 0, &[0x4F, 0, 0, 0, 1, 0, 0x12]).unwrap();
    assert_eq!((aptx.rate, aptx.channels, aptx.has_rtp()), (48_000, 2, false));
    let hd = stream_format(CodecKind::AptxHd, 0, 0, &[0xD7, 0, 0, 0, 0x24, 0, 0x22, 0, 0, 0, 0]).unwrap();
    assert_eq!((hd.rate, hd.has_rtp()), (44_100, true));
    let opus = stream_format(CodecKind::Opus, 0, 0, &[0xE0, 0, 0, 0, 1, 0, 0x92]).unwrap();
    assert_eq!((opus.rate, opus.channels), (48_000, 2));
    let fs = stream_format(CodecKind::FastStream, 0, 0, &[0x0A, 0, 0, 0, 1, 0, 1, 0x02]).unwrap();
    assert_eq!((fs.rate, fs.has_rtp()), (44_100, false));
    let ssc = stream_format(CodecKind::Ssc, 0, 0, &[0x75, 0, 0, 0, 3, 1, 0x02]).unwrap();
    assert_eq!(ssc.rate, 96_000);
    // Another codec's information, no rate
    assert!(stream_format(CodecKind::Aptx, 0, 0, &[0xD7, 0, 0, 0, 0x24, 0, 0x22]).is_err());
    assert!(stream_format(CodecKind::Aptx, 0, 0, &[0x4F, 0, 0, 0, 1, 0, 0x02]).is_err());
    assert!(stream_format(CodecKind::Ldac, 0, 0, &[0x2D, 1, 0, 0, 0xAA, 0, 0x10, 1]).is_err());
}

#[test]
fn sbc_packets_decode_to_the_tone_and_count_losses() {
    let config = SbcConfig {
        sample_rate: 48_000,
        channel_mode: ChannelMode::JointStereo,
        blocks: 16,
        subbands: 8,
        allocation: Allocation::Loudness,
        bitpool: 53,
    };
    let mut enc = SbcFrameEncoder::new(config).unwrap();
    let pcm = tone(48_000 / 2, 48_000, 1000.0, 1500.0);
    let format = stream_format(CodecKind::Sbc, 48_000, 2, &[]).unwrap();
    let mut dec = Decoder::new(&format).unwrap();
    let mut out = Vec::new();
    let mut frame = vec![0u8; enc.max_frame_len()];
    for (i, chunk) in pcm.chunks_exact(enc.pcm_samples() * 5).enumerate() {
        // Five frames per packet, packet 3 lost
        let mut payload = vec![5u8];
        for f in chunk.chunks_exact(enc.pcm_samples()) {
            let n = enc.encode(f, &mut frame).unwrap();
            payload.extend_from_slice(&frame[..n]);
        }
        if i != 3 {
            dec.decode(&rtp(100 + i as u16, &payload), &mut out);
        }
    }
    let s = dec.stats();
    assert_eq!((s.lost, s.errors), (1, 0), "{s:?}");
    assert!(s.frames > 50);
    assert_eq!(out.len() as u64, s.samples * 2);
    assert_eq!(strongest(&out[4096..], 0, 48_000, &[1000.0, 1500.0]), 1000.0);
    assert_eq!(strongest(&out[4096..], 1, 48_000, &[1000.0, 1500.0]), 1500.0);
}

#[test]
fn opus_packets_decode_to_the_tone() {
    let mut enc = opus_sys::OpusEnc::new(48_000, 2, opus_sys::ffi::OPUS_APPLICATION_AUDIO).unwrap();
    let pcm = tone(48_000 / 2, 48_000, 1000.0, 1500.0);
    let format = stream_format(CodecKind::Opus, 0, 0, &[0xE0, 0, 0, 0, 1, 0, 0x92]).unwrap();
    let mut dec = Decoder::new(&format).unwrap();
    let mut out = Vec::new();
    let mut buf = vec![0u8; 1500];
    for (i, f) in pcm.as_chunks::<{ 960 * 2 }>().0.iter().enumerate() {
        let n = enc.encode(f, &mut buf).unwrap();
        let mut payload = vec![1u8];
        payload.extend_from_slice(&buf[..n]);
        dec.decode(&rtp(i as u16, &payload), &mut out);
    }
    assert_eq!(dec.stats().errors, 0);
    assert_eq!(out.len(), pcm.len());
    assert_eq!(strongest(&out[9600..], 0, 48_000, &[1000.0, 1500.0]), 1000.0);
    assert_eq!(strongest(&out[9600..], 1, 48_000, &[1000.0, 1500.0]), 1500.0);
}

#[test]
fn mono_becomes_both_sides() {
    let mut out = Vec::new();
    stereo_into(&[1, 2, 3], 1, &mut out);
    assert_eq!(out, [1, 1, 2, 2, 3, 3]);
    out.clear();
    stereo_into(&[1, 2, 3, 4, 5, 6], 3, &mut out);
    assert_eq!(out, [1, 2, 4, 5]);
}

#[test]
fn a_codec_without_a_decoder_has_none() {
    let format = StreamFormat { kind: CodecKind::Ldac, rate: 48_000, channels: 2, description: String::new() };
    assert!(Decoder::new(&format).is_err());
}

/// aptX HD packets of 96 groups (576 bytes) of the test tone, as RTP
/// packets, each with `lead` in front of its frames
fn aptx_hd_packets(lead: &[u8]) -> Vec<Vec<u8>> {
    let mut enc = openaptx_sys::AptxContext::new(true).unwrap();
    let pcm = tone(48_000 / 2, 48_000, 1000.0, 1500.0);
    // Packed 24-bit little-endian, left then right
    let packed: Vec<u8> = pcm.iter().flat_map(|&s| [0, (s & 0xFF) as u8, (s >> 8) as u8]).collect();
    let mut packets = Vec::new();
    let mut out = vec![0u8; 576];
    for (i, chunk) in packed.as_chunks::<{ 96 * openaptx_sys::PCM_GROUP_BYTES }>().0.iter().enumerate() {
        let (_, n) = enc.encode(chunk, &mut out);
        assert_eq!(n, 576);
        let mut payload = lead.to_vec();
        payload.extend_from_slice(&out[..n]);
        packets.push(rtp(i as u16, &payload));
    }
    packets
}

fn decode_all(format: &StreamFormat, packets: &[Vec<u8>]) -> (Vec<i16>, DecodeStats) {
    let mut dec = Decoder::new(format).unwrap();
    let mut out = Vec::new();
    for p in packets {
        dec.decode(p, &mut out);
    }
    (out, dec.stats())
}

#[test]
fn aptx_hd_with_a_byte_before_its_frames_decodes_as_without_it() {
    let format = stream_format(CodecKind::AptxHd, 0, 0, &[0xD7, 0, 0, 0, 0x24, 0, 0x12, 0, 0, 0, 0]).unwrap();
    let (plain, plain_stats) = decode_all(&format, &aptx_hd_packets(&[]));
    // Whole groups: decoded as they are, the tone on both sides
    assert_eq!(plain_stats.errors, 0, "{plain_stats:?}");
    assert!(plain.len() > 48_000 / 2);
    assert_eq!(strongest(&plain[4096..], 0, 48_000, &[1000.0, 1500.0]), 1000.0);
    assert_eq!(strongest(&plain[4096..], 1, 48_000, &[1000.0, 1500.0]), 1500.0);
    // One 0x00 in front (a USB dongle, 589-byte packets): the same PCM
    let (led, led_stats) = decode_all(&format, &aptx_hd_packets(&[0]));
    assert_eq!(led_stats.errors, 0, "{led_stats:?}");
    assert_eq!(led, plain);
}
