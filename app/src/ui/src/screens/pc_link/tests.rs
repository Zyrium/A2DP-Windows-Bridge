use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use serde_json::{Value, json};

use super::*;
use crate::testing::{Answer, Harness, snapshot};

const DEN: &str = "0123456789abcdef0123456789abcdef";
const ATTIC: &str = "fedcba9876543210fedcba9876543210";

fn open_with(cx: &mut TestAppContext, pc_link: Value) -> (Harness, AnyWindowHandle, Entity<PcLink>) {
    let mut s = snapshot();
    s["settings"]["developer_mode"] = json!(true);
    s["settings"]["dev_features"]["pc_link"] = json!(true);
    s["settings"]["pc_link"] = pc_link;
    let mut h = Harness::start(cx, s);
    let (w, link) = h.open_sized(cx, (900., 1400.), |window, cx| cx.new(|cx| PcLink::new(window, cx)));
    (h, w, link)
}

fn open(cx: &mut TestAppContext, role: &str) -> (Harness, AnyWindowHandle, Entity<PcLink>) {
    open_with(cx, json!({"role": role, "host": "", "port": PC_LINK_PORT}))
}

fn saved(h: &Harness) -> Value {
    h.calls("settings.set").last().map(|p| p["settings"]["pc_link"].clone()).expect("settings were saved")
}

/// What assistive technology reads of the element `id` (registered for
/// tests); None when it is not shown
fn label(h: &mut Harness, cx: &mut TestAppContext, w: AnyWindowHandle, id: &str) -> Option<String> {
    let id = id.to_owned();
    h.on(cx, w, move |window, _| {
        window
            .elements()
            .iter()
            .find(|e| e.path().last().is_some_and(|l| l.to_string() == id))
            .and_then(|e| e.label().map(str::to_owned))
    })
}

/// The failure under the code field
fn pair_error(cx: &mut TestAppContext, link: &Entity<PcLink>) -> Option<String> {
    cx.read(|cx| link.read(cx).pair_error.clone())
}

fn shown(h: &mut Harness, cx: &mut TestAppContext, w: AnyWindowHandle, id: &str) -> bool {
    let id = id.to_owned();
    h.on(cx, w, move |window, _| window.try_find(SharedString::from(id)).is_some())
}

fn click(h: &mut Harness, cx: &mut TestAppContext, w: AnyWindowHandle, id: &str) {
    let id = id.to_owned();
    h.on(cx, w, move |window, cx| window.click(SharedString::from(id), cx));
    h.settle(cx);
}

/// Types `text` over `input`, then leaves it with `key`
fn type_into(
    h: &mut Harness,
    cx: &mut TestAppContext,
    w: AnyWindowHandle,
    input: &Entity<InputState>,
    text: &str,
    key: &str,
) {
    h.on(cx, w, |window, cx| {
        input.update(cx, |s, cx| s.focus(window, cx));
        window.press("ctrl-a", cx);
        window.press("backspace", cx);
        window.input(text, cx);
    });
    h.on(cx, w, |window, cx| window.press(key, cx));
    h.settle(cx);
}

fn found_pc(id: &str, name: &str, paired: bool, open: bool) -> Value {
    json!({"id": id, "name": name, "address": "192.0.2.7", "paired": paired, "pairing_open": open})
}

fn link_state(h: &mut Harness, cx: &mut TestAppContext, state: Value) {
    h.edit(cx, |s| s["pc_link"] = state);
}

#[gpui_kit::test]
fn each_role_saves_its_setting(cx: &mut TestAppContext) {
    let (mut h, w, link) = open(cx, "off");
    for r in ["send", "receive", "off"] {
        h.on(cx, w, |_, cx| link.update(cx, |l, cx| l.set_role(r, cx)));
        h.settle(cx);
        assert_eq!(saved(&h)["role"], r);
    }
    // The role it has already: nothing saved
    let count = h.calls("settings.set").len();
    h.on(cx, w, |_, cx| link.update(cx, |l, cx| l.set_role("off", cx)));
    h.settle(cx);
    assert_eq!(h.calls("settings.set").len(), count);
}

