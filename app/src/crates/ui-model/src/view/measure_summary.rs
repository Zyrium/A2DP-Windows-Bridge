//! The Measurements tab's summary: what the analyses showed since the
//! settings last changed, averaged. The delay (less the recorder's own,
//! once known), the band the codec carries, the band the recorder heard
//! (where the smoothed output stays within a chosen level of its middle,
//! [`EDGE_DBS`]) with its
//! ripple, the output's level against the input and its balance, and how
//! the output's channels line up (their correlation and lag: a mono signal
//! should be one line).
//!
//! Each change of the settings (the signal, what plays it, the stream's
//! codec, the recorder, the analysis) starts the averages again: a
//! [`Settings`] fingerprint the window compares.

use ipc::{MeasureAnalysis, StreamState, StreamStatus};

/// Where the band may end: this far under the middle of the response (dB),
/// and the one shown first
pub const EDGE_DBS: [u32; 4] = [3, 6, 10, 20];
pub const DEFAULT_EDGE_DB: u32 = 10;
/// The width the response is smoothed over before its edges are looked for
pub const SMOOTH_OCTAVES: f32 = 1.0 / 3.0;
/// Takes a band needs before it counts
const MIN_TAKES: u32 = 3;
/// The middle the response is levelled on (Hz), as the difference chart
const LEVEL_HZ: (f32, f32) = (200.0, 5_000.0);
/// Input bands quieter than this are not compared (dBFS)
const INPUT_FLOOR_DB: f32 = -80.0;

/// Count, sum, sum of squares, least and most
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stat {
    pub n: u32,
    sum: f64,
    sum_sq: f64,
    pub min: f64,
    pub max: f64,
}

impl Stat {
    pub fn add(&mut self, v: f64) {
        if self.n == 0 {
            (self.min, self.max) = (v, v);
        }
        self.n += 1;
        self.sum += v;
        self.sum_sq += v * v;
        self.min = self.min.min(v);
        self.max = self.max.max(v);
    }

    pub fn mean(&self) -> Option<f64> {
        (self.n > 0).then(|| self.sum / f64::from(self.n))
    }

    /// The standard deviation (0 for one value)
    pub fn sd(&self) -> f64 {
        if self.n < 2 {
            return 0.0;
        }
        let n = f64::from(self.n);
        ((self.sum_sq - self.sum * self.sum / n) / (n - 1.0)).max(0.0).sqrt()
    }
}

/// The averages so far
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SummaryAcc {
    /// Analyses taken
    pub takes: u32,
    bands_hz: Vec<f32>,
    /// Output less input per band, both channels
    bands: Vec<Stat>,
    pub delay_ms: Stat,
    last_delay: Option<f32>,
    /// The output's level less the input's (RMS of both channels), its
    /// balance (left less right), its channels' correlation and lag
    pub gain_db: Stat,
    pub balance_db: Stat,
    pub out_correlation: Stat,
    pub out_lag_ms: Stat,
}

impl SummaryAcc {
    pub fn clear(&mut self) {
        *self = SummaryAcc::default();
    }

