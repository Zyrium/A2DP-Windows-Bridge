//! PC audio link's Windows output path on a real render endpoint, the way
//! the link opens it: a render channel (session-host) with the link's
//! prefill (`pc_link::PREFILL_MS`) and its drift control following the
//! sender's clock, fed by what arrives over UDP on 127.0.0.1. A loopback
//! capture of the same endpoint checks the tone plays without gaps; the
//! channel's own counters give the underruns, overflows and the clock
//! correction.
//!
//! Ignored unless asked for: it plays a tone on the endpoint named by
//! `BC_PC_LINK_RENDER_NAME` (its full name), which must not be the default
//! output. Use a virtual cable's playback side that no app records from:
//!
//! ```text
//! set BC_PC_LINK_RENDER_NAME=CABLE Input (VB-Audio Virtual Cable)
//! set BC_PC_LINK_RENDER_SECONDS=65
//! cargo test -p bluecaster-core --test pc_link_render_live -- --ignored --nocapture --test-threads 1
//! ```

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use audio_capture::{Capture, CaptureOptions, Format, SampleFormat, Sink, Source};
use bluecaster_core::pc_link::PREFILL_MS;
use lan_audio::{MicHandler, PeerHandler, Receiver, ReceiverConfig, SenderConfig};
use session_host::host::render::{RenderChannel, RenderTarget, open_render};

