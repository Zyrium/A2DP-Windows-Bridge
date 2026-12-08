//! Sharing tab (developer mode, while sharing is on): where the shared radio
//! is, each listed peripheral's link to Windows (RSSI, connection
//! parameters, traffic) and how long packets take from their sender to the
//! adapter, classic audio's and Windows', with a chart of the last two
//! minutes. The history is window-wide (DiagShared::sharing): the
//! Diagnostics screen records each report of the core, so it is still there
//! when the tab is chosen again.

use std::rc::Rc;

use gpui_kit::{
    App, Context, Div, Entity, IntoElement, ParentElement as _, Render, Stateful, Styled as _, Window, div,
};
use ipc::{Settings, SharedRadioStatus};
use ui_model::i18n::t;
use ui_model::view::charts::Status;
use ui_model::view::shared_radio::{
    BannerTone, HISTORY_MS, SHARING_GAP_MS, SharedRadioBanner, interval_text, latency_text, link_for, link_state_text,
    peer_label, rssi_text, seen_text, shared_radio_banner, timeout_text, traffic_text, transit_axis,
    transit_chart_shown, transit_text,
};

use super::shared::{DiagShared, group, groups, heading, row, rows, shared};
use crate::app;
use crate::theme;
use crate::ui::charts::{ChartGroup, ChartHover, ChartSeries, TimeChart, chart_grid};
use crate::ui::{self, BannerKind};

/// The shared radio's banner (Adapter > Share with Windows too)
pub fn sharing_banner(b: SharedRadioBanner, cx: &App) -> Stateful<Div> {
    let kind = match b.tone {
        BannerTone::Info => BannerKind::Info,
        BannerTone::Warn => BannerKind::Warn,
        BannerTone::Error => BannerKind::Error,
        BannerTone::Good => BannerKind::Good,
    };
    let body = b.text.map(|text| div().child(ui::text(text)).into_any_element());
    ui::banner(kind, Some(b.title.into()), body, None, None, cx)
}

pub struct SharingPanel {
    hover: Entity<ChartHover>,
}

impl SharingPanel {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> SharingPanel {
        let core = app::core(cx);
        cx.observe(&core, |_, _, cx| cx.notify()).detach();
        cx.observe_global::<DiagShared>(|_, cx| cx.notify()).detach();
        SharingPanel { hover: ChartGroup::hover_for(cx) }
    }
}

/// A listed peripheral's card: its state, and its link's figures while
/// connected (else when it advertised last)
fn peer_card(settings: &Settings, status: Option<&SharedRadioStatus>, address: &str, cx: &App) -> Div {
    let link = link_for(status, address);
    let connected = link.is_some_and(|l| l.connected);
    let mut list = vec![
        row(t("ui.diag.sh_state"), link_state_text(link), connected.then_some(Status::Good), None, cx),
        row(t("ui.diag.sh_address"), address.to_owned(), None, None, cx),
        row(t("ui.radio.signal"), rssi_text(link.and_then(|l| l.rssi)), None, None, cx),
    ];
    match link.filter(|l| l.connected) {
        Some(l) => {
            let rate = shared(cx).sharing.rate(address);
            list.extend([
                row(t("ui.diag.sh_interval"), interval_text(l.interval), None, None, cx),
                row(t("ui.diag.sh_latency"), latency_text(l.latency), None, None, cx),
                row(t("ui.diag.supervision_timeout"), timeout_text(l.timeout), None, None, cx),
                row(
                    t("ui.diag.sh_from_peer"),
                    traffic_text(l.rx_packets, l.rx_bytes, rate.map_or(0.0, |r| r.rx)),
                    None,
                    None,
                    cx,
                ),
                row(
                    t("ui.diag.sh_to_peer"),
                    traffic_text(l.tx_packets, l.tx_bytes, rate.map_or(0.0, |r| r.tx)),
                    None,
                    None,
                    cx,
                ),
            ]);
        }
        None => list.push(row(t("ui.diag.sh_seen"), seen_text(link), None, None, cx)),
    }
    group(cx).child(heading(peer_label(&settings.shared_radio_peers, address))).child(rows(list))
}

