//! Developer > Measurements: the test signal form (test_signal's text form
//! built from the fields, and the fields from a signal) and the WAV files
//! saved from it.

use test_signal::{Channels, Kind, Signal};

/// Peak levels offered (dBFS); None: the kind's default
pub const LEVELS: [Option<i32>; 9] =
    [None, Some(0), Some(-3), Some(-6), Some(-12), Some(-18), Some(-24), Some(-30), Some(-40)];
/// WAV files: sample rates and lengths offered
pub const WAV_RATES: [u32; 6] = [16_000, 24_000, 32_000, 44_100, 48_000, 96_000];
pub const WAV_SECONDS: [u32; 5] = [5, 10, 30, 60, 120];
pub const WAV_DEFAULT_RATE: u32 = 48_000;
pub const WAV_DEFAULT_SECONDS: u32 = 30;
/// The folder for WAV files in the user's BlueCaster folder
pub const WAV_FOLDER: &str = "measurements";

/// The kinds, by name, in the order the picker shows
pub fn kinds() -> Vec<&'static str> {
    Kind::ALL.iter().map(|k| k.name()).collect()
}

/// The parameter fields of a kind: (translation key suffix, default)
pub fn fields(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind {
        "sine" => &[("hz", "1000")],
        "sweep" => &[("from", "20"), ("to", "20000"), ("seconds", "10")],
        "clicks" => &[("ms", "500")],
        "beeps" => &[("beep_ms", "100"), ("ms", "300")],
        _ => &[],
    }
}

/// The signal of the form: `kind`, its `params` (as [`fields`] lists
/// them), the level and the channels; the parser's error when a field is
/// wrong
pub fn build(kind: &str, params: &[String], level: Option<i32>, channels: Channels) -> Result<Signal, String> {
    let p = |i: usize| params.get(i).map(|s| s.trim()).unwrap_or_default();
    let mut text = match kind {
        "sine" => format!("sine:{}", p(0)),
        "sweep" => format!("sweep:{}-{}:{}", p(0), p(1), p(2)),
        "clicks" => format!("clicks:{}", p(0)),
        "beeps" => format!("beeps:{}:{}", p(0), p(1)),
        k => k.to_string(),
    };
    // The stream's own source keeps its level and channels: only swap,
    // invert and mono apply to it
    if takes_level(kind) {
        if let Some(db) = level {
            text.push_str(&format!(",level={db}"));
        }
        if channels != Channels::Both {
            text.push_str(&format!(",ch={}", channels.name()));
        }
    }
    Signal::parse(&text)
}

/// Whether the kind takes a level and a channel choice (the stream's own
/// source does not: nothing is generated)
pub fn takes_level(kind: &str) -> bool {
    kind != "source"
}

/// The fields of a signal: its kind's name and parameters
pub fn params_of(s: &Signal) -> (&'static str, Vec<String>) {
    let params = match s.kind {
        Kind::Sine { hz } => vec![hz.to_string()],
        Kind::Sweep { from_hz, to_hz, seconds } => vec![from_hz.to_string(), to_hz.to_string(), seconds.to_string()],
        Kind::Clicks { every_ms } => vec![every_ms.to_string()],
        Kind::Beeps { beep_ms, every_ms } => vec![beep_ms.to_string(), every_ms.to_string()],
        _ => Vec::new(),
    };
    (s.kind.name(), params)
}

/// The defaults of a kind's fields
pub fn default_params(kind: &str) -> Vec<String> {
    fields(kind).iter().map(|(_, d)| d.to_string()).collect()
}

/// The level offered nearest to a signal's (None stays the default)
pub fn level_of(s: &Signal) -> Option<i32> {
    let db = s.level_db?;
    LEVELS.iter().flatten().copied().min_by(|a, b| (f64::from(*a) - db).abs().total_cmp(&(f64::from(*b) - db).abs()))
}