#[gpui_kit::test]
fn the_address_is_saved_trimmed_when_left_and_the_port_held_to_its_range(cx: &mut TestAppContext) {
    let (mut h, w, link) = open(cx, "send");
    let (host, port) = cx.read(|cx| (link.read(cx).host.clone(), link.read(cx).port.clone()));
    h.on(cx, w, |window, cx| {
        host.update(cx, |s, cx| s.focus(window, cx));
        window.input("  192.168.1.20 ", cx);
    });
    assert!(h.calls("settings.set").is_empty(), "saved while typing");
    h.on(cx, w, |window, cx| window.press("enter", cx));
    h.settle(cx);
    assert_eq!(saved(&h)["host"], "192.168.1.20");
    assert_eq!(cx.read(|cx| host.read(cx).value().to_string()), "192.168.1.20");
    // Digits only; out of range: the saved port again, nothing saved
    let count = h.calls("settings.set").len();
    type_into(&mut h, cx, w, &port, "7x0000", "enter");
    assert_eq!(cx.read(|cx| port.read(cx).value().to_string()), PC_LINK_PORT.to_string());
    type_into(&mut h, cx, w, &port, "0", "tab");
    assert_eq!(cx.read(|cx| port.read(cx).value().to_string()), PC_LINK_PORT.to_string());
    assert_eq!(h.calls("settings.set").len(), count);
    type_into(&mut h, cx, w, &port, "50000", "enter");
    assert_eq!(saved(&h)["port"], 50000);
    // Empty: the default port
    type_into(&mut h, cx, w, &port, "", "enter");
    assert_eq!(saved(&h)["port"], PC_LINK_PORT);
    assert_eq!(cx.read(|cx| port.read(cx).value().to_string()), PC_LINK_PORT.to_string());
}

#[gpui_kit::test]
fn the_parts_show_for_their_role(cx: &mut TestAppContext) {
    let (mut h, w, link) = open(cx, "off");
    let ids = ["pc-link-host", "pc-link-port", "pc-link-search", "pc-link-mic", "pc-link-allow"];
    let parts = |h: &mut Harness, cx: &mut TestAppContext| ids.map(|id| shown(h, cx, w, id));
    assert_eq!(parts(&mut h, cx), [false; 5]);
    h.on(cx, w, |_, cx| link.update(cx, |l, cx| l.set_role("send", cx)));
    h.settle(cx);
    assert_eq!(parts(&mut h, cx), [true, true, true, true, false]);
    h.on(cx, w, |_, cx| link.update(cx, |l, cx| l.set_role("receive", cx)));
    h.settle(cx);
    assert_eq!(parts(&mut h, cx), [false, true, false, false, true]);
}

#[gpui_kit::test]
fn the_send_status_shows_the_search_the_answer_the_figures_and_errors(cx: &mut TestAppContext) {
    let (mut h, w, link) = open(cx, "send");
    assert_eq!(cx.read(|cx| link.read(cx).state(cx)), None);
    let state = |cx: &mut TestAppContext| cx.read(|cx| link.read(cx).state(cx)).unwrap();
    // Paired, not found yet
    h.event(cx, json!({"kind": "pc_link", "value": {"role": "send"}}));
    assert_eq!(send_status(&state(cx)), "Looking for the receiving PC...");
    // Found, no answer
    h.event(cx, json!({"kind": "pc_link", "value": {"role": "send", "target_address": "192.0.2.7"}}));
    assert_eq!(send_status(&state(cx)), t("ui.dev.pc_link_no_answer"));
    h.event(
        cx,
        json!({"kind": "pc_link", "value": {"role": "send", "answered": true, "connected": true,
            "target_address": "192.0.2.7", "packets": 240, "lost": 2}}),
    );
    let s = state(cx);
    assert_eq!(send_status(&s), "Connected to the receiving PC");
    assert_eq!((s.packets, s.lost, s.target_address.as_str()), (240, 2, "192.0.2.7"));
    // Each reason the link does not run is a banner
    for key in ["error.pc_link_not_paired", "error.pc_link_not_found", "error.pc_link_not_accepted"] {
        h.event(cx, json!({"kind": "pc_link", "value": {"role": "send", "error": {"key": key, "args": []}}}));
        assert_eq!(error_text(&state(cx)), Some(t(key)));
        // The banner takes the status' place, the search stays
        assert!(shown(&mut h, cx, w, "pc-link-search"));
    }
    // Off: no state
    h.event(cx, json!({"kind": "pc_link", "value": null}));
    assert_eq!(cx.read(|cx| link.read(cx).state(cx)), None);
}

