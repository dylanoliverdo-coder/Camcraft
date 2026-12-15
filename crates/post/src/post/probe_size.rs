//! The size part of the probing `FOUND` record (#6143): the span between
//! two opposite measuring touches on one axis (a bore's or a boss's two
//! walls), so a post can report the measured diameter against the
//! nominal one, not only the centre.
//! Provenance: touch-probe practice (the distance between two opposite
//! trips, corrected by the stylus ball, is the feature's size; the
//! nominal trips already hold the ball, so the measured span minus the
//! nominal span is the size error for a bore and for a boss); our own
//! record names and text form, specced beside `docs/CNC-INTERMEDIATE.md`.

use serde_json::{json, Value};

use super::probe_rec::{FoundAxisRec, AXES};
use crate::cl::Toolpath;

/// One found size on `axis` (0 X, 1 Y, 2 Z): the trip of measurement
/// `high` minus the trip of measurement `low`, expected at `span` (mm,
/// positive). `high` is the touch whose nominal trip lies on the plus
/// side. The difference of the two is the size error: the nominal trips
/// stand a ball diameter inside a bore's walls and outside a boss's, so
/// the ball drops out of measured span minus nominal span.
#[derive(Clone, Debug, PartialEq)]
pub struct FoundSizeRec {
    pub axis: usize,
    pub span: f64,
    pub low: u32,
    pub high: u32,
}

/// The nominal trips closer than this make no size (µm lattice of the
/// stream: one micron).
const MIN_SPAN_MM: f64 = 0.001;

/// The sizes a path's measuring touches find: an axis gets one size when
/// exactly two measuring touches travel along it, in opposite senses
/// (a bore touched outward, a boss inward). Any other count (one edge
/// touch, a face) finds no size.
#[must_use]
pub fn found_sizes(t: &Toolpath) -> Vec<FoundSizeRec> {
    // (axis, measure, travel sign, nominal trip on the axis)
    let mut seen: Vec<(usize, u32, f64, f64)> = Vec::new();
    for p in t.probes.iter().filter(|p| p.is_sane(&t.moves)) {
        let (Some(k), Some(d), Some(m)) = (p.measure, p.direction(&t.moves), t.moves.get(p.index)) else {
            continue;
        };
        let c = [d.x, d.y, d.z];
        let a = [c[0].abs(), c[1].abs(), c[2].abs()];
        let axis = if a[0] >= a[1] && a[0] >= a[2] {
            0
        } else if a[1] >= a[2] {
            1
        } else {
            2
        };
        seen.push((axis, k, c[axis].signum(), [m.to.x, m.to.y, m.to.z][axis]));
    }
    let mut out = Vec::new();
    for axis in 0..3 {
        let on: Vec<_> = seen.iter().filter(|s| s.0 == axis).collect();
        let [p, q] = on.as_slice() else {
            continue;
        };
        if p.2 == q.2 {
            continue;
        }
        let (hi, lo) = if p.3 >= q.3 { (p, q) } else { (q, p) };
        let span = hi.3 - lo.3;
        if span.is_finite() && span >= MIN_SPAN_MM {
            out.push(FoundSizeRec { axis, span, low: lo.1, high: hi.1 });
        }
    }
    out
}

/// The `Sizes` property of `onProbeResult`: `[{Axis, Span, Low, High}]`.
pub(super) fn props(sizes: &[FoundSizeRec]) -> Value {
    Value::Array(
        sizes
            .iter()
            .map(|s| json!({"Axis": AXES.get(s.axis).copied().unwrap_or("X"), "Span": s.span, "Low": s.low, "High": s.high}))
            .collect(),
    )
}

/// ` SIZE X span low high` (span in microns), one for each size.
pub(super) fn write(sizes: &[FoundSizeRec], um: impl Fn(f64) -> String) -> String {
    let mut s = String::new();
    for z in sizes {
        s.push_str(&format!(" SIZE {} {} {} {}", AXES.get(z.axis).copied().unwrap_or("X"), um(z.span), z.low, z.high));
    }
    s
}

/// The words after `SIZE`: `X|Y|Z span low high`. `span_mm` is the
/// span already read off the µm lattice.
pub(super) fn parse<'a>(
    it: &mut impl Iterator<Item = &'a str>,
    span_mm: impl FnOnce(Option<&str>) -> Result<f64, String>,
) -> Result<FoundSizeRec, String> {
    let name = it.next().ok_or("FOUND SIZE needs a letter")?;
    let axis = AXES.iter().position(|a| *a == name).ok_or_else(|| format!("FOUND SIZE {name:?}"))?;
    let span = span_mm(it.next())?;
    if span <= 0.0 {
        return Err(format!("FOUND SIZE {name} span must be positive"));
    }
    let mut k = || -> Result<u32, String> {
        let t = it.next().ok_or_else(|| format!("FOUND SIZE {name} needs two measurements"))?;
        t.parse::<u32>().map_err(|_| format!("FOUND SIZE {name} measurement {t:?}"))
    };
    let (low, high) = (k()?, k()?);
    if low == high {
        return Err(format!("FOUND SIZE {name} names measurement {low} twice"));
    }
    Ok(FoundSizeRec { axis, span, low, high })
}

/// A size is read only against the axes it sizes: both its measurements
/// are found on its own axis, and an axis has one size at most.
pub(super) fn check(sizes: &[FoundSizeRec], axes: &[FoundAxisRec]) -> Result<(), String> {
    for (i, s) in sizes.iter().enumerate() {
        let name = AXES.get(s.axis).copied().unwrap_or("X");
        let found = axes.iter().find(|a| a.axis == s.axis).ok_or_else(|| format!("FOUND SIZE {name} has no AXIS {name}"))?;
        if !(found.measures.contains(&s.low) && found.measures.contains(&s.high)) {
            return Err(format!("FOUND SIZE {name} names a measurement that AXIS {name} does not find"));
        }
        if sizes[..i].iter().any(|o| o.axis == s.axis) {
            return Err(format!("FOUND SIZE {name} is given twice"));
        }
    }
    Ok(())
}
