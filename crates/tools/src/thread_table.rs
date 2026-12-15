//! Issue #6374 S1: the thread tables and the one tap-drill rule - the ISO metric sizes and the unified inch sizes with their minor-diameter bands, the callout label, and the standard-name match in [`crate::thread_table_fit`].
//!
//! Provenance: ISO 68-1 (basic profile), ISO 261 (general-purpose metric
//! sizes, coarse and fine pitches), ISO 724 (basic dimensions, D1 = D -
//! 1.0825 P), ISO 965-1 (tolerance TD1 of the 6H internal minor diameter),
//! ISO 2306 (tap drill sizes) and ASME B1.1 (unified inch threads, class
//! 2B, in [`crate::thread_table_un`]), read from public handbooks and
//! standards. No vendor table is copied. Pure module: no flecs, no I/O.
//!
//! Every value is in millimetres, and a thread knows nothing of the
//! display units of the app: an inch thread keeps its inch table values
//! converted once (x 25.4).

pub use crate::thread_hand::ThreadHand;
pub use crate::thread_table_fit::{fit, Fit, Measured};
pub use crate::thread_table_un::{Drill, UnRow, UnSeries, MM_PER_INCH, STD_UN};

/// ISO 724: basic minor diameter D1 = D - `BASIC_MINOR_PER_PITCH` x P.
pub const BASIC_MINOR_PER_PITCH: f64 = 1.0825;
/// The finest pitch `tap_drill` sizes a bore for, mm (the first row of TD1).
pub const MIN_TAP_PITCH: f64 = 0.2;
/// The coarsest pitch `tap_drill` sizes a bore for, mm (the last row of TD1).
pub const MAX_TAP_PITCH: f64 = 6.0;
/// The step the tap-drill rule rounds to, mm.
pub const TAP_STEP: f64 = 0.05;
/// Agreement slack for a stated value against a table value, mm.
const SAME: f64 = 1e-6;
/// Float slack of a band check, mm.
const EDGE: f64 = 1e-9;

/// ISO 965-1 TD1, the internal minor-diameter tolerance of grade 6, mm,
/// by pitch (grade 4 at 0.2 and grade 5 at 0.25, the finest the table
/// gives there).
const TD1_GRADE6: [(f64, f64); 24] = [
    (0.2, 0.038),
    (0.25, 0.056),
    (0.3, 0.085),
    (0.35, 0.100),
    (0.4, 0.112),
    (0.45, 0.125),
    (0.5, 0.140),
    (0.6, 0.160),
    (0.7, 0.180),
    (0.75, 0.190),
    (0.8, 0.200),
    (1.0, 0.236),
    (1.25, 0.265),
    (1.5, 0.300),
    (1.75, 0.335),
    (2.0, 0.375),
    (2.5, 0.450),
    (3.0, 0.500),
    (3.5, 0.560),
    (4.0, 0.600),
    (4.5, 0.670),
    (5.0, 0.710),
    (5.5, 0.750),
    (6.0, 0.800),
];

/// The 6H band's width TD1 for `pitch`, mm: the row of the largest table
/// pitch not above it (the narrower band between rows), or `None` under
/// the table's finest pitch.
#[must_use]
pub fn td1_6h(pitch: f64) -> Option<f64> {
    TD1_GRADE6.iter().rev().find(|(p, _)| *p <= pitch + 1e-9).map(|(_, t)| *t)
}

/// One row of the metric table (ISO 261 size, ISO 2306 tap drill).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetricRow {
    /// The callout, "M8x1.25".
    pub name: &'static str,
    /// Nominal (major) diameter, mm.
    pub major: f64,
    /// Pitch, mm.
    pub pitch: f64,
    /// The tap drill, mm.
    pub drill: f64,
}

const fn m(name: &'static str, major: f64, pitch: f64, drill: f64) -> MetricRow {
    MetricRow { name, major, pitch, drill }
}