impl Render for SharingPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(snap) = app::core(cx).read(cx).snap().cloned() else { return div() };
        let settings = &snap.settings;
        let status = snap.adapter.shared_radio.as_ref();
        let banner = shared_radio_banner(settings, status).map(|b| sharing_banner(b, cx));

        let mut cards: Vec<Div> =
            settings.shared_radio_peers.iter().map(|p| peer_card(settings, status, &p.address, cx)).collect();
        cards.push(
            group(cx)
                .child(heading(t("ui.diag.sh_transit")))
                .child(rows([
                    row(
                        t("ui.diag.sh_transit_audio"),
                        transit_text(status.and_then(|r| r.audio_transit.as_ref())),
                        None,
                        None,
                        cx,
                    ),
                    row(
                        t("ui.diag.sh_transit_windows"),
                        transit_text(status.and_then(|r| r.guest_transit.as_ref())),
                        None,
                        None,
                        cx,
                    ),
                ]))
                .child(ui::hint(t("ui.diag.sh_transit_hint"), cx)),
        );

        let history = &shared(cx).sharing;
        let chart = transit_chart_shown(status, history).then(|| {
            let samples = history.samples();
            let times: Rc<[f64]> = samples.iter().map(|s| s.time).collect();
            let group = ChartGroup::new(samples.last().map(|s| s.time), HISTORY_MS, self.hover.clone());
            chart_grid(vec![
                TimeChart::new(
                    "sharing-transit",
                    t("ui.diag.sh_transit_p99"),
                    times,
                    vec![
                        ChartSeries::labelled(t("ui.diag.sh_transit_audio"), samples.iter().map(|s| s.audio).collect()),
                        ChartSeries::labelled(
                            t("ui.diag.sh_transit_windows"),
                            samples.iter().map(|s| s.guest).collect(),
                        ),
                    ],
                    transit_axis,
                )
                .min(0.0)
                .gap(SHARING_GAP_MS)
                .group(&group),
            ])
        });

        div().flex().flex_col().gap(theme::S4).children(banner).child(groups(cards)).children(chart)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AppContext as _, TestAppContext};
    use serde_json::json;

    use super::super::{Diagnostics, Tab};
    use super::*;
    use crate::testing::{Harness, snapshot};

    fn sharing_snapshot() -> serde_json::Value {
        let mut snap = snapshot();
        snap["settings"]["developer_mode"] = json!(true);
        snap["settings"]["shared_radio_enabled"] = json!(true);
        snap["settings"]["shared_radio_adapter"] = json!("0BDA:A729");
        snap["settings"]["shared_radio_peers"] =
            json!([{ "address": "AC:8E:BD:28:83:A3", "name": "Xbox" }, { "address": "F3:11:22:33:44:55" }]);
        snap["adapter"]["shared_radio"] = json!({
            "state": "connected",
            "peers": [{
                "address": "AC:8E:BD:28:83:A3", "connected": true, "rssi": -52, "interval": 6, "latency": 0,
                "timeout": 300, "tx_packets": 10, "rx_packets": 30, "tx_bytes": 200, "rx_bytes": 600, "seconds": 65
            }, {
                "address": "F3:11:22:33:44:55", "connected": false, "tx_packets": 0, "rx_packets": 0,
                "tx_bytes": 0, "rx_bytes": 0, "seconds": 0, "seen": 4
            }],
            "audio_transit": { "median_us": 120, "p99_us": 480, "packets": 50 }
        });
        snap
    }

    /// The tab is there while sharing is on: it records each new report,
    /// draws its cards and chart, and goes back to the stream when sharing
    /// turns off
    #[gpui_kit::test]
    fn the_sharing_tab_goes_with_sharing(cx: &mut TestAppContext) {
        let mut h = Harness::start(cx, sharing_snapshot());
        let (w, d) = h.open_sized(cx, (1000., 1200.), |window, cx| cx.new(|cx| Diagnostics::new(window, cx)));
        let samples = |cx: &TestAppContext| cx.read(|cx| shared(cx).sharing.samples().len());
        // The report there when the screen opened (the same one again within
        // a second is no new one: ui_model's tests)
        let first = samples(cx);
        assert!(first >= 1);
        h.on(cx, w, |window, cx| d.update(cx, |d, cx| d.select(Tab::Sharing, window, cx)));
        assert_eq!(cx.read(|cx| d.read(cx).tab), Tab::Sharing);
        // The next report: one more sample, and the chart is drawn with it
        h.edit(cx, |s| s["adapter"]["shared_radio"]["peers"][0]["rx_packets"] = json!(42));
        assert!(samples(cx) > first);
        h.on(cx, w, |_, cx| {
            assert!(transit_chart_shown(
                app::core(cx).read(cx).snap().and_then(|s| s.adapter.shared_radio.as_ref()),
                &shared(cx).sharing
            ))
        });
        // Switch off while still connected: the tab stays until sharing stops
        h.edit(cx, |s| s["settings"]["shared_radio_enabled"] = json!(false));
        assert_eq!(cx.read(|cx| d.read(cx).tab), Tab::Sharing);
        // Sharing stopped: back to the stream
        h.edit(cx, |s| s["adapter"]["shared_radio"]["state"] = json!("stopped"));
        assert_eq!(cx.read(|cx| d.read(cx).tab), Tab::Stream);
        h.on(cx, w, |_, _| ());
    }

    #[gpui_kit::test]
    fn the_panel_draws_without_a_report(cx: &mut TestAppContext) {
        let mut snap = sharing_snapshot();
        snap["adapter"]["shared_radio"] = json!(null);
        let mut h = Harness::start(cx, snap);
        let (w, _) = h.open(cx, |window, cx| cx.new(|cx| SharingPanel::new(window, cx)));
        let shown = h.on(cx, w, |_, cx| {
            let snap = app::core(cx).read(cx).snap().cloned().expect("a snapshot");
            shared_radio_banner(&snap.settings, snap.adapter.shared_radio.as_ref()).map(|b| b.title)
        });
        assert_eq!(shown.as_deref(), Some("Not running"));
    }
}
