//! The offset scan of the Rotary Guided pass family (#6461): from one
//! pass, the scan out in spans whose centres bend no more than the
//! chord margin off their chords, stopping at the first sample whose
//! gap exceeds the stepover, and the safeguarded secant search inside
//! that bracket. Moved out of `rotary_guided_family` unchanged (#6466)
//! so the family file stays under 400 lines as the angular band grows
//! it.
//!
//! Provenance: the adaptive scan (the chord walk's midpoint test) and
//! the secant search are textbook numerics. Our own composition. No
//! vendor material consulted.

use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::rotary_flow_frame::turn_radius;
use super::rotary_guided_family::{Field, Row};
use super::rotary_guided_ridge::gap;

/// The offset scan's resolution: between two scan samples no centre
/// of the pass moves farther than this fraction of the stepover.
const SCAN: f64 = 0.25;

/// What a scan out from pass `a` found: the last offset step whose
/// gap was measured within `step` (with that gap and row), and the
/// first step past it whose gap was not, when one was met.
struct Scan {
    lo: f64,
    glo: f64,
    lo_row: Row,
    hi: Option<(f64, f64)>,
}

/// How far the centres of `m` stand from the chords between `a` and
/// `b` (the farthest station), and the farthest any centre moves from
/// `a` to `b` (stations solid in all three).
fn bend(a: &Row, m: &Row, b: &Row) -> (f64, f64) {
    let (mut off, mut far) = (0.0f64, 0.0f64);
    for ((p, q), c) in a.iter().zip(m).zip(b) {
        let (Some(p), Some(q), Some(c)) = (*p, *q, *c) else { continue };
        let d = c - p;
        let mid = Point3::new(p.x + 0.5 * d.x, p.y + 0.5 * d.y, p.z + 0.5 * d.z);
        let e = q - mid;
        (off, far) = (off.max(e.dot(e).sqrt()), far.max(d.dot(d).sqrt()));
    }
    (off, far)
}

/// Scans out from pass `a` (at `th`) up to `rest` and stops at the
/// first sample whose gap exceeds `step` (or, with `settle`, at one
/// whose gap lands within 1e-4 of `step`). Each span between two
/// samples is taken only when no centre moves more than [`SCAN`]
/// stepovers across it and every centre at its midpoint stands within
/// the chord margin of its chord; a span that fails is halved, down to
/// the chord margin's arc at `reach` (where a jump in the ground is
/// sampled as it is). Distance to a pass is convex along a chord, so
/// no offset inside a taken span stands farther from pass `a` than
/// its farther end plus about that margin: the scan never steps past
/// a crossing wider than that.
fn scan(f: &Field<'_>, a: &Row, th: f64, rest: f64, step: f64, reach: f64, settle: bool) -> Result<Scan, GenError> {
    let res = SCAN * step;
    let (wide, fine) = ((res / reach).max(1e-12), (f.margin / reach).max(1e-12));
    let mut out = Scan { lo: 0.0, glo: 0.0, lo_row: a.clone(), hi: None };
    let mut h = wide;
    loop {
        let mut x = (out.lo + h).min(rest);
        let mut row = f.row(th + x)?;
        let mut mid = f.row(th + 0.5 * (out.lo + x))?;
        loop {
            let (off, far) = bend(&out.lo_row, &mid, &row);
            if x - out.lo <= fine || (far <= res && off <= f.margin) {
                break;
            }
            (x, row) = (0.5 * (out.lo + x), mid);
            mid = f.row(th + 0.5 * (out.lo + x))?;
        }
        h = x - out.lo;
        for (at, r) in [(out.lo + 0.5 * h, mid), (x, row)] {
            let g = gap(f, a, &r).0;
            // A NaN gap fails closed: read as a crossing, never a hold.
            if g.is_nan() || g > step {
                out.hi = Some((at, g));
                return Ok(out);
            }
            (out.lo, out.glo, out.lo_row) = (at, g, r);
        }
        if x >= rest || (settle && step - out.glo <= 1e-4 * step) {
            return Ok(out);
        }
        h = (2.0 * h).min(wide);
    }
}

/// Whether every offset from pass `a` (at `th`) up to `th + dx` holds
/// `step` to pass `a`, read at the scan's resolution.
pub(super) fn holds(f: &Field<'_>, a: &Row, th: f64, dx: f64, step: f64) -> Result<bool, GenError> {
    let s = scan(f, a, th, dx, step, reach_of(f, a), false)?;
    Ok(s.hi.is_none() && s.lo >= dx)
}

/// The largest centre turn radius of a row (at least the ball radius).
pub(super) fn reach_of(f: &Field<'_>, a: &Row) -> f64 {
    a.iter().flatten().map(|&c| turn_radius(f.basis, f.rho(c))).fold(f.r, f64::max)
}

/// The largest offset step from pass `a` (at `th`) whose centres keep
/// `step` at every station, up to `rest` (the turn's end, where the
/// next pass is pass 1 again), before the FIRST crossing: the scan
/// ([`scan`]) walks out until it meets one, and a safeguarded secant
/// search then refines inside that bracket only. Its answer is always
/// a step whose gap was measured within `step`.
pub(super) fn advance(f: &Field<'_>, a: &Row, th: f64, rest: f64, step: f64, reach: f64) -> Result<(f64, Row), GenError> {
    let Scan { mut lo, mut glo, mut lo_row, hi } = scan(f, a, th, rest, step, reach, true)?;
    let Some((mut h, mut gh)) = hi else {
        return Ok((lo, lo_row));
    };
    for _ in 0..48 {
        if step - glo <= 1e-4 * step || h - lo <= 1e-9 * h.max(1e-12) {
            break;
        }
        let s = lo + (h - lo) * (step - glo) / (gh - glo).max(1e-300);
        let x = s.clamp(lo + 0.05 * (h - lo), h - 0.05 * (h - lo));
        let row = f.row(th + x)?;
        let g = gap(f, a, &row).0;
        if g <= step {
            (lo, glo, lo_row) = (x, g, row);
        } else {
            (h, gh) = (x, g);
        }
    }
    Ok((lo, lo_row))
}