#[gpui_kit::test]
fn a_search_lists_the_receiving_pcs_and_says_when_none_answered(cx: &mut TestAppContext) {
    let (mut h, w, link) = open(cx, "send");
    let view = |cx: &mut TestAppContext| {
        cx.read(|cx| {
            let l = link.read(cx);
            l.search_view(l.state(cx).as_ref())
        })
    };
    assert_eq!(view(cx), (false, Vec::new(), None), "nothing before the first search");
    // Searching: the button waits, a line says so
    h.answer("pc_link.scan", Answer::Hold);
    click(&mut h, cx, w, "pc-link-search");
    assert_eq!(h.calls("pc_link.scan").last().unwrap()["host"], Value::Null, "no address typed");
    assert_eq!(view(cx), (true, Vec::new(), Some(t("ui.dev.pc_link_searching"))));
    // Nothing found
    h.release(cx, "pc_link.scan", Ok(json!([])));
    assert_eq!(view(cx), (false, Vec::new(), Some(t("ui.dev.pc_link_found_none"))));
    // The address typed is asked too
    h.edit(cx, |s| s["settings"]["pc_link"]["host"] = json!("192.0.2.7"));
    h.answer("pc_link.scan", Answer::Ok(json!([found_pc(DEN, "Den", false, true)])));
    click(&mut h, cx, w, "pc-link-search");
    assert_eq!(h.calls("pc_link.scan").last().unwrap()["host"], "192.0.2.7");
    let (_, list, line) = view(cx);
    assert_eq!((list.len(), line), (1, None));
    // The running link's list follows the core: a new search empties it
    link_state(&mut h, cx, json!({"role": "send", "scanning": true, "found": []}));
    assert_eq!(view(cx), (true, Vec::new(), Some(t("ui.dev.pc_link_searching"))));
    link_state(
        &mut h,
        cx,
        json!({"role": "send", "found": [found_pc(ATTIC, "Attic", true, false), found_pc(DEN, "Den", false, false)]}),
    );
    let (_, list, _) = view(cx);
    assert_eq!(list.iter().map(found_status).collect::<Vec<_>>(), ["Paired", "Not paired"]);
    // Pair only on the PC not paired yet
    assert!(!shown(&mut h, cx, w, "pc-link-pair-0"));
    assert!(shown(&mut h, cx, w, "pc-link-pair-1"));
}

