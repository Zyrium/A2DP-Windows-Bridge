//! Developer A/B switches of the encoders, process-wide and read on every
//! block, so a running stream changes at once: the earlier floor quantiser
//! (half a step low on average on real headphones) and the earlier fitted
//! joint-stereo filters. Both off by default.

use std::sync::atomic::{AtomicBool, Ordering};

static FLOOR_QUANTISER: AtomicBool = AtomicBool::new(false);
static FITTED_FILTERS: AtomicBool = AtomicBool::new(false);

/// Sets the switches: `floor_quantiser` for both forms, `fitted_filters` for
/// the joint-stereo form
pub fn set(floor_quantiser: bool, fitted_filters: bool) {
    FLOOR_QUANTISER.store(floor_quantiser, Ordering::Relaxed);
    FITTED_FILTERS.store(fitted_filters, Ordering::Relaxed);
}

/// The earlier floor quantiser is on
pub fn floor_quantiser() -> bool {
    FLOOR_QUANTISER.load(Ordering::Relaxed)
}

/// The earlier fitted joint-stereo filters are on
pub fn fitted_filters() -> bool {
    FITTED_FILTERS.load(Ordering::Relaxed)
}
