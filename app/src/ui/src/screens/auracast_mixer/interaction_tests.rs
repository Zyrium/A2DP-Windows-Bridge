//! The mixer's number fields typed into: a value counts when the field is
//! left or Enter is pressed and goes out after a short pause; one out of
//! range or not a number puts the field back; a field being typed into is
//! never overwritten by a new state from the core.

use std::time::Duration;

use gpui_kit::{AnyWindowHandle, Entity, IntoElement, Render, TestAppContext};
use serde_json::{Value, json};

use super::*;
use crate::testing::{Answer, Harness, snapshot};

/// The mixer's section in a window of its own
struct Host {
    mixer: Entity<AuracastMixer>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let section = self.mixer.update(cx, |m, cx| m.section(Vec::new(), cx));
        div().size_full().children(section)
    }
}

fn mix_state(auto: bool, center_db: f32) -> Value {
    let zeros = json!(vec![vec![0.0; 8]; 4]);
    let present = json!(vec![true; 8]);
    json!({
        "mix": {
            "auto": auto, "center_db": center_db, "lfe_db": 0.0, "surround_db": 0.0, "normalize": true,
            "matrix": zeros, "delay_ms": [0.0, 0.0, 0.0, 0.0], "invert": [false, false, false, false]
        },
        "presets": [], "live": false, "channels": 8, "present": present, "rear": true, "effective": zeros
    })
}

fn open(cx: &mut TestAppContext) -> (Harness, AnyWindowHandle, Entity<AuracastMixer>) {
    let mut h = Harness::start(cx, snapshot());
    h.answer("auracast.mix", Answer::Ok(mix_state(true, -3.0)));
    h.answer("auracast.mix_set", Answer::Ok(mix_state(true, -3.0)));
    let (w, host) = h.open_sized(cx, (1200., 900.), |window, cx| {
        let mixer = cx.new(|cx| AuracastMixer::new(window, cx));
        cx.new(|_| Host { mixer })
    });
    let mixer = cx.read(|cx| host.read(cx).mixer.clone());
    h.on(cx, w, |window, cx| mixer.update(cx, |m, cx| m.set_props((true, AuracastSub::None, false), window, cx)));
    (h, w, mixer)
}

fn field(mixer: &Entity<AuracastMixer>, cx: &TestAppContext, kind: MixField) -> Entity<InputState> {
    cx.read(|cx| mixer.read(cx).input(kind))
}

fn shown(mixer: &Entity<AuracastMixer>, cx: &TestAppContext, kind: MixField) -> String {
    let input = field(mixer, cx, kind);
    cx.read(|cx| input.read(cx).value().to_string())
}

/// Focuses the field and types `text` over what it shows
fn type_into(h: &mut Harness, cx: &mut TestAppContext, w: AnyWindowHandle, input: &Entity<InputState>, text: &str) {
    h.on(cx, w, |window, cx| input.update(cx, |s, cx| s.focus(window, cx)));
    h.key(cx, w, "ctrl-a");
    h.key(cx, w, "backspace");
    h.type_text(cx, w, text);
}

/// What the mixer sent once its pause is over
fn sent(h: &mut Harness, cx: &mut TestAppContext) -> Vec<Value> {
    cx.executor().advance_clock(Duration::from_millis(MIX_SEND_MS + 10));
    h.settle(cx);
    h.calls("auracast.mix_set").into_iter().map(|p| p["mix"].clone()).collect()
}

#[gpui_kit::test]
fn a_level_counts_on_enter_and_goes_out_after_the_pause(cx: &mut TestAppContext) {
    let (mut h, w, mixer) = open(cx);
    assert_eq!(shown(&mixer, cx, MixField::Center), "-3");
    let center = field(&mixer, cx, MixField::Center);
    type_into(&mut h, cx, w, &center, "-6");
    assert!(sent(&mut h, cx).is_empty(), "sent while typing");
    h.key(cx, w, "enter");
    let mixes = sent(&mut h, cx);
    assert_eq!(mixes.len(), 1);
    assert_eq!(mixes[0]["center_db"], json!(-6.0));
}

#[gpui_kit::test]
fn a_level_not_a_number_goes_back_and_one_out_of_range_is_held_to_it(cx: &mut TestAppContext) {
    let (mut h, w, mixer) = open(cx);
    let lfe = field(&mixer, cx, MixField::Lfe);
    for bad in ["abc", "", "-"] {
        type_into(&mut h, cx, w, &lfe, bad);
        h.key(cx, w, "enter");
        assert_eq!(shown(&mixer, cx, MixField::Lfe), "0", "{bad:?} kept");
    }
    assert!(sent(&mut h, cx).is_empty());
    // Above +12 dB: +12 goes out
    type_into(&mut h, cx, w, &lfe, "13");
    h.key(cx, w, "tab");
    assert_eq!(sent(&mut h, cx).last().map(|m| m["lfe_db"].clone()), Some(json!(12.0)));
}