    /// One analysis. The delay is worked out once a second (the same value
    /// meanwhile): a value counts when it changes.
    pub fn take(&mut self, a: &MeasureAnalysis) {
        self.takes += 1;
        if let Some(d) = a.delay_ms {
            if self.last_delay != Some(d) {
                self.delay_ms.add(f64::from(d));
            }
            self.last_delay = Some(d);
        }
        let Some(o) = &a.output else { return };
        if let Some(c) = o.correlation {
            self.out_correlation.add(f64::from(c));
        }
        if let Some(l) = o.lr_lag_ms {
            self.out_lag_ms.add(f64::from(l));
        }
        if o.rms_left > -100.0 && o.rms_right > -100.0 {
            self.balance_db.add(f64::from(o.rms_left - o.rms_right));
        }
        let Some(i) = &a.input else { return };
        let rms = |s: &ipc::MeasureSpectrum| 10.0 * ((db_power(s.rms_left) + db_power(s.rms_right)) / 2.0).log10();
        if i.rms_left.max(i.rms_right) > INPUT_FLOOR_DB {
            self.gain_db.add(rms(o) - rms(i));
        }
        if i.bands_hz != o.bands_hz {
            return;
        }
        if self.bands_hz != i.bands_hz {
            self.bands_hz = i.bands_hz.clone();
            self.bands = vec![Stat::default(); self.bands_hz.len()];
        }
        let top = i.rate.min(o.rate) as f32 / 2.0;
        for (k, &hz) in i.bands_hz.iter().enumerate() {
            if hz >= top {
                continue;
            }
            for (a, b) in [(i.left[k], o.left[k]), (i.right[k], o.right[k])] {
                if a > INPUT_FLOOR_DB {
                    self.bands[k].add(f64::from(b - a));
                }
            }
        }
    }

    /// The response so far: each band's mean less the middle's (None:
    /// too few takes there)
    pub fn levelled(&self) -> Vec<Option<f32>> {
        let means: Vec<Option<f32>> =
            self.bands.iter().map(|s| (s.n >= MIN_TAKES).then(|| s.mean().unwrap_or(0.0) as f32)).collect();
        let pick = |only_middle: bool| -> Vec<f32> {
            means
                .iter()
                .zip(&self.bands_hz)
                .filter(|(_, hz)| !only_middle || (**hz >= LEVEL_HZ.0 && **hz <= LEVEL_HZ.1))
                .filter_map(|(m, _)| *m)
                .collect()
        };
        let mut middle = pick(true);
        if middle.is_empty() {
            middle = pick(false);
        }
        let Some(reference) = median(&mut middle) else { return vec![None; means.len()] };
        means.into_iter().map(|m| m.map(|m| m - reference)).collect()
    }

    pub fn bands_hz(&self) -> &[f32] {
        &self.bands_hz
    }

    pub fn response(&self, edge_db: u32) -> Option<Response> {
        response(&self.bands_hz, &self.levelled(), edge_db as f32)
    }
}

fn db_power(db: f32) -> f64 {
    10f64.powf(f64::from(db) / 10.0)
}

fn median(v: &mut [f32]) -> Option<f32> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f32::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 })
}

/// Where a side of the band ends
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edge {
    /// Here the response falls past the edge (Hz, between two bands)
    At(f32),
    /// Still within it where the measured bands end (Hz): it goes further
    Beyond(f32),
}

impl Edge {
    pub fn hz(self) -> f32 {
        match self {
            Edge::At(hz) | Edge::Beyond(hz) => hz,
        }
    }
}

/// The band the recorder heard and the ripple within it (dB from the middle)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Response {
    pub low: Edge,
    pub high: Edge,
    pub plus_db: f32,
    pub minus_db: f32,
}

/// The response smoothed over [`SMOOTH_OCTAVES`] (each band the mean of
/// those measured within half of it either side): a narrow dip (a notch
/// of the microphone, a room mode) does not end the band
pub fn smoothed(bands_hz: &[f32], levelled: &[Option<f32>]) -> Vec<Option<f32>> {
    let half = SMOOTH_OCTAVES / 2.0;
    (0..levelled.len())
        .map(|i| {
            levelled[i]?;
            let near: Vec<f32> = (0..levelled.len())
                .filter(|&j| (bands_hz[j] / bands_hz[i]).log2().abs() <= half)
                .filter_map(|j| levelled[j])
                .collect();
            Some(near.iter().sum::<f32>() / near.len() as f32)
        })
        .collect()
}

