//! Home's rules: the bars over the cards (firmware, another adapter, Hi-Res,
//! the maker's app hint), the error shown, and what each device's card shows and does. The parts
//! other screens use are in `view::stream` (entry_state, hidden_by_hung,
//! headset_chip).

use ipc::{AdapterInfo, AdapterStatus, DriverKind, ErrorInfo, Msg, Snapshot, StreamState};

use crate::codecs::{CARD_ORDER, card_of, card_order, offered_codecs};
use crate::i18n::t;
use crate::profile::{AudioEntry, codecs_on_request, known_codecs};
use crate::view::codecs::{codec_shown, picked_codec, shown_profile, streaming_codec};
use crate::view::multi;
use crate::view::stream::{
    FALLBACK_APP, adapter_drivers, entry_name, entry_state, hidden_by_hung, shows_battery, source_text, status_text,
};

/// Adapters whose firmware files are missing from the settings folder or
/// invalid (v1's "Firmware not found!" / "Firmware file is invalid!" bar).
/// Only those on WinUSB: one Windows runs, or that is disabled, needs none
/// yet (issue #86)
pub fn adapters_missing_firmware(snap: &Snapshot) -> Vec<&AdapterInfo> {
    snap.adapter
        .adapters
        .iter()
        .filter(|a| a.firmware_present == Some(false) && a.driver == DriverKind::Winusb)
        .collect()
}

/// The bar over Home while an adapter lacks its firmware files, or the
/// running stack found its Realtek adapter on the ROM code (issue #81)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FirmwareBar<'a> {
    /// Files missing or invalid: the adapters, the title's key, the one whose
    /// files the core can fetch (the first: one download at a time)
    Missing { adapters: Vec<&'a AdapterInfo>, title_key: &'static str, downloadable: Option<&'a AdapterInfo> },
    /// The files are there, the adapter runs its ROM code
    Rom,
}

/// Which firmware bar Home shows, if any
pub fn firmware_bar(snap: &Snapshot) -> Option<FirmwareBar<'_>> {
    let missing = adapters_missing_firmware(snap);
    if missing.is_empty() {
        return snap.adapter.rom_firmware.then_some(FirmwareBar::Rom);
    }
    let title_key = if missing.iter().any(|a| a.firmware_invalid.is_some()) {
        "firmware.invalid_short"
    } else {
        "firmware.missing_manual"
    };
    let downloadable = missing.iter().find(|a| a.firmware_download).copied();
    Some(FirmwareBar::Missing { adapters: missing, title_key, downloadable })
}

/// Another Bluetooth adapter is active (issue #86): its line, until dismissed
pub fn other_radio_text(snap: &Snapshot) -> Option<String> {
    let r = snap.adapter.other_radio.as_ref()?;
    let key = if r.paired { "ui.home.other_adapter_paired" } else { "ui.home.other_adapter_unpaired" };
    Some(crate::t!(key, &r.name))
}

/// The adapter in use shares a USB hub (not the PC's own ports) with a
/// 2.4 GHz receiver of a wireless mouse or keyboard (issue #252)
pub fn receiver_near_adapter(snap: &Snapshot) -> bool {
    let Some(active) = snap.adapter.active_instance.as_deref() else { return false };
    snap.adapter.near_receiver.iter().any(|id| id.eq_ignore_ascii_case(active))
}

/// Home's hint to move the adapter away from a 2.4 GHz receiver: only
/// with the receiver on the adapter's hub and the link losing packets now
/// (the quality's "poor": packets dropped on the way to the headphones, not
/// audio the PC lost). The caller keeps it shown once it appeared, until
/// dismissed or the adapter moved: a link that recovers for a moment must
/// not make it come and go.
pub fn receiver_hint(snap: &Snapshot, quality: Option<&crate::view::stream::LinkQuality>) -> bool {
    use crate::view::stream::{QualityCause, QualityStatus};
    let poor = quality
        .is_some_and(|q| q.status == QualityStatus::Bad && !q.pc_busy && q.causes.contains(&QualityCause::Drops));
    poor && snap.stream.state == StreamState::Streaming && receiver_near_adapter(snap)
}

