//! Developer > Tools > PC audio link: one PC sends what it plays to another
//! PC on the local network, and that PC plays it (Settings.pc_link,
//! Snapshot.pc_link). The PCs pair once: the receiving PC shows a 6-digit
//! code, the sending PC finds it on the network (pc_link.scan) and types the
//! code (pc_link.pair). The role, the receiving PC sent to, the address
//! typed instead of finding it, the port and the microphone are settings;
//! the paired PCs are the core's. The state comes from the core about once a
//! second.

use ipc::{
    AudioDevice, ErrorInfo, PC_LINK_PORT, PcLinkFound, PcLinkPairProgress, PcLinkPaired, PcLinkPairingCode,
    PcLinkPairingOpen, PcLinkPeer, PcLinkState, Settings,
};

use super::developer::feature;
use super::devices::{ListOption, mic_cable_options};
use crate::i18n::{has_key, t, tm};
use crate::t;

/// The roles, in the order the choice lists them
pub const ROLES: [&str; 3] = ["off", "send", "receive"];

/// The digits of a pairing code
pub const CODE_DIGITS: usize = 6;

/// Wrong codes after which the receiving PC closes pairing
pub const PAIRING_ATTEMPTS: u32 = 3;

/// The language key of a role's label
pub fn role_key(role: &str) -> &'static str {
    match role {
        "send" => "ui.dev.pc_link_send",
        "receive" => "ui.dev.pc_link_receive",
        _ => "ui.dev.pc_link_off",
    }
}

/// The role the settings have: anything unknown counts as off
pub fn role(s: &Settings) -> &'static str {
    ROLES.into_iter().find(|r| *r == s.pc_link.role).unwrap_or("off")
}

/// The PC audio link is offered as an Output Source: developer mode, its
/// feature on and this PC receiving
pub fn as_source(s: &Settings) -> bool {
    feature(s, |f| f.pc_link) && role(s) == "receive"
}

/// The receiving PC's address as typed: trimmed
pub fn commit_host(text: &str) -> String {
    text.trim().to_owned()
}

/// The port as typed: empty is the default port; None for anything that is
/// not a whole number in 1..=65535 (the field shows the saved port again)
pub fn commit_port(text: &str) -> Option<u16> {
    let text = text.trim();
    if text.is_empty() {
        return Some(PC_LINK_PORT);
    }
    text.parse::<u16>().ok().filter(|p| *p != 0)
}

/// A pairing code as typed: six digits, spaces left out; None for anything
/// else (error.pc_link_bad_code, without asking the core)
pub fn commit_code(text: &str) -> Option<String> {
    let code: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    (code.len() == CODE_DIGITS && code.chars().all(|c| c.is_ascii_digit())).then_some(code)
}

/// What the code field takes while typing: digits and spaces, a few more
/// than the code ("123 456")
pub fn code_typing(text: &str) -> bool {
    text.chars().count() <= CODE_DIGITS + 2 && text.chars().all(|c| c.is_ascii_digit() || c == ' ')
}

/// Why the link does not run, in words; None while it runs
pub fn error_text(s: &PcLinkState) -> Option<String> {
    s.error.as_ref().map(|m| tm(Some(m))).filter(|e| !e.is_empty())
}

/// Why the microphone does not play on this (sending) PC; None while it
/// plays or is off
pub fn mic_error_text(s: &PcLinkState) -> Option<String> {
    s.mic_error.as_ref().map(|m| tm(Some(m))).filter(|e| !e.is_empty())
}

/// A failed pc_link.* request in words: its message; a core that sends
/// none, by its code (pc_link.wrong_code: error.pc_link_wrong_code); else
/// the general error
pub fn request_error_text(e: &ErrorInfo) -> String {
    let text = tm(Some(&e.message));
    if !text.is_empty() {
        return text;
    }
    match e.code.strip_prefix("pc_link.").map(|rest| format!("error.pc_link_{rest}")) {
        Some(key) if has_key(&key) => t(&key),
        _ => t("status.error"),
    }
}