#[gpui_kit::test]
fn pairing_sends_the_code_shows_progress_and_lets_a_wrong_code_be_typed_again(cx: &mut TestAppContext) {
    let (mut h, w, link) = open(cx, "send");
    h.answer("pc_link.scan", Answer::Ok(json!([found_pc(DEN, "Den", false, true)])));
    click(&mut h, cx, w, "pc-link-search");
    click(&mut h, cx, w, "pc-link-pair-0");
    assert!(shown(&mut h, cx, w, "pc-link-code"));
    assert!(!shown(&mut h, cx, w, "pc-link-pair-0"), "Pair moves into the code field");
    // Not six digits: said at once, nothing sent
    h.type_text(cx, w, "12345");
    h.key(cx, w, "enter");
    assert!(h.calls("pc_link.pair").is_empty());
    assert_eq!(pair_error(cx, &link), Some(t("error.pc_link_bad_code")));
    // Six digits: sent with where the PC answered; progress meanwhile
    h.type_text(cx, w, "6");
    assert_eq!(pair_error(cx, &link), None, "typing clears the failure");
    h.answer("pc_link.pair", Answer::Hold);
    click(&mut h, cx, w, "pc-link-pair-confirm");
    let call = h.calls("pc_link.pair").last().unwrap().clone();
    assert_eq!(call, json!({"id": DEN, "code": "123456", "host": "192.0.2.7"}));
    assert!(cx.read(|cx| link.read(cx).pair_busy));
    link_state(
        &mut h,
        cx,
        json!({"role": "send", "found": [found_pc(DEN, "Den", false, true)],
            "pair_progress": {"id": DEN, "name": "Den", "status": "pairing"}}),
    );
    // A wrong code: the failure under the field, the field stays for another try
    h.release(cx, "pc_link.pair", Err("pc_link.wrong_code"));
    assert!(!cx.read(|cx| link.read(cx).pair_busy));
    assert_eq!(pair_error(cx, &link), Some(t("error.pc_link_wrong_code")));
    assert!(shown(&mut h, cx, w, "pc-link-code"));
    // A core still being built answers with a code of its own: the general error
    h.answer("pc_link.pair", Answer::Err("pc_link.unavailable".into()));
    click(&mut h, cx, w, "pc-link-pair-confirm");
    assert_eq!(cx.read(|cx| link.read(cx).pair_error.clone()), Some(t("status.error")));
    // Paired: the field closes; the paired PC comes from the core, not the screen
    let settings_saved = h.calls("settings.set").len();
    h.answer("pc_link.pair", Answer::Ok(json!({"id": DEN, "name": "Den"})));
    type_into(&mut h, cx, w, &cx.read(|cx| link.read(cx).code.clone()), "654 321", "enter");
    assert_eq!(h.calls("pc_link.pair").last().unwrap()["code"], "654321");
    assert!(!shown(&mut h, cx, w, "pc-link-code"));
    assert_eq!(h.calls("settings.set").len(), settings_saved, "the screen saves no pairing");
    assert!(!shown(&mut h, cx, w, "pc-link-forget-0"));
    h.edit(cx, |s| s["settings"]["pc_link"]["paired"] = json!([{"id": DEN, "name": "Den"}]));
    assert!(shown(&mut h, cx, w, "pc-link-forget-0"));
}

#[gpui_kit::test]
fn each_pairing_failure_the_core_names_reads_under_the_field(cx: &mut TestAppContext) {
    let (mut h, w, link) = open(cx, "send");
    h.answer("pc_link.scan", Answer::Ok(json!([found_pc(DEN, "Den", false, false)])));
    click(&mut h, cx, w, "pc-link-search");
    click(&mut h, cx, w, "pc-link-pair-0");
    h.type_text(cx, w, "123456");
    for code in ["wrong_code", "pairing_closed", "not_found", "no_answer", "busy", "mismatch", "socket"] {
        h.answer("pc_link.pair", Answer::Err(format!("pc_link.{code}")));
        click(&mut h, cx, w, "pc-link-pair-confirm");
        let key = format!("error.pc_link_{code}");
        assert_eq!(cx.read(|cx| link.read(cx).pair_error.clone()), Some(t(&key)));
    }
    // Saving the pairing failed (a message the core words itself; without
    // one, the general error)
    h.answer("pc_link.pair", Answer::Err("pc_link.store_failed".into()));
    click(&mut h, cx, w, "pc-link-pair-confirm");
    assert_eq!(cx.read(|cx| link.read(cx).pair_error.clone()), Some(t("status.error")));
    // Cancel closes the field
    click(&mut h, cx, w, "pc-link-pair-cancel");
    assert!(!shown(&mut h, cx, w, "pc-link-code"));
    assert!(shown(&mut h, cx, w, "pc-link-pair-0"));
}