/// The codec chosen fell back, and the headphones' maker's app may have it
/// turned off (the core's [`FALLBACK_APP`] message): where to turn it on,
/// over the cards while that stream plays, so nobody has to hover the
/// codec's warning icon to read it
pub fn app_hint_text(snap: &Snapshot) -> Option<String> {
    let s = &snap.stream;
    let fell_back = s.info.as_ref().is_some_and(|i| i.requested_codec.is_some());
    (s.state == StreamState::Streaming && fell_back && s.message.key == FALLBACK_APP)
        .then(|| crate::i18n::tm(Some(&s.message)))
        .filter(|text| !text.is_empty())
}

/// OPPO earbuds turned Hi-Res on and reconnected once for it (issue #237):
/// said for the stream it happened in, until dismissed
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HiResBar {
    dismissed: bool,
}

impl HiResBar {
    /// Follows the stream: a stream without it forgets the dismissal
    pub fn update(&mut self, snap: &Snapshot) {
        if !hi_res_set(snap) {
            self.dismissed = false;
        }
    }

    pub fn dismiss(&mut self) {
        self.dismissed = true;
    }

    pub fn shown(&self, snap: &Snapshot) -> bool {
        hi_res_set(snap) && !self.dismissed
    }
}

fn hi_res_set(snap: &Snapshot) -> bool {
    snap.stream.info.as_ref().is_some_and(|i| i.hi_res_set)
}

/// The error over the cards: its request's code (if a request failed) and
/// its message
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeError {
    pub code: Option<String>,
    pub message: Msg,
}

/// The error Home shows: a failed request (Connect) until the state moves
/// on, else the stream's, else the adapter's; none while the adapter seems
/// hung and the error is the stack's start-up one (AdapterHung says what to do)
pub fn home_error(snap: &Snapshot, request: Option<&ErrorInfo>) -> Option<HomeError> {
    let e = if let Some(e) = request {
        HomeError { code: Some(e.code.clone()), message: e.message.clone() }
    } else if snap.stream.state == StreamState::Error {
        HomeError { code: None, message: snap.stream.message.clone() }
    } else {
        let a = &snap.adapter;
        let m = a.error.as_ref().filter(|_| a.status == AdapterStatus::Error)?;
        HomeError { code: None, message: m.clone() }
    };
    (!hidden_by_hung(snap, Some(&e.message))).then_some(e)
}

/// What clears a failed request's error when it changes: the stream's state
/// and the adapters' drivers (the error's own button put one on WinUSB)
pub fn request_error_key(snap: &Snapshot) -> (StreamState, String) {
    (snap.stream.state, adapter_drivers(snap))
}

/// A lone card does not stretch over the page: "Add device" beside it
/// (issue #86)
pub fn offers_add(entries: &[AudioEntry]) -> bool {
    entries.len() == 1
}

/// What a device's card shows
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCard {
    pub state: StreamState,
    /// Its device is the one in use (connecting, streaming, or failed)
    pub live: bool,
    /// Its button stops the stream
    pub running: bool,
    /// The device's name, else its address
    pub name: String,
    /// The battery beside the state
    pub battery: bool,
    /// The status dot: not for an error (a red dot read as recording, issue #86)
    pub dot: bool,
    pub status: String,
    /// The button's label: Disconnect, Cancel or Connect
    pub label: String,
    /// The application it captures is not playing yet, in words
    pub waiting: Option<String>,
    /// Added in More headphones and taking part in the stream: its button
    /// removes it, and `added_codec` replaces the codec list
    pub added: bool,
    /// The codec and bit rate of an added headphone while it plays
    pub added_codec: Option<String>,
    /// The stream's headphones: the added ones that play beside them
    pub also_on: Option<String>,
}