/// A PC's name; a fallback before it gave one
fn name_or_unnamed(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() { t("ui.dev.pc_link_unnamed") } else { name.to_owned() }
}

/// A paired PC's name
pub fn paired_name(p: &PcLinkPaired) -> String {
    name_or_unnamed(&p.name)
}

/// A PC found on the network, by its name
pub fn found_name(f: &PcLinkFound) -> String {
    name_or_unnamed(&f.name)
}

/// The paired PC this PC sends to; None: none chosen, or forgotten
pub fn send_to(s: &Settings) -> Option<&PcLinkPaired> {
    s.pc_link.paired.iter().find(|p| !p.id.is_empty() && p.id == s.pc_link.send_to)
}

/// The choice of the PC to send to: shown with more than one paired PC, or
/// with one that is not chosen. (value, label) in the order paired; first
/// a "choose" entry while none is chosen.
pub fn send_to_choices(s: &Settings) -> Option<Vec<(String, String)>> {
    let paired = &s.pc_link.paired;
    let chosen = send_to(s).is_some();
    if paired.is_empty() || (paired.len() == 1 && chosen) {
        return None;
    }
    let choose = (!chosen).then(|| (String::new(), t("ui.dev.pc_link_choose")));
    Some(choose.into_iter().chain(paired.iter().map(|p| (p.id.clone(), paired_name(p)))).collect())
}

/// The value the choice shows: the PC chosen, else the "choose" entry
pub fn send_to_value(s: &Settings) -> String {
    send_to(s).map(|p| p.id.clone()).unwrap_or_default()
}

/// The sending PC's line: connected, still looking for the receiving PC, or
/// found but it does not answer
pub fn send_status(s: &PcLinkState) -> String {
    t(if s.connected {
        "ui.dev.pc_link_answered"
    } else if s.target_address.is_empty() {
        "ui.dev.pc_link_looking"
    } else {
        "ui.dev.pc_link_no_answer"
    })
}

/// A PC found on the network: paired, pairing open there, or neither
pub fn found_status(f: &PcLinkFound) -> String {
    t(if f.paired {
        "ui.dev.pc_link_paired"
    } else if f.pairing_open {
        "ui.dev.pc_link_ready"
    } else {
        "ui.dev.pc_link_not_paired"
    })
}

/// The PCs a search found: the running link's list (it follows the core),
/// else the search's own answer (`answered`)
pub fn found<'a>(state: Option<&'a PcLinkState>, answered: Option<&'a [PcLinkFound]>) -> &'a [PcLinkFound] {
    match (state, answered) {
        (Some(s), _) if !s.found.is_empty() || s.scanning => &s.found,
        (_, Some(list)) => list,
        (Some(s), None) => &s.found,
        (None, None) => &[],
    }
}

/// The code as it shows: "123 456"
pub fn code_text(code: &str) -> String {
    if code.len() == CODE_DIGITS && code.is_ascii() {
        format!("{} {}", &code[..3], &code[3..])
    } else {
        code.to_owned()
    }
}