/// The band the recorder heard: from the lowest to the highest band whose
/// smoothed response is above -`edge_db` (dips between them stay inside,
/// as the ripple), each edge between that band and the next measured one
/// outside it; [`Edge::Beyond`] where no band measured lies outside
pub fn response(bands_hz: &[f32], levelled: &[Option<f32>], edge_db: f32) -> Option<Response> {
    let sm = smoothed(bands_hz, levelled);
    let inside = |i: usize| sm[i].is_some_and(|v| v >= -edge_db);
    let lo = (0..sm.len()).find(|&i| inside(i))?;
    let hi = (0..sm.len()).rev().find(|&i| inside(i))?;
    // Between the last band inside and the first outside, on a log scale
    let cross = |a: usize, b: usize| {
        let (va, vb) = (sm[a].unwrap_or(0.0), sm[b].unwrap_or(0.0));
        let t = ((va + edge_db) / (va - vb)).clamp(0.0, 1.0);
        let (fa, fb) = (bands_hz[a].ln(), bands_hz[b].ln());
        (fa + (fb - fa) * t).exp()
    };
    let low = match (0..lo).rev().find(|&j| sm[j].is_some()) {
        Some(j) => Edge::At(cross(lo, j)),
        None => Edge::Beyond(bands_hz[lo]),
    };
    let high = match (hi + 1..sm.len()).find(|&j| sm[j].is_some()) {
        Some(j) => Edge::At(cross(hi, j)),
        None => Edge::Beyond(bands_hz[hi]),
    };
    let within = sm[lo..=hi].iter().flatten();
    let plus_db = within.clone().copied().fold(f32::MIN, f32::max).max(0.0);
    let minus_db = within.copied().fold(f32::MAX, f32::min).min(0.0);
    Some(Response { low, high, plus_db, minus_db })
}

/// The band the stream's codec carries (nominal), with its name
#[derive(Debug, Clone, PartialEq)]
pub struct CodecBand {
    pub high_hz: f32,
    pub label: String,
}

/// The codec of what streams: the call codec while the headset mode plays
/// (mono call quality), else the stream's. LC3 by its audio bandwidth
/// (4 / 8 / 12 / 16 / 20 kHz); codecs that carry up to half their rate:
/// that, at most 20 kHz but for LDAC and LHDC (hi-res).
pub fn codec_band(st: &StreamStatus) -> Option<CodecBand> {
    if st.state != StreamState::Streaming {
        return None;
    }
    if let Some(v) = st.voice.as_ref().filter(|v| v.link == "hfp") {
        let high = match v.codec.as_str() {
            "cvsd" => 4_000.0,
            "msbc" => 8_000.0,
            "lc3_swb" => 16_000.0,
            _ => v.rate as f32 / 2.0,
        };
        return Some(CodecBand { high_hz: high, label: format!("{} {}", v.codec.to_uppercase(), khz(v.rate)) });
    }
    let info = st.info.as_ref()?;
    let rate = info.sample_rate;
    let codec = info.codec.to_ascii_lowercase();
    let high = match codec.as_str() {
        "lc3" => match rate {
            0..=8_000 => 4_000.0,
            8_001..=16_000 => 8_000.0,
            16_001..=24_000 => 12_000.0,
            24_001..=32_000 => 16_000.0,
            _ => 20_000.0,
        },
        "ldac" | "lhdcv5" | "lhdc" => rate as f32 / 2.0,
        _ => (rate as f32 / 2.0).min(20_000.0),
    };
    Some(CodecBand { high_hz: high, label: format!("{} {}", info.codec.to_uppercase(), khz(rate)) })
}

fn khz(rate: u32) -> String {
    let k = rate as f32 / 1_000.0;
    if k.fract() == 0.0 { format!("{k:.0} kHz") } else { format!("{k:.1} kHz") }
}

/// A frequency as "45 Hz", "1.25 kHz", "15.8 kHz"
pub fn hz_short(hz: f32) -> String {
    if hz < 1_000.0 {
        format!("{hz:.0} Hz")
    } else if hz < 10_000.0 {
        format!("{:.2} kHz", hz / 1_000.0)
    } else {
        format!("{:.1} kHz", hz / 1_000.0)
    }
}

