//! PC audio link against a receiving core that runs on this PC as its own
//! process (`bluecaster-core --cli ... -m pc_link --pc-link-key <key>`,
//! streaming to the emulator's virtual headset), over this PC's real network
//! interfaces: the broadcast search and the send role with no address.
//! Ignored unless asked for, with the core's port and key in the
//! environment (nothing plays on this PC's outputs: the test tone goes to
//! the receiving core, whose stream reads it):
//!
//! ```text
//! set BC_PC_LINK_LIVE_PORT=<the core's --pc-link-port>
//! set BC_PC_LINK_LIVE_KEY=<the core's --pc-link-key>
//! cargo test -p bluecaster-core --test pc_link_live -- --ignored --nocapture
//! ```

use std::net::IpAddr;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use bluecaster_core::pc_link::{Config, MicConfig, PcLink, SendSource, TEST_RECEIVER_ID};

/// The receiving core's port and key; None (the test does nothing) when
/// the environment does not name them
fn live() -> Option<(u16, [u8; 32])> {
    let port = std::env::var("BC_PC_LINK_LIVE_PORT").ok()?.parse().ok()?;
    let hex = std::env::var("BC_PC_LINK_LIVE_KEY").ok()?;
    let bytes: Vec<u8> = (0..hex.len())
        .step_by(2)
        .filter_map(|i| hex.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok()))
        .collect();
    Some((port, bytes.try_into().ok()?))
}

/// What kind of address it is (the address itself is not printed)
fn kind(address: &str) -> &'static str {
    match address.parse::<IpAddr>() {
        Ok(a) if a.is_loopback() => "loopback",
        Ok(IpAddr::V4(_)) => "IPv4",
        Ok(IpAddr::V6(v6)) if v6.segments()[0] & 0xffc0 == 0xfe80 => "IPv6 link-local",
        Ok(IpAddr::V6(_)) => "IPv6",
        Err(_) => "not an address",
    }
}

#[test]
#[ignore = "needs a receiving core: BC_PC_LINK_LIVE_PORT, BC_PC_LINK_LIVE_KEY"]
fn a_scan_finds_the_receiving_core_by_broadcast() {
    let Some((port, _)) = live() else { return };
    let link = PcLink::default();
    let started = Instant::now();
    let found = link.scan(port, None);
    let id = lan_audio::id_to_hex(&TEST_RECEIVER_ID);
    let answers: Vec<&str> = found.iter().filter(|f| f.id == id).map(|f| kind(&f.address)).collect();
    println!(
        "scan: {} PC(s) in {} ms, the receiving core {} time(s), from {answers:?}",
        found.len(),
        started.elapsed().as_millis(),
        answers.len()
    );
    assert!(!answers.is_empty(), "the receiving core was not found");
}

#[test]
#[ignore = "needs a receiving core: BC_PC_LINK_LIVE_PORT, BC_PC_LINK_LIVE_KEY"]
fn the_send_role_finds_the_receiving_core_with_no_address() {
    let Some((port, key)) = live() else { return };
    let link = PcLink::default();
    let (tx, _rx) = mpsc::channel();
    let (me, pairing) = bluecaster_core::pc_link::test_send(key);
    let config = Config::Send {
        host: String::new(),
        port,
        source: SendSource::TestTone,
        me,
        pairing: Some(pairing),
        mic: MicConfig::default(),
    };
    let started = Instant::now();
    link.force(config, &tx);
    let mut answered_at = None;
    let mut last = None;
    while started.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(100));
        let s = link.status().expect("the link runs");
        if s.answered && answered_at.is_none() {
            answered_at = Some(started.elapsed());
        }
        let done = answered_at.is_some_and(|t| started.elapsed() >= t + Duration::from_secs(5));
        last = Some(s);
        if done {
            break;
        }
    }
    link.stop();
    let s = last.expect("a state");
    println!(
        "send with no address: answered after {:?}, at a {} address, {} packets, {} lost, error {:?}",
        answered_at,
        kind(&s.target_address),
        s.packets,
        s.lost,
        s.error.as_ref().map(|e| &e.key)
    );
    assert!(answered_at.is_some(), "never answered: {:?}", s.error);
    assert!(s.packets > 800 && s.lost == 0, "{} packets, {} lost", s.packets, s.lost);
}