/// The ISO 261 metric sizes: the coarse series first, then the fine pitches.
pub static STD_METRIC: &[MetricRow] = &[
    m("M1x0.25", 1.0, 0.25, 0.75),
    m("M1.2x0.25", 1.2, 0.25, 0.95),
    m("M1.4x0.3", 1.4, 0.3, 1.1),
    m("M1.6x0.35", 1.6, 0.35, 1.25),
    m("M2x0.4", 2.0, 0.4, 1.6),
    m("M2.5x0.45", 2.5, 0.45, 2.05),
    m("M3x0.5", 3.0, 0.5, 2.5),
    m("M4x0.7", 4.0, 0.7, 3.3),
    m("M5x0.8", 5.0, 0.8, 4.2),
    m("M6x1", 6.0, 1.0, 5.0),
    m("M8x1.25", 8.0, 1.25, 6.8),
    m("M10x1.5", 10.0, 1.5, 8.5),
    m("M12x1.75", 12.0, 1.75, 10.2),
    m("M14x2", 14.0, 2.0, 12.0),
    m("M16x2", 16.0, 2.0, 14.0),
    m("M18x2.5", 18.0, 2.5, 15.5),
    m("M20x2.5", 20.0, 2.5, 17.5),
    m("M22x2.5", 22.0, 2.5, 19.5),
    m("M24x3", 24.0, 3.0, 21.0),
    m("M27x3", 27.0, 3.0, 24.0),
    m("M30x3.5", 30.0, 3.5, 26.5),
    m("M33x3.5", 33.0, 3.5, 29.5),
    m("M36x4", 36.0, 4.0, 32.0),
    m("M42x4.5", 42.0, 4.5, 37.5),
    m("M48x5", 48.0, 5.0, 43.0),
    m("M2x0.25", 2.0, 0.25, 1.75),
    m("M2.5x0.35", 2.5, 0.35, 2.15),
    m("M3x0.35", 3.0, 0.35, 2.65),
    m("M4x0.5", 4.0, 0.5, 3.5),
    m("M5x0.5", 5.0, 0.5, 4.5),
    m("M6x0.75", 6.0, 0.75, 5.25),
    m("M8x1", 8.0, 1.0, 7.0),
    m("M10x1.25", 10.0, 1.25, 8.8),
    m("M10x1", 10.0, 1.0, 9.0),
    m("M12x1.5", 12.0, 1.5, 10.5),
    m("M12x1.25", 12.0, 1.25, 10.8),
    m("M14x1.5", 14.0, 1.5, 12.5),
    m("M16x1.5", 16.0, 1.5, 14.5),
    m("M18x1.5", 18.0, 1.5, 16.5),
    m("M20x1.5", 20.0, 1.5, 18.5),
    m("M20x1", 20.0, 1.0, 19.0),
    m("M22x1.5", 22.0, 1.5, 20.5),
    m("M24x2", 24.0, 2.0, 22.0),
    m("M24x1.5", 24.0, 1.5, 22.5),
    m("M27x2", 27.0, 2.0, 25.0),
    m("M30x2", 30.0, 2.0, 28.0),
    m("M30x1.5", 30.0, 1.5, 28.5),
    m("M33x2", 33.0, 2.0, 31.0),
    m("M36x3", 36.0, 3.0, 33.0),
    m("M36x2", 36.0, 2.0, 34.0),
    m("M42x3", 42.0, 3.0, 39.0),
    m("M48x3", 48.0, 3.0, 45.0),
    m("M16x1", 16.0, 1.0, 15.0),
    m("M20x2", 20.0, 2.0, 18.0),
    m("M42x2", 42.0, 2.0, 40.0),
    m("M48x2", 48.0, 2.0, 46.0),
];

/// The series row a thread is named after: a metric or an inch row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StdName {
    /// An ISO 261 metric size.
    Metric(&'static MetricRow),
    /// A unified inch size (UNC or UNF).
    Un(&'static UnRow),
}

impl StdName {
    /// The callout of the row, without the hand.
    #[must_use]
    pub fn designation(self) -> &'static str {
        match self {
            Self::Metric(r) => r.name,
            Self::Un(r) => r.name,
        }
    }
    /// Nominal (major) diameter, mm.
    #[must_use]
    pub fn major_mm(self) -> f64 {
        match self {
            Self::Metric(r) => r.major,
            Self::Un(r) => r.major_mm(),
        }
    }
    /// Pitch, mm.
    #[must_use]
    pub fn pitch_mm(self) -> f64 {
        match self {
            Self::Metric(r) => r.pitch,
            Self::Un(r) => r.pitch_mm(),
        }
    }
    /// The table's tap drill, mm.
    #[must_use]
    pub fn drill_mm(self) -> f64 {
        match self {
            Self::Metric(r) => r.drill,
            Self::Un(r) => r.drill_mm(),
        }
    }
    /// The minor-diameter band of the row, mm: D1 to D1 + TD1 (6H) for a
    /// metric row, the 2B limits for an inch row.
    ///
    /// # Errors
    /// A metric pitch under the TD1 table.
    pub fn band(self) -> Result<(f64, f64), String> {
        match self {
            Self::Metric(r) => band_6h(r.major, r.pitch),
            Self::Un(r) => Ok((r.minor_min_mm(), r.minor_max_mm())),
        }
    }
}

/// The row of the tables that `major` and `pitch` (mm) are, metric rows
/// first, or `None` for a size that is in no table.
#[must_use]
pub fn find_std(major: f64, pitch: f64) -> Option<StdName> {
    let same = |a: f64, b: f64| (a - b).abs() <= SAME;
    STD_METRIC
        .iter()
        .find(|r| same(r.major, major) && same(r.pitch, pitch))
        .map(StdName::Metric)
        .or_else(|| STD_UN.iter().find(|r| same(r.major_mm(), major) && same(r.pitch_mm(), pitch)).map(StdName::Un))
}

/// A thread: its size in millimetres, its hand and, for a table row, the
/// row it is named after. `name` is `None` for a custom thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadSpec {
    /// Nominal (major) diameter, mm.
    pub major_mm: f64,
    /// Pitch, mm.
    pub pitch_mm: f64,
    /// The hand.
    pub hand: ThreadHand,
    /// The table row, `None` for a custom thread.
    pub name: Option<StdName>,
}