/// The time pairing stays open: "1:45"
pub fn time_left(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The lines under the code: the time left, then the wrong codes so far
pub fn pairing_lines(p: &PcLinkPairingOpen) -> Vec<String> {
    let mut lines = vec![t!("ui.dev.pc_link_time_left", time_left(p.seconds_left))];
    if p.failures > 0 {
        lines.push(t!("ui.dev.pc_link_wrong_codes", p.failures, PAIRING_ATTEMPTS));
    }
    lines
}

/// The pairing code this window got from pc_link.pairing_open: the only
/// place it is kept (the state that every client reads has none). Shown
/// while the state says pairing is open; dropped when pairing closes, when
/// it was opened anew elsewhere (its time went up), on Cancel and on a role
/// change. No Debug: the code is never logged.
#[derive(Default)]
pub struct HeldCode {
    code: Option<String>,
    /// The state has said pairing is open since the code came
    seen_open: bool,
    /// The seconds left last told (the answer's, then the state's)
    last_left: Option<u32>,
}

impl HeldCode {
    /// The answer of pc_link.pairing_open
    pub fn set(&mut self, answer: &PcLinkPairingCode) {
        self.code = Some(answer.code.clone());
        self.seen_open = false;
        self.last_left = Some(answer.seconds_left);
    }

    pub fn clear(&mut self) {
        *self = HeldCode::default();
    }

    /// The state's pairing, each time the state changes
    pub fn follow(&mut self, pairing: Option<&PcLinkPairingOpen>) {
        if self.code.is_none() {
            return;
        }
        match pairing {
            // More time than before: pairing was opened again, with
            // another code
            Some(p) if self.last_left.is_some_and(|left| p.seconds_left > left) => self.clear(),
            Some(p) => {
                self.seen_open = true;
                self.last_left = Some(p.seconds_left);
            }
            // Closed (the answer may come before the state says open)
            None if self.seen_open => self.clear(),
            None => {}
        }
    }

    /// The code to show: only while pairing is open
    pub fn shown(&self, pairing: Option<&PcLinkPairingOpen>) -> Option<String> {
        pairing.and(self.code.as_deref()).map(code_text)
    }
}

/// How the last pairing went, as a line
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    Running(String),
    Paired(String),
    Failed(String),
}

/// The last pairing in words; None for none (or a status this version does
/// not know)
pub fn progress(p: &PcLinkPairProgress) -> Option<Progress> {
    let name = name_or_unnamed(&p.name);
    match p.status.as_str() {
        "pairing" => Some(Progress::Running(t("ui.dev.pc_link_pairing"))),
        "paired" => Some(Progress::Paired(t!("ui.dev.pc_link_paired_with", name))),
        "failed" => {
            let why = tm(p.error.as_ref());
            Some(Progress::Failed(if why.is_empty() { t("status.error") } else { why }))
        }
        _ => None,
    }
}

/// The microphone on the sending PC: whether its audio arrives
pub fn mic_status(s: &PcLinkState) -> String {
    t(if s.mic_arriving { "ui.dev.pc_link_mic_arriving" } else { "ui.dev.pc_link_mic_waiting" })
}

/// The outputs the microphone can play into on the sending PC: the virtual
/// cables apps record from, by the name apps show (as a device's Input
/// Source lists them), after Windows' default output (""). One chosen that
/// is gone shows as not connected.
pub fn mic_output_choices(devices: &[AudioDevice], chosen: &str, all: bool) -> Vec<ListOption> {
    let mut list = mic_cable_options(devices, chosen, &t("device.name_unknown"), "", all);
    list.insert(
        0,
        ListOption { value: String::new(), label: t("ui.dev.sink_default_output"), group: None, disabled: false },
    );
    list
}

/// A sending PC's name; a fallback before the PC gave one
pub fn peer_name(p: &PcLinkPeer) -> String {
    name_or_unnamed(&p.name)
}

/// Whether a sending PC plays, in words
pub fn peer_status(p: &PcLinkPeer) -> String {
    t(if p.playing { "ui.dev.multi_playing" } else { "ui.dev.pc_link_not_playing" })
}

/// The receiving PC's line above the sending PCs: none sends yet, where the
/// audio plays
pub fn receive_status(s: &PcLinkState) -> String {
    t(if s.peers.is_empty() {
        "ui.dev.pc_link_none"
    } else if s.direct {
        "ui.dev.pc_link_direct"
    } else {
        "ui.dev.pc_link_via_output"
    })
}

