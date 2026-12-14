//! The microphone direction: the receiving PC's headset microphone to the
//! sending PCs that ask for it.
//!
//! On the receiving PC the microphone's capture thread pushes into a
//! [`MicFeed`] (a lock-free ring, never blocking it); the receive thread
//! takes it out in 5 ms packets and seals one copy per sending PC that
//! wants it. On the sending PC the send thread hands what arrives to a
//! [`MicHandler`].

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::wire::{self, MAX_FRAMES};

/// The ring between the microphone's thread and the receive thread, in
/// frames (500 ms at 48 kHz)
const RING_FRAMES: usize = 24_000;

/// What travels in the ring: frames, and the format of the frames after it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MicItem {
    Format {
        rate: u32,
        channels: u16,
    },
    /// Mono frames use the first sample
    Frame([i16; 2]),
}

#[derive(Debug, Default)]
pub(crate) struct MicShared {
    /// A sending PC in a slot asks for the microphone
    pub(crate) wanted: AtomicBool,
    /// Frames dropped because the ring was full
    pub(crate) dropped: AtomicU64,
}

/// Where the receiving PC's microphone goes in: hand it to the
/// microphone's capture thread. Take it once with
/// [`crate::Receiver::mic_feed`].
#[derive(Debug)]
pub struct MicFeed {
    ring: rtrb::Producer<MicItem>,
    shared: Arc<MicShared>,
    /// The format last put in the ring (rate 0: none)
    format: (u32, u16),
}

/// The receive thread's end of the ring
pub(crate) struct MicSource {
    ring: rtrb::Consumer<MicItem>,
    rate: u32,
    channels: u16,
    pcm: [i16; MAX_FRAMES * 2],
    frames: usize,
}

pub(crate) fn mic_ring() -> (MicFeed, MicSource, Arc<MicShared>) {
    let (p, c) = rtrb::RingBuffer::new(RING_FRAMES);
    let shared = Arc::new(MicShared::default());
    (
        MicFeed { ring: p, shared: shared.clone(), format: (0, 0) },
        MicSource { ring: c, rate: 0, channels: 0, pcm: [0; MAX_FRAMES * 2], frames: 0 },
        shared,
    )
}

impl MicFeed {
    /// A paired sending PC asks for the microphone now: worth capturing it
    pub fn wanted(&self) -> bool {
        self.shared.wanted.load(Ordering::Relaxed)
    }

    /// Frames dropped so far because the receive thread fell behind
    pub fn dropped(&self) -> u64 {
        self.shared.dropped.load(Ordering::Relaxed)
    }

    /// Queues interleaved s16 `pcm` of `channels` (1 or 2) at `rate` (8000,
    /// 16000, 24000, 32000, 44100 or 48000). Never blocks or allocates; a full
    /// queue drops the newest frames and counts them. False when nothing
    /// was queued: another format, or no one wants it.
    pub fn push(&mut self, rate: u32, channels: u16, pcm: &[i16]) -> bool {
        if !wire::is_mic_rate(rate) || !(1..=2).contains(&channels) || !self.wanted() {
            return false;
        }
        if self.format != (rate, channels) {
            if self.ring.push(MicItem::Format { rate, channels }).is_err() {
                return false;
            }
            self.format = (rate, channels);
        }
        let ch = usize::from(channels);
        let frames = pcm.len() / ch;
        let fit = frames.min(self.ring.slots());
        if fit < frames {
            self.shared.dropped.fetch_add((frames - fit) as u64, Ordering::Relaxed);
        }
        if fit > 0
            && let Ok(chunk) = self.ring.write_chunk_uninit(fit)
        {
            chunk.fill_from_iter(pcm.chunks_exact(ch).take(fit).map(|f| MicItem::Frame([f[0], f[ch - 1]])));
        }
        true
    }
}

impl MicSource {
    /// Cuts what the ring holds into 5 ms packets: `packet(rate, channels,
    /// pcm)` for each; a partial one waits, unless the format changes.
    /// `discard`: nobody wants it, the ring is emptied.
    pub(crate) fn pump(&mut self, discard: bool, mut packet: impl FnMut(u32, u16, &[i16])) {
        let available = self.ring.slots();
        let Ok(chunk) = self.ring.read_chunk(available) else { return };
        if discard {
            chunk.commit_all();
            self.frames = 0;
            return;
        }
        for item in chunk {
            match item {
                MicItem::Format { rate, channels } => {
                    if self.frames > 0 && self.rate != 0 {
                        let n = self.frames * usize::from(self.channels);
                        packet(self.rate, self.channels, &self.pcm[..n]);
                    }
                    self.frames = 0;
                    (self.rate, self.channels) = (rate, channels);
                }
                MicItem::Frame(f) if self.rate != 0 => {
                    let ch = usize::from(self.channels);
                    let o = self.frames * ch;
                    self.pcm[o..o + ch].copy_from_slice(&f[..ch]);
                    self.frames += 1;
                    if self.frames >= wire::frames_per_packet(self.rate).clamp(1, MAX_FRAMES) {
                        packet(self.rate, self.channels, &self.pcm[..self.frames * ch]);
                        self.frames = 0;
                    }
                }
                MicItem::Frame(_) => {}
            }
        }
    }
}