impl ThreadSpec {
    /// The thread of a table row.
    #[must_use]
    pub fn standard(name: StdName, hand: ThreadHand) -> Self {
        Self { major_mm: name.major_mm(), pitch_mm: name.pitch_mm(), hand, name: Some(name) }
    }
    /// A custom thread (no row).
    #[must_use]
    pub fn custom(major_mm: f64, pitch_mm: f64, hand: ThreadHand) -> Self {
        Self { major_mm, pitch_mm, hand, name: None }
    }
    /// The row this thread is: its name, or the row that its size equals.
    fn resolved(&self) -> Option<StdName> {
        self.name.or_else(|| find_std(self.major_mm, self.pitch_mm))
    }
    fn check(&self) -> Result<(), String> {
        if self.major_mm.is_finite() && self.pitch_mm.is_finite() && self.major_mm > 0.0 && self.pitch_mm > 0.0 && self.pitch_mm < self.major_mm {
            Ok(())
        } else {
            Err(format!("thread {} x {} is not a size (the major and the pitch must be positive and the pitch under the major)", self.major_mm, self.pitch_mm))
        }
    }
}

/// ISO 724 basic minor diameter D1 of `spec`, mm.
#[must_use]
pub fn basic_minor(spec: &ThreadSpec) -> f64 {
    spec.major_mm - BASIC_MINOR_PER_PITCH * spec.pitch_mm
}

fn band_6h(major: f64, pitch: f64) -> Result<(f64, f64), String> {
    let td1 = td1_6h(pitch).filter(|t| t.is_finite()).ok_or_else(|| format!("pitch {pitch} mm is under the finest pitch of the ISO 965-1 tolerance table (0.2 mm)"))?;
    let d1 = major - BASIC_MINOR_PER_PITCH * pitch;
    Ok((d1, d1 + td1))
}

/// The minor-diameter band a bore for `spec` must lie in, mm (low, high):
/// the 2B limits of an inch row, else D1 to D1 + TD1 (6H). A custom
/// thread that equals a table row gets that row's band.
///
/// # Errors
/// A size that is not a thread, or a pitch under the TD1 table.
pub fn minor_band(spec: &ThreadSpec) -> Result<(f64, f64), String> {
    spec.check()?;
    match spec.resolved() {
        Some(n) => n.band(),
        None => band_6h(spec.major_mm, spec.pitch_mm),
    }
}

/// `x` rounded down to [`TAP_STEP`].
fn step_down(x: f64) -> f64 {
    ((x / TAP_STEP + EDGE).floor() as i64) as f64 * 5.0 / 100.0
}

/// `x` rounded up to [`TAP_STEP`].
fn step_up(x: f64) -> f64 {
    ((x / TAP_STEP - EDGE).ceil() as i64) as f64 * 5.0 / 100.0
}

/// The one tap-drill rule, mm: the table value when the size is a row of
/// the metric table (ISO 2306) or the inch table; else D - P rounded down
/// to 0.05 mm, and when that falls under D1, rounded up to the next 0.05
/// mm. In each case the drill must lie inside [`minor_band`], or the
/// thread is refused.
///
/// # Errors
/// A pitch under 0.2 mm or over 6.0 mm (the ends of the TD1 table), a size
/// that is not a thread, or a drill that falls outside the band.
pub fn tap_drill(spec: &ThreadSpec) -> Result<f64, String> {
    spec.check()?;
    let p = spec.pitch_mm;
    if !(MIN_TAP_PITCH - EDGE..=MAX_TAP_PITCH + EDGE).contains(&p) {
        return Err(format!("pitch {p} mm is outside the 0.2 to 6.0 mm range for which a tap drill is sized"));
    }
    let (lo, hi) = minor_band(spec)?;
    let drill = match spec.resolved() {
        Some(n) => n.drill_mm(),
        None => {
            let down = step_down(spec.major_mm - p);
            if down >= lo - EDGE { down } else { step_up(lo) }
        }
    };
    if drill.is_finite() && drill >= lo - EDGE && drill <= hi + EDGE {
        Ok(drill)
    } else {
        Err(format!("the tap drill {drill:.3} mm for {} x {p} lies outside the minor band {lo:.3} to {hi:.3} mm", spec.major_mm))
    }
}

/// The callout text of `spec`: "M8x1.25", "1/4-20 UNC", "No.10-32 UNF"
/// from its row, else "Ø8x1.25" for a custom thread; a left-hand thread
/// gets " LH".
#[must_use]
pub fn label(spec: &ThreadSpec) -> String {
    let mut s = match spec.name {
        Some(n) => n.designation().to_owned(),
        None => {
            let r = |v: f64| (v * 1000.0).round() / 1000.0;
            format!("Ø{}x{}", r(spec.major_mm), r(spec.pitch_mm))
        }
    };
    if !spec.hand.is_right() {
        s.push_str(" LH");
    }
    s
}