#[gpui_kit::test]
fn a_field_being_typed_into_keeps_its_text_when_the_state_comes_again(cx: &mut TestAppContext) {
    let (mut h, w, mixer) = open(cx);
    let center = field(&mixer, cx, MixField::Center);
    type_into(&mut h, cx, w, &center, "-1");
    // The mixer is read again (the broadcast's rear changed)
    h.answer("auracast.mix", Answer::Ok(mix_state(true, -9.0)));
    h.on(cx, w, |window, cx| mixer.update(cx, |m, cx| m.set_props((false, AuracastSub::None, false), window, cx)));
    assert_eq!(shown(&mixer, cx, MixField::Center), "-1");
    // The other fields show the new state
    assert_eq!(shown(&mixer, cx, MixField::Surround), "0");
    // Left with Tab: the typed value counts
    h.key(cx, w, "tab");
    let mixes = sent(&mut h, cx);
    assert_eq!(mixes.last().map(|m| m["center_db"].clone()), Some(json!(-1.0)));
}

/// The earbuds' mixer (Developer > TWS), off until turned on
fn open_tws(cx: &mut TestAppContext) -> (Harness, AnyWindowHandle, Entity<AuracastMixer>) {
    let mut h = Harness::start(cx, snapshot());
    let mut st = mix_state(true, -3.0);
    st["rear"] = json!(false);
    st["enabled"] = json!(false);
    h.answer("tws.mix", Answer::Ok(st.clone()));
    st["enabled"] = json!(true);
    h.answer("tws.mix_set", Answer::Ok(st));
    let (w, host) = h.open_sized(cx, (1200., 900.), |window, cx| {
        let mixer = cx.new(|cx| AuracastMixer::new_for(MixTarget::Tws, window, cx));
        cx.new(|_| Host { mixer })
    });
    let mixer = cx.read(|cx| host.read(cx).mixer.clone());
    h.on(cx, w, |window, cx| mixer.update(cx, |m, cx| m.set_props((false, AuracastSub::None, false), window, cx)));
    (h, w, mixer)
}

#[gpui_kit::test]
fn the_earbuds_mixer_reads_and_saves_through_tws_and_turns_on_from_its_switch(cx: &mut TestAppContext) {
    let (mut h, w, mixer) = open_tws(cx);
    assert!(h.methods().iter().any(|m| m == "tws.mix"));
    assert!(!h.methods().iter().any(|m| m.starts_with("auracast.")));
    assert_eq!(cx.read(|cx| mixer.read(cx).output_names(AuracastSub::None).len()), 2);
    h.on(cx, w, |window, cx| mixer.update(cx, |m, cx| m.set_enabled(true, window, cx)));
    h.settle(cx);
    let calls = h.calls("tws.mix_set");
    assert_eq!(calls.last().map(|p| p["enabled"].clone()), Some(json!(true)));
    assert_eq!(cx.read(|cx| mixer.read(cx).state.as_ref().map(|s| s.enabled)), Some(true));
    // A level typed goes out through tws.mix_set too, without turning it on or off
    let center = field(&mixer, cx, MixField::Center);
    type_into(&mut h, cx, w, &center, "-6");
    h.key(cx, w, "enter");
    cx.executor().advance_clock(Duration::from_millis(MIX_SEND_MS + 10));
    h.settle(cx);
    let last = h.calls("tws.mix_set").last().cloned().unwrap();
    assert_eq!(last["mix"]["center_db"], json!(-6.0));
    assert_eq!(last["enabled"], Value::Null);
    assert!(h.calls("auracast.mix_set").is_empty());
}

/// The mixer on a page, as the Developer screen shows it
struct PageHost {
    mixer: Entity<AuracastMixer>,
}

impl Render for PageHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let section = self.mixer.update(cx, |m, cx| m.section(Vec::new(), cx));
        crate::ui::page("page", "Page").child(div().flex().flex_col().gap(theme::S4).children(section))
    }
}

/// The mixer on a page `width` wide (the window without its sidebar) and the
/// card's inner right edge (the save button ends its row)
fn on_page(cx: &mut TestAppContext, width: f32) -> (Harness, AnyWindowHandle, gpui_kit::Pixels) {
    use gpui_kit::test::TestWindowExt as _;
    let mut h = Harness::start(cx, snapshot());
    h.answer("auracast.mix", Answer::Ok(mix_state(false, -3.0)));
    let (w, host) = h.open_sized(cx, (width, 900.), |window, cx| {
        let mixer = cx.new(|cx| AuracastMixer::new(window, cx));
        cx.new(|_| PageHost { mixer })
    });
    let mixer = cx.read(|cx| host.read(cx).mixer.clone());
    h.on(cx, w, |window, cx| mixer.update(cx, |m, cx| m.set_props((true, AuracastSub::None, false), window, cx)));
    h.settle(cx);
    let edge = h.on(cx, w, |window, _| window.find("mix-save").bounds()).right();
    (h, w, edge)
}

