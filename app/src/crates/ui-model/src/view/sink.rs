//! Developer > Tools > A2DP sink: which adapter the tool receives on (the
//! one of the stream to headphones, or a second one in a process of its
//! own), which one headphones use, and the codecs the tool offers.

use std::collections::BTreeMap;

use ipc::{ActiveAdapter, AdapterInfo, DriverKind};

use super::adapter::adapter_title_in;
use crate::i18n::t;

/// The adapter headphones use among those on WinUSB: the one chosen on the
/// Adapters screen, else the one the running stack has (by its USB ID, when
/// only one has it); None while neither tells
pub fn headphones_adapter<'a>(
    list: &'a [AdapterInfo],
    chosen: &str,
    active: Option<&ActiveAdapter>,
) -> Option<&'a AdapterInfo> {
    let winusb = || list.iter().filter(|a| a.driver == DriverKind::Winusb);
    let chosen = chosen.trim();
    if !chosen.is_empty() {
        return winusb().find(|a| a.instance_id.eq_ignore_ascii_case(chosen));
    }
    let active = active?;
    let mut same = winusb().filter(|a| (a.vid, a.pid) == (active.vid, active.pid));
    match (same.next(), same.next()) {
        (Some(a), None) => Some(a),
        _ => None,
    }
}

/// The choices of adapter for receiving: the headphones' one first ("" as
/// today), then each other adapter on WinUSB by name and MAC address (VID:PID
/// while its address is not known). None when there is no second adapter
/// to offer and the tool does not run on one (`current`): the choice is not
/// shown then.
pub fn sink_adapter_choices(
    list: &[AdapterInfo],
    chosen: &str,
    active: Option<&ActiveAdapter>,
    current: &str,
    labels: &BTreeMap<String, String>,
) -> Option<Vec<(String, String)>> {
    let headphones = headphones_adapter(list, chosen, active).map(|a| a.instance_id.as_str());
    let others: Vec<&AdapterInfo> = list
        .iter()
        .filter(|a| a.driver == DriverKind::Winusb)
        .filter(|a| headphones.is_none_or(|h| !a.instance_id.eq_ignore_ascii_case(h)))
        .collect();
    let winusb = list.iter().filter(|a| a.driver == DriverKind::Winusb).count();
    if (winusb < 2 || others.is_empty()) && current.trim().is_empty() {
        return None;
    }
    let mut options = vec![(String::new(), t("ui.dev.sink_adapter_same"))];
    options.extend(others.iter().map(|a| {
        let at = a.address.clone().unwrap_or_else(|| format!("{:04X}:{:04X}", a.vid, a.pid));
        (a.instance_id.clone(), format!("{} · {at}", adapter_title_in(a, labels)))
    }));
    Some(options)
}

/// The option `id` names among `options` (any case), else the headphones'
/// adapter ("")
pub fn sink_adapter_value(options: &[(String, String)], id: &str) -> String {
    options.iter().find(|(v, _)| v.eq_ignore_ascii_case(id.trim())).map(|(v, _)| v.clone()).unwrap_or_default()
}

/// The headphones' adapter as the tool's screen names it: its title, else
/// the running stack's name
pub fn headphones_adapter_name(
    list: &[AdapterInfo],
    chosen: &str,
    active: Option<&ActiveAdapter>,
    labels: &BTreeMap<String, String>,
) -> Option<String> {
    match headphones_adapter(list, chosen, active) {
        Some(a) => Some(adapter_title_in(a, labels)),
        None => active.map(|a| a.windows_name.clone().unwrap_or_else(|| a.display_name.clone())),
    }
}

/// The codecs the tool can offer, as the core's codec::caps::SINK_CODECS:
/// key (sink.start's `codecs`) and name
pub const SINK_CODECS: [(&str, &str); 9] = [
    ("sbc", "SBC"),
    ("aac", "AAC"),
    ("aptx", "aptX"),
    ("aptxhd", "aptX HD"),
    ("aptxll", "aptX Low Latency"),
    ("faststream", "FastStream"),
    ("opus", "Opus"),
    ("opus05", "Opus 05"),
    ("ssc", "SSC"),
];

/// SBC, the codec every A2DP device has: always offered
pub const SINK_MANDATORY: &str = "sbc";

/// The codecs offered unless chosen otherwise: all but Google's Opus (as
/// the core's codec::caps::sink_default_codecs)
pub fn sink_default_codecs() -> Vec<String> {
    SINK_CODECS.iter().filter(|(k, _)| *k != "opus").map(|(k, _)| k.to_string()).collect()
}

