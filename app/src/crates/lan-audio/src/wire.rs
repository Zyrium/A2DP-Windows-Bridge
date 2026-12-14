//! The datagrams of the link, version 2: paired, authenticated and
//! encrypted. Version 1 (plain PCM, anyone could send) is dropped.
//!
//! # Header
//!
//! Every datagram starts with 20 bytes (integers little-endian):
//!
//! | bytes  | field                                                       |
//! |--------|-------------------------------------------------------------|
//! | 0..4   | magic `BCPL`                                                |
//! | 4      | version, [`VERSION`] (2)                                    |
//! | 5      | kind ([`kind`])                                             |
//! | 6..8   | flags, per kind (0 where none)                              |
//! | 8..12  | session: chosen by the receiver (sealed kinds; else 0)      |
//! | 12..20 | counter: per session and direction (sealed kinds; else 0)   |
//!
//! # Kinds in the clear
//!
//! Discovery (no secrets; S = a sending PC, R = a receiving PC):
//!
//! - `PROBE` S→R, broadcast: the header and 108 zero bytes, exactly
//!   [`PROBE_LEN`] (padded so that the answer is never larger).
//! - `ANNOUNCE` R→S: R's install id (16), name length (1), name (64, zero
//!   padded): [`ANNOUNCE_LEN`]. Flag bit 0: pairing is open on R.
//!
//! Pairing (SPAKE2 on Ed25519, crate spake2; S is side A, R side B; the
//! identities are the two install ids, the password the 6-digit code):
//!
//! 1. `PAIR_START` S→R: S's id, R's id, S's name length and name (64), the
//!    SPAKE2 message of A (33): [`PAIR_START_LEN`].
//! 2. `PAIR_REPLY` R→S: S's id, R's id, R's name length and name, the
//!    SPAKE2 message of B: [`PAIR_REPLY_LEN`] (as long as the start).
//! 3. `PAIR_CONFIRM` S→R: S's id, R's id, MAC_S (32): [`PAIR_CONFIRM_LEN`].
//! 4. `PAIR_RESULT` R→S: S's id, R's id, MAC_R or zeros (32):
//!    [`PAIR_RESULT_LEN`]. Flags: [`PAIR_OK`], [`PAIR_WRONG_CODE`],
//!    [`PAIR_CLOSED`] (not open, expired, or closed after
//!    [`crate::MAX_PAIR_FAILURES`] wrong codes), [`PAIR_BUSY`].
//!
//! With K the SPAKE2 key, PRK = HKDF-Extract(salt "bcpl2 pairing", K) and
//! T = the start datagram ‖ the reply datagram (both whole):
//! k_cs = Expand(PRK, "confirm sender"), k_cr = Expand(PRK, "confirm
//! receiver"), MAC_S = HMAC-SHA256(k_cs, T), MAC_R = HMAC-SHA256(k_cr, T),
//! and the long-term key LTK = Expand(PRK, "long-term key"). S proves the
//! code first; R answers with MAC_R only after MAC_S checked out, so a
//! party without the code learns nothing it could test offline: each wrong
//! guess costs one online attempt, and R closes pairing after three. A
//! recorded exchange replayed to R meets a fresh SPAKE2 message of R and
//! fails its confirmation. The names are in T: both MACs cover them.
//!
//! Session handshake (each time S starts, and when R stopped answering),
//! with k_hs = HKDF(salt "bcpl2 handshake", LTK, info "handshake mac"):
//!
//! 1. `SESSION_INIT` S→R: S's id, R's id, nonce_s (16 random bytes), a
//!    cookie (16; zeros the first time), MAC (32) = HMAC-SHA256(k_hs, the
//!    datagram before the MAC): [`SESSION_INIT_LEN`].
//! 2. Without a current cookie for its source address R answers only
//!    `SESSION_COOKIE` R→S: S's id, R's id, nonce_s, cookie (16) =
//!    HMAC-SHA256(secret, "bcpl2 cookie" ‖ source address (IPv6 form, 16)
//!    ‖ source port ‖ S's id ‖ nonce_s), cut to 16 bytes:
//!    [`SESSION_COOKIE_LEN`], shorter than the init. R keeps no state for
//!    it; its secret is random, replaced every 5 s, the one before still
//!    accepted (a cookie holds 5 to 10 s, without any clock shared with S).
//!    S sends the same init again with that cookie, once per nonce.
//! 3. `SESSION_ACCEPT` R→S, header session = a fresh random session id: S's
//!    id, R's id, nonce_s, nonce_r (16 random bytes), MAC as above:
//!    [`SESSION_ACCEPT_LEN`] (as long as the init).
//!
//! Both then derive 64 bytes = HKDF-SHA256(salt nonce_s ‖ nonce_r, LTK,
//! info "bcpl2 session" ‖ S's id ‖ R's id ‖ session): the key S→R, then
//! the key R→S.
//!
//! R checks an init in this order, with no state and no allocation: paired
//! PC, MAC, cookie. Only an init with a current cookie for the address it
//! came from goes further: a recorded init is useless once the secret
//! changed, and a spoofed source never sees its cookie. Cookies go out at a
//! limited rate (a generous one: they are cheap and never longer than the
//! init). Past the cookie, R drops an init whose nonce it saw lately (a
//! replay) and accepts at most a few a second per paired PC, from that
//! PC's own budget, into that PC's own place for one handshake in progress:
//! one PC's traffic, or recordings of it, cannot take another PC's turn.
//! The handshake waits there until the first sealed packet of the session
//! proves that S holds the key *and* saw nonce_r: only then does S get a
//! slot.
//!
//! S sends audio, hellos and its goodbye only while something authentic
//! came from R within the last 3 s; otherwise only inits, once a second
//! (captured audio is dropped meanwhile). A new address for R ends the
//! session: nothing sealed goes there before a handshake there succeeded.
//!
//! # Sealed kinds
//!
//! Header ‖ ChaCha20-Poly1305(key of the direction, nonce, plaintext,
//! associated data = the 20 header bytes) ‖ tag (16). The nonce is the
//! direction (1: S→R, 2: R→S) as one byte, three zero bytes and the
//! counter (8, little-endian): unique per key because each sender of a
//! direction counts up from 0 and never wraps, and the keys themselves are
//! new for every session and different per direction. The receiving side
//! keeps a 64-packet sliding window on the counter: duplicates and older
//! packets are dropped before any use (replay).
//!
//! - `AUDIO` S→R: seq (4), rate (4: 44100 or 48000), interleaved s16
//!   stereo, 1..=[`MAX_FRAMES`] frames. seq counts audio packets from 0
//!   (wrapping) for the loss count; the counter is for the crypto.
//! - `HELLO` S→R, once a second (the keepalive): rate (4: 0 before audio,
//!   else 44100 or 48000), flags (1: bit 0 = send me the microphone), name
//!   length (1), name (64, zero padded).
//! - `BYE` S→R: empty; S stops, R frees the slot at once.
//! - `REPORT` R→S, once a second: audio packets received (8) and lost (8).
//! - `MIC` R→S: seq (4), rate (4: 8000, 16000, 24000, 32000, 44100 or 48000),
//!   channels (1: 1 or 2), 3 zero bytes, interleaved s16 (5 ms).
//!
//! # Checks
//!
//! Before anything is authenticated a datagram costs a fixed amount of
//! work: a header parse, a lookup in fixed tables, and at most one MAC or
//! AEAD check, without allocating; anything that fails is counted and
//! dropped. The parsers here never panic on any input.