/// One device: ring, name, battery and state, codec, volume, link quality
/// while streaming, and its own button, all in one card (issue #86)
pub fn device_card(snap: &Snapshot, entry: &AudioEntry) -> DeviceCard {
    let s = &snap.stream;
    let state = entry_state(snap, entry);
    // Added in More headphones (developer mode): it plays the stream too,
    // on a connection of its own
    if state == StreamState::Idle
        && let Some(o) = multi::active_output(snap, &entry.address)
    {
        let state = multi::output_state(o);
        return DeviceCard {
            state,
            live: false,
            running: false,
            name: entry_name(entry).to_owned(),
            battery: false,
            dot: true,
            status: multi::output_status(o),
            label: t("ui.dev.multi_stop_here"),
            waiting: None,
            added: true,
            added_codec: multi::output_codec(o),
            also_on: None,
        };
    }
    let live = state != StreamState::Idle;
    let running = matches!(state, StreamState::Streaming | StreamState::Connecting | StreamState::Reconnecting);
    let label = t(match state {
        StreamState::Streaming => "connection.disconnect",
        StreamState::Connecting | StreamState::Reconnecting => "modal.cancel",
        _ => "connection.connect",
    });
    // An error's text is in the panel above, with its fix
    let status = if live { status_text(state, &s.message, s.codec_stop.as_ref()) } else { t("status.ready") };
    let waiting = s
        .info
        .as_ref()
        .and_then(|i| i.source.as_ref())
        .filter(|src| live && src.waiting)
        .map(|src| source_text(src, entry.profile.as_ref()).text);
    DeviceCard {
        state,
        live,
        running,
        name: entry_name(entry).to_owned(),
        battery: live && shows_battery(s),
        dot: state != StreamState::Error,
        status,
        label,
        waiting,
        added: false,
        added_codec: None,
        also_on: if live { multi::also_on(snap) } else { None },
    }
}

/// What a card's button does
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardPress {
    /// Stops the stream (Disconnect, Cancel)
    Stop,
    /// Starts the device's profile; another device streaming gives way
    /// (stream.start stops it first)
    Start(String),
    /// A device without a profile: Auto is made for it first, then started
    StartAuto,
    /// Removes a headphone added in More headphones (outputs.remove)
    Remove(String),
}

pub fn card_press(snap: &Snapshot, entry: &AudioEntry) -> CardPress {
    let card = device_card(snap, entry);
    if card.added {
        CardPress::Remove(entry.address.clone())
    } else if card.running {
        CardPress::Stop
    } else {
        entry.profile.as_ref().map_or(CardPress::StartAuto, |p| CardPress::Start(p.name.clone()))
    }
}

// ---------------------------------------------------------------------------
// The codec chosen on the card (Home's CodecPicker, also in the flyout)
// ---------------------------------------------------------------------------

/// Both modes: the card's codec list ([`dual_picker`])
#[derive(Debug, Clone)]
pub struct DualPicker {
    /// The classic side's entry
    pub classic: AudioEntry,
    /// The LE Audio side's entry
    pub le: AudioEntry,
    /// The codec shown chosen: the side the entry shows, its codec ("lc3",
    /// "lc3_ll" for LE Audio); None: not known yet
    pub value: Option<String>,
    /// The classic codecs to choose from (as [`codec_picker`]), without
    /// those turned off for the device
    pub classic_choices: Vec<String>,
    /// LE Audio's: "lc3", "lc3_ll", without those turned off
    pub le_choices: Vec<String>,
}

/// LE Audio's codec cards on a device's list (both modes)
/// (Game Mode's offered as le_presets::card_offered says)
pub const LE_CHOICES: [&str; 3] = ["lc3", "lc3_ll", "game"];

/// Both modes (Settings.le_mode "both"): the codecs of a device with both
/// sides in one list, classic and LE Audio apart, a codec of the other side
/// switching the mode (the core connects that way). None: not both modes,
/// a hearing aid, or a device with one side.
pub fn dual_picker(snap: &Snapshot, entry: &AudioEntry) -> Option<DualPicker> {
    if !crate::profile::dual_mode_on(&snap.settings) || entry.device.hearing_aid {
        return None;
    }
    let classic = crate::profile::side_entry(snap, entry, false)?;
    let le = crate::profile::side_entry(snap, entry, true)?;
    let modes = crate::profile::device_modes(&snap.settings, &entry.address);
    let off = &modes.codecs_off;
    let picker = codec_picker(snap, &classic);
    let classic_choices: Vec<String> =
        if modes.classic_off { Vec::new() } else { picker.choices.into_iter().filter(|c| !off.contains(c)).collect() };
    // An adapter known to have no LE Audio: the device connects over
    // classic whatever is chosen, so LE Audio is no choice
    let card = le.profile.as_ref().map_or("lc3", crate::le_presets::card_of);
    let le_choices: Vec<String> = if modes.le_off || snap.adapter.le_audio == Some(false) {
        Vec::new()
    } else {
        LE_CHOICES
            .iter()
            .filter(|c| !off.iter().any(|o| o == *c) && crate::le_presets::card_offered(&snap.settings, c, card))
            .map(|c| c.to_string())
            .collect()
    };
    let value = if entry.le_audio { Some(card.to_owned()) } else { picker.value };
    Some(DualPicker { classic, le, value, classic_choices, le_choices })
}

