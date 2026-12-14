//! The headset microphone in Developer > Measurements: its own level before
//! everything else (the device's pre-gain), its spectrum (a ring of
//! [`crate::measure`]), its sound mixed straight into the stream to the
//! headphones (the monitor: no Windows device on the way) and a WAV file of
//! it.
//!
//! [`tap`] runs on the le-decode thread for every mixed microphone frame
//! (before it goes to Windows); [`mix_into`] on the encode thread for every
//! round of captured audio. Both cost one atomic load while their part is
//! off; the encode thread waits for the monitor's queue at most as long as
//! the decode thread copies one frame into it.

use std::collections::VecDeque;
use std::io::{Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::convert::SampleType;

/// The pre-gain's lowest and highest (dB)
pub const GAIN_MIN_DB: i8 = -12;
pub const GAIN_MAX_DB: i8 = 30;
/// The monitor's level, lowest and highest (dB)
pub const MONITOR_MIN_DB: i8 = -40;
pub const MONITOR_MAX_DB: i8 = 12;

/// The pre-gain as a factor (f32 bits); 1.0: none
static GAIN: AtomicU32 = AtomicU32::new(0x3F80_0000);
/// The monitor's level as a factor (f32 bits); 0: off
static MONITOR: AtomicU32 = AtomicU32::new(0);
/// The monitor's level as asked (dB), kept while off too
static MONITOR_DB: std::sync::atomic::AtomicI8 = std::sync::atomic::AtomicI8::new(-6);
static QUEUE: Mutex<Queue> = Mutex::new(Queue::new());
static RECORD: Mutex<Option<Recording>> = Mutex::new(None);
/// A recording runs ([`RECORD`] holds one): [`tap`] takes the lock only then
static RECORDING: AtomicBool = AtomicBool::new(false);

fn factor(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// The microphone's level before everything else (`db`, clamped to
/// [`GAIN_MIN_DB`]..=[`GAIN_MAX_DB`]): what Windows, the monitor and the
/// recording get
pub fn set_gain_db(db: i8) {
    let db = db.clamp(GAIN_MIN_DB, GAIN_MAX_DB);
    GAIN.store(factor(f32::from(db)).to_bits(), Ordering::Relaxed);
}

/// The pre-gain in force (dB, rounded)
pub fn gain_db() -> i8 {
    let g = f32::from_bits(GAIN.load(Ordering::Relaxed));
    (20.0 * g.log10()).round() as i8
}

/// The monitor: the microphone into the stream to the headphones at
/// `level_db` (clamped), or off
pub fn set_monitor(on: bool, level_db: i8) {
    let level_db = level_db.clamp(MONITOR_MIN_DB, MONITOR_MAX_DB);
    MONITOR_DB.store(level_db, Ordering::Relaxed);
    let v = if on { factor(f32::from(level_db)) } else { 0.0 };
    MONITOR.store(v.to_bits(), Ordering::Relaxed);
    if !on {
        QUEUE.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

/// The monitor's level as a factor; None: off
fn monitor() -> Option<f32> {
    let v = f32::from_bits(MONITOR.load(Ordering::Relaxed));
    (v > 0.0).then_some(v)
}

/// Whether the monitor is on
pub fn monitor_on() -> bool {
    monitor().is_some()
}

/// The monitor's level (dB), on or off
pub fn monitor_db() -> i8 {
    MONITOR_DB.load(Ordering::Relaxed)
}

/// The microphone's samples waiting for the encode thread, at their rate
struct Queue {
    rate: u32,
    samples: VecDeque<f32>,
    /// Where the next output sample falls between the first two (0..1)
    pos: f64,
    /// Filling up again (after the start or a gap): nothing played yet
    filling: bool,
    /// The fade in (0..1) after filling, and the last sample played (the
    /// fade out from it when the queue runs dry)
    fade: f32,
    last: f32,
    /// The step between microphone samples per output sample, kept smooth
    /// (follows how full the queue is: the two clocks drift apart)
    step: f64,
    /// Since the last log line: runs dry, samples cut (far too full),
    /// output samples played, the queue's lowest and highest (samples)
    dry: u32,
    cut: u64,
    played: u64,
    low: usize,
    high: usize,
    /// Microphone samples pushed, and the longest gaps (µs) between two
    /// pushes and between two rounds taken
    pushed: u64,
    last_push: Option<std::time::Instant>,
    last_take: Option<std::time::Instant>,
    push_gap_us: u64,
    take_gap_us: u64,
    /// The gap the microphone's frames come with (ms): up at once to a
    /// longer one, down slowly; the queue holds that much plus a margin
    expected_gap_ms: f32,
    /// The output rate last asked for
    out_rate: u32,
}

/// How much the queue holds before it plays (ms); the rate is pulled
/// towards it. Past the most it holds, the excess goes at once.
const QUEUE_TARGET_MS: u32 = 100;
const QUEUE_MAX_MS: u32 = 500;
/// The target follows the frames' gaps: this much above them, within
/// these bounds (ms); a gap seen counts less by this much a second
const TARGET_MARGIN_MS: f32 = 15.0;
const TARGET_MIN_MS: f32 = 25.0;
const TARGET_MAX_MS: f32 = 250.0;
const GAP_FORGET_MS_PER_S: f32 = 20.0;
/// Past the target by this much (ms, at least) the excess goes at once
const EXCESS_MS: f32 = 30.0;
/// How far the rate may be pulled (relative), and how fast it follows
const PULL_MAX: f64 = 0.005;
const PULL_SMOOTH: f64 = 1.0 / 4_800.0;
/// Fade in/out length (output samples, ~2.5 ms at 48 kHz)
const FADE_SAMPLES: f32 = 120.0;

impl Queue {
    const fn new() -> Queue {
        Queue {
            rate: 0,
            samples: VecDeque::new(),
            pos: 0.0,
            filling: true,
            fade: 0.0,
            last: 0.0,
            step: 0.0,
            dry: 0,
            cut: 0,
            played: 0,
            low: usize::MAX,
            high: 0,
            pushed: 0,
            last_push: None,
            last_take: None,
            push_gap_us: 0,
            take_gap_us: 0,
            expected_gap_ms: 0.0,
            out_rate: 0,
        }
    }

    fn gap(last: &mut Option<std::time::Instant>, longest: &mut u64) {
        let now = std::time::Instant::now();
        if let Some(at) = last.replace(now) {
            *longest = (*longest).max(now.duration_since(at).as_micros() as u64);
        }
    }

    fn clear(&mut self) {
        self.samples.clear();
        self.pos = 0.0;
        self.filling = true;
        self.fade = 0.0;
        self.last = 0.0;
        self.expected_gap_ms = 0.0;
        self.last_push = None;
        self.last_take = None;
    }

    fn target_ms(&self) -> f32 {
        if self.expected_gap_ms == 0.0 {
            return QUEUE_TARGET_MS as f32;
        }
        (self.expected_gap_ms + TARGET_MARGIN_MS).clamp(TARGET_MIN_MS, TARGET_MAX_MS)
    }

    fn target(&self) -> usize {
        (self.rate as f32 * self.target_ms() / 1000.0) as usize
    }

    fn push(&mut self, rate: u32, pcm: &[i16], gain: f32) {
        if self.rate != rate {
            self.clear();
            self.rate = rate;
            self.step = 0.0;
            self.samples.reserve((rate * QUEUE_MAX_MS / 1000) as usize + pcm.len());
        }
        self.samples.extend(pcm.iter().map(|&s| f32::from(s) / 32_768.0 * gain));
        self.pushed += pcm.len() as u64;
        let now = std::time::Instant::now();
        if let Some(at) = self.last_push {
            let gap = now.duration_since(at).as_secs_f32() * 1000.0;
            let forgotten = self.expected_gap_ms - gap * GAP_FORGET_MS_PER_S / 1000.0;
            self.expected_gap_ms = gap.max(forgotten).max(1.0);
        }
        Self::gap(&mut self.last_push, &mut self.push_gap_us);
        // Far past the target (a burst after a gap): the excess goes now,
        // crossfaded, rather than over many seconds of rate pull
        let excess = (self.rate as f32 * (self.target_ms() / 2.0).max(EXCESS_MS) / 1000.0) as usize;
        if !self.filling && self.samples.len() > self.target() + excess {
            let drop = self.samples.len() - self.target();
            self.samples.drain(..drop);
            self.cut += drop as u64;
            self.fade = 0.0;
        }
        let max = (rate * QUEUE_MAX_MS / 1000) as usize;
        if self.samples.len() > max {
            // Far too far behind (the stream stalled): back to the target
            let drop = self.samples.len() - self.target();
            self.samples.drain(..drop);
            self.cut += drop as u64;
        }
        self.high = self.high.max(self.samples.len());
    }

    /// The next sample at `out_rate` (linear between the microphone's);
    /// silence while filling, faded in after it and out into it
    fn next(&mut self, out_rate: u32) -> f32 {
        if self.filling {
            if self.samples.len() < self.target().max(2) {
                // Fading out what played last
                self.last *= 1.0 - 1.0 / FADE_SAMPLES;
                return self.last;
            }
            self.filling = false;
            self.fade = 0.0;
        }
        if self.samples.len() < 2 {
            self.filling = true;
            self.dry += 1;
            self.last *= 1.0 - 1.0 / FADE_SAMPLES;
            return self.last;
        }
        self.low = self.low.min(self.samples.len());
        self.out_rate = out_rate;
        // The rate pulled towards the target fill (smoothly)
        let nominal = f64::from(self.rate) / f64::from(out_rate.max(1));
        if self.step == 0.0 {
            self.step = nominal;
        }
        let target = self.target().max(1) as f64;
        let off = ((self.samples.len() as f64 - target) / target).clamp(-1.0, 1.0) * PULL_MAX;
        self.step += (nominal * (1.0 + off) - self.step) * PULL_SMOOTH;
        let a = self.samples[0];
        let b = self.samples[1];
        let mut v = a + (b - a) * self.pos as f32;
        if self.fade < 1.0 {
            self.fade = (self.fade + 1.0 / FADE_SAMPLES).min(1.0);
            v = self.last + (v - self.last) * self.fade;
        }
        self.last = v;
        self.played += 1;
        self.pos += self.step;
        while self.pos >= 1.0 && self.samples.len() > 1 {
            self.samples.pop_front();
            self.pos -= 1.0;
        }
        v
    }

    /// The log line of the last while, its counters started again; None
    /// when nothing played
    fn report(&mut self) -> Option<String> {
        if self.played == 0 && self.dry == 0 {
            return None;
        }
        let ms = |n: usize| if self.rate == 0 { 0 } else { n * 1000 / self.rate as usize };
        let low = if self.low == usize::MAX { 0 } else { ms(self.low) };
        let line = format!(
            "microphone monitor: {} in, {} samples played, ran dry {} time(s), {} samples cut, queue {}..{} ms (target {:.0} ms), longest gap {} ms in / {} ms out, rate pull {:+.0} ppm",
            self.pushed,
            self.played,
            self.dry,
            self.cut,
            low,
            ms(self.high),
            self.target_ms(),
            self.push_gap_us / 1000,
            self.take_gap_us / 1000,
            if self.rate == 0 || self.out_rate == 0 || self.step == 0.0 {
                0.0
            } else {
                (self.step / (f64::from(self.rate) / f64::from(self.out_rate)) - 1.0) * 1e6
            }
        );
        self.dry = 0;
        self.cut = 0;
        self.played = 0;
        self.low = usize::MAX;
        self.high = 0;
        self.pushed = 0;
        self.push_gap_us = 0;
        self.take_gap_us = 0;
        Some(line)
    }
}

/// A WAV file of the microphone being written (16-bit mono)
struct Recording {
    path: PathBuf,
    file: std::io::BufWriter<std::fs::File>,
    rate: u32,
    samples: u64,
}

fn header(rate: u32, samples: u64) -> [u8; 44] {
    let data = (samples * 2).min(u64::from(u32::MAX - 36)) as u32;
    let mut h = [0u8; 44];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(36 + data).to_le_bytes());
    h[8..12].copy_from_slice(b"WAVE");
    h[12..16].copy_from_slice(b"fmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes());
    h[22..24].copy_from_slice(&1u16.to_le_bytes());
    h[24..28].copy_from_slice(&rate.to_le_bytes());
    h[28..32].copy_from_slice(&(rate * 2).to_le_bytes());
    h[32..34].copy_from_slice(&2u16.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data.to_le_bytes());
    h
}

impl Recording {
    /// The header with the sizes, the file flushed
    fn finish(mut self) -> std::io::Result<(PathBuf, f64)> {
        self.file.flush()?;
        let mut f = self.file.into_inner().map_err(|e| e.into_error())?;
        f.seek(SeekFrom::Start(0))?;
        f.write_all(&header(self.rate, self.samples))?;
        f.flush()?;
        let secs = if self.rate == 0 { 0.0 } else { self.samples as f64 / f64::from(self.rate) };
        Ok((self.path, secs))
    }
}

/// Starts a WAV file of the microphone at `path` (a recording running is
/// finished first); its rate is the microphone's first frame's
pub fn start_recording(path: &Path) -> std::io::Result<()> {
    let _ = stop_recording();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
    file.write_all(&header(0, 0))?;
    *RECORD.lock().unwrap_or_else(|e| e.into_inner()) =
        Some(Recording { path: path.to_path_buf(), file, rate: 0, samples: 0 });
    RECORDING.store(true, Ordering::Release);
    Ok(())
}

/// Finishes the recording: its file and length (s); None: none ran. A
/// recording that got no microphone sound is deleted (its rate is unknown)
pub fn stop_recording() -> Option<std::io::Result<(PathBuf, f64)>> {
    let r = {
        let mut g = RECORD.lock().unwrap_or_else(|e| e.into_inner());
        RECORDING.store(false, Ordering::Release);
        g.take()?
    };
    if r.samples == 0 {
        let path = r.path.clone();
        drop(r);
        let _ = std::fs::remove_file(&path);
        return Some(Err(std::io::Error::other("no microphone sound reached the recording")));
    }
    Some(r.finish())
}

/// The recording running: its file and its length so far (s)
pub fn recording() -> Option<(PathBuf, f64)> {
    let g = RECORD.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref().map(|r| (r.path.clone(), if r.rate == 0 { 0.0 } else { r.samples as f64 / f64::from(r.rate) }))
}

/// One mixed microphone frame at `rate` (le-decode thread): the pre-gain
/// in place, then the spectrum's ring, the monitor's queue and the
/// recording
pub fn tap(rate: u32, pcm: &mut [i16]) {
    let gain = f32::from_bits(GAIN.load(Ordering::Relaxed));
    if gain != 1.0 {
        for s in pcm.iter_mut() {
            *s = (f32::from(*s) * gain).round().clamp(-32_768.0, 32_767.0) as i16;
        }
    }
    thread_local! {
        static KEEPER: std::cell::RefCell<crate::measure::Keeper> =
            std::cell::RefCell::new(crate::measure::Keeper::new(crate::measure::Side::Mic));
    }
    KEEPER.with_borrow_mut(|k| k.keep_mono(rate, pcm));
    if monitor().is_some() {
        QUEUE.lock().unwrap_or_else(|e| e.into_inner()).push(rate, pcm, 1.0);
    }
    // Waits for the lock (held only briefly by the window's poll and by the
    // start and the end): a frame skipped would be a gap in the file
    if !RECORDING.load(Ordering::Acquire) {
        return;
    }
    let mut g = RECORD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(r) = g.as_mut() {
        if r.rate == 0 {
            r.rate = rate;
        }
        // The rate changed (another stream): the rest is left out
        if r.rate == rate {
            let mut ok = true;
            for s in pcm.iter() {
                ok &= r.file.write_all(&s.to_le_bytes()).is_ok();
            }
            if ok {
                r.samples += pcm.len() as u64;
            }
        }
    }
}

/// Whether [`mix_into`] would change anything
pub fn mixing() -> bool {
    monitor().is_some()
}

/// The monitor into mono 16-bit audio at `rate` (the voice link's uplink)
pub fn mix_mono(rate: u32, samples: &mut [i16]) {
    let Some(level) = monitor() else { return };
    let mut q = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    let qq = &mut *q;
    Queue::gap(&mut qq.last_take, &mut qq.take_gap_us);
    for s in samples.iter_mut() {
        let add = q.next(rate) * level;
        *s = (f32::from(*s) + add * 32_768.0).round().clamp(-32_768.0, 32_767.0) as i16;
    }
}

/// The monitor into one round of captured audio (interleaved, `in_ch`
/// channels of `t`, at `rate`; encode thread): the microphone added to
/// every channel at its level. It waits for the queue (the decode thread
/// holds it for a copy of one frame): a round left without the microphone
/// would be a gap.
pub fn mix_into(raw: &mut [u8], t: SampleType, in_ch: usize, rate: u32) {
    let Some(level) = monitor() else { return };
    let frame = in_ch * t.bytes();
    if frame == 0 {
        return;
    }
    let mut q = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    thread_local! {
        static LOGGED: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
    }
    let now = std::time::Instant::now();
    let due = LOGGED.with(|l| match l.get() {
        Some(at) if now.duration_since(at) < std::time::Duration::from_secs(10) => false,
        Some(_) => {
            l.set(Some(now));
            true
        }
        None => {
            l.set(Some(now));
            false
        }
    });
    if due && let Some(line) = q.report() {
        tracing::debug!("{line}");
    }
    let qq = &mut *q;
    Queue::gap(&mut qq.last_take, &mut qq.take_gap_us);
    let b = t.bytes();
    for f in raw.chunks_exact_mut(frame) {
        let add = q.next(rate) * level;
        if add == 0.0 {
            continue;
        }
        for c in 0..in_ch {
            let s = &mut f[c * b..c * b + b];
            match t {
                SampleType::F32 => {
                    let v = f32::from_le_bytes([s[0], s[1], s[2], s[3]]) + add;
                    s.copy_from_slice(&v.to_le_bytes());
                }
                SampleType::I16 => {
                    let v = f32::from(i16::from_le_bytes([s[0], s[1]])) / 32_768.0 + add;
                    s.copy_from_slice(&((v.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes());
                }
                SampleType::I32 => {
                    let v = f64::from(i32::from_le_bytes([s[0], s[1], s[2], s[3]])) / 2_147_483_648.0 + f64::from(add);
                    s.copy_from_slice(&((v.clamp(-1.0, 1.0) * 2_147_483_647.0) as i32).to_le_bytes());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_queue_fills_then_plays_at_the_streams_rate_and_drops_what_runs_far_ahead() {
        let mut q = Queue::new();
        // 16 kHz into 48 kHz: three output samples per microphone sample
        q.push(16_000, &[0; 320], 1.0);
        assert_eq!(q.next(48_000), 0.0, "filling: under 100 ms");
        q.push(16_000, &[16_384; 1_700], 1.0);
        q.next(48_000);
        let mut n = 1;
        while !q.filling {
            q.next(48_000);
            n += 1;
        }
        assert!((6_000..=6_100).contains(&n), "{n}");
        // Far ahead: back to the target
        q.push(16_000, &vec![0; 16_000], 1.0);
        assert_eq!(q.samples.len(), q.target());
    }

    #[test]
    fn a_steady_queue_plays_without_gaps_though_the_clocks_differ() {
        // The microphone 0.1 % fast and in 10 ms bursts, the stream in
        // 10 ms rounds: never dry, nothing cut, no jump between samples
        let mut q = Queue::new();
        let burst: Vec<i16> = vec![8_192; 161];
        let mut prev: Option<f32> = None;
        for round in 0..3_000 {
            q.push(16_000, &burst[..if round % 10 == 0 { 161 } else { 160 }], 1.0);
            for _ in 0..480 {
                let v = q.next(48_000);
                if let Some(p) = prev
                    && !q.filling
                    && round > 10
                {
                    assert!((v - p).abs() < 0.01, "jump at round {round}: {p} -> {v}");
                }
                prev = Some(v);
            }
        }
        assert_eq!(q.cut, 0);
        assert_eq!(q.dry, 0);
    }

    #[test]
    fn a_header_says_the_rate_and_the_length() {
        let h = header(16_000, 8_000);
        assert_eq!(&h[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes([h[24], h[25], h[26], h[27]]), 16_000);
        assert_eq!(u32::from_le_bytes([h[40], h[41], h[42], h[43]]), 16_000);
    }

    #[test]
    fn a_recording_keeps_every_frame_and_one_without_sound_is_deleted() {
        let dir = std::env::temp_dir().join(format!("bc-mic-rec-{}", std::process::id()));
        let path = dir.join("mic.wav");
        // No frame: no file left (a WAV of an unknown rate)
        start_recording(&path).unwrap();
        assert!(stop_recording().unwrap().is_err());
        assert!(!path.exists());
        // Frames while the window polls: none left out
        start_recording(&path).unwrap();
        for _ in 0..50 {
            let _ = recording();
            tap(16_000, &mut [100i16; 80]);
        }
        let (_, secs) = stop_recording().unwrap().unwrap();
        assert!((secs - 0.25).abs() < 1e-9, "{secs}");
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 44 + 50 * 80 * 2);
        assert!(stop_recording().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn gain_steps_are_decibels() {
        assert!((factor(6.0) - 1.995).abs() < 0.01);
        assert!((factor(-12.0) - 0.251).abs() < 0.01);
    }
}