/// The rightmost control of the grid: the last output's mute button
fn last_column(h: &mut Harness, cx: &mut TestAppContext, w: AnyWindowHandle) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    use gpui_kit::test::TestWindowExt as _;
    h.on(cx, w, |window, _| window.find_all(("mix-mute-out", 3usize)).remove(0).bounds())
}

#[gpui_kit::test]
fn the_grid_fits_the_window_at_its_default_size(cx: &mut TestAppContext) {
    // The default window (960) without the sidebar (240)
    let (mut h, w, edge) = on_page(cx, 960. - 240.);
    let last = last_column(&mut h, cx, w);
    assert!(last.right() <= edge, "{last:?} past the card's edge {edge:?}");
}

#[gpui_kit::test]
fn a_grid_wider_than_the_card_scrolls_sideways(cx: &mut TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    let (mut h, w, edge) = on_page(cx, 560.);
    let before = last_column(&mut h, cx, w);
    assert!(before.left() > edge, "the last column starts out of view: {before:?}, edge {edge:?}");
    // A plain mouse wheel over the grid scrolls it sideways
    let over = h.on(cx, w, |window, _| window.find(("mix-solo-in", 0usize)).bounds()).center();
    h.on(cx, w, |window, cx| crate::testing::wheel_at(window, over, -20., cx));
    let after = last_column(&mut h, cx, w);
    assert!(after.right() <= edge, "scrolled into view: {after:?}, edge {edge:?}");
}

/// The broadcast's signal chain of the mixer's state, in a window of its own
struct ChainHost {
    mixer: Entity<AuracastMixer>,
}

impl Render for ChainHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.mixer.read(cx).state().cloned();
        let weak = self.mixer.downgrade();
        crate::ui::page("page", "Page")
            .children(st.map(|st| crate::ui::signal_chain::auracast_chain(&st, weak, None, cx)))
    }
}

/// 2.1: the blocks of every row stand in the same columns, the matrix over
/// the first, the result over the others; the subwoofer's row (no width)
/// keeps its outputs under the front's
#[gpui_kit::test]
fn the_chains_blocks_line_up_in_columns(cx: &mut TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    let mut h = Harness::start(cx, snapshot());
    let mut st = mix_state(true, -3.0);
    st["sub"] = json!("stereo");
    h.answer("auracast.mix", Answer::Ok(st));
    let (w, host) = h.open_sized(cx, (1400., 900.), |window, cx| {
        let mixer = cx.new(|cx| AuracastMixer::new(window, cx));
        cx.new(|cx| {
            cx.observe(&mixer, |_, _, cx| cx.notify()).detach();
            ChainHost { mixer }
        })
    });
    let mixer = cx.read(|cx| host.read(cx).mixer.clone());
    h.on(cx, w, |window, cx| mixer.update(cx, |m, cx| m.set_props((true, AuracastSub::Stereo, false), window, cx)));
    h.settle(cx);
    let (front, sub) = (MixEq::Front as usize, MixEq::Sub as usize);
    let b = |h: &mut Harness, cx: &mut TestAppContext, id: gpui_kit::ElementId| {
        h.on(cx, w, |window, _| window.find(id).bounds())
    };
    let matrix = b(&mut h, cx, "chain-mix-matrix".into());
    let eq = [b(&mut h, cx, ("chain-mix-eq", front).into()), b(&mut h, cx, ("chain-mix-eq", sub).into())];
    let cut =
        [b(&mut h, cx, ("chain-mix-crossover", front).into()), b(&mut h, cx, ("chain-mix-crossover", sub).into())];
    let out = [b(&mut h, cx, ("chain-mix-output", front).into()), b(&mut h, cx, ("chain-mix-output", sub).into())];
    let width = b(&mut h, cx, ("chain-mix-width", front).into());
    let near = |a: gpui_kit::Pixels, b: gpui_kit::Pixels| (a - b).abs() <= px(1.);
    assert!(near(matrix.left(), eq[0].left()) && near(matrix.right(), eq[0].right()), "{matrix:?} {:?}", eq[0]);
    for col in [eq, cut, out] {
        assert!(near(col[0].left(), col[1].left()) && near(col[0].right(), col[1].right()), "{col:?}");
    }
    // Equal columns
    for x in [cut[0], width, out[0]] {
        assert!(near(x.size.width, eq[0].size.width), "{x:?} {:?}", eq[0]);
    }
}