/// The endpoint's id, and how long to play; None: the test does nothing
fn target() -> Option<(String, Duration)> {
    let name = std::env::var("BC_PC_LINK_RENDER_NAME").ok()?;
    let seconds = std::env::var("BC_PC_LINK_RENDER_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(65);
    let devices = session_host::devices::render_devices().expect("the render endpoints");
    let d = devices.iter().find(|d| d.name == name).expect("no render endpoint of that name");
    assert!(!d.is_default, "the endpoint is the default output: not played on");
    assert!(!d.is_display, "a monitor's speakers: not played on");
    Some((d.id.clone(), Duration::from_secs(seconds)))
}

type Shared = Arc<Mutex<Option<RenderChannel>>>;

/// Opens the channel as the link does, on the first packet of a format
fn open(slot: &Shared, device: &str, rate: u32, channels: u16) {
    let mut s = slot.lock().unwrap();
    if s.as_ref().is_some_and(|c| c.format().sample_rate == rate && c.format().channels == channels) {
        return;
    }
    let format = Format { sample_rate: rate, channels, sample_format: SampleFormat::I16 };
    let target = RenderTarget::Endpoint { device_id: device.to_string(), prefill_ms: PREFILL_MS };
    *s = Some(open_render(format, target).expect("the render channel opens"));
}

fn push(slot: &Shared, pcm: &[i16]) -> bool {
    let bytes: Vec<u8> = pcm.iter().flat_map(|x| x.to_le_bytes()).collect();
    slot.lock().unwrap().as_mut().is_some_and(|c| c.push(&bytes))
}

/// The sending PC's microphone player: the receiving PC's microphone on
/// the endpoint
struct MicOut {
    slot: Shared,
    device: String,
    refused: Arc<Mutex<u64>>,
}

impl MicHandler for MicOut {
    fn joined(&mut self, rate: u32, channels: u16) {
        open(&self.slot, &self.device, rate, channels);
    }
    fn audio(&mut self, rate: u32, channels: u16, pcm: &[i16]) {
        open(&self.slot, &self.device, rate, channels);
        if !push(&self.slot, pcm) {
            *self.refused.lock().unwrap() += 1;
        }
    }
    fn left(&mut self) {}
}

/// The receiving PC's player of one sender (the receive role's default
/// output path, here on the endpoint)
struct PeerOut {
    slot: Shared,
    device: String,
    refused: Arc<Mutex<u64>>,
}

impl PeerHandler for PeerOut {
    fn joined(&mut self, _slot: usize, _rate: u32) {}
    fn audio(&mut self, _slot: usize, rate: u32, pcm: &[i16]) {
        open(&self.slot, &self.device, rate, 2);
        if !push(&self.slot, pcm) {
            *self.refused.lock().unwrap() += 1;
        }
    }
    fn left(&mut self, _slot: usize) {}
}

/// Discards what the senders send (the microphone test)
struct Nowhere;

impl PeerHandler for Nowhere {
    fn joined(&mut self, _slot: usize, _rate: u32) {}
    fn audio(&mut self, _slot: usize, _rate: u32, _pcm: &[i16]) {}
    fn left(&mut self, _slot: usize) {}
}

/// The loopback of the endpoint, judged in 10 ms blocks and not kept: how
/// many carried the tone, were quiet (a gap) or held something else
#[derive(Default, Debug)]
struct Heard {
    blocks: u64,
    first_tone: Option<u64>,
    tone: u64,
    quiet_after_start: u64,
    other_after_start: u64,
    /// The last block with the tone
    last_tone: u64,
    pending: Vec<f32>,
}

struct Judge {
    heard: Arc<Mutex<Heard>>,
    hz: f64,
}

fn tone_share(xs: &[f32], rate: f64, hz: f64) -> f64 {
    let w = std::f64::consts::TAU * hz / rate;
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    for &x in xs {
        let s = f64::from(x) + 2.0 * w.cos() * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    let bin = s1 * s1 + s2 * s2 - 2.0 * w.cos() * s1 * s2;
    let total: f64 = xs.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    bin * 2.0 / (xs.len() as f64 * total.max(1e-12))
}

impl Judge {
    fn block(&self, h: &mut Heard, left: &[f32], rate: f64) {
        let rms = (left.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / left.len() as f64).sqrt();
        let n = h.blocks;
        h.blocks += 1;
        let tone = rms > 0.02 && tone_share(left, rate, self.hz) > 0.8;
        if tone {
            h.first_tone.get_or_insert(n);
            h.tone += 1;
            h.last_tone = n;
        } else if h.first_tone.is_some() {
            if rms <= 0.02 {
                h.quiet_after_start += 1;
            } else {
                h.other_after_start += 1;
            }
        }
    }
}

impl Sink for Judge {
    fn audio(&mut self, data: &[u8], frames: usize, format: Format) {
        assert_eq!(format.sample_format, SampleFormat::F32);
        let ch = usize::from(format.channels);
        let per_block = format.sample_rate as usize / 100;
        let mut h = self.heard.lock().unwrap();
        for f in data.as_chunks::<4>().0.chunks(ch).take(frames) {
            h.pending.push(f32::from_le_bytes(f[0]));
        }
        while h.pending.len() >= per_block {
            let block: Vec<f32> = h.pending.drain(..per_block).collect();
            self.block(&mut h, &block, f64::from(format.sample_rate));
        }
    }

    fn silence(&mut self, frames: usize, format: Format) {
        self.audio(&vec![0u8; frames * usize::from(format.channels) * 4], frames, format);
    }
}

fn listen(device: &str, hz: f64) -> (audio_capture::Running, Arc<Mutex<Heard>>) {
    let heard = Arc::new(Mutex::new(Heard::default()));
    let options = CaptureOptions { preferred_rate: Some(48_000), fill_silence: true, ..CaptureOptions::default() };
    let running = Capture::open(&Source::RenderDevice { id: device.to_string() }, &options)
        .expect("the endpoint's loopback")
        .start(Box::new(Judge { heard: heard.clone(), hz }))
        .unwrap();
    (running, heard)
}

/// Prints the channel's counters every 10 s until `until`; the last ones
fn watch(slot: &Shared, until: Instant, label: &str) -> Option<session_host::host::render::OutputStats> {
    let started = Instant::now();
    let mut last = None;
    while Instant::now() < until {
        std::thread::sleep(Duration::from_secs(10).min(until.saturating_duration_since(Instant::now())));
        let stats = slot.lock().unwrap().as_ref().and_then(|c| c.stats().ok());
        if let Some(o) = stats.as_ref().and_then(|s| s.output) {
            println!(
                "{label} {:>3} s: written {} silence {} underruns {} overflow {} dropped {} duplicated {} \
                 queued {} correction {} ppm",
                started.elapsed().as_secs(),
                o.frames_written,
                o.silence_frames,
                o.underruns,
                o.overflow,
                o.dropped,
                o.duplicated,
                o.queued,
                o.ratio_ppm
            );
            last = Some(o);
        } else {
            println!("{label} {:>3} s: no channel yet", started.elapsed().as_secs());
        }
    }
    last
}

fn check(label: &str, heard: &Heard, refused: u64, stats: Option<session_host::host::render::OutputStats>) {
    let start = heard.first_tone.expect("the tone never played");
    // The tail after the last tone block (the stop) is not a gap
    let span = heard.last_tone - start + 1;
    println!(
        "{label}: loopback {} blocks of 10 ms, the tone from block {start} for {span}: {} with it, {} quiet, {} other; \
         {refused} packet(s) the channel refused",
        heard.blocks, heard.tone, heard.quiet_after_start, heard.other_after_start
    );
    let s = stats.expect("the channel's counters");
    assert_eq!(s.underruns, 0, "{label}: underruns");
    assert_eq!(s.overflow, 0, "{label}: overflows");
    assert_eq!(refused, 0, "{label}: packets the channel refused");
    assert!(heard.tone * 1000 >= span * 999, "{label}: {} of {span} blocks with the tone", heard.tone);
}

fn pair() -> (lan_audio::Identity, Vec<lan_audio::Pairing>, lan_audio::Identity, lan_audio::Pairing) {
    let key = [0x3C; 32];
    let (rme, rpairings) = bluecaster_core::pc_link::test_receive(key);
    let (sme, spairing) = bluecaster_core::pc_link::test_send(key);
    (rme, rpairings, sme, spairing)
}

#[test]
#[ignore = "plays a tone on BC_PC_LINK_RENDER_NAME"]
fn the_microphone_plays_on_an_endpoint_without_gaps() {
    let Some((device, length)) = target() else { return };
    let (rme, rpairings, sme, spairing) = pair();
    let receiver =
        Receiver::start(ReceiverConfig { port: 0, me: rme, pairings: rpairings }, Box::new(Nowhere)).unwrap();
    let mut feed = receiver.mic_feed().expect("the microphone feed");
    let to = SocketAddr::from(([127, 0, 0, 1], receiver.local_port()));
    let slot: Shared = Arc::default();
    let refused = Arc::new(Mutex::new(0));
    let mic = MicOut { slot: slot.clone(), device: device.clone(), refused: refused.clone() };
    let config = SenderConfig { target: to, me: sme, pairing: spairing, want_mic: true };
    let (sender, sink) = lan_audio::Sender::start(config, Some(Box::new(mic))).unwrap();
    // The sending PC's own audio: the test tone (the session runs on it)
    let options = CaptureOptions { preferred_rate: Some(48_000), ..CaptureOptions::default() };
    let tone = Capture::open(&Source::TestTone, &options).unwrap().start(Box::new(sink)).unwrap();
    let (loopback, heard) = listen(&device, 1000.0);

    // The headset microphone: 1 kHz at 16 kHz mono in 7.5 ms blocks (as
    // mSBC delivers it), paced by this PC's clock
    let started = Instant::now();
    let until = started + length;
    let feeder = std::thread::spawn(move || {
        let mut n = 0u64;
        let mut next = Instant::now();
        while Instant::now() < until {
            let block: Vec<i16> = (0..120)
                .map(|i| {
                    let t = (n + i) as f64 / 16_000.0;
                    ((std::f64::consts::TAU * 1000.0 * t).sin() * 8000.0) as i16
                })
                .collect();
            n += 120;
            feed.push(16_000, 1, &block);
            next += Duration::from_micros(7500);
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
        }
        feed.dropped()
    });
    let stats = watch(&slot, until, "microphone");
    let fed_dropped = feeder.join().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    drop(loopback);
    drop(tone);
    let st = sender.stats();
    drop(sender);
    println!("microphone: sender {st:?}, receiver's feed dropped {fed_dropped}");
    let heard = heard.lock().unwrap();
    check("microphone", &heard, *refused.lock().unwrap(), stats);
}

#[test]
#[ignore = "plays a tone on BC_PC_LINK_RENDER_NAME"]
fn a_senders_audio_plays_on_an_endpoint_without_gaps() {
    let Some((device, length)) = target() else { return };
    let (rme, rpairings, sme, spairing) = pair();
    let slot: Shared = Arc::default();
    let refused = Arc::new(Mutex::new(0));
    let out = PeerOut { slot: slot.clone(), device: device.clone(), refused: refused.clone() };
    let receiver = Receiver::start(ReceiverConfig { port: 0, me: rme, pairings: rpairings }, Box::new(out)).unwrap();
    let to = SocketAddr::from(([127, 0, 0, 1], receiver.local_port()));
    let (loopback, heard) = listen(&device, audio_capture::TEST_TONE_LEFT_HZ);
    let config = SenderConfig { target: to, me: sme, pairing: spairing, want_mic: false };
    let (sender, sink) = lan_audio::Sender::start(config, None).unwrap();
    // The test tone, paced by this PC's clock; the endpoint runs on its own
    let options = CaptureOptions { preferred_rate: Some(48_000), ..CaptureOptions::default() };
    let tone = Capture::open(&Source::TestTone, &options).unwrap().start(Box::new(sink)).unwrap();
    let stats = watch(&slot, Instant::now() + length, "sender's audio");
    drop(tone);
    std::thread::sleep(Duration::from_millis(300));
    drop(loopback);
    let st = sender.stats();
    drop(sender);
    let peers = receiver.peers();
    println!("sender's audio: sender {st:?}, receiver {:?}", receiver.stats());
    drop(peers);
    let heard = heard.lock().unwrap();
    check("sender's audio", &heard, *refused.lock().unwrap(), stats);
}