/// `chosen` with `key` added or taken out: in [`SINK_CODECS`]'s order, SBC
/// always, unknown keys left out
pub fn sink_codecs_with(chosen: &[String], key: &str, on: bool) -> Vec<String> {
    SINK_CODECS
        .iter()
        .map(|(k, _)| *k)
        .filter(|k| {
            *k == SINK_MANDATORY || if *k == key { on } else { chosen.iter().any(|c| c.eq_ignore_ascii_case(k)) }
        })
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter(instance_id: &str, pid: u16, address: Option<&str>, driver: DriverKind) -> AdapterInfo {
        AdapterInfo {
            instance_id: instance_id.into(),
            vid: 0x0BDA,
            pid,
            display_name: format!("RTL (0x0BDA:0x{pid:04X})"),
            device_name: String::new(),
            vendor: "Realtek".into(),
            driver,
            driver_service: String::new(),
            realtek_chip: None,
            firmware_present: None,
            firmware_files: vec![],
            firmware_invalid: None,
            firmware_download: false,
            firmware_from_driver: false,
            firmware_driver: false,
            vendor_note: None,
            restart_needed: false,
            le_audio: None,
            address: address.map(str::to_owned),
            bt_version: None,
            windows_name: None,
            driver_firmware: None,
            problem_code: None,
            health: None,
            driver_packages: None,
            firmware_source: None,
        }
    }

    fn active(pid: u16) -> ActiveAdapter {
        ActiveAdapter {
            display_name: format!("RTL (0x0BDA:0x{pid:04X})"),
            windows_name: Some("UB500".into()),
            vid: 0x0BDA,
            pid,
            vendor: "Realtek".into(),
            chip: None,
            bt_version: None,
        }
    }

    #[test]
    fn a_second_adapter_is_offered_beside_the_headphones_one() {
        let labels = BTreeMap::new();
        let list = [
            adapter("USB\\A", 0x8771, Some("00:1A:7D:DA:71:13"), DriverKind::Winusb),
            adapter("USB\\B", 0xB85B, None, DriverKind::Winusb),
            adapter("USB\\C", 0x0001, Some("11:22:33:44:55:66"), DriverKind::Bluetooth),
        ];
        // Headphones on A (chosen): B is the second adapter
        let options = sink_adapter_choices(&list, "usb\\a", None, "", &labels).unwrap();
        assert_eq!(options[0], (String::new(), t("ui.dev.sink_adapter_same")));
        assert_eq!(options.len(), 2);
        assert_eq!(options[1].0, "USB\\B");
        assert!(options[1].1.ends_with(" · 0BDA:B85B"));
        // By the running stack's USB ID when none is chosen
        let options = sink_adapter_choices(&list, "", Some(&active(0xB85B)), "", &labels).unwrap();
        assert_eq!(options.iter().map(|o| o.0.as_str()).collect::<Vec<_>>(), ["", "USB\\A"]);
        // Neither tells: both are offered
        assert_eq!(sink_adapter_choices(&list, "", None, "", &labels).unwrap().len(), 3);
        // One adapter on WinUSB: no choice, unless the tool runs elsewhere
        assert_eq!(sink_adapter_choices(&list[..1], "", None, "", &labels), None);
        assert!(sink_adapter_choices(&list[..1], "", None, "USB\\B", &labels).is_some());
        assert_eq!(sink_adapter_value(&options, "usb\\a"), "USB\\A");
        assert_eq!(sink_adapter_value(&options, "USB\\Z"), "");
        assert_eq!(
            headphones_adapter_name(&list, "", Some(&active(0x8771)), &labels).as_deref(),
            Some(adapter_title_in(&list[0], &labels).as_str())
        );
        // Not on WinUSB (a race with the list): the stack's own name
        assert_eq!(headphones_adapter_name(&list, "", Some(&active(0x9999)), &labels).as_deref(), Some("UB500"));
        assert_eq!(headphones_adapter_name(&list, "", None, &labels), None);
    }

    #[test]
    fn codecs_offered_keep_sbc_and_the_list_order() {
        let default = sink_default_codecs();
        assert_eq!(default.len(), SINK_CODECS.len() - 1);
        assert!(!default.iter().any(|k| k == "opus") && default.iter().any(|k| k == "opus05"));
        let with_opus = sink_codecs_with(&default, "opus", true);
        assert_eq!(with_opus.len(), SINK_CODECS.len());
        assert_eq!(with_opus[6], "opus");
        assert_eq!(sink_codecs_with(&with_opus, "opus", false), default);
        // SBC cannot be taken out; unknown keys go
        assert!(sink_codecs_with(&default, "sbc", false).contains(&"sbc".to_string()));
        assert_eq!(sink_codecs_with(&["LDAC".into(), "AAC".into()], "ssc", true), ["sbc", "aac", "ssc"]);
    }
}
