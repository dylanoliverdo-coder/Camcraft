//! The plain Slot along a curved centerline (#2912): the rows of the
//! straight slot (`slots.rs`) laid along offsets of the centerline, each
//! row reaching into the round ends as far as the cutter-centre band
//! lets it, then one lap of that band, level by level.
//!
//! Provenance: our own design over our own straight-slot rows; offset
//! curves of lines and arcs (`slot_path`) and the disc sweep of the
//! centerline (`geo2d::sweep`); no vendor material consulted.

use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use crate::links::Links;

use super::face::{GenError, band};
use super::levels::{Cert, Motion, run_level_walks};
use super::slot_lap::cap_point;
use super::slot_path::{CenterPath, PATH_SAG};
use super::slots::SlotParams;

/// The round end of the cutter-centre band about one end of the walk.
struct Cap {
    c: Point2,
    t: Point2,
    n: Point2,
    at_b: bool,
}

impl Cap {
    fn of(path: &CenterPath, at_b: bool) -> Cap {
        let (a, b) = path.ends();
        let t = path.tangent(at_b);
        Cap { c: if at_b { b } else { a }, t, n: Point2::new(-t.y, t.x), at_b }
    }

    fn at(&self, h: f64, d: f64) -> Point2 {
        cap_point(self.c, self.t, self.n, h, d, self.at_b)
    }

    /// The cap from offset `d0` to `d1` (both in `[-h, h]`), sampled as
    /// inscribed chords, without its first point; it ends on
    /// [`Cap::at`]`(h, d1)` to the bit.
    fn walk(&self, h: f64, d0: f64, d1: f64, out: &mut Vec<Point2>) {
        let (f0, f1) = ((d0 / h).clamp(-1.0, 1.0).acos(), (d1 / h).clamp(-1.0, 1.0).acos());
        let step = if h > PATH_SAG { 2.0 * (1.0 - PATH_SAG / h).acos() } else { std::f64::consts::FRAC_PI_2 };
        let k = ((f1 - f0).abs() / step.clamp(1e-4, std::f64::consts::FRAC_PI_2)).ceil().max(1.0) as usize;
        for i in 1..k {
            let f = f0 + (f1 - f0) * i as f64 / k as f64;
            out.push(self.at(h, h * f.cos()));
        }
        out.push(self.at(h, d1));
    }
}

/// One row at offset `d`: from the round end at the start, along the
/// offset walk, into the round end at the far end.
fn row(path: &CenterPath, h: f64, d: f64) -> Vec<Point2> {
    let (ca, cb) = (Cap::of(path, false), Cap::of(path, true));
    let mut pts = vec![ca.at(h, d)];
    for q in path.row(d, PATH_SAG) {
        if pts.last().is_none_or(|&l| (q.x - l.x).hypot(q.y - l.y) > 1e-9) {
            pts.push(q);
        }
    }
    let e = cb.at(h, d);
    match pts.last() {
        Some(&l) if (e.x - l.x).hypot(e.y - l.y) <= 1e-9 => {
            pts.pop();
            pts.push(e);
        }
        _ => pts.push(e),
    }
    pts
}

/// One lap of the cutter-centre band from the end of the last row (the
/// `+h` side, at the far end when `at_b`), back to it. `ccw` walks it
/// with the band on the left, the climb sense of the rows.
fn lap(path: &CenterPath, h: f64, ds: &[f64], at_b: bool, ccw: bool) -> Vec<Point2> {
    let mut cd: Vec<f64> = ds.to_vec();
    if !cd.iter().any(|d| d.abs() < 1e-6) {
        cd.push(0.0);
    }
    cd.sort_by(f64::total_cmp);
    let (lo, hi) = (cd.first().copied().unwrap_or(-h), cd.last().copied().unwrap_or(h));
    let corner = [(true, lo), (true, hi), (false, hi), (false, lo)];
    let start = if at_b { 1usize } else { 2 };
    let mut pts = Vec::new();
    for k in 0..4usize {
        let (i, j) = if ccw { ((start + k) % 4, (start + k + 1) % 4) } else { ((start + 4 - k) % 4, (start + 3 - k) % 4) };
        let ((on_b, d0), (on_b_to, d1)) = (corner[i], corner[j]);
        if on_b != on_b_to {
            // A side: the row at `d1`, toward the end it reaches.
            let mut side = row(path, h, d1);
            if !on_b_to {
                side.reverse();
            }
            pts.extend(side.into_iter().skip(1));
            continue;
        }
        // A cap: through every row end between `d0` and `d1`.
        let cap = Cap::of(path, on_b);
        let walk: Vec<f64> = if d1 > d0 {
            cd.iter().copied().filter(|&d| d > d0 && d <= d1).collect()
        } else {
            cd.iter().rev().copied().filter(|&d| d < d0 && d >= d1).collect()
        };
        let mut from = d0;
        for d in walk {
            cap.walk(h, from, d, &mut pts);
            from = d;
        }
    }
    pts
}