/// "BCPL"
pub const MAGIC: [u8; 4] = *b"BCPL";
/// The wire version; datagrams of any other version are dropped
pub const VERSION: u8 = 2;
pub const HEADER: usize = 20;
/// Poly1305 tag
pub const TAG: usize = 16;
/// Most frames in one audio or microphone packet (10 ms at 48 kHz; the
/// senders here send 5 ms)
pub const MAX_FRAMES: usize = 480;
/// Bytes of one s16 stereo frame
pub const FRAME_BYTES: usize = 4;
/// Longest display name, in bytes
pub const MAX_NAME: usize = 64;
/// An install id
pub const ID_LEN: usize = 16;
/// A long-term or session key
pub const KEY_LEN: usize = 32;
/// A handshake nonce
pub const NONCE_LEN: usize = 16;
/// HMAC-SHA256
pub const MAC_LEN: usize = 32;
/// A session cookie (truncated HMAC-SHA256)
pub const COOKIE_LEN: usize = 16;
/// A SPAKE2 message (Ed25519 group: a side byte and a point)
pub const SPAKE_MSG: usize = 33;

/// The kinds (byte 5)
pub mod kind {
    pub const PROBE: u8 = 0x01;
    pub const ANNOUNCE: u8 = 0x02;
    pub const PAIR_START: u8 = 0x10;
    pub const PAIR_REPLY: u8 = 0x11;
    pub const PAIR_CONFIRM: u8 = 0x12;
    pub const PAIR_RESULT: u8 = 0x13;
    pub const SESSION_INIT: u8 = 0x20;
    pub const SESSION_ACCEPT: u8 = 0x21;
    pub const SESSION_COOKIE: u8 = 0x22;
    pub const AUDIO: u8 = 0x30;
    pub const HELLO: u8 = 0x31;
    pub const BYE: u8 = 0x32;
    pub const REPORT: u8 = 0x40;
    pub const MIC: u8 = 0x41;
}