/// A seq further ahead than this is a restart of the count, not a loss
const MAX_GAP: u32 = 1000;

/// The loss count of a packet sequence (audio, microphone)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SeqTrack {
    /// The seq the next packet should have (None: none yet)
    next: Option<u32>,
}

impl SeqTrack {
    /// A packet with `seq`: Some(packets missed before it), or None when it
    /// is behind (late or a duplicate: not to be played). A jump further
    /// than [`MAX_GAP`] either way starts the count again there.
    pub(crate) fn take(&mut self, seq: u32) -> Option<u32> {
        let mut lost = 0;
        if let Some(next) = self.next {
            let ahead = seq.wrapping_sub(next);
            if ahead > u32::MAX - MAX_GAP {
                return None;
            }
            if ahead <= MAX_GAP {
                lost = ahead;
            }
        }
        self.next = Some(seq.wrapping_add(1));
        Some(lost)
    }

    pub(crate) fn reset(&mut self) {
        self.next = None;
    }
}

/// What the sending PC does with the receiving PC's microphone. Called on
/// the send thread: never block (push into a render channel or a ring).
pub trait MicHandler: Send + 'static {
    /// The microphone arrives (again, or in another format)
    fn joined(&mut self, rate: u32, channels: u16);
    /// One packet, in order: interleaved s16 of `channels`
    fn audio(&mut self, rate: u32, channels: u16, pcm: &[i16]);
    /// No microphone for a second, or the session ended
    fn left(&mut self);
    /// About every 200 ms on the send thread, also while no microphone
    /// arrives: for work that must not wait for the next packet (an output
    /// that finished opening after the microphone left)
    fn tick(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_of_5_ms_and_formats() {
        let (mut feed, mut src, shared) = mic_ring();
        // Nobody wants it: nothing queued
        assert!(!feed.push(16_000, 1, &[1; 160]));
        shared.wanted.store(true, Ordering::Relaxed);
        assert!(!feed.push(22_050, 1, &[1; 160]), "not a microphone rate");
        assert!(!feed.push(16_000, 3, &[1; 160]), "three channels");
        let mono: Vec<i16> = (0..200).collect();
        assert!(feed.push(16_000, 1, &mono));
        let mut got = Vec::new();
        src.pump(false, |r, c, p| got.push((r, c, p.to_vec())));
        // 80 frames each, 40 waiting
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].0, got[0].1, got[0].2.len()), (16_000, 1, 80));
        assert_eq!(got[1].2[0], 80);
        // Another format: the 40 go out first
        let stereo = [5i16; 480 * 2];
        feed.push(48_000, 2, &stereo);
        let mut lens: Vec<(u32, u16, usize)> = Vec::new();
        src.pump(false, |r, c, p| lens.push((r, c, p.len())));
        assert_eq!(lens, [(16_000, 1, 40), (48_000, 2, 480), (48_000, 2, 480)]);
        // Discarded while nobody wants it
        feed.push(48_000, 2, &stereo);
        src.pump(true, |_, _, _| panic!("discarded"));
        lens.clear();
        src.pump(false, |r, c, p| lens.push((r, c, p.len())));
        assert!(lens.is_empty());
    }

    #[test]
    fn loss_is_counted_by_seq() {
        let mut t = SeqTrack::default();
        assert_eq!(t.take(500), Some(0), "the first sets the base");
        assert_eq!(t.take(501), Some(0));
        assert_eq!(t.take(505), Some(3));
        assert_eq!(t.take(504), None, "behind");
        assert_eq!(t.take(505), None, "a duplicate");
        assert_eq!(t.take(100_000), Some(0), "an absurd jump starts again");
        t.take(u32::MAX);
        assert_eq!(t.take(1), Some(1), "across the wrap");
        t.reset();
        assert_eq!(t.take(7), Some(0));
    }

    #[test]
    fn a_full_ring_counts_drops() {
        let (mut feed, _src, shared) = mic_ring();
        shared.wanted.store(true, Ordering::Relaxed);
        let block = vec![0i16; 1000];
        for _ in 0..30 {
            feed.push(48_000, 1, &block);
        }
        // One slot went to the format
        assert_eq!(feed.dropped(), 30_000 - (RING_FRAMES as u64 - 1));
    }
}