/// The file name of a WAV of `s`: its text with what a file name cannot
/// hold replaced, the rate and the length
pub fn wav_name(s: &Signal, rate: u32, seconds: u32) -> String {
    let text: String = s
        .to_string()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    format!("{text}_{rate}Hz_{seconds}s.wav")
}

/// Whether the kind can be saved as a WAV file (the stream's own source
/// cannot: nothing is generated)
pub fn saves_wav(kind: &str) -> bool {
    kind != "source"
}

// ---- The spectrum (measure.spectrum) -------------------------------------

/// The spectrum's level range (dBFS), top to bottom
pub const SPECTRUM_TOP_DB: f32 = 0.0;
pub const SPECTRUM_BOTTOM_DB: f32 = -100.0;
/// Rows of the sonogram (one per answer, 10 a second: 6 s)
pub const SONOGRAM_ROWS: usize = 60;
/// The spectrum's bands and FFT lengths to choose from, and the first ones
pub const SPECTRUM_BANDS: [u32; 5] = [64, 96, 192, 256, 384];
pub const SPECTRUM_FFT_LENS: [u32; 3] = [4_096, 8_192, 16_384];
pub const SPECTRUM_DEFAULT_BANDS: u32 = 192;
pub const SPECTRUM_DEFAULT_FFT_LEN: u32 = 8_192;
/// Steps of a sonogram cell's strength: neighbours on the same step are
/// drawn as one cell
pub const SONOGRAM_STEPS: f32 = 24.0;

/// What one FFT shows at this rate: the width of a bin (Hz) and the time
/// it takes in (ms)
pub fn fft_resolution(rate: u32, fft_len: u32) -> (f32, f32) {
    let rate = rate.max(1) as f32;
    (rate / fft_len.max(1) as f32, fft_len as f32 * 1_000.0 / rate)
}
/// Frequencies marked on the spectrum (those under half the rate)
pub const SPECTRUM_MARKS_HZ: [f32; 7] = [50.0, 100.0, 500.0, 1_000.0, 5_000.0, 10_000.0, 32_000.0];
/// Codec limits marked apart (their own colour and labels): where codecs'
/// low-pass filters often cut (SBC / AAC ~12-16 kHz, LC3 16 kHz at 32 kHz,
/// 22 kHz at 44.1 / 48 kHz)
pub const SPECTRUM_KEY_MARKS_HZ: [f32; 3] = [12_000.0, 16_000.0, 22_000.0];

/// A level's place from the top, 0..1
pub fn level_y(db: f32) -> f64 {
    f64::from(((SPECTRUM_TOP_DB - db) / (SPECTRUM_TOP_DB - SPECTRUM_BOTTOM_DB)).clamp(0.0, 1.0))
}

/// A level's strength for the sonogram, 0 (the bottom) to 1 (0 dBFS)
pub fn level_strength(db: f32) -> f32 {
    1.0 - level_y(db) as f32
}

/// A frequency's place from the left (0..1) on bands of these centres
/// (log spaced), None outside them
pub fn freq_x(bands_hz: &[f32], hz: f32) -> Option<f64> {
    let (first, last) = (*bands_hz.first()?, *bands_hz.last()?);
    if bands_hz.len() < 2 || hz < first || hz > last {
        return None;
    }
    let n = bands_hz.len() as f64;
    // Centres at (i + 0.5) / n
    let i = f64::from((hz / first).ln() / (last / first).ln()) * (n - 1.0);
    Some((i + 0.5) / n)
}

/// A frequency as the marks and the peak show it: 950 Hz, 1.2 kHz, 12 kHz
pub fn hz_text(hz: f32) -> String {
    if hz < 1_000.0 {
        format!("{} Hz", hz.round())
    } else if hz < 10_000.0 {
        format!("{:.2} kHz", hz / 1_000.0)
    } else {
        format!("{:.1} kHz", hz / 1_000.0)
    }
}

/// A level in dBFS with one decimal (the floor as "-inf")
pub fn db_text(db: f32) -> String {
    if db <= -119.5 { "-inf".into() } else { format!("{db:.1}") }
}