pub const PROBE_LEN: usize = 128;
pub const ANNOUNCE_LEN: usize = HEADER + ID_LEN + 1 + MAX_NAME;
pub const PAIR_START_LEN: usize = HEADER + 2 * ID_LEN + 1 + MAX_NAME + SPAKE_MSG;
pub const PAIR_REPLY_LEN: usize = PAIR_START_LEN;
pub const PAIR_CONFIRM_LEN: usize = HEADER + 2 * ID_LEN + MAC_LEN;
pub const PAIR_RESULT_LEN: usize = PAIR_CONFIRM_LEN;
pub const SESSION_INIT_LEN: usize = HEADER + 2 * ID_LEN + NONCE_LEN + COOKIE_LEN + MAC_LEN;
pub const SESSION_COOKIE_LEN: usize = HEADER + 2 * ID_LEN + NONCE_LEN + COOKIE_LEN;
pub const SESSION_ACCEPT_LEN: usize = SESSION_INIT_LEN;

/// ANNOUNCE flag: pairing is open
pub const ANNOUNCE_PAIRING_OPEN: u16 = 1;
/// PAIR_RESULT flags
pub const PAIR_OK: u16 = 0;
pub const PAIR_WRONG_CODE: u16 = 1;
pub const PAIR_CLOSED: u16 = 2;
pub const PAIR_BUSY: u16 = 3;
/// HELLO flag byte: the sender wants the microphone
pub const HELLO_WANTS_MIC: u8 = 1;

/// Plaintext bytes before the PCM of an audio packet (seq, rate)
pub const AUDIO_PREFIX: usize = 8;
/// Plaintext of a hello
pub const HELLO_PLAIN: usize = 4 + 1 + 1 + MAX_NAME;
/// Plaintext of a report
pub const REPORT_PLAIN: usize = 16;
/// Plaintext bytes before the PCM of a microphone packet (seq, rate,
/// channels, 3 zero bytes)
pub const MIC_PREFIX: usize = 12;
/// Longest valid datagram (a full microphone packet)
pub const MAX_DATAGRAM: usize = HEADER + MIC_PREFIX + MAX_FRAMES * FRAME_BYTES + TAG;

/// Direction byte of the nonce: sending PC to receiving PC
pub const DIR_TO_RECEIVER: u8 = 1;
/// Direction byte of the nonce: receiving PC to sending PC
pub const DIR_TO_SENDER: u8 = 2;

/// The sample rates the link carries forward
pub fn is_supported_rate(rate: u32) -> bool {
    rate == 44_100 || rate == 48_000
}

/// The sample rates of the microphone direction
pub fn is_mic_rate(rate: u32) -> bool {
    matches!(rate, 8_000 | 16_000 | 24_000 | 32_000 | 44_100 | 48_000)
}

/// Frames in 5 ms at `rate` (220 at 44.1 kHz)
pub fn frames_per_packet(rate: u32) -> usize {
    (rate / 200) as usize
}