#[gpui_kit::test]
fn remove_calls_the_core_and_the_screen_never_writes_the_paired_pcs(cx: &mut TestAppContext) {
    let paired = json!([{"id": DEN, "name": "Den"}, {"id": ATTIC, "name": ""}]);
    let (mut h, w, link) = open_with(
        cx,
        json!({"role": "send", "host": "", "port": PC_LINK_PORT, "paired": paired.clone(), "send_to": DEN}),
    );
    click(&mut h, cx, w, "pc-link-forget-1");
    assert_eq!(h.calls("pc_link.forget"), [json!({"id": ATTIC})]);
    // The PC sent to: a choice between the two, saved
    assert!(shown(&mut h, cx, w, "pc-link-send-to"));
    h.on(cx, w, |_, cx| link.update(cx, |l, cx| l.set_send_to(ATTIC.into(), cx)));
    h.settle(cx);
    assert_eq!(saved(&h)["send_to"], ATTIC);
    // The microphone and its output
    h.on(cx, w, |_, cx| link.update(cx, |l, cx| l.set_mic(true, cx)));
    h.settle(cx);
    assert_eq!(saved(&h)["mic"], true);
    assert!(shown(&mut h, cx, w, "pc-link-mic-output"));
    h.on(cx, w, |_, cx| link.update(cx, |l, cx| l.set_mic_output("{cable}".into(), cx)));
    h.settle(cx);
    assert_eq!(saved(&h)["mic_output"], "{cable}");
    // Every save carries the core's list unchanged
    for call in h.calls("settings.set") {
        assert_eq!(call["settings"]["pc_link"]["paired"], paired);
    }
    // One paired PC, the one sent to: no choice
    h.edit(cx, |s| s["settings"]["pc_link"]["paired"] = json!([{"id": ATTIC, "name": "Attic"}]));
    assert!(!shown(&mut h, cx, w, "pc-link-send-to"));
}

#[gpui_kit::test]
fn the_microphone_shows_whether_it_arrives_and_why_it_does_not_play(cx: &mut TestAppContext) {
    let (mut h, w, link) =
        open_with(cx, json!({"role": "send", "host": "", "port": PC_LINK_PORT, "mic": true, "mic_output": "{gone}"}));
    link_state(
        &mut h,
        cx,
        json!({"role": "send", "connected": true, "mic_arriving": true, "mic_packets": 50, "mic_lost": 1,
            "mic_error": {"key": "error.pc_link_mic_output_missing", "args": []}}),
    );
    let state = cx.read(|cx| link.read(cx).state(cx)).unwrap();
    assert_eq!(mic_status(&state), "Receiving audio");
    assert_eq!(mic_error_text(&state), Some(t("error.pc_link_mic_output_missing")));
    assert!(shown(&mut h, cx, w, "pc-link-mic-output"));
    // Off: no output list
    h.on(cx, w, |_, cx| link.update(cx, |l, cx| l.set_mic(false, cx)));
    h.settle(cx);
    assert!(!shown(&mut h, cx, w, "pc-link-mic-output"));
}

fn peer(name: &str, playing: bool, mic: bool) -> Value {
    json!({"id": DEN, "name": name, "packets": 1000, "lost": 3, "playing": playing, "mic": mic})
}