/// The error keys the core reports for the PC audio link: the link's state,
/// pairing (the methods' errors and the last pairing), the microphone
pub const ERROR_KEYS: [&str; 19] = [
    "error.pc_link_no_host",
    "error.pc_link_unresolved",
    "error.pc_link_port_in_use",
    "error.pc_link_no_capture",
    "error.pc_link_socket",
    "error.pc_link_not_paired",
    "error.pc_link_not_found",
    "error.pc_link_not_accepted",
    "error.pc_link_keys_unreadable",
    "error.pc_link_wrong_code",
    "error.pc_link_pairing_closed",
    "error.pc_link_pairing_attempts",
    "error.pc_link_pairing_timed_out",
    "error.pc_link_no_answer",
    "error.pc_link_busy",
    "error.pc_link_bad_code",
    "error.pc_link_mismatch",
    "error.pc_link_not_receiving",
    "error.pc_link_mic_output_missing",
];

#[cfg(test)]
mod tests {
    use ipc::{DevFeatures, Msg};

    use super::*;

    fn settings(developer: bool, pc_link: bool, role: &str) -> Settings {
        let mut s: Settings = serde_json::from_value(serde_json::json!({
            "language": "en", "theme": "system", "start_with_windows": false, "start_minimized": false,
            "minimize_to_tray": false, "check_updates_on_startup": true, "include_prereleases": false,
            "media_keys": true, "developer_mode": developer, "bt_chip_pid": 0, "bt_chip_fw_stem": "",
            "afh": "auto", "remote_sink": ""
        }))
        .unwrap();
        s.dev_features = DevFeatures { pc_link, ..Default::default() };
        s.pc_link.role = role.into();
        s
    }

    fn peer(name: &str, playing: bool) -> PcLinkPeer {
        PcLinkPeer { name: name.into(), packets: 100, lost: 1, playing, ..Default::default() }
    }

    fn paired(id: &str, name: &str) -> PcLinkPaired {
        PcLinkPaired { id: id.into(), name: name.into() }
    }

    fn found_pc(name: &str, paired: bool, open: bool) -> PcLinkFound {
        PcLinkFound { id: "a".repeat(32), name: name.into(), address: "192.0.2.7".into(), paired, pairing_open: open }
    }

    #[test]
    fn roles_read_unknown_as_off() {
        assert_eq!(role(&settings(true, true, "send")), "send");
        assert_eq!(role(&settings(true, true, "relay")), "off");
        assert_eq!(role(&settings(true, true, "")), "off");
        assert_eq!(ROLES.map(role_key), ["ui.dev.pc_link_off", "ui.dev.pc_link_send", "ui.dev.pc_link_receive"]);
    }

    #[test]
    fn the_source_is_offered_only_while_receiving_in_developer_mode() {
        assert!(as_source(&settings(true, true, "receive")));
        assert!(!as_source(&settings(true, true, "send")));
        assert!(!as_source(&settings(true, true, "off")));
        assert!(!as_source(&settings(true, false, "receive")), "feature off");
        assert!(!as_source(&settings(false, true, "receive")), "developer mode off");
    }

    #[test]
    fn the_host_is_trimmed_and_the_port_held_to_its_range() {
        assert_eq!(commit_host("  192.168.1.20 \t"), "192.168.1.20");
        assert_eq!(commit_host("   "), "");
        assert_eq!(commit_port("51210"), Some(51210));
        assert_eq!(commit_port(" 1 "), Some(1));
        assert_eq!(commit_port("65535"), Some(65535));
        assert_eq!(commit_port(""), Some(PC_LINK_PORT));
        assert_eq!(commit_port("0"), None);
        assert_eq!(commit_port("65536"), None);
        assert_eq!(commit_port("12a"), None);
        assert_eq!(commit_port("-5"), None);
    }

