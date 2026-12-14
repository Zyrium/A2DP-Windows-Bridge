//! Receiving tab (developer mode, while the A2DP sink tool is on): what the
//! tool receives over time, to watch crackle and drift for minutes. Bit
//! rate, buffer, clock correction, packets lost, underruns and decoder
//! errors per sample, and the source's link: RSSI, channel hopping and the
//! share of the radio's time the received stream takes. The Radio tab shows
//! the source's link beside the headphones' ([`receiving_radio_card`]).

use gpui_kit::{App, Context, Div, Entity, IntoElement, ParentElement as _, Render, Styled as _, Window};
use ipc::SinkSample;
use ui_model::format::kbps;
use ui_model::i18n::t;
use ui_model::linkstats::gauge_value;
use ui_model::view::charts::Status;
use ui_model::view::diagnostics::{BR_CHANNELS, count_text, fixed, ms_text, round, rssi_db, rssi_value};
use ui_model::view::receiving::{
    afh_text, air_text, ms_value, per_sample, ppm_value, receiving_shown, rssi_text, total_airtime,
};
use ui_model::view::stream::QUALITY_AIRTIME_MAX;

use super::shared::{DASH, Link, group, groups, heading, link_charts, row, rows, want_link};
use crate::app;
use crate::theme;
use crate::ui::charts::{ChartGroup, ChartHover, ChartRef, ChartSeries, RefKind, TimeChart, gauge};

fn problem_status(v: f64) -> Status {
    if v == 0.0 { Status::Good } else { Status::Bad }
}

/// The source's link: RSSI, channel hopping, the received stream's share of
/// the radio's time and, on the headphones' adapter, the adapter's total
fn radio_rows(link: &Link, last: Option<&SinkSample>, cx: &App) -> Vec<Div> {
    let mut list = vec![
        row(t("ui.diag.rssi"), rssi_text(last), None, None, cx),
        row(t("ui.diag.afh"), afh_text(last), None, None, cx),
        row(t("quality.airtime"), air_text(last), None, None, cx),
    ];
    if let Some(total) = link.last().and_then(total_airtime).map(|v| v * 100.0) {
        let status = (total >= QUALITY_AIRTIME_MAX * 100.0).then_some(Status::Bad);
        list.push(row(
            t("ui.diag.airtime_total"),
            format!("{} %", fixed(total, 1)),
            status,
            Some(gauge(Some(gauge_value(Some(total))), status, cx).into_any_element()),
            cx,
        ));
    }
    list
}

/// The Radio tab's card of the source's link, while the tool is on
pub fn receiving_radio_card(link: &Link, cx: &App) -> Option<Div> {
    let shown = app::core(cx).read(cx).snap().is_some_and(receiving_shown);
    let last = link.last().and_then(|s| s.sink.as_deref()).filter(|_| shown)?;
    Some(group(cx).child(heading(t("ui.diag.tab_receiving"))).child(rows(radio_rows(link, Some(last), cx))))
}

pub struct ReceivingPanel {
    hover: Entity<ChartHover>,
}

impl ReceivingPanel {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> ReceivingPanel {
        want_link(cx);
        ReceivingPanel { hover: ChartGroup::hover_for(cx) }
    }
}