/// What the card's codec list shows
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecPicker {
    /// The codec shown chosen; None: "None" (not known yet)
    pub value: Option<String>,
    /// The codecs to choose from, in the device's order
    pub choices: Vec<String>,
}

/// The codec of the device in use, chosen on its card (Home, the flyout;
/// issue #86): one of the codecs it supports, as on Codecs, by name only.
/// It shows the codec streaming (the warning beside it says why another
/// one than chosen), else Auto's pick or the one chosen; choosing a codec turns
/// Auto-select off, which is turned back on on Codecs. An LE Audio device
/// has LC3 only (no list: the window shows the name).
pub fn codec_picker(snap: &Snapshot, entry: &AudioEntry) -> CodecPicker {
    let developer = crate::view::developer::developer_codecs(&snap.settings);
    let auto_all = snap.settings.auto_codec;
    let codec = entry_codec(snap, entry);
    let order = picker_order(entry, auto_all);
    let picked = picked_codec(snap, entry, auto_all, &order);
    // What it streams with; else Auto's pick, or the one used instead of a
    // codec it does not offer
    let value = streaming_codec(snap, entry).map(str::to_owned).or(picked.clone()).or_else(|| {
        (codec != "auto" && !offered_codecs(&[codec.as_str()], developer).is_empty()).then(|| codec.clone())
    });
    // A quick choice: what the device supports, never the codecs Codecs hides
    let known = known_codecs(&snap.devices, &entry.address);
    let on_request = codecs_on_request(&snap.devices, &entry.address);
    let mut choices: Vec<String> = offered_codecs(&order, developer)
        .into_iter()
        .filter(|id| codec_shown(id, picked.as_deref(), known, true, on_request))
        .map(str::to_owned)
        .collect();
    if let Some(v) = value.as_ref().filter(|v| !choices.contains(v)) {
        choices.insert(0, v.clone());
    }
    CodecPicker { value, choices }
}

/// What choosing a codec on the card does
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecPick {
    /// The one shown, or the one chosen already while another one streams
    /// instead (in use elsewhere): the list goes back to what it shows
    Keep,
    /// Saved with the device's profile; `auto_off`: Auto-select (one setting
    /// for every device, as on Codecs) is turned off first, so the device
    /// connects again with it
    Save { auto_off: bool },
}

pub fn codec_pick(snap: &Snapshot, entry: &AudioEntry, id: &str) -> CodecPick {
    let auto_all = snap.settings.auto_codec;
    if codec_picker(snap, entry).value.as_deref() == Some(id) || (!auto_all && id == entry_codec(snap, entry)) {
        return CodecPick::Keep;
    }
    CodecPick::Save { auto_off: auto_all }
}

/// The stream starts again with the codec chosen: the next choice waits for
/// it, as on Codecs (issue #86)
pub fn codec_restarts(snap: &Snapshot, entry: &AudioEntry) -> bool {
    !matches!(entry_state(snap, entry), StreamState::Idle | StreamState::Error)
}

/// The card the device's profile is on (Auto for a device without one)
fn entry_codec(snap: &Snapshot, entry: &AudioEntry) -> String {
    let p = shown_profile(snap, entry);
    card_of(&p.codec, &p.quality).to_owned()
}

/// The device's card order; Auto-select's default under it
fn picker_order(entry: &AudioEntry, auto_all: bool) -> Vec<&'static str> {
    if auto_all {
        CARD_ORDER.to_vec()
    } else {
        card_order(entry.profile.as_ref().map_or(&[][..], |p| p.codec_order.as_slice()))
    }
}

#[cfg(test)]
mod tests;