    #[test]
    fn a_code_is_six_digits_with_spaces_left_out() {
        assert_eq!(commit_code("123456").as_deref(), Some("123456"));
        assert_eq!(commit_code(" 123 456 ").as_deref(), Some("123456"));
        assert_eq!(commit_code("12345"), None);
        assert_eq!(commit_code("1234567"), None);
        assert_eq!(commit_code("12345a"), None);
        assert_eq!(commit_code(""), None);
        assert!(code_typing("123 456"));
        assert!(!code_typing("12a"));
        assert!(!code_typing("123 456 78"));
        assert_eq!(code_text("042917"), "042 917");
        assert_eq!(code_text("42"), "42");
    }

    #[test]
    fn the_send_status_follows_the_search_and_the_answer() {
        let mut s = PcLinkState { role: "send".into(), packets: 500, lost: 3, ..Default::default() };
        assert_eq!(send_status(&s), t("ui.dev.pc_link_looking"), "not found yet");
        s.target_address = "192.0.2.7".into();
        assert_eq!(send_status(&s), t("ui.dev.pc_link_no_answer"), "found, no session");
        s.connected = true;
        s.answered = true;
        assert_eq!(send_status(&s), t("ui.dev.pc_link_answered"));
        assert_eq!(error_text(&s), None);
        for key in ["error.pc_link_not_paired", "error.pc_link_not_found", "error.pc_link_not_accepted"] {
            s.error = Some(Msg::new(key));
            assert_eq!(error_text(&s), Some(t(key)));
            assert_ne!(t(key), key, "the key has a text");
        }
    }

    #[test]
    fn the_pc_sent_to_is_chosen_among_the_paired_ones() {
        let mut s = settings(true, true, "send");
        assert_eq!(send_to(&s), None);
        assert_eq!(send_to_choices(&s), None, "nothing paired: no choice");
        s.pc_link.paired = vec![paired("1", "Den")];
        s.pc_link.send_to = "1".into();
        assert_eq!(send_to(&s).map(|p| p.name.as_str()), Some("Den"));
        assert_eq!(send_to_choices(&s), None, "the only one, chosen");
        s.pc_link.paired.push(paired("2", ""));
        let choices = send_to_choices(&s).unwrap();
        assert_eq!(choices, [("1".into(), "Den".into()), ("2".into(), t("ui.dev.pc_link_unnamed"))]);
        assert_eq!(send_to_value(&s), "1");
        // The one sent to was forgotten: a "choose" entry first
        s.pc_link.send_to = "9".into();
        assert_eq!(send_to(&s), None);
        assert_eq!(send_to_value(&s), "");
        assert_eq!(send_to_choices(&s).unwrap()[0], (String::new(), t("ui.dev.pc_link_choose")));
        s.pc_link.paired.truncate(1);
        assert_eq!(send_to_choices(&s).unwrap().len(), 2, "one paired but not chosen");
    }

    #[test]
    fn found_pcs_say_whether_they_can_pair() {
        assert_eq!(found_status(&found_pc("Den", true, true)), t("ui.dev.pc_link_paired"));
        assert_eq!(found_status(&found_pc("Den", false, true)), t("ui.dev.pc_link_ready"));
        assert_eq!(found_status(&found_pc("Den", false, false)), t("ui.dev.pc_link_not_paired"));
        assert_eq!(found_name(&found_pc(" ", false, false)), t("ui.dev.pc_link_unnamed"));
        // The running link's list, else the search's answer
        let answer = [found_pc("Den", false, true)];
        let mut state = PcLinkState { role: "send".into(), ..Default::default() };
        assert_eq!(found(None, None).len(), 0);
        assert_eq!(found(None, Some(&answer))[0].name, "Den");
        assert_eq!(found(Some(&state), Some(&answer))[0].name, "Den", "the link has none yet");
        state.found = vec![found_pc("Attic", true, false)];
        assert_eq!(found(Some(&state), Some(&answer))[0].name, "Attic");
        state.found.clear();
        state.scanning = true;
        assert!(found(Some(&state), Some(&answer)).is_empty(), "a new search runs");
    }

