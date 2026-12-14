//! Developer > Tools > More headphones: saved headphones that play the
//! stream's audio too, each on its own connection with its own codec
//! (outputs.add / outputs.remove / outputs.offset / outputs.codec; the
//! core's crate::multi_out). A card per headphone, as on Home: the stream's
//! own first (its codec and reported delay, the reference for the others),
//! then one per saved device with a classic side
//! (`ui_model::view::multi::candidates`). Each one added shows its state,
//! a codec list and its delays (Snapshot.outputs).

use gpui_kit::component::Disableable as _;
use gpui_kit::{
    AnyElement, App, AsyncApp, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, WeakEntity, Window, div, px,
};
use ipc::{Method, OutputState, Snapshot};
use ui_model::i18n::t;
use ui_model::t;
use ui_model::view::diagnostics::sink_delay_text;
use ui_model::view::multi;
use ui_model::view::stream::{codec_details, codec_name, pill_state_text};

use crate::app;
use crate::core::{self, Core, CoreEvent, WantKind};
use crate::theme::{self, ActivePalette as _};
use crate::ui::{self, ButtonKind, Choice};

/// The developer offsets offered (ms)
const OFFSETS: [i32; 11] = [-200, -100, -50, -20, -10, 0, 10, 20, 50, 100, 200];
/// Further headphones at most (the core's multi_out::MAX_OUTPUTS)
const MAX_OUTPUTS: usize = 3;
/// A card's width: as narrow as Home's cards at least, never so wide that
/// a value is far from its label
const CARD_MIN: f32 = 320.;
const CARD_MAX: f32 = 480.;
/// The labels' column in a card
const LABEL_W: f32 = 170.;

pub struct MoreHeadphones {
    core: Entity<Core>,
    /// A request is under way
    busy: bool,
}

/// What one card shows
struct HeadphoneCard {
    address: String,
    name: String,
    /// Its state in words; None: not added
    status: Option<String>,
    /// Label and value lines under its name
    rows: Vec<(String, String)>,
    /// Added: its output (Remove, the offset)
    output: Option<OutputState>,
    /// The stream's own headphones: no button
    stream: bool,
}

impl MoreHeadphones {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> MoreHeadphones {
        let core = app::core(cx);
        cx.observe(&core, |_, _, cx| cx.notify()).detach();
        // The stream's reported delay comes with the link samples
        core::want(WantKind::Link, cx);
        cx.subscribe(&core, |_, _, ev: &CoreEvent, cx| {
            if *ev == CoreEvent::Link {
                cx.notify();
            }
        })
        .detach();
        MoreHeadphones { core, busy: false }
    }