#[gpui_kit::test]
fn the_receive_status_lists_each_sending_pc_and_its_microphone(cx: &mut TestAppContext) {
    let (mut h, _w, link) = open(cx, "receive");
    let lines = |cx: &mut TestAppContext| {
        cx.read(|cx| link.read(cx).state(cx)).map(|s| (receive_status(&s), PcLink::peer_lines(&s))).unwrap()
    };
    link_state(&mut h, cx, json!({"role": "receive", "peers": []}));
    let (line, peers) = lines(cx);
    assert_eq!(line, "No PC is sending audio yet.");
    assert!(peers.is_empty());
    link_state(&mut h, cx, json!({"role": "receive", "peers": [peer("Office", true, true)]}));
    let (line, peers) = lines(cx);
    assert_eq!(line, t("ui.dev.pc_link_via_output"));
    assert_eq!(
        peers,
        [PeerLine {
            name: "Office".into(),
            status: "Playing".into(),
            mic: Some("Using the microphone".into()),
            counts: "Packets: 1000, lost: 3".into()
        }]
    );
    // Four PCs, the audio source the link: only the first plays
    link_state(
        &mut h,
        cx,
        json!({"role": "receive", "direct": true, "peers": [peer("Office", true, false), peer("", false, false),
            peer("Den", false, false), peer("Attic", false, false)]}),
    );
    let (line, peers) = lines(cx);
    assert_eq!(line, t("ui.dev.pc_link_direct"));
    let names: Vec<&str> = peers.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Office", "Unknown PC", "Den", "Attic"]);
    assert!(peers.iter().all(|p| p.mic.is_none()));
}

#[gpui_kit::test]
fn the_receiving_pc_opens_pairing_shows_the_code_and_how_it_ended(cx: &mut TestAppContext) {
    let (mut h, w, _link) = open_with(
        cx,
        json!({"role": "receive", "host": "", "port": PC_LINK_PORT, "paired": [{"id": DEN, "name": "Den"}]}),
    );
    link_state(&mut h, cx, json!({"role": "receive"}));
    h.answer("pc_link.pairing_open", Answer::Ok(json!({"code": "042917", "seconds_left": 120, "failures": 0})));
    click(&mut h, cx, w, "pc-link-allow");
    assert_eq!(h.calls("pc_link.pairing_open").len(), 1);
    // Open: the code, large; Allow waits; Cancel closes it
    link_state(&mut h, cx, json!({"role": "receive", "pairing": {"seconds_left": 105, "failures": 0}}));
    assert_eq!(label(&mut h, cx, w, "pc-link-code-shown").as_deref(), Some("042 917"));
    assert!(!shown(&mut h, cx, w, "pc-link-new-code"));
    assert!(h.on(cx, w, |window, _| window.find(SharedString::from("pc-link-allow")).disabled() == Some(true)));
    // A wrong code only counts: the code stays, no result line
    link_state(&mut h, cx, json!({"role": "receive", "pairing": {"seconds_left": 90, "failures": 1}}));
    assert_eq!(label(&mut h, cx, w, "pc-link-code-shown").as_deref(), Some("042 917"));
    assert_eq!(label(&mut h, cx, w, "pc-link-progress"), None);
    // Cancel: the code goes at once, before the core says pairing closed
    h.answer("pc_link.pairing_close", Answer::Ok(Value::Null));
    click(&mut h, cx, w, "pc-link-allow-close");
    assert_eq!(h.calls("pc_link.pairing_close").len(), 1);
    assert_eq!(label(&mut h, cx, w, "pc-link-code-shown"), None);
    assert!(shown(&mut h, cx, w, "pc-link-new-code"));
    // Closed: how the last pairing ended
    for (progress, text) in [
        (
            json!({"id": "", "name": "", "status": "failed", "error": {"key": "error.pc_link_pairing_attempts", "args": []}}),
            t("error.pc_link_pairing_attempts"),
        ),
        (
            json!({"id": "", "name": "", "status": "failed", "error": {"key": "error.pc_link_pairing_timed_out", "args": []}}),
            t("error.pc_link_pairing_timed_out"),
        ),
        (json!({"id": ATTIC, "name": "Attic", "status": "paired"}), "Paired with Attic".to_owned()),
    ] {
        link_state(&mut h, cx, json!({"role": "receive", "pair_progress": progress}));
        assert_eq!(label(&mut h, cx, w, "pc-link-progress"), Some(text));
        assert_eq!(label(&mut h, cx, w, "pc-link-code-shown"), None);
    }
    // Remove on a paired PC
    click(&mut h, cx, w, "pc-link-forget-0");
    assert_eq!(h.calls("pc_link.forget"), [json!({"id": DEN})]);
    // Not receiving yet (the core's error): Allow cannot be pressed
    link_state(&mut h, cx, json!({"role": "receive", "error": {"key": "error.pc_link_port_in_use", "args": []}}));
    assert!(h.on(cx, w, |window, _| window.find(SharedString::from("pc-link-allow")).disabled() == Some(true)));
}

