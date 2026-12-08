//! Audio Devices' layout: a device's output and input side by side where
//! the page has room for both, and adding devices from a button.

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};
use serde_json::json;

use super::Devices;
use crate::testing::{Harness, device, profile, snapshot};

const ADDR: &str = "0A:00:00:00:00:03";

/// The screen in a window as large as the main window's page; `found`
/// more devices a scan found
fn open(cx: &mut TestAppContext, size: (f32, f32), found: usize) -> (Harness, AnyWindowHandle) {
    let mut s = snapshot();
    let mut devices = vec![device(ADDR, "Headset")];
    for i in 0..found {
        devices.push(json!({
            "address": format!("0A:00:00:00:01:{i:02X}"), "name": format!("Found {i}"), "saved": false, "audio": true,
            "rssi": -60
        }));
    }
    s["devices"] = json!(devices);
    s["profiles"] = json!([profile("Headset", ADDR, "Headset", json!({}))]);
    let mut h = Harness::start(cx, s);
    let (w, _) = h.open_sized(cx, size, |window, cx| cx.new(|cx| Devices::new(window, cx)));
    (h, w)
}

#[gpui_kit::test]
fn output_and_input_are_side_by_side_in_the_default_window(cx: &mut TestAppContext) {
    // The page of the 960 px default window, beside its 240 px navigation
    let (mut h, w) = open(cx, (720., 608.), 0);
    let (out, mic) =
        h.on(cx, w, |window, _| (window.find("capture-source").bounds(), window.find("mic-output").bounds()));
    assert!(mic.left() >= out.right(), "the input side is right of the output side: {out:?} {mic:?}");
    assert!(mic.top() < out.bottom() && out.top() < mic.bottom(), "in one line: {out:?} {mic:?}");
}

#[gpui_kit::test]
fn output_and_input_stack_without_room_for_both(cx: &mut TestAppContext) {
    // The navigation opened in the smallest window: 780 - 240
    let (mut h, w) = open(cx, (540., 608.), 0);
    let (out, mic) =
        h.on(cx, w, |window, _| (window.find("capture-source").bounds(), window.find("mic-output").bounds()));
    assert!(mic.top() >= out.bottom(), "the input side is under the output side: {out:?} {mic:?}");
}

#[gpui_kit::test]
fn adding_devices_is_a_button_not_a_card(cx: &mut TestAppContext) {
    // The smallest main window (780 x 520) less its title bar, the
    // navigation closed; a scan that found more than fits
    let (mut h, w) = open(cx, (728., 488.), 8);
    let (add, scan) =
        h.on(cx, w, |window, _| (window.try_find("devices-add").is_some(), window.try_find("scan").is_some()));
    assert!(add, "the page has the button that opens the dialog");
    assert!(!scan, "the scan is in the dialog only");
}
