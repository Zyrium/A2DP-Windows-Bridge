//! The key schedule and the sealing of packets ([`crate::wire`] documents
//! both). Nothing here allocates once built; keys are zeroized when
//! dropped.

use chacha20poly1305::aead::AeadInOut;
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce, Tag};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::wire::{self, HEADER, Header, ID_LEN, KEY_LEN, MAC_LEN, NONCE_LEN, TAG};

type HmacSha256 = Hmac<Sha256>;

/// Fills `buf` from the system's random source. Only fails if the system
/// has none; nothing of the link can work then.
pub(crate) fn random(buf: &mut [u8]) {
    if let Err(e) = getrandom::fill(buf) {
        // Not expected on any supported Windows; refuse rather than go on
        // with predictable bytes
        panic!("no system random source: {e}");
    }
}

pub(crate) fn random_u32() -> u32 {
    let mut b = [0u8; 4];
    random(&mut b);
    u32::from_le_bytes(b)
}

/// HMAC-SHA256 of `data` under `key`
pub(crate) fn mac(key: &[u8], data: &[&[u8]]) -> [u8; MAC_LEN] {
    // A key of any length is valid for HMAC
    let mut m = <HmacSha256 as Mac>::new_from_slice(key).unwrap_or_else(|_| unreachable!());
    for d in data {
        m.update(d);
    }
    m.finalize().into_bytes().into()
}

/// Whether `tag` is the HMAC-SHA256 of `data` under `key`, in constant time
pub(crate) fn mac_ok(key: &[u8], data: &[&[u8]], tag: &[u8]) -> bool {
    let Ok(mut m) = <HmacSha256 as Mac>::new_from_slice(key) else { return false };
    for d in data {
        m.update(d);
    }
    m.verify_slice(tag).is_ok()
}

/// Whether two byte strings are equal, in time that depends only on their
/// length
pub(crate) fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// The keys a pairing's SPAKE2 key gives: both confirmations and the
/// long-term key
pub(crate) struct PairingKeys {
    pub confirm_sender: Zeroizing<[u8; KEY_LEN]>,
    pub confirm_receiver: Zeroizing<[u8; KEY_LEN]>,
    pub long_term: Zeroizing<[u8; KEY_LEN]>,
}

pub(crate) fn pairing_keys(spake_key: &[u8]) -> PairingKeys {
    let hk = Hkdf::<Sha256>::new(Some(b"bcpl2 pairing"), spake_key);
    let expand = |info: &[u8]| {
        let mut k = Zeroizing::new([0u8; KEY_LEN]);
        // 32 bytes are always within HKDF-SHA256's limit
        hk.expand(info, &mut k[..]).unwrap_or_else(|_| unreachable!());
        k
    };
    PairingKeys {
        confirm_sender: expand(b"confirm sender"),
        confirm_receiver: expand(b"confirm receiver"),
        long_term: expand(b"long-term key"),
    }
}

/// The handshake MAC key of a long-term key
pub(crate) fn handshake_key(long_term: &[u8; KEY_LEN]) -> Zeroizing<[u8; KEY_LEN]> {
    let hk = Hkdf::<Sha256>::new(Some(b"bcpl2 handshake"), long_term);
    let mut k = Zeroizing::new([0u8; KEY_LEN]);
    hk.expand(b"handshake mac", &mut k[..]).unwrap_or_else(|_| unreachable!());
    k
}

/// A session's two keys: sending PC to receiving PC, and back
pub(crate) fn session_keys(
    long_term: &[u8; KEY_LEN],
    sender: &[u8; ID_LEN],
    receiver: &[u8; ID_LEN],
    nonce_s: &[u8; NONCE_LEN],
    nonce_r: &[u8; NONCE_LEN],
    session: u32,
) -> (Zeroizing<[u8; KEY_LEN]>, Zeroizing<[u8; KEY_LEN]>) {
    let mut salt = [0u8; 2 * NONCE_LEN];
    salt[..NONCE_LEN].copy_from_slice(nonce_s);
    salt[NONCE_LEN..].copy_from_slice(nonce_r);
    let hk = Hkdf::<Sha256>::new(Some(&salt), long_term);
    let mut info = [0u8; 13 + 2 * ID_LEN + 4];
    info[..13].copy_from_slice(b"bcpl2 session");
    info[13..13 + ID_LEN].copy_from_slice(sender);
    info[13 + ID_LEN..13 + 2 * ID_LEN].copy_from_slice(receiver);
    info[13 + 2 * ID_LEN..].copy_from_slice(&session.to_le_bytes());
    let mut okm = Zeroizing::new([0u8; 2 * KEY_LEN]);
    hk.expand(&info, &mut okm[..]).unwrap_or_else(|_| unreachable!());
    let mut to_receiver = Zeroizing::new([0u8; KEY_LEN]);
    let mut to_sender = Zeroizing::new([0u8; KEY_LEN]);
    to_receiver.copy_from_slice(&okm[..KEY_LEN]);
    to_sender.copy_from_slice(&okm[KEY_LEN..]);
    (to_receiver, to_sender)
}