/// Whether a kind is sealed with the session keys, and in which direction
pub fn sealed_direction(kind: u8) -> Option<u8> {
    match kind {
        kind::AUDIO | kind::HELLO | kind::BYE => Some(DIR_TO_RECEIVER),
        kind::REPORT | kind::MIC => Some(DIR_TO_SENDER),
        _ => None,
    }
}

/// The fixed fields of a datagram
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub kind: u8,
    pub flags: u16,
    pub session: u32,
    pub counter: u64,
}

/// Why a datagram was dropped before any key was used
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("shorter than the header")]
    Short,
    #[error("bad magic")]
    Magic,
    #[error("another version")]
    Version,
    #[error("unknown kind")]
    Kind,
    #[error("bad length")]
    Length,
    #[error("session 0")]
    Session,
}

pub(crate) fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}

pub(crate) fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

pub(crate) fn u64_at(b: &[u8], o: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(a)
}

pub(crate) fn id_at(b: &[u8], o: usize) -> [u8; ID_LEN] {
    let mut a = [0u8; ID_LEN];
    a.copy_from_slice(&b[o..o + ID_LEN]);
    a
}

/// The length a clear kind must have, or the bounds of a sealed one
fn length_ok(kind: u8, len: usize) -> bool {
    let sealed =
        |min_plain: usize, max_plain: usize| len >= HEADER + min_plain + TAG && len <= HEADER + max_plain + TAG;
    match kind {
        kind::PROBE => len == PROBE_LEN,
        kind::ANNOUNCE => len == ANNOUNCE_LEN,
        kind::PAIR_START => len == PAIR_START_LEN,
        kind::PAIR_REPLY => len == PAIR_REPLY_LEN,
        kind::PAIR_CONFIRM => len == PAIR_CONFIRM_LEN,
        kind::PAIR_RESULT => len == PAIR_RESULT_LEN,
        kind::SESSION_INIT => len == SESSION_INIT_LEN,
        kind::SESSION_ACCEPT => len == SESSION_ACCEPT_LEN,
        kind::SESSION_COOKIE => len == SESSION_COOKIE_LEN,
        kind::AUDIO => {
            sealed(AUDIO_PREFIX + FRAME_BYTES, AUDIO_PREFIX + MAX_FRAMES * FRAME_BYTES)
                && (len - HEADER - TAG - AUDIO_PREFIX).is_multiple_of(FRAME_BYTES)
        }
        kind::HELLO => len == HEADER + HELLO_PLAIN + TAG,
        kind::BYE => len == HEADER + TAG,
        kind::REPORT => len == HEADER + REPORT_PLAIN + TAG,
        kind::MIC => {
            sealed(MIC_PREFIX + 2, MIC_PREFIX + MAX_FRAMES * FRAME_BYTES)
                && (len - HEADER - TAG - MIC_PREFIX).is_multiple_of(2)
        }
        _ => false,
    }
}

/// Checks a datagram's header, kind and length (not its contents, which
/// need keys or the kind's own parser). Never panics.
pub fn parse_header(b: &[u8]) -> Result<Header, ParseError> {
    if b.len() < HEADER {
        return Err(ParseError::Short);
    }
    if b[0..4] != MAGIC {
        return Err(ParseError::Magic);
    }
    if b[4] != VERSION {
        return Err(ParseError::Version);
    }
    let h = Header { kind: b[5], flags: u16_at(b, 6), session: u32_at(b, 8), counter: u64_at(b, 12) };
    let known = matches!(
        h.kind,
        kind::PROBE
            | kind::ANNOUNCE
            | kind::PAIR_START
            | kind::PAIR_REPLY
            | kind::PAIR_CONFIRM
            | kind::PAIR_RESULT
            | kind::SESSION_INIT
            | kind::SESSION_ACCEPT
            | kind::SESSION_COOKIE
            | kind::AUDIO
            | kind::HELLO
            | kind::BYE
            | kind::REPORT
            | kind::MIC
    );
    if !known {
        return Err(ParseError::Kind);
    }
    if !length_ok(h.kind, b.len()) {
        return Err(ParseError::Length);
    }
    let needs_session = sealed_direction(h.kind).is_some() || h.kind == kind::SESSION_ACCEPT;
    if needs_session && h.session == 0 {
        return Err(ParseError::Session);
    }
    Ok(h)
}