#[gpui_kit::test]
fn open_pairing_without_the_code_here_offers_a_new_code_and_never_an_old_one(cx: &mut TestAppContext) {
    let (mut h, w, link) = open(cx, "receive");
    // Opened before this window (or by another one): open, no code
    link_state(&mut h, cx, json!({"role": "receive", "pairing": {"seconds_left": 80, "failures": 0}}));
    assert_eq!(label(&mut h, cx, w, "pc-link-code-shown"), None);
    assert_eq!(label(&mut h, cx, w, "pc-link-open-no-code"), Some(t("ui.dev.pc_link_open_no_code")));
    // A new code: shown from the answer
    h.answer("pc_link.pairing_open", Answer::Ok(json!({"code": "135790", "seconds_left": 120, "failures": 0})));
    click(&mut h, cx, w, "pc-link-new-code");
    assert_eq!(h.calls("pc_link.pairing_open").len(), 1);
    link_state(&mut h, cx, json!({"role": "receive", "pairing": {"seconds_left": 119, "failures": 0}}));
    assert_eq!(label(&mut h, cx, w, "pc-link-code-shown").as_deref(), Some("135 790"));
    assert!(!shown(&mut h, cx, w, "pc-link-new-code"));
    // Opened again elsewhere (its time went up): this code no longer counts
    link_state(&mut h, cx, json!({"role": "receive", "pairing": {"seconds_left": 120, "failures": 0}}));
    assert_eq!(label(&mut h, cx, w, "pc-link-code-shown"), None);
    assert!(shown(&mut h, cx, w, "pc-link-new-code"));
    // Closed by the core: dropped, and not back when pairing opens again
    click(&mut h, cx, w, "pc-link-new-code");
    link_state(&mut h, cx, json!({"role": "receive", "pairing": {"seconds_left": 118, "failures": 0}}));
    assert!(label(&mut h, cx, w, "pc-link-code-shown").is_some());
    link_state(
        &mut h,
        cx,
        json!({"role": "receive", "pair_progress": {"id": "", "name": "", "status": "failed",
        "error": {"key": "error.pc_link_pairing_timed_out", "args": []}}}),
    );
    assert_eq!(label(&mut h, cx, w, "pc-link-progress"), Some(t("error.pc_link_pairing_timed_out")));
    link_state(&mut h, cx, json!({"role": "receive", "pairing": {"seconds_left": 50, "failures": 0}}));
    assert_eq!(label(&mut h, cx, w, "pc-link-code-shown"), None);
    // A role change drops it too
    click(&mut h, cx, w, "pc-link-new-code");
    link_state(&mut h, cx, json!({"role": "receive", "pairing": {"seconds_left": 117, "failures": 0}}));
    assert!(label(&mut h, cx, w, "pc-link-code-shown").is_some());
    h.on(cx, w, |_, cx| link.update(cx, |l, cx| l.set_role("send", cx)));
    h.on(cx, w, |_, cx| link.update(cx, |l, cx| l.set_role("receive", cx)));
    h.settle(cx);
    link_state(&mut h, cx, json!({"role": "receive", "pairing": {"seconds_left": 116, "failures": 0}}));
    assert_eq!(label(&mut h, cx, w, "pc-link-code-shown"), None);
    // Refused (not receiving): still no code
    h.answer("pc_link.pairing_open", Answer::Err("pc_link.not_receiving".into()));
    click(&mut h, cx, w, "pc-link-new-code");
    assert_eq!(label(&mut h, cx, w, "pc-link-code-shown"), None);
}
