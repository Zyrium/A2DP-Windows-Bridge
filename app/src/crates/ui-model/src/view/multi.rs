//! More headphones (developer mode): the headphones the tool offers, and
//! what Home, the side list and the flyout show of those added
//! (Snapshot.outputs). By address and the entries' kinds, never by name.

use ipc::{Device, OutputState, Snapshot, StreamState};

use crate::i18n::t;
use crate::view::stream::stream_active;

/// The address (upper case) of the headphones the stream plays on, while
/// it connects or streams; None while no stream runs
pub fn stream_address(snap: &Snapshot) -> Option<String> {
    if !stream_active(snap.stream.state) {
        return None;
    }
    let name = snap.stream.profile.as_deref()?;
    snap.profiles.iter().find(|p| p.name == name).map(|p| p.device_address.to_uppercase())
}

/// The saved headphones the tool lists: one per device with a classic side
/// (the tool streams A2DP; a dual-mode device's LE Audio entry is left out,
/// as are LE-only devices and hearing aids), in the devices' order. The
/// stream's own headphones are left out: the core drops them from the
/// added ones when their stream starts.
pub fn candidates(snap: &Snapshot) -> Vec<Device> {
    let stream = stream_address(snap);
    let mut out: Vec<Device> = Vec::new();
    for d in &snap.devices {
        if !d.saved || !d.audio || d.le_audio || d.hearing_aid {
            continue;
        }
        if out.iter().any(|o| o.address.eq_ignore_ascii_case(&d.address)) {
            continue;
        }
        if stream.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(&d.address)) {
            continue;
        }
        out.push(d.clone());
    }
    out
}

/// The headphone added at `address`, if it is
pub fn output<'a>(snap: &'a Snapshot, address: &str) -> Option<&'a OutputState> {
    snap.outputs.iter().find(|o| o.address.eq_ignore_ascii_case(address))
}

/// The headphones added, without the stream's own (an old entry of them is
/// not an added headphone)
pub fn added(snap: &Snapshot) -> Vec<&OutputState> {
    let stream = stream_address(snap);
    snap.outputs.iter().filter(|o| !stream.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(&o.address))).collect()
}

/// A headphone added that takes part in the stream running now (it plays,
/// connects or is looked for); not one waiting for a stream, and never the
/// stream's own headphones
pub fn active_output<'a>(snap: &'a Snapshot, address: &str) -> Option<&'a OutputState> {
    let own = stream_address(snap).is_some_and(|s| s.eq_ignore_ascii_case(address));
    output(snap, address).filter(|o| !own && o.state != "waiting")
}

/// The state an added headphone shows as (its ring and dot)
pub fn output_state(o: &OutputState) -> StreamState {
    match o.state.as_str() {
        "playing" => StreamState::Streaming,
        "connecting" | "missing" => StreamState::Connecting,
        _ => StreamState::Idle,
    }
}

/// An added headphone's state in words
pub fn output_status(o: &OutputState) -> String {
    match o.state.as_str() {
        "connecting" => t("status.connecting"),
        "playing" => t("ui.dev.multi_playing"),
        "missing" => t("ui.dev.multi_missing"),
        _ => t("ui.dev.multi_waiting"),
    }
}

/// An added headphone's codec and bit rate while it plays ("SBC, 48 kHz,
/// 328 kbps")
pub fn output_codec(o: &OutputState) -> Option<String> {
    let codec = o.codec.clone()?;
    if o.bitrate_kbps == 0 {
        return Some(codec);
    }
    Some(format!("{codec}, {}", crate::t!("quality.bitrate_value", f64::from(o.bitrate_kbps))))
}

/// The name of the saved device at `address`, else the address
fn device_name(snap: &Snapshot, address: &str) -> String {
    snap.devices
        .iter()
        .filter(|d| d.address.eq_ignore_ascii_case(address) && !d.name.is_empty())
        .min_by_key(|d| d.le_audio)
        .map_or_else(|| address.to_owned(), |d| d.name.clone())
}

/// "Also playing on: BNC500" for the stream's headphones while added ones
/// play beside them; None while none plays
pub fn also_on(snap: &Snapshot) -> Option<String> {
    stream_address(snap)?;
    let names: Vec<String> = snap
        .outputs
        .iter()
        .filter(|o| o.state == "playing" && active_output(snap, &o.address).is_some())
        .map(|o| device_name(snap, &o.address))
        .collect();
    (!names.is_empty()).then(|| crate::t!("ui.dev.multi_also_on", names.join(", ")))
}