/// The AEAD nonce of a packet: the direction, three zero bytes, the counter
pub fn nonce(direction: u8, counter: u64) -> [u8; 12] {
    let mut n = [0u8; 12];
    n[0] = direction;
    n[4..].copy_from_slice(&counter.to_le_bytes());
    n
}

fn cipher(key: &[u8; KEY_LEN]) -> ChaCha20Poly1305 {
    // The crate's zeroize feature clears its copy of the key when dropped
    ChaCha20Poly1305::new(&(*key).into())
}

/// Seals the packets of one direction of a session
pub(crate) struct Sealer {
    cipher: ChaCha20Poly1305,
    direction: u8,
    session: u32,
    next: u64,
}

impl Sealer {
    pub(crate) fn new(key: &[u8; KEY_LEN], direction: u8, session: u32) -> Sealer {
        Sealer { cipher: cipher(key), direction, session, next: 0 }
    }

    /// Writes the header into `buf` and seals the `plain` bytes already at
    /// `buf[HEADER..]` in place, the tag after them. Returns the datagram's
    /// length; None once the counter would wrap (a new session is needed)
    /// or if `buf` is too short.
    pub(crate) fn seal(&mut self, buf: &mut [u8], kind: u8, flags: u16, plain: usize) -> Option<usize> {
        let len = HEADER + plain + TAG;
        if self.next == u64::MAX || buf.len() < len {
            return None;
        }
        let counter = self.next;
        self.next += 1;
        wire::write_header(buf, kind, flags, self.session, counter);
        let (head, rest) = buf.split_at_mut(HEADER);
        let (body, tail) = rest.split_at_mut(plain);
        let n = Nonce::from(nonce(self.direction, counter));
        let tag = self.cipher.encrypt_inout_detached(&n, head, body.into()).ok()?;
        tail[..TAG].copy_from_slice(&tag);
        Some(len)
    }

    #[cfg(test)]
    pub(crate) fn next_counter(&self) -> u64 {
        self.next
    }
}

/// Why a sealed packet was dropped
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenError {
    /// Its counter was seen, or is older than the window
    Replay,
    /// Not sealed with this key, or changed on the way
    Auth,
}

/// Checks and opens the packets of one direction of a session
pub(crate) struct Opener {
    cipher: ChaCha20Poly1305,
    direction: u8,
    window: ReplayWindow,
}

impl Opener {
    pub(crate) fn new(key: &[u8; KEY_LEN], direction: u8) -> Opener {
        Opener { cipher: cipher(key), direction, window: ReplayWindow::default() }
    }

    /// Opens a sealed datagram in place: on success `buf[HEADER..HEADER +
    /// plain]` holds the plaintext (returned: its length). The replay
    /// window is checked first and moved only for an authentic packet.
    pub(crate) fn open(&mut self, buf: &mut [u8], h: &Header) -> Result<usize, OpenError> {
        if buf.len() < HEADER + TAG {
            return Err(OpenError::Auth);
        }
        self.window.check(h.counter).map_err(|_| OpenError::Replay)?;
        let plain = buf.len() - HEADER - TAG;
        let (head, rest) = buf.split_at_mut(HEADER);
        let (body, tag) = rest.split_at_mut(plain);
        let Ok(tag) = Tag::try_from(&tag[..]) else { return Err(OpenError::Auth) };
        let n = Nonce::from(nonce(self.direction, h.counter));
        self.cipher.decrypt_inout_detached(&n, head, body.into(), &tag).map_err(|_| OpenError::Auth)?;
        self.window.commit(h.counter);
        Ok(plain)
    }
}