    fn call(&mut self, method: Method, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();
        let task = app::run(app::request::<serde_json::Value>(method, cx), cx);
        cx.spawn(async move |this: WeakEntity<MoreHeadphones>, cx: &mut AsyncApp| {
            task.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// The cards: the stream's headphones first, then each saved headphone
    /// the tool offers, then any added one no longer saved
    fn cards(&self, cx: &App) -> Vec<HeadphoneCard> {
        let core = self.core.read(cx);
        let Some(snap) = core.snap() else { return Vec::new() };
        let mut cards: Vec<HeadphoneCard> =
            stream_card(snap, sink_delay_text(core.store.link().back())).into_iter().collect();
        let candidates = multi::candidates(snap);
        for d in &candidates {
            let name = if d.name.is_empty() { d.address.clone() } else { d.name.clone() };
            cards.push(headphone_card(d.address.clone(), name, multi::output(snap, &d.address)));
        }
        for o in multi::added(snap) {
            if !candidates.iter().any(|d| d.address.eq_ignore_ascii_case(&o.address)) {
                cards.push(headphone_card(o.address.clone(), o.address.clone(), Some(o)));
            }
        }
        cards
    }

    /// The codec list of a headphone added: Auto with what it plays, then
    /// the codecs it lists (keys; "" is Auto). The one chosen shows what
    /// plays too.
    fn codec_choices(o: &OutputState) -> Vec<Choice<String>> {
        let auto = match (&o.codec_choice, &o.codec) {
            (None, Some(c)) => t!("codec.auto_value", c.clone()),
            _ => t("codec.auto"),
        };
        let mut keys = o.codecs.clone();
        if let Some(c) = o.codec_choice.as_ref().filter(|c| !keys.contains(c)) {
            keys.push(c.clone());
        }
        let label = |k: &String| match (&o.codec_choice, &o.codec) {
            (Some(c), Some(playing)) if c == k => playing.clone(),
            _ => match ui_model::codecs::codec_label_key(k) {
                "" => k.clone(),
                key => t(key),
            },
        };
        std::iter::once(Choice::new(String::new(), auto))
            .chain(keys.iter().map(|k| Choice::new(k.clone(), label(k))))
            .collect()
    }

    fn render_card(&self, card: HeadphoneCard, full: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = *cx.palette();
        let button = if card.stream {
            None
        } else {
            let (id, label, method): (String, String, fn(String) -> Method) = if card.output.is_some() {
                (format!("multi-remove-{}", card.address), t("ui.dev.multi_remove"), |address| Method::OutputsRemove {
                    address,
                })
            } else {
                (format!("multi-add-{}", card.address), t("ui.dev.multi_add"), |address| Method::OutputsAdd { address })
            };
            let disabled = self.busy || (card.output.is_none() && full);
            let (this, address) = (cx.weak_entity(), card.address.clone());
            Some(ui::button(SharedString::from(id), label, ButtonKind::Default).disabled(disabled).on_click(
                move |_, _, cx| {
                    let address = address.clone();
                    let _ = this.update(cx, |this, cx| this.call(method(address), cx));
                },
            ))
        };
        // Name and state, the button at the end of the line
        let head = div()
            .flex()
            .items_center()
            .gap(theme::S3)
            .min_h(px(32.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .gap_x(theme::S3)
                    .flex_1()
                    .min_w_0()
                    .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(card.name.clone()))
                    .children(card.status.clone().map(|s| ui::hint(s, cx))),
            )
            .children(button.map(|b| div().flex_none().child(b)));
        // A label with its value right beside it
        let line = |label: String, value: AnyElement| {
            div()
                .flex()
                .items_center()
                .gap(theme::S3)
                .min_h(px(28.))
                .child(div().flex_none().w(px(LABEL_W)).text_color(p.text_2).child(label))
                .child(div().flex_1().min_w_0().child(value))
        };
        let mut body = ui::card(cx).gap(theme::S2).min_w_0().child(head);
        // An added headphone's codec: a list in place of the text line
        if let Some(o) = &card.output {
            let (address, this) = (o.address.clone(), cx.weak_entity());
            let value = o.codec_choice.clone().unwrap_or_default();
            // One id per headphone: lists that share one open together
            let codec = ui::select(
                SharedString::from(format!("multi-codec-{address}")),
                &value,
                Self::codec_choices(o),
                self.busy,
                move |k, _, cx| {
                    let (codec, address) = ((!k.is_empty()).then(|| k.clone()), address.clone());
                    let _ = this.update(cx, |this, cx| this.call(Method::OutputsCodec { address, codec }, cx));
                },
            );
            body = body.child(line(t("quality.codec"), div().flex().child(codec).into_any_element()));
        }
        for (label, value) in card.rows {
            body = body.child(line(label, ui::mono(value).into_any_element()));
        }
        if let Some(o) = card.output {
            let this = cx.weak_entity();
            let address = o.address.clone();
            let choices = OFFSETS.iter().map(|&ms| Choice::new(ms, format!("{ms:+} ms"))).collect();
            // One id per headphone: lists that share one open together
            let offset = ui::select(
                SharedString::from(format!("multi-offset-{address}")),
                &o.offset_ms,
                choices,
                self.busy,
                move |ms, _, cx| {
                    let (ms, address) = (*ms, address.clone());
                    let _ = this.update(cx, |this, cx| this.call(Method::OutputsOffset { address, ms }, cx));
                },
            );
            body = body.child(line(t("ui.dev.multi_offset"), div().flex().child(offset).into_any_element()));
        }
        div()
            .flex()
            .flex_col()
            .flex_grow(1.)
            .flex_shrink(1.)
            .flex_basis(px(CARD_MIN))
            .max_w(px(CARD_MAX))
            .min_w_0()
            .child(body)
            .into_any_element()
    }
}

/// The stream's own headphones while a stream runs: its state, codec and
/// reported delay (`delay`, from the latest link sample)
fn stream_card(snap: &Snapshot, delay: String) -> Option<HeadphoneCard> {
    let address = multi::stream_address(snap)?;
    let name = snap
        .devices
        .iter()
        .filter(|d| d.address.eq_ignore_ascii_case(&address) && !d.name.is_empty())
        .min_by_key(|d| d.le_audio)
        .map_or_else(|| address.clone(), |d| d.name.clone());
    let codec = snap
        .stream
        .info
        .as_ref()
        .map_or_else(|| "\u{2013}".to_string(), |i| format!("{} {}", codec_name(i), codec_details(i).join(" ")));
    Some(HeadphoneCard {
        address,
        name,
        status: Some(pill_state_text(snap, snap.stream.state)),
        rows: vec![(t("quality.codec"), codec), (t("quality.sink_delay"), delay)],
        output: None,
        stream: true,
    })
}

/// A saved headphone: added (its state and delays; its codec list comes
/// from `output`) or not
fn headphone_card(address: String, name: String, output: Option<&OutputState>) -> HeadphoneCard {
    let Some(o) = output else {
        return HeadphoneCard { address, name, status: None, rows: Vec::new(), output: None, stream: false };
    };
    let dash = || "\u{2013}".to_string();
    HeadphoneCard {
        address,
        name,
        status: Some(multi::output_status(o)),
        // The codec is a list (render_card)
        rows: vec![
            (t("quality.sink_delay"), o.reported_ms.map_or_else(dash, |ms| format!("{ms} ms"))),
            (t("ui.dev.multi_sync"), format!("{} ms", o.added_ms)),
        ],
        output: Some(o.clone()),
        stream: false,
    }
}

impl Render for MoreHeadphones {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let full = self.core.read(cx).snap().is_some_and(|s| s.outputs.len() >= MAX_OUTPUTS);
        let cards: Vec<AnyElement> = self.cards(cx).into_iter().map(|card| self.render_card(card, full, cx)).collect();
        div()
            .flex()
            .flex_col()
            .gap(theme::S4)
            .child(ui::hint(t("ui.dev.multi_hint"), cx))
            .child(div().flex().flex_wrap().gap(theme::S4).children(cards))
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};
    use serde_json::{Value, json};

    use super::*;
    use crate::testing::{Harness, click_at, device, profile, snapshot};

    const STREAM: &str = "00:A2:D0:00:00:01";
    const FIVE: &str = "00:A2:D0:00:00:05";
    const SIX: &str = "00:A2:D0:00:00:06";

    fn output(address: &str, state: &str) -> Value {
        json!({"address": address, "state": state, "codec": "SBC, 48 kHz", "bitrate_kbps": 328,
            "reported_ms": 50, "offset_ms": 0, "added_ms": 100})
    }

    /// The stream on STREAM; FIVE and SIX saved (SIX dual-mode: a classic
    /// and an LE Audio entry) and an LE-only device; `outputs` added
    fn state(outputs: Value) -> Value {
        let mut s = snapshot();
        s["settings"]["developer_mode"] = json!(true);
        let mut six_le = device(SIX, "Six");
        six_le["le_audio"] = json!(true);
        let mut le_only = device("00:A2:D0:00:00:07", "Seven");
        le_only["le_audio"] = json!(true);
        s["devices"] = json!([device(STREAM, "One"), device(FIVE, "Five"), device(SIX, "Six"), six_le, le_only]);
        s["profiles"] = json!([profile("One (SBC)", STREAM, "One", json!({}))]);
        s["stream"] = json!({"state": "streaming", "message": {"key": "status.connected", "args": []},
            "profile": "One (SBC)", "info": {"codec": "SBC", "bitrate_kbps": 328, "sample_rate": 48000,
            "channels": 2, "source_sample_rate": 48000, "source_channels": 2, "source_bits": 32,
            "requested_codec": null, "requested_in_use": true}});
        s["outputs"] = outputs;
        s
    }

    /// The tool in a wide window (a maximized one)
    fn open(cx: &mut TestAppContext, outputs: Value) -> (Harness, AnyWindowHandle, Entity<MoreHeadphones>) {
        let mut h = Harness::start(cx, state(outputs));
        let (w, more) = h.open_sized(cx, (1800., 900.), |window, cx| cx.new(|cx| MoreHeadphones::new(window, cx)));
        (h, w, more)
    }

    fn shown(h: &mut Harness, cx: &mut TestAppContext, w: AnyWindowHandle, id: String) -> usize {
        h.on(cx, w, move |window, _| window.find_all(SharedString::from(id)).len())
    }

    #[gpui_kit::test]
    fn headphones_are_added_and_removed(cx: &mut TestAppContext) {
        let (mut h, w, _) = open(cx, json!([]));
        h.on(cx, w, |window, cx| window.click(SharedString::from(format!("multi-add-{FIVE}")), cx));
        h.settle(cx);
        assert_eq!(h.calls("outputs.add").last().unwrap()["address"], FIVE);
        h.edit(cx, |s| s["outputs"] = json!([output(FIVE, "playing")]));
        assert_eq!(shown(&mut h, cx, w, format!("multi-add-{FIVE}")), 0);
        h.on(cx, w, |window, cx| window.click(SharedString::from(format!("multi-remove-{FIVE}")), cx));
        h.settle(cx);
        assert_eq!(h.calls("outputs.remove").last().unwrap()["address"], FIVE);
    }

    #[gpui_kit::test]
    fn lists_each_classic_device_once_and_not_the_streams_own(cx: &mut TestAppContext) {
        let (mut h, w, more) = open(cx, json!([]));
        // SIX once, though saved twice; no LE-only device; no Add for the stream's
        assert_eq!(shown(&mut h, cx, w, format!("multi-add-{SIX}")), 1);
        assert_eq!(shown(&mut h, cx, w, format!("multi-add-{FIVE}")), 1);
        assert_eq!(shown(&mut h, cx, w, "multi-add-00:A2:D0:00:00:07".into()), 0);
        assert_eq!(shown(&mut h, cx, w, format!("multi-add-{STREAM}")), 0);
        // The stream's own card comes first, with its codec and reported delay
        let cards = cx.read(|cx| more.read(cx).cards(cx));
        let names: Vec<&str> = cards.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["One", "Five", "Six"]);
        assert!(cards[0].stream);
        assert_eq!(cards[0].rows[0], ("Codec".to_owned(), "SBC 328 kbps 48 kHz".to_owned()));
        assert_eq!(cards[0].rows[1].0, t("quality.sink_delay"));
    }

    #[gpui_kit::test]
    fn each_offset_list_opens_alone_and_sends_its_own_headphones_offset(cx: &mut TestAppContext) {
        let (mut h, w, _) = open(cx, json!([output(FIVE, "playing"), output(SIX, "playing")]));
        h.on(cx, w, |window, cx| window.click(SharedString::from(format!("multi-offset-{SIX}")), cx));
        let labels: Vec<String> = h.on(cx, w, |window, _| {
            window.find_all("choice").into_iter().map(|e| e.label().unwrap_or_default().to_owned()).collect()
        });
        assert_eq!(labels.len(), OFFSETS.len(), "one list open: {labels:?}");
        let at = labels.iter().position(|l| l == "+50 ms").unwrap();
        let center = h.on(cx, w, move |window, _| window.find_all("choice")[at].bounds().center());
        h.on(cx, w, |window, cx| click_at(window, center, cx));
        h.settle(cx);
        let calls = h.calls("outputs.offset");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0]["address"], SIX);
        assert_eq!(calls[0]["ms"], 50);
        // The other one's list opens alone as well
        h.on(cx, w, |window, cx| window.click(SharedString::from(format!("multi-offset-{FIVE}")), cx));
        assert_eq!(h.on(cx, w, |window, _| window.find_all("choice").len()), OFFSETS.len());
    }

    #[gpui_kit::test]
    fn the_codec_list_shows_what_auto_plays_and_sends_the_choice(cx: &mut TestAppContext) {
        let mut five = output(FIVE, "playing");
        five["codec"] = json!("AAC, 48 kHz");
        five["codecs"] = json!(["aptxhd", "aac", "sbc"]);
        let (mut h, w, more) = open(cx, json!([five]));
        // A list for the headphone added only; the stream's codec stays text
        assert_eq!(shown(&mut h, cx, w, format!("multi-codec-{STREAM}")), 0);
        h.on(cx, w, |window, cx| window.click(SharedString::from(format!("multi-codec-{FIVE}")), cx));
        let labels: Vec<String> = h.on(cx, w, |window, _| {
            window.find_all("choice").into_iter().map(|e| e.label().unwrap_or_default().to_owned()).collect()
        });
        assert_eq!(labels, ["Auto (AAC, 48 kHz)", "aptX HD", "AAC", "SBC"]);
        let center = h.on(cx, w, |window, _| window.find_all("choice")[1].bounds().center());
        h.on(cx, w, |window, cx| click_at(window, center, cx));
        h.settle(cx);
        let call = h.calls("outputs.codec").last().unwrap().clone();
        assert_eq!((call["address"].as_str(), call["codec"].as_str()), (Some(FIVE), Some("aptxhd")));
        // Chosen and playing: the one chosen shows what plays, Auto no value
        let cards = cx.read(|cx| more.read(cx).cards(cx));
        let mut chosen = cards.iter().find_map(|c| c.output.clone()).unwrap();
        chosen.codec_choice = Some("aptxhd".into());
        chosen.codec = Some("aptX HD, 48 kHz".into());
        let labels: Vec<String> = MoreHeadphones::codec_choices(&chosen).iter().map(|c| c.label.to_string()).collect();
        assert_eq!(labels[..2], ["Auto", "aptX HD, 48 kHz"]);
    }
}
