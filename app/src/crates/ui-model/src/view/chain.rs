//! Developer > TWS: the signal chain of a stream to a device (LE Audio or
//! Classic), block by block (matrix, crossfeed, playback EQ, stereo width, delay and
//! polarity), with what each of them does as the settings in force make it.
//! The crossfeed and the width both act on the difference between the
//! sides only (S of M/S), so both are drawn as the gain of S over frequency.

use ipc::Crossfeed;

pub use crate::eq::{FREQ_MAX, FREQ_MIN};

/// `n + 1` frequencies from [`FREQ_MIN`] to [`FREQ_MAX`], evenly on a log
/// scale
pub fn freqs(n: usize) -> Vec<f64> {
    (0..=n).map(|i| FREQ_MIN * (FREQ_MAX / FREQ_MIN).powf(i as f64 / n.max(1) as f64)).collect()
}

/// Where `f` lies between [`FREQ_MIN`] (0) and [`FREQ_MAX`] (1) on a log
/// scale
pub fn freq_pos(f: f64) -> f64 {
    ((f.max(FREQ_MIN) / FREQ_MIN).ln() / (FREQ_MAX / FREQ_MIN).ln()).clamp(0.0, 1.0)
}

/// The gain of S at `f` of a width `low` below `split` Hz and `high` above
/// it, the split a first-order low pass as the mixer has it: with
/// `x = f / split`, `|low * LP + high * (1 - LP)|`
pub fn side_gain(low: f64, high: f64, split: f64, f: f64) -> f64 {
    let x = f / split.max(1.0);
    let x2 = x * x;
    ((low + high * x2).powi(2) + x2 * (high - low).powi(2)).sqrt() / (1.0 + x2)
}

/// A crossfeed preset: its cut frequency (Hz) and how far under the
/// channel's own the opposite one comes in (dB); None when off
pub fn crossfeed_params(c: Crossfeed) -> Option<(f64, f64)> {
    match c {
        Crossfeed::Off => None,
        Crossfeed::VeryStrong => Some((1000.0, 2.0)),
        Crossfeed::Strong => Some((700.0, 3.0)),
        Crossfeed::Default => Some((700.0, 4.5)),
        Crossfeed::ChuMoy => Some((700.0, 6.0)),
        Crossfeed::JanMeier => Some((650.0, 9.5)),
    }
}

/// The crossfeed as a stereo width: below its cut S is kept at `1 - 2k`
/// (k the opposite channel's share), above it S is as it was. Returns
/// (low width, cut).
pub fn crossfeed_as_width(c: Crossfeed) -> Option<(f64, f64)> {
    crossfeed_params(c).map(|(cut, db)| {
        let r = 10f64.powf(-db / 20.0);
        let k = r / (1.0 + r);
        (1.0 - 2.0 * k, cut)
    })
}

/// The language key of a crossfeed preset's name
pub fn crossfeed_key(c: Crossfeed) -> &'static str {
    match c {
        Crossfeed::Off => "ui.dev.crossfeed_off",
        Crossfeed::VeryStrong => "ui.dev.crossfeed_very_strong",
        Crossfeed::Strong => "ui.dev.crossfeed_strong",
        Crossfeed::Default => "ui.dev.crossfeed_default",
        Crossfeed::ChuMoy => "ui.dev.crossfeed_chu_moy",
        Crossfeed::JanMeier => "ui.dev.crossfeed_jan_meier",
    }
}

/// A Linkwitz-Riley crossover section (24 dB per octave, two Butterworth
/// sections as the mixer has it) at `cut` Hz: its complex response at `f`,
/// the low pass or the high pass
pub fn lr4(cut: f64, f: f64, high: bool) -> (f64, f64) {
    let x = f / cut.max(1.0);
    // Butterworth: 1 / (1 - x² + j√2 x), the high pass times -x²
    let (dr, di) = (1.0 - x * x, std::f64::consts::SQRT_2 * x);
    let d2 = dr * dr + di * di;
    let (mut re, mut im) = (dr / d2, -di / d2);
    if high {
        re *= -x * x;
        im *= -x * x;
    }
    // Two sections in a row
    (re * re - im * im, 2.0 * re * im)
}

/// A complex gain in dB (-120 dB at the least)
pub fn db_of((re, im): (f64, f64)) -> f64 {
    20.0 * (re * re + im * im).sqrt().max(1e-6).log10()
}

/// A gain in percent as the width selects show it
pub fn percent(w: f64) -> String {
    format!("{:.0} %", w * 100.0)
}

/// A delay in ms, short
pub fn ms(d: f64) -> String {
    let s = format!("{d:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    format!("{s} ms")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_side_gain_goes_from_the_low_width_to_the_high_one() {
        assert!((side_gain(0.5, 1.5, 300.0, 1.0) - 0.5).abs() < 1e-3);
        assert!((side_gain(0.5, 1.5, 300.0, 1e6) - 1.5).abs() < 1e-3);
        // As it is: 1 everywhere
        assert!(freqs(50).iter().all(|&f| (side_gain(1.0, 1.0, 300.0, f) - 1.0).abs() < 1e-9));
        assert_eq!(freqs(10).len(), 11);
        assert!((freq_pos(FREQ_MIN)).abs() < 1e-9 && (freq_pos(FREQ_MAX) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn the_crossover_sums_flat_and_cuts_at_6_db() {
        for f in [20.0, 50.0, 80.0, 120.0, 500.0, 5000.0] {
            let (l, h) = (lr4(80.0, f, false), lr4(80.0, f, true));
            assert!((db_of((l.0 + h.0, l.1 + h.1))).abs() < 1e-6, "{f}");
        }
        assert!((db_of(lr4(80.0, 80.0, false)) + 6.02).abs() < 0.05);
        assert!(db_of(lr4(80.0, 640.0, false)) < -70.0);
        assert!(db_of(lr4(80.0, 10.0, true)) < -70.0);
    }

    #[test]
    fn the_crossfeed_presets_as_widths() {
        let (w, cut) = crossfeed_as_width(Crossfeed::Default).unwrap();
        assert!((w - 0.253).abs() < 0.01 && cut == 700.0, "{w}");
        let (w, _) = crossfeed_as_width(Crossfeed::JanMeier).unwrap();
        assert!((w - 0.498).abs() < 0.01, "{w}");
        assert!(crossfeed_as_width(Crossfeed::Off).is_none());
        assert_eq!(ms(1.25), "1.25 ms");
        assert_eq!(ms(0.0), "0 ms");
        assert_eq!(percent(1.2), "120 %");
    }
}