/// Writes a header into `buf[..HEADER]`
pub fn write_header(buf: &mut [u8], kind: u8, flags: u16, session: u32, counter: u64) {
    buf[0..4].copy_from_slice(&MAGIC);
    buf[4] = VERSION;
    buf[5] = kind;
    buf[6..8].copy_from_slice(&flags.to_le_bytes());
    buf[8..12].copy_from_slice(&session.to_le_bytes());
    buf[12..20].copy_from_slice(&counter.to_le_bytes());
}

/// The longest prefix of `name` of at most [`MAX_NAME`] bytes that ends on
/// a character boundary
pub fn truncate_name(name: &str) -> &str {
    if name.len() <= MAX_NAME {
        return name;
    }
    let mut end = MAX_NAME;
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    &name[..end]
}

/// Writes a name field: its length (1) and the name, zero padded to
/// [`MAX_NAME`]
pub(crate) fn write_name(buf: &mut [u8], name: &str) {
    let name = truncate_name(name);
    buf[0] = name.len() as u8;
    buf[1..1 + MAX_NAME].fill(0);
    buf[1..1 + name.len()].copy_from_slice(name.as_bytes());
}

/// Reads a name field; None when its length is out of range or it is not
/// UTF-8
pub(crate) fn read_name(buf: &[u8]) -> Option<&str> {
    let len = usize::from(buf[0]);
    if len > MAX_NAME {
        return None;
    }
    std::str::from_utf8(&buf[1..1 + len]).ok()
}

/// A probe: the header and zeros
pub fn encode_probe(buf: &mut [u8; PROBE_LEN]) -> usize {
    buf.fill(0);
    write_header(buf, kind::PROBE, 0, 0, 0);
    PROBE_LEN
}

/// An announce of the receiving PC `id`
pub fn encode_announce(buf: &mut [u8], id: &[u8; ID_LEN], name: &str, pairing_open: bool) -> usize {
    let flags = if pairing_open { ANNOUNCE_PAIRING_OPEN } else { 0 };
    write_header(buf, kind::ANNOUNCE, flags, 0, 0);
    buf[HEADER..HEADER + ID_LEN].copy_from_slice(id);
    write_name(&mut buf[HEADER + ID_LEN..], name);
    ANNOUNCE_LEN
}

/// An announce's fields: id, name, pairing open
pub fn parse_announce(b: &[u8]) -> Option<([u8; ID_LEN], &str, bool)> {
    let h = parse_header(b).ok()?;
    if h.kind != kind::ANNOUNCE {
        return None;
    }
    let name = read_name(&b[HEADER + ID_LEN..])?;
    Some((id_at(b, HEADER), name, h.flags & ANNOUNCE_PAIRING_OPEN != 0))
}

