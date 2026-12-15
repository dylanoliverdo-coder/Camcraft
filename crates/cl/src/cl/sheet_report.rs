//! The 2D sheet job report (#4590): what a plasma, waterjet, laser or
//! router job costs to run - pierces, cutting and rapid travel, motion
//! time, pierce delays and the cycle time - per operation and in total,
//! with the sheet and, when the document holds one, the nest. The data
//! here is plain values; the app fills it from the document and the
//! writers (`sheet_report_write`) turn it into CSV, HTML or JSON.
//!
//! Provenance: our own model. The fields follow general sheet-cutting
//! shop practice (a job report gives the sheet, its use, the part
//! counts, the pierce count that drives consumable wear, and the cut
//! and rapid lengths that drive the cycle time); the SheetCam TNG manual
//! was read for the list of report fields only (behaviour, no text).
//! The time law is the caller's: `time = distance / rate` per move, as
//! the tool list states it.
//!
//! ## The pierce law
//!
//! A pierce is where the cut starts through the material: the torch
//! fires, the jet opens, the beam lights or the cutter enters.
//! - A path that carries a plasma record counts its torch spans: the
//!   record is the program's own statement of each torch on.
//! - Any other path counts each cutting move (feed, plunge or arc) that
//!   follows a rapid, or that starts the path. A waterjet or laser
//!   contour is a rapid down to the cut plane and then the lit moves,
//!   so it counts once; a tab gap that the path crosses at rapid counts
//!   the re-pierce after it. A router entry is a plunge after a rapid.
//!   Depth passes that do not leave the cut count as one entry.

use std::collections::BTreeMap;

use super::moves::MoveKind;
use super::path::Toolpath;

/// The pierces of one path, by the pierce law of the module head.
#[must_use]
pub fn pierce_count(path: &Toolpath) -> usize {
    if let Some(plasma) = path.plasma.as_ref().filter(|p| !p.torches.is_empty()) {
        return plasma.torches.len();
    }
    let mut count = 0usize;
    let mut after_rapid = true;
    for m in &path.moves {
        match m.kind {
            MoveKind::Rapid => after_rapid = true,
            MoveKind::Feed | MoveKind::Plunge => {
                if after_rapid {
                    count = count.saturating_add(1);
                }
                after_rapid = false;
            }
        }
    }
    count
}

/// One operation's row of the report. Lengths in mm, times in seconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetOp {
    pub name: String,
    /// The operation kind's label, as the operation list shows it.
    pub kind: String,
    pub tool: String,
    /// False when the operation has no generated path: its numbers are
    /// zero and the report says so.
    pub generated: bool,
    /// True when the path is on record but the operation changed after
    /// it was generated: its numbers are those of the old path, and the
    /// report marks the row "stale" instead of presenting it as current.
    /// The totals still count it, as the tool list does (an estimate).
    pub stale: bool,
    pub pierces: usize,
    /// The delay at each pierce (pierce delay or dwell, plus a waterjet's
    /// abrasive delay), seconds.
    pub pierce_s: f64,
    pub cut_mm: f64,
    pub rapid_mm: f64,
    /// Feed, plunge and rapid time and the cycle dwells, seconds.
    pub motion_s: f64,
}

impl SheetOp {
    /// All the pierce delays of this operation, seconds.
    #[must_use]
    pub fn delay_s(&self) -> f64 {
        finite(self.pierces as f64 * self.pierce_s)
    }

    /// Motion plus pierce delays, seconds.
    #[must_use]
    pub fn cycle_s(&self) -> f64 {
        finite(self.motion_s + self.delay_s())
    }
}

/// The sheet the job is cut from. `length` is X, `width` is Y, mm.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetStock {
    pub length: f64,
    pub width: f64,
    pub thickness: f64,
    /// The workpiece material's name; `None` when the document states none.
    pub material: Option<String>,
    /// Where the sizes come from: "sheet job" or "stock box".
    pub source: &'static str,
}

/// One part of a nest: how many were asked for and how many were placed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NestPart {
    pub name: String,
    pub requested: usize,
    pub placed: usize,
}

/// The nest's numbers, when the job has a nest.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NestSummary {
    pub sheet_count: usize,
    pub utilization_pct: f64,
    pub parts: Vec<NestPart>,
}

impl NestSummary {
    /// The summary of a nest result: its sheets, its use and each part's
    /// requested and placed counts, by part name.
    #[must_use]
    pub fn of(report: &camcraft_geometry::nesting::NestReport) -> Self {
        let mut parts: BTreeMap<&str, NestPart> = BTreeMap::new();
        for (name, n) in &report.requested_counts {
            parts.entry(name).or_insert_with(|| NestPart { name: name.clone(), ..NestPart::default() }).requested = *n;
        }
        for (name, n) in &report.placed_counts {
            parts.entry(name).or_insert_with(|| NestPart { name: name.clone(), ..NestPart::default() }).placed = *n;
        }
        NestSummary {
            sheet_count: report.sheet_count,
            utilization_pct: finite(report.overall_utilization_pct),
            parts: parts.into_values().collect(),
        }
    }
}

/// The whole report of one setup.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetReport {
    pub setup: String,
    pub stock: Option<SheetStock>,
    pub nest: Option<NestSummary>,
    pub ops: Vec<SheetOp>,
}

/// The sums over all operations.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SheetTotals {
    pub pierces: usize,
    pub cut_mm: f64,
    pub rapid_mm: f64,
    pub motion_s: f64,
    pub delay_s: f64,
    pub cycle_s: f64,
}

impl SheetReport {
    /// The sums over all operations. A sum that leaves finite space reads
    /// as the largest finite value, never NaN.
    #[must_use]
    pub fn totals(&self) -> SheetTotals {
        let mut t = SheetTotals::default();
        for op in &self.ops {
            t.pierces = t.pierces.saturating_add(op.pierces);
            t.cut_mm += op.cut_mm;
            t.rapid_mm += op.rapid_mm;
            t.motion_s += op.motion_s;
            t.delay_s += op.delay_s();
        }
        t.cut_mm = finite(t.cut_mm);
        t.rapid_mm = finite(t.rapid_mm);
        t.motion_s = finite(t.motion_s);
        t.delay_s = finite(t.delay_s);
        t.cycle_s = finite(t.motion_s + t.delay_s);
        t
    }

    /// The operations that have no generated path, in report order.
    #[must_use]
    pub fn not_generated(&self) -> Vec<&str> {
        self.ops.iter().filter(|o| !o.generated).map(|o| o.name.as_str()).collect()
    }

    /// The operations whose path is stale, in report order.
    #[must_use]
    pub fn stale(&self) -> Vec<&str> {
        self.ops.iter().filter(|o| o.generated && o.stale).map(|o| o.name.as_str()).collect()
    }
}

/// NaN reads as zero, an infinity as the largest finite value of its sign.
fn finite(v: f64) -> f64 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(f64::MIN, f64::MAX)
    }
}