    #[test]
    fn open_pairing_shows_the_time_left_and_wrong_codes() {
        let mut p = PcLinkPairingOpen { seconds_left: 105, failures: 0 };
        assert_eq!(pairing_lines(&p), ["Time left: 1:45"]);
        p.seconds_left = 9;
        p.failures = 2;
        assert_eq!(pairing_lines(&p), ["Time left: 0:09", "Wrong codes: 2 of 3"]);
    }

    #[test]
    fn the_code_shows_only_in_the_window_that_opened_pairing_while_open() {
        let open = |left: u32| PcLinkPairingOpen { seconds_left: left, failures: 0 };
        let answer = PcLinkPairingCode { code: "042917".into(), seconds_left: 120, failures: 0 };
        let mut held = HeldCode::default();
        // Another window (or before this one asked): open, but no code here
        assert_eq!(held.shown(Some(&open(100))), None);
        held.set(&answer);
        // The answer may come before the state says open
        held.follow(None);
        assert_eq!(held.shown(Some(&open(120))), Some("042 917".into()));
        assert_eq!(held.shown(None), None, "closed: nothing shown");
        held.follow(Some(&open(119)));
        held.follow(Some(&open(90)));
        assert_eq!(held.shown(Some(&open(90))), Some("042 917".into()));
        // Opened again elsewhere: more time, another code
        held.follow(Some(&open(120)));
        assert_eq!(held.shown(Some(&open(120))), None);
        // Closed after it was open: dropped
        held.set(&answer);
        held.follow(Some(&open(118)));
        held.follow(None);
        assert_eq!(held.shown(Some(&open(118))), None);
        // Cancel, a role change
        held.set(&answer);
        held.clear();
        assert_eq!(held.shown(Some(&open(118))), None);
    }

    #[test]
    fn the_last_pairing_reads_as_running_paired_or_failed() {
        let mut p = PcLinkPairProgress { id: "1".into(), name: "Den".into(), status: "pairing".into(), error: None };
        assert_eq!(progress(&p), Some(Progress::Running(t("ui.dev.pc_link_pairing"))));
        p.status = "paired".into();
        assert_eq!(progress(&p), Some(Progress::Paired("Paired with Den".into())));
        p.status = "failed".into();
        for key in ["error.pc_link_wrong_code", "error.pc_link_pairing_attempts", "error.pc_link_pairing_timed_out"] {
            p.error = Some(Msg::new(key));
            assert_eq!(progress(&p), Some(Progress::Failed(t(key))));
        }
        p.error = None;
        assert_eq!(progress(&p), Some(Progress::Failed(t("status.error"))));
        p.status = "later".into();
        assert_eq!(progress(&p), None);
    }

    #[test]
    fn a_failed_request_reads_by_its_message_else_its_code() {
        let e = |code: &str, key: &str| ErrorInfo { code: code.into(), message: Msg::new(key) };
        assert_eq!(
            request_error_text(&e("pc_link.wrong_code", "error.pc_link_wrong_code")),
            t("error.pc_link_wrong_code")
        );
        assert_eq!(request_error_text(&e("pc_link.busy", "")), t("error.pc_link_busy"));
        assert_eq!(request_error_text(&e("pc_link.unavailable", "")), t("status.error"));
        assert_eq!(request_error_text(&e("ipc.timeout", "")), t("status.error"));
        // What pc_link.pair and pc_link.pairing_open fail with besides
        assert_eq!(request_error_text(&e("pc_link.socket", "error.pc_link_socket")), t("error.pc_link_socket"));
        assert_eq!(request_error_text(&e("pc_link.socket", "")), t("error.pc_link_socket"));
        assert_eq!(request_error_text(&e("pc_link.store_failed", "")), t("status.error"));
        let failed = ErrorInfo {
            code: "pc_link.store_failed".into(),
            message: Msg { key: "ipc.error.failed".into(), args: vec!["disk".into()] },
        };
        assert_eq!(request_error_text(&failed), "Request failed: disk");
        assert_eq!(
            request_error_text(&e("pc_link.not_receiving", "error.pc_link_not_receiving")),
            t("error.pc_link_not_receiving")
        );
    }