/// A sliding window over the last [`ReplayWindow::SIZE`] counters
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ReplayWindow {
    /// None before the first packet
    highest: Option<u64>,
    /// Bit i: `highest - i` was seen
    seen: u64,
}

impl ReplayWindow {
    pub(crate) const SIZE: u64 = 64;

    /// Ok when `counter` may be new: ahead of the highest, or within the
    /// window and not seen
    pub(crate) fn check(&self, counter: u64) -> Result<(), ()> {
        let Some(highest) = self.highest else { return Ok(()) };
        if counter > highest {
            return Ok(());
        }
        let back = highest - counter;
        if back >= Self::SIZE || self.seen & (1 << back) != 0 {
            return Err(());
        }
        Ok(())
    }

    /// Marks `counter` seen (after [`ReplayWindow::check`] and the tag)
    pub(crate) fn commit(&mut self, counter: u64) {
        match self.highest {
            None => {
                self.highest = Some(counter);
                self.seen = 1;
            }
            Some(h) if counter > h => {
                let shift = counter - h;
                self.seen = if shift >= Self::SIZE { 0 } else { self.seen << shift };
                self.seen |= 1;
                self.highest = Some(counter);
            }
            Some(h) => {
                let back = h - counter;
                if back < Self::SIZE {
                    self.seen |= 1 << back;
                }
            }
        }
    }
}

/// A token bucket: at most `burst` at once, `per_sec` a second after that
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bucket {
    tokens_milli: u64,
    burst: u64,
    per_sec: u64,
    last: Option<std::time::Instant>,
    /// Refused since the last [`Bucket::take_refused`]
    refused: u64,
}

impl Bucket {
    pub(crate) const fn new(burst: u64, per_sec: u64) -> Bucket {
        Bucket { tokens_milli: burst * 1000, burst, per_sec, last: None, refused: 0 }
    }

    pub(crate) fn take(&mut self, now: std::time::Instant) -> bool {
        if let Some(last) = self.last {
            let ms = now.saturating_duration_since(last).as_millis().min(u128::from(u32::MAX)) as u64;
            self.tokens_milli = (self.tokens_milli + ms * self.per_sec).min(self.burst * 1000);
        }
        self.last = Some(now);
        if self.tokens_milli >= 1000 {
            self.tokens_milli -= 1000;
            true
        } else {
            self.refused += 1;
            false
        }
    }