/// A frequency mark's label under a chart, short so neighbours fit: 50,
/// 500, 1k, 12k, 22.05k
pub fn axis_hz(hz: f32) -> String {
    if hz < 1_000.0 {
        return format!("{hz:.0}");
    }
    let k = format!("{:.2}", hz / 1_000.0);
    let k = k.trim_end_matches('0');
    format!("{}k", k.strip_suffix('.').unwrap_or(k))
}

/// A figure space: as wide as a digit in the UI font, so a number padded
/// with it keeps its width without a monospace font
pub const FIGURE_SPACE: char = '\u{2007}';

/// `text` padded in front to `width` characters with figure spaces
fn pad_figures(text: String, width: usize) -> String {
    let n = width.saturating_sub(text.chars().count());
    std::iter::repeat_n(FIGURE_SPACE, n).chain(text.chars()).collect()
}

/// [`hz_text`] and [`db_text`] at a fixed width (figure spaces in front), so
/// the readout keeps its place as the numbers change
pub fn hz_field(hz: f32) -> String {
    pad_figures(hz_text(hz), 8)
}

pub fn db_field(db: f32) -> String {
    pad_figures(db_text(db), 6)
}

/// The difference chart's range: +-this (dB)
pub const DIFF_RANGE_DB: f32 = 30.0;
/// Bands quieter than this in the input (dBFS) are not compared: the
/// output there is the room and the microphone's noise
pub const DIFF_INPUT_FLOOR_DB: f32 = -80.0;
/// The bands the level is matched on (Hz): where a microphone and a
/// headphone are flattest
const DIFF_LEVEL_HZ: (f32, f32) = (200.0, 5_000.0);

/// Output less input per band, both channels (None: not compared there),
/// less `offset_db`: the steady difference (the microphone's gain and the
/// volume), the median over 200 Hz - 5 kHz
#[derive(Debug, Clone, PartialEq)]
pub struct Difference {
    pub left: Vec<Option<f32>>,
    pub right: Vec<Option<f32>>,
    pub offset_db: f32,
}

/// The output against the input, on their one grid of bands; None when the
/// grids differ or no band compares
pub fn difference(input: &ipc::MeasureSpectrum, output: &ipc::MeasureSpectrum) -> Option<Difference> {
    let mut hold = DifferenceHold::default();
    hold.take(input, output);
    hold.levelled()
}

/// The differences seen so far, band by band: a band keeps its last one
/// (new ones blended in) while the sound leaves it, so a sound that moves
/// (beeps of random pitch, a sweep) draws the whole response over time.
/// Cleared by hand or when the grid of bands changes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DifferenceHold {
    bands_hz: Vec<f32>,
    /// Output less input, not levelled
    left: Vec<Option<f32>>,
    right: Vec<Option<f32>>,
}

/// How much of a band's new difference goes in (the rest: what it held)
const DIFF_BLEND: f32 = 0.5;

impl DifferenceHold {
    /// The bands compared in this analysis
    pub fn take(&mut self, input: &ipc::MeasureSpectrum, output: &ipc::MeasureSpectrum) {
        if input.bands_hz != output.bands_hz {
            return;
        }
        if self.bands_hz != input.bands_hz {
            let n = input.bands_hz.len();
            *self = DifferenceHold { bands_hz: input.bands_hz.clone(), left: vec![None; n], right: vec![None; n] };
        }
        let top = input.rate.min(output.rate) as f32 / 2.0;
        let bands = &input.bands_hz;
        let merge = |held: &mut [Option<f32>], i: &[f32], o: &[f32]| {
            for (((h, &a), &b), &hz) in held.iter_mut().zip(i).zip(o).zip(bands) {
                if a > DIFF_INPUT_FLOOR_DB && hz < top {
                    let d = b - a;
                    *h = Some(h.map_or(d, |old| old + (d - old) * DIFF_BLEND));
                }
            }
        };
        merge(&mut self.left, &input.left, &output.left);
        merge(&mut self.right, &input.right, &output.right);
    }