impl Render for ReceivingPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let link = Link::read(cx);
        let state = app::core(cx).read(cx).snap().and_then(|s| s.sink.clone()).unwrap_or_default();
        let last = link.last().and_then(|s| s.sink.as_deref()).cloned();
        let times = link.times.clone();
        let sink = |pick: fn(&SinkSample) -> Option<f64>| link.series(|s| s.sink.as_deref().and_then(pick));
        let counter = |key: &str, id: &'static str, pick: fn(&SinkSample) -> u64| {
            TimeChart::new(
                id,
                t(key),
                times.clone(),
                vec![ChartSeries::new(per_sample(&link.samples, pick))],
                count_text,
            )
            .min(0.0)
            .status(problem_status)
        };
        let charts = vec![
            TimeChart::new(
                "rx-bitrate",
                t("ui.dev.sink_bitrate"),
                times.clone(),
                vec![ChartSeries::new(sink(|k| Some(kbps(k.bytes_per_second))))],
                |v| format!("{} kbps", round(v)),
            )
            .min(0.0),
            TimeChart::new(
                "rx-buffer",
                t("receiver.row_buffer"),
                times.clone(),
                vec![ChartSeries::new(sink(|k| k.buffer_ms.map(f64::from)))],
                ms_text,
            )
            .min(0.0),
            TimeChart::new(
                "rx-drift",
                t("ui.dev.sink_drift"),
                times.clone(),
                vec![ChartSeries::new(sink(|k| k.drift_ppm.map(f64::from)))],
                |v| format!("{} ppm", round(v)),
            )
            .refs(vec![ChartRef { value: 0.0, kind: RefKind::Target }]),
            counter("receiver.row_loss", "rx-lost", |k| k.lost),
            counter("ui.dev.sink_late", "rx-late", |k| k.late),
            counter("ui.dev.sink_errors", "rx-errors", |k| k.errors),
            TimeChart::new(
                "rx-rssi",
                t("ui.diag.rssi"),
                times.clone(),
                vec![ChartSeries::new(sink(|k| k.rssi.map(f64::from)))],
                rssi_db,
            )
            .min(-40.0)
            .max(Some(10.0))
            .refs(vec![ChartRef { value: 0.0, kind: RefKind::Target }])
            .format_value(|v, _| rssi_value(v)),
            TimeChart::new(
                "rx-afh",
                t("ui.diag.afh"),
                times.clone(),
                vec![ChartSeries::new(sink(|k| k.afh_in_use.map(f64::from)))],
                |v| format!("{}", round(v)),
            )
            .min(0.0)
            .max(Some(BR_CHANNELS)),
            TimeChart::new(
                "rx-airtime",
                t("quality.airtime"),
                times,
                vec![ChartSeries::new(sink(|k| k.airtime.map(|a| a * 100.0)))],
                |v| format!("{} %", round(v)),
            )
            .min(0.0)
            .max(Some(100.0))
            .refs(vec![ChartRef { value: QUALITY_AIRTIME_MAX * 100.0, kind: RefKind::Limit }])
            .format_value(|v, _| format!("{} %", fixed(v, 1))),
        ];

        let k = last.as_ref();
        let count = |pick: fn(&SinkSample) -> u64| k.map_or_else(|| DASH.to_owned(), |k| pick(k).to_string());
        let problem = |pick: fn(&SinkSample) -> u64| k.map(pick).filter(|&n| n > 0).map(|_| Status::Bad);
        let stream = group(cx).child(heading(t("ui.dev.sink"))).child(rows([
            row(t("quality.codec"), state.codec.clone().unwrap_or_else(|| DASH.into()), None, None, cx),
            row(
                t("ui.dev.sink_bitrate"),
                k.filter(|k| k.packets_per_second > 0.0)
                    .map_or_else(|| DASH.into(), |k| format!("{} kbps", round(kbps(k.bytes_per_second)))),
                None,
                None,
                cx,
            ),
            row(t("receiver.row_buffer"), ms_value(k.and_then(|k| k.buffer_ms)), None, None, cx),
            row(t("ui.dev.sink_drift"), ppm_value(k.and_then(|k| k.drift_ppm)), None, None, cx),
            row(t("quality.packets"), count(|k| k.packets), None, None, cx),
            row(t("receiver.row_loss"), count(|k| k.lost), problem(|k| k.lost), None, cx),
            row(t("ui.dev.sink_late"), count(|k| k.late), problem(|k| k.late), None, cx),
            row(t("ui.dev.sink_errors"), count(|k| k.errors), problem(|k| k.errors), None, cx),
        ]));
        let radio = group(cx).child(heading(t("ui.diag.tab_radio"))).child(rows(radio_rows(&link, k, cx)));

        gpui_kit::div()
            .flex()
            .flex_col()
            .gap(theme::S4)
            .child(link_charts(&link, &self.hover, charts))
            .child(groups([stream, radio]))
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AppContext as _, TestAppContext};
    use serde_json::json;

    use super::super::{Diagnostics, Tab};
    use super::*;
    use crate::testing::{Harness, snapshot};

    fn link_sample(time_ms: u64, lost: u64, same_adapter: bool) -> serde_json::Value {
        json!({"kind": "link", "value": {
            "time_ms": time_ms, "rssi": -2, "afh_in_use": 79, "afh_usable": null, "afh_avoided": "",
            "bytes_per_second": 40000.0, "packets_per_second": 120.0, "queue_depth": 0, "dropped": 0,
            "capture_dropped": 0, "airtime": 0.45,
            "sink": {"bytes_per_second": 32000.0, "packets_per_second": 90.0, "packets": 900, "lost": lost,
                "late": 0, "errors": 0, "buffer_ms": 150, "drift_ppm": -40, "rssi": -6, "afh_in_use": 40,
                "airtime": 0.225, "acl_packet": {"name": "3-DH3", "slots": 4}, "same_adapter": same_adapter}
        }})
    }

    fn receiving_card(cx: &TestAppContext) -> Option<bool> {
        cx.read(|cx| receiving_radio_card(&Link::read(cx), cx).map(|_| true))
    }

    /// The tab and the Radio tab's card are there while the tool is on in
    /// developer mode: the received samples are charted, and the tab goes
    /// back to the stream when the tool turns off
    #[gpui_kit::test]
    fn the_receiving_tab_goes_with_the_sink_tool(cx: &mut TestAppContext) {
        let mut snap = snapshot();
        snap["settings"]["developer_mode"] = json!(true);
        snap["sink"] = json!({"visible": true, "connected": true, "codec": "AAC, 44.1 kHz, stereo", "streaming": true,
            "packets": 900, "lost": 0, "errors": 0, "late": 0, "output": ""});
        let mut h = Harness::start(cx, snap);
        let (w, d) = h.open_sized(cx, (1000., 1400.), |window, cx| cx.new(|cx| Diagnostics::new(window, cx)));
        h.on(cx, w, |window, cx| d.update(cx, |d, cx| d.select(Tab::Receiving, window, cx)));
        assert_eq!(cx.read(|cx| d.read(cx).tab), Tab::Receiving);
        for (i, lost) in [0, 0, 3].into_iter().enumerate() {
            h.event(cx, link_sample(1000 + 250 * i as u64, lost, true));
        }
        h.on(cx, w, |_, cx| {
            let link = Link::read(cx);
            assert_eq!(per_sample(&link.samples, |k| k.lost), [None, Some(0.0), Some(3.0)]);
            // Sending 45 % and receiving 22.5 % on one adapter
            assert!((link.last().and_then(total_airtime).unwrap() - 0.675).abs() < 1e-9);
        });
        assert_eq!(receiving_card(cx), Some(true));
        // The Radio tab draws with the receiving link's card
        h.on(cx, w, |window, cx| d.update(cx, |d, cx| d.select(Tab::Radio, window, cx)));
        // On an adapter of its own: no total for the headphones' adapter
        h.event(cx, link_sample(2000, 3, false));
        h.on(cx, w, |_, cx| assert_eq!(Link::read(cx).last().and_then(total_airtime), None));
        h.on(cx, w, |window, cx| d.update(cx, |d, cx| d.select(Tab::Receiving, window, cx)));
        // Off: back to the stream, and no card
        h.edit(cx, |s| s["sink"] = json!(null));
        assert_eq!(cx.read(|cx| d.read(cx).tab), Tab::Stream);
        assert_eq!(receiving_card(cx), None);
        h.on(cx, w, |_, _| ());
    }

    /// Outside developer mode nothing of it shows, even with samples
    #[gpui_kit::test]
    fn nothing_without_developer_mode(cx: &mut TestAppContext) {
        let mut snap = snapshot();
        snap["sink"] = json!({"visible": true, "connected": false, "streaming": false, "packets": 0, "lost": 0,
            "errors": 0, "late": 0, "output": ""});
        let mut h = Harness::start(cx, snap);
        let (w, _d) = h.open_sized(cx, (1000., 1200.), |window, cx| cx.new(|cx| Diagnostics::new(window, cx)));
        h.event(cx, link_sample(1000, 0, true));
        assert_eq!(receiving_card(cx), None);
        h.on(cx, w, |_, _| ());
    }
}