// Answers are never longer than what they answer (no amplification), and a
// 5 ms stereo packet at 48 kHz fits an Ethernet frame unfragmented
const _: () = {
    assert!(ANNOUNCE_LEN <= PROBE_LEN);
    assert!(PAIR_REPLY_LEN == PAIR_START_LEN);
    assert!(PAIR_RESULT_LEN <= PAIR_CONFIRM_LEN && PAIR_RESULT_LEN <= PAIR_START_LEN);
    assert!(SESSION_ACCEPT_LEN == SESSION_INIT_LEN);
    assert!(SESSION_COOKIE_LEN <= SESSION_INIT_LEN);
    assert!(HEADER + AUDIO_PREFIX + 240 * FRAME_BYTES + TAG <= 1472);
    assert!(HEADER + MIC_PREFIX + 240 * FRAME_BYTES + TAG <= 1472);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_round_trip() {
        let mut buf = [0u8; HEADER + REPORT_PLAIN + TAG];
        write_header(&mut buf, kind::REPORT, 0x0102, 0xDEAD_BEEF, u64::MAX - 1);
        assert_eq!(&buf[0..6], b"BCPL\x02\x40");
        assert_eq!(
            parse_header(&buf),
            Ok(Header { kind: kind::REPORT, flags: 0x0102, session: 0xDEAD_BEEF, counter: u64::MAX - 1 })
        );
    }

    #[test]
    fn announce_round_trip() {
        let mut buf = [0u8; ANNOUNCE_LEN];
        let id = [7u8; ID_LEN];
        encode_announce(&mut buf, &id, "Office PC", true);
        assert_eq!(parse_announce(&buf), Some((id, "Office PC", true)));
        // A 3-byte character past 64 bytes is cut before it
        let long = format!("{}{}", "a".repeat(63), "\u{3042}");
        encode_announce(&mut buf, &id, &long, false);
        assert_eq!(parse_announce(&buf), Some((id, &long[..63], false)));
        buf[HEADER + ID_LEN] = 65;
        assert_eq!(parse_announce(&buf), None);
    }

    #[test]
    fn truncation() {
        assert_eq!(truncate_name("PC"), "PC");
        let exact = "x".repeat(64);
        assert_eq!(truncate_name(&exact), exact);
        assert_eq!(truncate_name(&"\u{00e9}".repeat(40)).len(), 64);
        assert_eq!(truncate_name(&"\u{3042}".repeat(30)).len(), 63);
    }

    #[test]
    fn malformed_rejected() {
        let mut probe = [0u8; PROBE_LEN];
        encode_probe(&mut probe);
        assert!(parse_header(&probe).is_ok());
        let with = |f: &dyn Fn(&mut Vec<u8>)| {
            let mut v = probe.to_vec();
            f(&mut v);
            v
        };
        let mut audio = vec![0u8; HEADER + AUDIO_PREFIX + 240 * FRAME_BYTES + TAG];
        write_header(&mut audio, kind::AUDIO, 0, 1, 0);
        assert!(parse_header(&audio).is_ok());
        let cases: Vec<(&str, Vec<u8>, ParseError)> = vec![
            ("empty", vec![], ParseError::Short),
            ("short", probe[..HEADER - 1].to_vec(), ParseError::Short),
            ("magic", with(&|v| v[0] = b'X'), ParseError::Magic),
            ("version 1", with(&|v| v[4] = 1), ParseError::Version),
            ("version 3", with(&|v| v[4] = 3), ParseError::Version),
            ("kind 0", with(&|v| v[5] = 0), ParseError::Kind),
            ("kind 0x7F", with(&|v| v[5] = 0x7F), ParseError::Kind),
            ("probe short", probe[..PROBE_LEN - 1].to_vec(), ParseError::Length),
            ("probe long", [&probe[..], &[0]].concat(), ParseError::Length),
            ("audio odd", audio[..audio.len() - 2].to_vec(), ParseError::Length),
            ("audio no frames", audio[..HEADER + AUDIO_PREFIX + TAG].to_vec(), ParseError::Length),
            (
                "audio session 0",
                {
                    let mut a = audio.clone();
                    a[8..12].fill(0);
                    a
                },
                ParseError::Session,
            ),
        ];
        for (what, bytes, err) in cases {
            assert_eq!(parse_header(&bytes), Err(err), "{what}");
        }
    }

    #[test]
    fn version_1_datagrams_are_dropped() {
        // A v1 audio packet: 20-byte header, version 1, kind 1, PCM
        let mut v1 = vec![0u8; 20 + 960];
        v1[0..4].copy_from_slice(b"BCPL");
        v1[4] = 1;
        v1[5] = 1;
        v1[8] = 1;
        v1[16..20].copy_from_slice(&48_000u32.to_le_bytes());
        assert_eq!(parse_header(&v1), Err(ParseError::Version));
    }

    #[test]
    fn random_bytes_never_panic() {
        // A fixed xorshift sequence: reproducible, no dependency
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut buf = [0u8; MAX_DATAGRAM + 64];
        for i in 0..50_000 {
            let len = next() as usize % buf.len();
            for b in buf[..len].iter_mut() {
                *b = next() as u8;
            }
            // Most of them with a valid start, so the length checks run too
            if i % 4 != 0 && len >= 6 {
                buf[0..4].copy_from_slice(&MAGIC);
                buf[4] = VERSION;
                buf[5] = [kind::PROBE, kind::ANNOUNCE, kind::PAIR_START, kind::SESSION_INIT, kind::AUDIO, kind::MIC]
                    [(next() % 6) as usize];
            }
            let _ = parse_header(&buf[..len]);
            let _ = parse_announce(&buf[..len]);
        }
    }
}