/// An edge as "45 Hz", or "≤ 500 Hz" / "≥ 2.00 kHz" when the response goes
/// past the bands measured
pub fn edge_text(e: Edge, low: bool) -> String {
    match e {
        Edge::At(hz) => hz_short(hz),
        Edge::Beyond(hz) => format!("{} {}", if low { "≤" } else { "≥" }, hz_short(hz)),
    }
}

/// The summary in one line of the measurements' log (English)
pub fn log_line(acc: &SummaryAcc, codec: Option<&CodecBand>, recorder_ms: f64, edge_db: u32) -> String {
    let mut parts = vec![format!("{} analyses", acc.takes)];
    if let Some(m) = acc.delay_ms.mean() {
        parts.push(format!(
            "delay {m:.1} ms sd {:.1} (n {}, {:.1}..{:.1}), less the recorder's {recorder_ms:.1}: {:.1} ms",
            acc.delay_ms.sd(),
            acc.delay_ms.n,
            acc.delay_ms.min,
            acc.delay_ms.max,
            m - recorder_ms
        ));
    }
    if let Some(c) = codec {
        parts.push(format!("codec band 20 Hz-{} ({})", hz_short(c.high_hz), c.label));
    }
    if let Some(r) = acc.response(edge_db) {
        parts.push(format!(
            "response -{edge_db} dB (1/3 octave) {}-{} +{:.1}/{:.1} dB",
            edge_text(r.low, true),
            edge_text(r.high, false),
            r.plus_db,
            r.minus_db
        ));
    }
    if let Some(g) = acc.gain_db.mean() {
        parts.push(format!("output to input {g:+.1} dB"));
    }
    if let Some(b) = acc.balance_db.mean() {
        parts.push(format!("balance L-R {b:+.1} dB"));
    }
    if let Some(c) = acc.out_correlation.mean() {
        parts.push(format!("output L/R correlation {c:+.2}"));
    }
    if let Some(l) = acc.out_lag_ms.mean() {
        parts.push(format!("R after L {l:+.3} ms ({:+.0} deg at 1 kHz)", l * 360.0));
    }
    parts.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spectrum(rate: u32, bands_hz: &[f32], levels: &[f32]) -> ipc::MeasureSpectrum {
        ipc::MeasureSpectrum {
            rate,
            bands_hz: bands_hz.to_vec(),
            left: levels.to_vec(),
            right: levels.to_vec(),
            rms_left: -20.0,
            rms_right: -20.0,
            ..Default::default()
        }
    }

    #[test]
    fn the_band_ends_where_the_smoothed_response_last_stays_above_the_edge() {
        // Bands an octave apart: smoothing over 1/3 octave leaves them alone
        let bands = [50.0, 100.0, 1_000.0, 10_000.0, 20_000.0];
        let r = response(&bands, &[Some(-9.0), Some(-1.0), Some(0.0), Some(2.0), Some(-5.0)], 3.0).unwrap();
        // Between 100 Hz (-1) and 50 Hz (-9): a quarter of the way
        assert!(matches!(r.low, Edge::At(hz) if (hz - 100.0 * 0.5f32.powf(0.25)).abs() < 0.1));
        // Between 10 kHz (+2) and 20 kHz (-5): 5/7 of the way
        assert!(matches!(r.high, Edge::At(hz) if (hz - 10_000.0 * 2f32.powf(5.0 / 7.0)).abs() < 1.0));
        assert_eq!((r.plus_db, r.minus_db), (2.0, -1.0));
        // A dip inside (1 kHz at -12) does not end it: it is the ripple
        let r = response(&bands, &[Some(-1.0), Some(0.0), Some(-12.0), Some(0.0), Some(-30.0)], 10.0).unwrap();
        assert_eq!(r.low, Edge::Beyond(50.0));
        assert!(matches!(r.high, Edge::At(hz) if hz > 10_000.0 && hz < 20_000.0));
        assert_eq!(r.minus_db, -12.0);
        // Close bands are smoothed: one band's notch fills in
        let close: Vec<f32> = (0..7).map(|i| 1_000.0 * 2f32.powf(i as f32 / 8.0)).collect();
        let sm = smoothed(&close, &[Some(0.0), Some(0.0), Some(0.0), Some(-9.0), Some(0.0), Some(0.0), Some(0.0)]);
        assert_eq!(sm[3], Some(-3.0));
        // Beeps of 500 Hz to 2 kHz: the bands measured end inside the band
        let r = response(&bands, &[None, None, Some(0.0), None, None], 3.0).unwrap();
        assert_eq!((r.low, r.high), (Edge::Beyond(1_000.0), Edge::Beyond(1_000.0)));
        assert_eq!(edge_text(r.low, true), "≤ 1.00 kHz");
        assert_eq!(response(&bands, &[None; 5], 3.0), None);
    }

    #[test]
    fn the_averages_take_the_analyses_and_start_again() {
        let bands = [100.0, 1_000.0, 10_000.0, 30_000.0];
        let input = spectrum(96_000, &bands, &[-20.0, -20.0, -20.0, -20.0]);
        let mut acc = SummaryAcc::default();
        for (i, delay) in [100.0, 100.0, 110.0, 120.0].into_iter().enumerate() {
            let out = spectrum(48_000, &bands, &[-30.0, -30.0 + i as f32, -40.0, -120.0]);
            let a = MeasureAnalysis {
                input: Some(input.clone()),
                output: Some(ipc::MeasureSpectrum { correlation: Some(0.9), lr_lag_ms: Some(0.1), ..out }),
                delay_ms: Some(delay),
                ..Default::default()
            };
            acc.take(&a);
        }
        // The same delay twice: once (the core's value of the second)
        assert_eq!(acc.delay_ms.n, 3);
        assert!((acc.delay_ms.mean().unwrap() - 110.0).abs() < 1e-9);
        assert_eq!(acc.takes, 4);
        // Levelled on the middle (1 kHz: -8.5 mean): 100 Hz -1.5, 10 kHz
        // -11.5, above 24 kHz none
        let l = acc.levelled();
        assert_eq!(l, [Some(-1.5), Some(0.0), Some(-11.5), None]);
        assert!(log_line(&acc, None, 10.0, 10).contains("less the recorder's 10.0: 100.0 ms"));
        acc.clear();
        assert_eq!(acc, SummaryAcc::default());
    }

    #[test]
    fn the_codec_band_follows_lc3s_rate_and_the_call_codec() {
        let mut st = StreamStatus { state: StreamState::Streaming, ..Default::default() };
        st.info = Some(ipc::StreamInfo {
            codec: "lc3".into(),
            bitrate_kbps: 64,
            sample_rate: 32_000,
            channels: 2,
            bits: 0,
            source_sample_rate: 48_000,
            source_channels: 2,
            source_bits: 32,
            requested_codec: None,
            requested_in_use: false,
            abr: false,
            bitrate_capped: false,
            hi_res_set: false,
            low_latency: false,
            source: None,
            le: None,
            details: None,
        });
        assert_eq!(codec_band(&st).unwrap().high_hz, 16_000.0);
        st.info.as_mut().unwrap().codec = "sbc".into();
        st.info.as_mut().unwrap().sample_rate = 48_000;
        assert_eq!(codec_band(&st).unwrap(), CodecBand { high_hz: 20_000.0, label: "SBC 48 kHz".into() });
        st.voice =
            Some(ipc::VoiceStatus { codec: "msbc".into(), link: "hfp".into(), rate: 16_000, ..Default::default() });
        assert_eq!(codec_band(&st).unwrap().high_hz, 8_000.0);
        st.state = StreamState::Idle;
        assert_eq!(codec_band(&st), None);
    }
}