/// The cutter-centre band as a region for the entry and link proofs: the
/// sweep of the sampled walk, drawn in by the sample sag, so a chord
/// that sags inside an arc can only refuse a descent, never bless one.
fn centre_area(path: &CenterPath, h: f64) -> Option<Region> {
    let r = h - PATH_SAG;
    (r > 0.0).then(|| Region::sweep(&[path.sample(PATH_SAG)], r).ok()).flatten().filter(|r| !r.is_empty())
}

/// The plain Slot of `p` along `path`, cut from its first end.
///
/// # Errors
/// A slot narrower than the tool, a bend tighter than the half-width,
/// arc turns at the row ends (not offered on a curved centerline), or
/// the entry and link refusals of the straight slot.
pub fn slot_along(path: &CenterPath, p: &SlotParams) -> Result<Toolpath, GenError> {
    p.validate()?;
    if p.blend_turns {
        return Err(GenError::Invalid(
            "arc turns at the row ends are not offered on a curved centerline - switch the row-end arcs off".into(),
        ));
    }
    path.bend_law(p.width).map_err(GenError::Invalid)?;
    let Some(h) = super::slot_band::slot_centre_band(p.width, p.tool_diameter, p.stock_to_leave)? else {
        return Err(GenError::Invalid(format!(
            "slot is narrower than the tool: the curved slot is {:.3} mm wide ({:.3} mm left on each wall) and the tool is {:.3} mm",
            p.width, p.stock_to_leave, p.tool_diameter
        )));
    };
    let ds = band(-h, h, 0.0, p.stepover)?;
    let mut pass: Vec<Point2> = Vec::new();
    for (i, &d) in ds.iter().enumerate() {
        let mut r = row(path, h, d);
        if p.climb != (i % 2 == 0) {
            r.reverse();
        }
        pass.extend(r);
    }
    if h > 0.0 && !pass.is_empty() {
        let at_b = p.climb == (ds.len().saturating_sub(1) % 2 == 0);
        pass.extend(lap(path, h, &ds, at_b, p.climb));
    }

    let zs = super::equal_steps::cut_levels_for(p.top_z, &p.links.approach, p.bottom_z, p.stepdown)?;
    let mut bld = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    let mut motion = Motion::new(p.clearance_z, p.retract_z, p.feed, p.plunge_feed);
    // As the straight slot: a Plunge with a centre-cutting tool dives at
    // the pass start; every other entry is proved against the band.
    let tess = if p.entry == Entry3D::Plunge && p.links.approach.center_cutting {
        None
    } else {
        motion = motion.with_entry(p.entry, p.helix_radius).with_arc_radius(p.tool_diameter);
        let t = centre_area(path, h);
        if t.is_none() {
            bld.note("entry: the channel has no room the descent could stand in - axial dive at the starter end, unchanged");
        }
        t
    };
    let link_tess = match &tess {
        Some(_) => None,
        None if p.links == Links::PLANAR => None,
        None => centre_area(path, h),
    };
    motion = motion.with_arc_radius(p.tool_diameter).with_links(p.links, p.helix_radius).with_top(p.links.approach.entry_top(p.top_z));
    let center = tess.as_ref().map(Cert::Region);
    let link_cert = tess.as_ref().or(link_tess.as_ref()).map(Cert::Region);
    run_level_walks(&mut bld, &[pass], &zs, &motion, None, center.as_ref(), link_cert.as_ref());
    let cur = bld.at();
    bld.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, p.clearance_z), None);
    let out = bld.finish();
    if let Some(why) = crate::approach::refusal(&out) {
        return Err(GenError::Invalid(why).with_ghost(&out));
    }
    if !out.all_finite() {
        return Err(GenError::Invalid("path left the finite horizon".into()));
    }
    Ok(out)
}

#[cfg(test)]
#[path = "slot_along_tests.rs"]
mod tests;