    pub fn clear(&mut self) {
        *self = DifferenceHold::default();
    }

    /// The grid of bands held (empty: nothing yet)
    pub fn bands_hz(&self) -> &[f32] {
        &self.bands_hz
    }

    /// What is held, less the steady difference: the median over 200 Hz -
    /// 5 kHz (all bands held when none there); None while nothing is held
    pub fn levelled(&self) -> Option<Difference> {
        let in_level = |i: usize| {
            let hz = self.bands_hz[i];
            hz >= DIFF_LEVEL_HZ.0 && hz <= DIFF_LEVEL_HZ.1
        };
        let pick = |only_level: bool| -> Vec<f32> {
            self.left
                .iter()
                .enumerate()
                .chain(self.right.iter().enumerate())
                .filter(|(i, _)| !only_level || in_level(*i))
                .filter_map(|(_, d)| *d)
                .collect()
        };
        let mut ds = pick(true);
        if ds.is_empty() {
            ds = pick(false);
        }
        if ds.is_empty() {
            return None;
        }
        ds.sort_by(f32::total_cmp);
        let offset_db = ds[ds.len() / 2];
        let less = |v: &[Option<f32>]| v.iter().map(|d| d.map(|d| d - offset_db)).collect();
        Some(Difference { left: less(&self.left), right: less(&self.right), offset_db })
    }
}

/// A difference's place from the top, 0..1
pub fn diff_y(db: f32) -> f64 {
    f64::from(((DIFF_RANGE_DB - db) / (2.0 * DIFF_RANGE_DB)).clamp(0.0, 1.0))
}

/// A sonogram row: each band's louder channel
pub fn sonogram_row(s: &ipc::MeasureSpectrum) -> Vec<f32> {
    s.left.iter().zip(&s.right).map(|(l, r)| l.max(*r)).collect()
}

/// A sonogram row's cells to draw: (first band, bands, strength 0..1),
/// next bands on the same step of strength as one, the faintest left out
pub fn sonogram_runs(row: &[f32]) -> Vec<(usize, usize, f32)> {
    let step = |db: f32| (level_strength(db) * SONOGRAM_STEPS).round();
    let mut runs: Vec<(usize, usize, f32)> = Vec::new();
    for (i, &db) in row.iter().enumerate() {
        let v = step(db);
        match runs.last_mut() {
            Some((at, n, last)) if *at + *n == i && *last == v => *n += 1,
            _ => runs.push((i, 1, v)),
        }
    }
    runs.into_iter().filter(|r| r.2 >= 2.0).map(|(at, n, v)| (at, n, v / SONOGRAM_STEPS)).collect()
}

/// The XY scope's points in a 0..1 box: left across (to the right +),
/// right up, zoomed so the loudest point reaches [`SCOPE_FILL`] of the
/// way out; and that zoom (dB, 0 for full scale). One sound in both
/// channels is a line up to the right, in antiphase down to the right.
pub fn scope_xy(points: &[[f32; 2]]) -> (Vec<(f64, f64)>, f32) {
    let peak = points.iter().fold(SCOPE_QUIET, |m, p| m.max(p[0].abs()).max(p[1].abs()));
    let zoom = SCOPE_FILL / peak;
    let xy = points.iter().map(|p| (0.5 + 0.5 * f64::from(p[0] * zoom), 0.5 - 0.5 * f64::from(p[1] * zoom))).collect();
    (xy, 20.0 * zoom.max(1.0).log10())
}

