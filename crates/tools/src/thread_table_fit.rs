//! Issue #6374 S1: the match of a measured thread to the standard tables - exactly one row gives a name, two rows give none (ambiguous), no row gives "no standard".
//!
//! Provenance: our own reading of ISO 965-1 (the 6H minor band; an
//! internal thread has no upper limit on the major diameter, and models
//! often add a clearance) and ASME B1.1 (the 2B minor limits). The
//! windows are named constants, tuned by the fixtures of the detector.
//! The unit of the file and the display units of the app play no part:
//! every value is in millimetres.

use crate::thread_hand::ThreadHand;
use crate::thread_table::{StdName, ThreadSpec, STD_METRIC, STD_UN};

/// Pitch window, mm, for a fit of [`LONG_FIT_TURNS`] full turns or more.
pub const PITCH_WINDOW_LONG: f64 = 0.004;
/// Pitch window, mm, for a shorter fit.
pub const PITCH_WINDOW_SHORT: f64 = 0.01;
/// Full turns from which the narrow pitch window holds.
pub const LONG_FIT_TURNS: f64 = 4.0;
/// How far under the nominal major a measured major may stand, mm.
pub const MAJOR_UNDER: f64 = 0.02;
/// The major's upper window is nominal + this x pitch + [`MAJOR_OVER_BASE`], mm.
pub const MAJOR_OVER_PER_PITCH: f64 = 0.2;
/// See [`MAJOR_OVER_PER_PITCH`], mm.
pub const MAJOR_OVER_BASE: f64 = 0.05;
/// How far outside the minor band a measured minor may stand, mm.
pub const MINOR_SLACK: f64 = 0.02;

/// What the detector measured on a thread, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    /// The lead of one start, mm.
    pub pitch_mm: f64,
    /// The major diameter, mm.
    pub major_mm: f64,
    /// The minor diameter, mm.
    pub minor_mm: f64,
    /// Full turns the fit covers.
    pub turns: f64,
    /// The hand.
    pub hand: ThreadHand,
}

/// The result of the match.
#[derive(Clone, Debug, PartialEq)]
pub enum Fit {
    /// Exactly one row fits, right-hand.
    Recognized(ThreadSpec),
    /// Exactly one row fits and the thread is left-hand: named, never replaced without a choice.
    LeftHand(ThreadSpec),
    /// Two or more rows fit: no name, no tie-break.
    Ambiguous(Vec<StdName>),
    /// No row fits, or the measurement is not a size.
    NoStandard,
}

fn holds(m: &Measured, n: StdName) -> bool {
    let pitch_window = if m.turns >= LONG_FIT_TURNS { PITCH_WINDOW_LONG } else { PITCH_WINDOW_SHORT };
    let (d, p) = (n.major_mm(), n.pitch_mm());
    let Ok((lo, hi)) = n.band() else { return false };
    (m.pitch_mm - p).abs() <= pitch_window
        && m.major_mm >= d - MAJOR_UNDER
        && m.major_mm <= d + MAJOR_OVER_PER_PITCH * p + MAJOR_OVER_BASE
        && m.minor_mm >= lo - MINOR_SLACK
        && m.minor_mm <= hi + MINOR_SLACK
}

/// Matches `m` to the metric and inch tables as one candidate list.
#[must_use]
pub fn fit(m: &Measured) -> Fit {
    if ![m.pitch_mm, m.major_mm, m.minor_mm, m.turns].iter().all(|v| v.is_finite()) || m.pitch_mm <= 0.0 {
        return Fit::NoStandard;
    }
    let found: Vec<StdName> = STD_METRIC.iter().map(StdName::Metric).chain(STD_UN.iter().map(StdName::Un)).filter(|n| holds(m, *n)).collect();
    match found.as_slice() {
        [] => Fit::NoStandard,
        [one] if m.hand.is_right() => Fit::Recognized(ThreadSpec::standard(*one, m.hand)),
        [one] => Fit::LeftHand(ThreadSpec::standard(*one, m.hand)),
        _ => Fit::Ambiguous(found),
    }
}
