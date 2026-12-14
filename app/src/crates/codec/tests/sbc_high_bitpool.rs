//! SBC bitpool above 53 with the codec's settings not held to the sink's
//! list (issue #839): the configuration goes above 53 only when the
//! profile asks for it, the encoder takes up to 250, and a frame still
//! fits the MTU.

use codec::caps::{ConfigRequest, RemoteCaps, SbcCapabilities};
use codec::sbc::{SbcEncoder, SbcParams};
use codec::{CodecKind, Encoder, EncoderConfig, Pcm, PeerParams, Quality};

fn sink(max_bitpool: u8) -> SbcCapabilities {
    SbcCapabilities {
        sampling_frequency: 0x0F,
        channel_mode: 0x0F,
        block_length: 0x0F,
        subbands: 0x03,
        allocation_method: 0x03,
        min_bitpool: 2,
        max_bitpool,
    }
}

/// The configured bitpool range for a sink listing `max_bitpool`, the
/// profile asking for `asked` (0 = Auto)
fn configured(kind: CodecKind, max_bitpool: u8, unlisted: bool, asked: u8) -> (u8, u8) {
    let mut caps = RemoteCaps::default();
    caps.add_sbc_caps(1, sink(max_bitpool));
    let caps = if unlisted { caps.unlisted(kind) } else { caps };
    let sbc = SbcParams { max_bitpool: asked, ..Default::default() };
    let c = caps.configuration_with(kind, 48000, 2, 16, Default::default(), sbc).unwrap();
    let ConfigRequest::Sbc { min_bitpool, max_bitpool, .. } = c.request else { panic!("{:?}", c.request) };
    (min_bitpool, max_bitpool)
}

fn encoder(kind: CodecKind, bitpool: u8, unlisted: bool, mtu: u16) -> SbcEncoder {
    let config = EncoderConfig {
        sample_rate: 48000,
        channels: 2,
        quality: Quality::High,
        mtu,
        bits_per_sample: 16,
        abr: false,
        peer: PeerParams { sbc_bitpool: bitpool, sbc_unlisted: unlisted, ..Default::default() },
    };
    match kind {
        CodecKind::SbcXq => SbcEncoder::new_xq(&config).unwrap(),
        _ => SbcEncoder::new(&config).unwrap(),
    }
}

#[test]
fn bitpool_above_53_only_with_unlisted_settings() {
    // Held to the list: 53 for SBC, SBC XQ's own largest (43 at 48 kHz),
    // whatever the sink lists or the profile asks
    assert_eq!(configured(CodecKind::Sbc, 250, false, 200), (2, 53));
    assert_eq!(configured(CodecKind::SbcXq, 250, false, 200), (2, 43));
    assert_eq!(encoder(CodecKind::Sbc, 200, false, 1011).bitpool(), 53);

    // Not held to it: 53 as before unless the profile asks for more, then
    // that bitpool, at most 250
    assert_eq!(configured(CodecKind::Sbc, 53, true, 0), (2, 53));
    assert_eq!(configured(CodecKind::Sbc, 53, true, 40), (2, 53));
    assert_eq!(configured(CodecKind::Sbc, 53, true, 200), (2, 200));
    assert_eq!(configured(CodecKind::SbcXq, 53, true, 120), (2, 120));
    assert_eq!(configured(CodecKind::Sbc, 53, true, 255), (2, 250));
    let enc = encoder(CodecKind::Sbc, 200, true, 1011);
    assert_eq!(enc.bitpool(), 200);
    assert_eq!(encoder(CodecKind::SbcXq, 120, true, 1011).bitpool(), 120);
    // Auto stays at the quality's bitpool
    assert_eq!(encoder(CodecKind::Sbc, 0, true, 1011).bitpool(), 53);

    // The frames have that length (joint stereo, 16 blocks, 8 subbands:
    // 4 + 8 + (8 + 16 * 200) / 8 = 413 bytes)
    let mut enc = enc;
    let pcm = vec![0i16; enc.pcm_frames_per_encode() * 2];
    let mut out = vec![0u8; enc.max_output_bytes()];
    let e = enc.encode(Pcm::I16(&pcm), &mut out).unwrap();
    assert_eq!((e.bytes, e.frames), (413, 1));

    // A frame larger than the MTU's payload: the bitpool is lowered until
    // one fits (bitpool 250 = 513 bytes fits 671 - 1, not 300 - 1)
    assert_eq!(encoder(CodecKind::Sbc, 250, true, 671).bitpool(), 250);
    let mut small = encoder(CodecKind::Sbc, 250, true, 300);
    assert!(small.bitpool() < 250);
    let mut out = vec![0u8; small.max_output_bytes()];
    let e = small.encode(Pcm::I16(&pcm), &mut out).unwrap();
    assert!(e.bytes <= 299, "{} bytes", e.bytes);
}