/// How far out the scope's loudest point goes, and the quietest peak it
/// zooms on (-80 dBFS)
pub const SCOPE_FILL: f32 = 0.9;
const SCOPE_QUIET: f32 = 1e-4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scope_zooms_on_its_loudest_point() {
        let (xy, zoom) = scope_xy(&[[0.1, 0.1], [-0.1, 0.05]]);
        assert_eq!(xy.len(), 2);
        assert!((xy[0].0 - 0.95).abs() < 1e-6 && (xy[0].1 - 0.05).abs() < 1e-6);
        assert!((xy[1].0 - 0.05).abs() < 1e-6 && (xy[1].1 - 0.275).abs() < 1e-6);
        assert!((zoom - 19.08).abs() < 0.01);
        // Full scale: no zoom; silence stays in the middle
        assert_eq!(scope_xy(&[[1.0, -1.0]]).1, 0.0);
        assert_eq!(scope_xy(&[[0.0, 0.0]]).0, [(0.5, 0.5)]);
    }

    #[test]
    fn a_sonogram_row_draws_its_neighbours_on_one_step_as_one_cell() {
        // -100 dBFS and below: left out; 0 dBFS: full
        let runs = sonogram_runs(&[-120.0, -100.0, 0.0, 0.0, -0.5, -50.0, -50.0, -10.0]);
        assert_eq!(runs, [(2, 3, 1.0), (5, 2, 0.5), (7, 1, 22.0 / 24.0)]);
        assert!(sonogram_runs(&[]).is_empty());
    }

    #[test]
    fn the_difference_is_levelled_on_the_middle_and_leaves_out_quiet_and_missing_bands() {
        let spectrum = |rate: u32, left: Vec<f32>| ipc::MeasureSpectrum {
            rate,
            bands_hz: vec![100.0, 1_000.0, 3_000.0, 10_000.0, 30_000.0],
            right: left.clone(),
            left,
            ..Default::default()
        };
        let input = spectrum(96_000, vec![-20.0, -20.0, -20.0, -90.0, -20.0]);
        // 12 dB quieter, the bass 6 dB less; above 24 kHz the recorder has nothing
        let output = spectrum(48_000, vec![-38.0, -32.0, -32.0, -70.0, -120.0]);
        let d = difference(&input, &output).unwrap();
        assert_eq!(d.offset_db, -12.0);
        assert_eq!(d.left, [Some(-6.0), Some(0.0), Some(0.0), None, None]);
        assert_eq!(d.right, d.left);
        // Other grids: not compared
        let mut other = output.clone();
        other.bands_hz[0] = 90.0;
        assert_eq!(difference(&input, &other), None);
        assert_eq!((diff_y(30.0), diff_y(0.0), diff_y(-40.0)), (0.0, 0.5, 1.0));
    }

    #[test]
    fn a_held_difference_keeps_the_bands_the_sound_left_and_blends_new_ones() {
        let spectrum = |left: Vec<f32>| ipc::MeasureSpectrum {
            rate: 48_000,
            bands_hz: vec![500.0, 1_000.0, 2_000.0],
            right: left.clone(),
            left,
            ..Default::default()
        };
        let mut hold = DifferenceHold::default();
        // A beep at 500 Hz, then one at 2 kHz: both stay
        hold.take(&spectrum(vec![-10.0, -100.0, -100.0]), &spectrum(vec![-30.0, -110.0, -110.0]));
        hold.take(&spectrum(vec![-100.0, -100.0, -10.0]), &spectrum(vec![-100.0, -100.0, -26.0]));
        let d = hold.levelled().unwrap();
        assert_eq!(d.offset_db, -16.0);
        assert_eq!(d.left, [Some(-4.0), None, Some(0.0)]);
        // 500 Hz again, 4 dB louder: half of it goes in
        hold.take(&spectrum(vec![-10.0, -100.0, -100.0]), &spectrum(vec![-26.0, -110.0, -110.0]));
        assert_eq!(hold.levelled().unwrap().left[0], Some(-18.0 - -16.0));
        hold.clear();
        assert_eq!(hold.levelled(), None);
        assert!(hold.bands_hz().is_empty());
    }

    #[test]
    fn an_fft_s_resolution() {
        assert_eq!(fft_resolution(48_000, 8_192), (48_000.0 / 8_192.0, 8_192_000.0 / 48_000.0));
        assert_eq!(fft_resolution(96_000, 4_096).0, 23.4375);
    }

    #[test]
    fn the_spectrum_s_places_and_texts() {
        assert_eq!(level_y(0.0), 0.0);
        assert_eq!(level_y(-100.0), 1.0);
        assert_eq!(level_y(-150.0), 1.0);
        assert!((level_strength(-50.0) - 0.5).abs() < 1e-6);
        let bands: Vec<f32> = (0..64).map(|i| 20.0 * 1000f32.powf((i as f32 + 0.5) / 64.0)).collect();
        assert_eq!(freq_x(&bands, 10.0), None);
        let x = freq_x(&bands, bands[0]).unwrap();
        assert!((x - 0.5 / 64.0).abs() < 1e-6);
        let x = freq_x(&bands, bands[63]).unwrap();
        assert!((x - 63.5 / 64.0).abs() < 1e-6);
        assert_eq!(hz_text(950.4), "950 Hz");
        assert_eq!(hz_text(1234.0), "1.23 kHz");
        assert_eq!(hz_text(12_345.0), "12.3 kHz");
        assert_eq!(db_text(-6.02), "-6.0");
        assert_eq!(db_text(-120.0), "-inf");
        // Every width the same
        for hz in [20.0, 950.4, 1234.0, 12_345.0, 47_999.0] {
            assert_eq!(hz_field(hz).chars().count(), 8, "{hz}");
        }
        for db in [0.0, -6.02, -60.0, -119.0, -120.0] {
            assert_eq!(db_field(db).chars().count(), 6, "{db}");
        }
        assert_eq!(db_field(-6.02), "\u{2007}\u{2007}-6.0");
        assert_eq!(axis_hz(50.0), "50");
        assert_eq!(axis_hz(500.0), "500");
        assert_eq!(axis_hz(1_000.0), "1k");
        assert_eq!(axis_hz(12_000.0), "12k");
        assert_eq!(axis_hz(22_050.0), "22.05k");
        assert_eq!(axis_hz(32_000.0), "32k");
        assert!(saves_wav("pink_stereo") && !saves_wav("source"));
    }

    #[test]
    fn the_form_builds_the_signal_and_back() {
        let s = build("sweep", &default_params("sweep"), Some(-18), Channels::Left).unwrap();
        assert_eq!(s.to_string(), "sweep:20-20000:10,level=-18,ch=left");
        let (kind, params) = params_of(&s);
        assert_eq!(build(kind, &params, level_of(&s), s.channels).unwrap(), s);
        for kind in kinds() {
            let s = build(kind, &default_params(kind), None, Channels::Both).unwrap();
            assert_eq!(s.kind.name(), kind);
            let (k, p) = params_of(&s);
            assert_eq!((k, p.len()), (kind, fields(kind).len()));
        }
        assert_eq!(build("tone", &[], None, Channels::Both).unwrap(), Signal::default());
        // The stream's own source: no level, no channel choice
        assert_eq!(build("source", &[], Some(-18), Channels::Left).unwrap().to_string(), "source");
        assert!(takes_level("pink") && !takes_level("source"));
    }

    #[test]
    fn a_wrong_field_tells_why() {
        let e = build("sine", &["5".into()], None, Channels::Both).unwrap_err();
        assert!(e.contains("sine"), "{e}");
        assert!(build("sweep", &["2000".into(), "100".into(), "10".into()], None, Channels::Both).is_err());
        assert!(build("clicks", &["".into()], None, Channels::Both).is_err());
    }

    #[test]
    fn levels_and_file_names() {
        let s = Signal::parse("pink,level=-17").unwrap();
        assert_eq!(level_of(&s), Some(-18));
        assert_eq!(level_of(&Signal::parse("pink").unwrap()), None);
        assert_eq!(
            wav_name(&Signal::parse("sweep:20-20000:10,ch=right").unwrap(), 48_000, 30),
            "sweep_20-20000_10_ch_right_48000Hz_30s.wav"
        );
    }
}
