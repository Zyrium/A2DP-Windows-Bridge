//! SSC encoder: a test tone through every mode and bit rate step, decoded
//! again with the decoder that comes with the encoder: one or two whole
//! frames per media payload, each as long as its header says, and the
//! decoded tone on both channels.

#![cfg(feature = "ssc")]

use codec::ssc::{FRAME, SscEncoder};
use codec::{Encoder, EncoderConfig, Pcm, PcmFormat, PeerParams, Quality};
use ssc_sys::SscDec;

/// The media MTU (RTP header excluded) of a sink with L2CAP MTU 672 (BlueZ)
const MTU: u16 = 672 - 12;

fn config(sample_rate: u32, bits: u8, channels: u32) -> EncoderConfig {
    EncoderConfig {
        sample_rate,
        channels,
        quality: Quality::High,
        mtu: MTU,
        bits_per_sample: bits,
        abr: false,
        peer: PeerParams { ssc_unlimited: true, ..Default::default() },
    }
}

/// 1 kHz left, 1.5 kHz right (mono: 1 kHz), amplitude 0.5
fn tone(n0: usize, channels: usize, rate: u32) -> Vec<i16> {
    let mut v = Vec::with_capacity(FRAME * channels);
    for i in 0..FRAME {
        let t = (n0 + i) as f64 / f64::from(rate);
        for ch in 0..channels {
            let f = if ch == 0 { 1000.0 } else { 1500.0 };
            v.push((0.5 * (2.0 * std::f64::consts::PI * f * t).sin() * 32767.0).round() as i16);
        }
    }
    v
}

/// Amplitude of `freq` in `xs` (Goertzel), full scale 1.0
fn amplitude(xs: &[i16], freq: f64, rate: u32) -> f64 {
    let k = 2.0 * (2.0 * std::f64::consts::PI * freq / f64::from(rate)).cos();
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    for &x in xs {
        let s = f64::from(x) / 32768.0 + k * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    2.0 * (s1 * s1 + s2 * s2 - k * s1 * s2).max(0.0).sqrt() / xs.len() as f64
}

/// Encodes 1 s of tone, `low` at the lowest step; returns (frames per
/// packet, bytes per frame, the tone's amplitude left and right)
fn run(cfg: &EncoderConfig, low: bool) -> (u32, usize, f64, f64) {
    let rate = cfg.sample_rate;
    let channels = cfg.channels as usize;
    let mut enc = SscEncoder::new(cfg).unwrap();
    if low {
        assert!(enc.reduce(true));
    }
    let mut dec = SscDec::new(rate).unwrap();
    let mut out = vec![0u8; enc.max_output_bytes()];
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let (mut per_packet, mut frame_bytes) = (0, 0);
    for f in 0..rate as usize / FRAME {
        let pcm = tone(f * FRAME, channels, rate);
        let r = if enc.pcm_format() == PcmFormat::I32 {
            let wide: Vec<i32> = pcm.iter().map(|&s| i32::from(s) << 16).collect();
            enc.encode(Pcm::I32(&wide), &mut out).unwrap()
        } else {
            enc.encode(Pcm::I16(&pcm), &mut out).unwrap()
        };
        if r.frames == 0 {
            assert_eq!(r.bytes, 0);
            continue;
        }
        per_packet = r.frames;
        assert!(r.bytes <= usize::from(MTU), "{} bytes", r.bytes);
        // Whole frames back to back, each as long as its header says
        let mut payload = &out[..r.bytes];
        for _ in 0..r.frames {
            let n = dec.frame_bytes(payload).expect("frame header");
            assert_eq!(n as u32, enc.details().frame_bytes.unwrap());
            frame_bytes = n;
            let mut pcm = [0i16; FRAME * 2];
            assert!(dec.decode(&payload[..n], &mut pcm));
            // Past the first frames (the codec's 108-sample delay and start)
            if f >= 4 {
                left.extend(pcm.iter().step_by(2));
                right.extend(pcm.iter().skip(1).step_by(2));
            }
            payload = &payload[n..];
        }
        assert!(payload.is_empty());
    }
    let right_freq = if channels == 1 { 1000.0 } else { 1500.0 };
    (per_packet, frame_bytes, amplitude(&left, 1000.0, rate), amplitude(&right, right_freq, rate))
}

#[test]
fn every_mode_decodes_to_the_tone() {
    // (rate, bits, best: frames per packet and frame bytes, lowest: the same)
    let modes = [
        (44100, 16, (1, 484), (1, 224)),
        (48000, 16, (1, 484), (1, 224)),
        (48000, 24, (1, 484), (1, 224)),
        (96000, 24, (1, 660), (2, 174)),
    ];
    for (rate, bits, best, lowest) in modes {
        for (low, expected) in [(false, best), (true, lowest)] {
            let (per_packet, frame_bytes, l, r) = run(&config(rate, bits, 2), low);
            assert_eq!((per_packet, frame_bytes), expected, "{rate} Hz {bits}-bit low {low}");
            assert!((0.45..0.55).contains(&l), "{rate} Hz {bits}-bit low {low}: left {l}");
            assert!((0.45..0.55).contains(&r), "{rate} Hz {bits}-bit low {low}: right {r}");
        }
    }
}

#[test]
fn mono_input_plays_on_both_channels() {
    let (per_packet, frame_bytes, l, r) = run(&config(44100, 16, 1), false);
    assert_eq!((per_packet, frame_bytes), (1, 484));
    assert!((0.45..0.55).contains(&l) && (0.45..0.55).contains(&r), "{l} {r}");
}

#[test]
fn created_through_the_factory() {
    let enc = codec::create(codec::CodecKind::Ssc, &config(48000, 24, 2)).unwrap();
    assert_eq!((enc.kind(), enc.bitrate_kbps(), enc.pcm_frames_per_encode()), (codec::CodecKind::Ssc, 192, FRAME));
    assert!(!enc.abr_active());
}