    pub(crate) fn take_refused(&mut self) -> u64 {
        std::mem::take(&mut self.refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{DIR_TO_RECEIVER, DIR_TO_SENDER, REPORT_PLAIN, kind};

    #[test]
    fn nonces_differ_by_direction_and_counter() {
        // The construction: direction, zeros, counter
        assert_eq!(nonce(1, 0x0102_0304_0506_0708), [1, 0, 0, 0, 8, 7, 6, 5, 4, 3, 2, 1]);
        let mut seen = std::collections::HashSet::new();
        for dir in [DIR_TO_RECEIVER, DIR_TO_SENDER] {
            for c in (0..1000u64).chain([u64::MAX - 1]) {
                assert!(seen.insert(nonce(dir, c)), "nonce repeated");
            }
        }
    }

    #[test]
    fn session_keys_differ_per_direction_and_session() {
        let ltk = [9u8; KEY_LEN];
        let (s, r) = ([1u8; ID_LEN], [2u8; ID_LEN]);
        let (a1, b1) = session_keys(&ltk, &s, &r, &[3; NONCE_LEN], &[4; NONCE_LEN], 77);
        let (a2, b2) = session_keys(&ltk, &s, &r, &[3; NONCE_LEN], &[5; NONCE_LEN], 77);
        let (a3, _) = session_keys(&ltk, &s, &r, &[3; NONCE_LEN], &[4; NONCE_LEN], 78);
        assert_ne!(*a1, *b1);
        assert_ne!(*a1, *a2);
        assert_ne!(*b1, *b2);
        assert_ne!(*a1, *a3);
        // Deterministic for the same inputs: both sides agree
        let (a1b, b1b) = session_keys(&ltk, &s, &r, &[3; NONCE_LEN], &[4; NONCE_LEN], 77);
        assert_eq!((*a1, *b1), (*a1b, *b1b));
    }

    fn sealed(sealer: &mut Sealer, value: u8) -> Vec<u8> {
        let mut buf = vec![0u8; HEADER + REPORT_PLAIN + TAG];
        buf[HEADER..HEADER + REPORT_PLAIN].fill(value);
        let len = sealer.seal(&mut buf, kind::REPORT, 0, REPORT_PLAIN).unwrap();
        buf.truncate(len);
        buf
    }

    #[test]
    fn seal_open_round_trip_and_tampering() {
        let key = [5u8; KEY_LEN];
        let mut sealer = Sealer::new(&key, DIR_TO_SENDER, 42);
        let mut opener = Opener::new(&key, DIR_TO_SENDER);
        let good = sealed(&mut sealer, 0xAB);
        let h = wire::parse_header(&good).unwrap();
        assert_eq!((h.session, h.counter), (42, 0));
        // Any changed byte, header or body or tag, fails
        for i in 0..good.len() {
            let mut bad = good.clone();
            bad[i] ^= 0x01;
            let Ok(hb) = wire::parse_header(&bad) else { continue };
            assert_eq!(opener.open(&mut bad, &hb), Err(OpenError::Auth), "byte {i}");
        }
        let mut ok = good.clone();
        assert_eq!(opener.open(&mut ok, &h), Ok(REPORT_PLAIN));
        assert!(ok[HEADER..HEADER + REPORT_PLAIN].iter().all(|&b| b == 0xAB));
        // The same packet again: a replay
        let mut again = good.clone();
        assert_eq!(opener.open(&mut again, &h), Err(OpenError::Replay));
        // The other direction's key or direction does not open it
        let mut other = Opener::new(&key, DIR_TO_RECEIVER);
        let mut copy = sealed(&mut sealer, 1);
        let hc = wire::parse_header(&copy).unwrap();
        assert_eq!(other.open(&mut copy, &hc), Err(OpenError::Auth));
        let mut wrong_key = Opener::new(&[6u8; KEY_LEN], DIR_TO_SENDER);
        let mut copy = sealed(&mut sealer, 1);
        let hc = wire::parse_header(&copy).unwrap();
        assert_eq!(wrong_key.open(&mut copy, &hc), Err(OpenError::Auth));
    }

    #[test]
    fn the_counter_never_wraps() {
        let mut sealer = Sealer::new(&[1; KEY_LEN], DIR_TO_SENDER, 1);
        sealer.next = u64::MAX - 1;
        let mut buf = [0u8; HEADER + TAG];
        assert!(sealer.seal(&mut buf, kind::BYE, 0, 0).is_some());
        assert_eq!(sealer.next_counter(), u64::MAX);
        assert!(sealer.seal(&mut buf, kind::BYE, 0, 0).is_none());
    }

    #[test]
    fn the_window_takes_reordering_and_drops_replays() {
        let mut w = ReplayWindow::default();
        for c in [5u64, 7, 6, 100, 40, 99] {
            assert!(w.check(c).is_ok(), "{c}");
            w.commit(c);
        }
        for c in [5u64, 6, 7, 100, 40, 99, 36, 0] {
            assert!(w.check(c).is_err(), "{c} again or too old");
        }
        // Within the window and not seen
        assert!(w.check(41).is_ok() && w.check(98).is_ok() && w.check(101).is_ok());
        // A jump beyond the window forgets everything before
        w.commit(1000);
        assert!(w.check(999).is_ok() && w.check(1000).is_err() && w.check(936).is_err());
    }

    #[test]
    fn the_bucket_limits_the_rate() {
        let t0 = std::time::Instant::now();
        let mut b = Bucket::new(5, 10);
        assert_eq!((0..20).filter(|_| b.take(t0)).count(), 5);
        assert_eq!(b.take_refused(), 15);
        // 10 a second after the burst
        let later = t0 + std::time::Duration::from_millis(1000);
        assert_eq!((0..20).filter(|_| b.take(later)).count(), 5);
        let mut b = Bucket::new(5, 10);
        let mut granted = 0;
        for ms in 0..10_000u64 {
            granted += usize::from(b.take(t0 + std::time::Duration::from_millis(ms)));
        }
        assert!((100..=106).contains(&granted), "{granted}");
    }

    #[test]
    fn macs_check_in_constant_time_api() {
        let t = mac(b"key", &[b"a", b"b"]);
        assert!(mac_ok(b"key", &[b"ab"], &t));
        assert!(!mac_ok(b"key", &[b"ab"], &[0u8; MAC_LEN]));
        assert!(!mac_ok(b"other", &[b"ab"], &t));
    }
}
