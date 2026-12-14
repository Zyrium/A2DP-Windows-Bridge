//! Diagnostics > Receiving (developer mode): the A2DP sink tool's reception
//! over time (LinkSample.sink): the received stream's bit rate, buffer,
//! clock correction and problems, and the radio readings of the source's
//! link. The Radio tab shows that link's readings beside the headphones'.

use ipc::{LinkSample, SinkSample, Snapshot};

use super::diagnostics::{DASH, fixed, rssi_value};
use crate::t;

/// The Receiving tab and the receiving link's card are shown: the sink tool
/// is on (it exists in developer mode only)
pub fn receiving_shown(snap: &Snapshot) -> bool {
    snap.settings.developer_mode && snap.sink.is_some()
}

/// A counter's rise from one sample to the next (None where a sample has no
/// reception); a lower value is a new configuration's count from 0
pub fn per_sample(samples: &[LinkSample], pick: impl Fn(&SinkSample) -> u64) -> Vec<Option<f64>> {
    let mut prev: Option<u64> = None;
    samples
        .iter()
        .map(|s| {
            let now = s.sink.as_deref().map(&pick);
            let rise = match (prev, now) {
                (Some(p), Some(n)) => Some(if n >= p { n - p } else { n } as f64),
                _ => None,
            };
            prev = now;
            rise
        })
        .collect()
}

/// The adapter's air time with the reception added (0..1): only while the
/// tool receives on the headphones' adapter and both links carry packets
pub fn total_airtime(s: &LinkSample) -> Option<f64> {
    let sink = s.sink.as_deref().filter(|k| k.same_adapter)?;
    let receiving = sink.airtime?;
    (s.packets_per_second > 0.0).then_some(s.airtime + receiving)
}

pub fn rssi_text(s: Option<&SinkSample>) -> String {
    s.and_then(|s| s.rssi).map_or_else(|| DASH.into(), |r| rssi_value(f64::from(r)))
}

pub fn afh_text(s: Option<&SinkSample>) -> String {
    s.and_then(|s| s.afh_in_use).map_or_else(|| DASH.into(), |n| t!("radio.afh", n))
}

/// The received stream's share of the air time, with its packet type
pub fn air_text(s: Option<&SinkSample>) -> String {
    let Some(s) = s else { return DASH.into() };
    let Some(air) = s.airtime else { return DASH.into() };
    match &s.acl_packet {
        Some(a) => t!("quality.airtime_value", air * 100.0, &a.name, a.slots),
        None => format!("{} %", fixed(air * 100.0, 1)),
    }
}

pub fn ms_value(v: Option<u32>) -> String {
    v.map_or_else(|| DASH.into(), |v| format!("{v} ms"))
}

pub fn ppm_value(v: Option<i32>) -> String {
    v.map_or_else(|| DASH.into(), |v| format!("{v:+} ppm"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(sink: Option<SinkSample>) -> LinkSample {
        LinkSample { sink: sink.map(Box::new), ..Default::default() }
    }

    #[test]
    fn counters_rise_per_sample_and_start_over_with_a_new_configuration() {
        let s = |lost| Some(SinkSample { lost, ..Default::default() });
        let samples = [with(s(1)), with(s(1)), with(s(4)), with(None), with(s(5)), with(s(2))];
        assert_eq!(per_sample(&samples, |k| k.lost), [None, Some(0.0), Some(3.0), None, None, Some(2.0)]);
    }

    #[test]
    fn the_total_air_time_counts_the_reception_on_the_same_adapter_only() {
        let sink = |same_adapter| SinkSample { airtime: Some(0.2), same_adapter, ..Default::default() };
        let sending = |sink| LinkSample { packets_per_second: 120.0, airtime: 0.45, ..with(Some(sink)) };
        assert!((total_airtime(&sending(sink(true))).unwrap() - 0.65).abs() < 1e-9);
        // On an adapter of its own: the headphones' adapter carries none of it
        assert_eq!(total_airtime(&sending(sink(false))), None);
        // Nothing sent to headphones: no total
        assert_eq!(total_airtime(&LinkSample { packets_per_second: 0.0, ..sending(sink(true)) }), None);
        assert_eq!(total_airtime(&with(None)), None);
    }

    #[test]
    fn texts() {
        let s = SinkSample {
            rssi: Some(-6),
            afh_in_use: Some(40),
            airtime: Some(0.225),
            acl_packet: Some(ipc::AclPacket { name: "3-DH5".into(), slots: 6, from_features: Some(true) }),
            ..Default::default()
        };
        assert_eq!(afh_text(Some(&s)), "AFH 40/79 ch");
        assert_eq!(air_text(Some(&s)), "22.5% (3-DH5, 6 slots per packet incl. reply)");
        assert!(rssi_text(Some(&s)).starts_with("-6 dB"));
        assert_eq!(air_text(None), DASH);
        assert_eq!(ppm_value(Some(-35)), "-35 ppm");
        assert_eq!(ms_value(None), DASH);
    }
}