    #[test]
    fn the_microphone_says_whether_it_arrives_and_why_not() {
        let mut s = PcLinkState { role: "send".into(), ..Default::default() };
        assert_eq!(mic_status(&s), t("ui.dev.pc_link_mic_waiting"));
        s.mic_arriving = true;
        assert_eq!(mic_status(&s), t("ui.dev.pc_link_mic_arriving"));
        assert_eq!(mic_error_text(&s), None);
        s.mic_error = Some(Msg::new("error.pc_link_mic_output_missing"));
        assert_eq!(mic_error_text(&s), Some(t("error.pc_link_mic_output_missing")));
    }

    #[test]
    fn the_microphone_plays_into_a_cable_or_the_default_output() {
        let device = |id: &str, name: &str, virt: bool, capture: Option<&str>| {
            let mut d: AudioDevice = serde_json::from_value(serde_json::json!({
                "id": id, "name": name, "is_default": false, "is_virtual": virt
            }))
            .unwrap();
            d.capture_name = capture.map(str::to_owned);
            d
        };
        let devices = [
            device("spk", "Speakers (Realtek(R) Audio)", false, None),
            device("cable", "CABLE Input (VB-Audio Virtual Cable)", true, Some("CABLE Output")),
        ];
        let labels =
            |list: Vec<ListOption>| list.into_iter().map(|o| (o.value, o.label)).collect::<Vec<(String, String)>>();
        let default = (String::new(), t("ui.dev.sink_default_output"));
        assert_eq!(
            labels(mic_output_choices(&devices, "", false)),
            [default.clone(), ("cable".into(), "CABLE Output".into())]
        );
        // A chosen one that is gone stays listed, not connected
        let gone = labels(mic_output_choices(&devices, "old", false));
        assert_eq!(gone[1], ("old".into(), t!("capture.volume_sync_missing", t("device.name_unknown"))));
        // Every audio device (developer): the speakers too
        assert_eq!(mic_output_choices(&devices, "", true).len(), 3);
    }

    #[test]
    fn the_receive_status_follows_the_sending_pcs() {
        let mut s = PcLinkState { role: "receive".into(), ..Default::default() };
        assert_eq!(receive_status(&s), t("ui.dev.pc_link_none"));
        s.peers = vec![peer("Office", true)];
        assert_eq!(receive_status(&s), t("ui.dev.pc_link_via_output"));
        s.direct = true;
        s.peers = vec![peer("Office", true), peer("", false), peer("Den", false), peer(" ", false)];
        assert_eq!(receive_status(&s), t("ui.dev.pc_link_direct"));
        let names: Vec<String> = s.peers.iter().map(peer_name).collect();
        let unnamed = t("ui.dev.pc_link_unnamed");
        assert_eq!(names, ["Office".to_owned(), unnamed.clone(), "Den".to_owned(), unnamed]);
        assert_eq!(peer_status(&s.peers[0]), t("ui.dev.multi_playing"));
        assert_eq!(peer_status(&s.peers[1]), t("ui.dev.pc_link_not_playing"));
    }

    #[test]
    fn every_error_the_core_reports_has_a_text_in_every_language() {
        for key in ERROR_KEYS {
            for (code, _) in crate::i18n::LANGUAGES {
                assert!(crate::i18n::has_key_in(code, key), "{code}: {key}");
            }
        }
        // The pc_link.* error codes of the methods each have the text of the same name
        for code in
            ["bad_code", "wrong_code", "pairing_closed", "not_found", "no_answer", "busy", "mismatch", "not_receiving"]
        {
            assert!(ERROR_KEYS.contains(&format!("error.pc_link_{code}").as_str()), "{code}");
        }
    }
}
