//! One pass of Rotary Guided (#6461): the grid row split at air into
//! solid runs, each run chorded by the shared chord walk
//! (`rotary_flow_pass::Walk`) through the same station oracle, every
//! station read for its contact side, every run read for radius
//! jumps, and the run oriented by the #6288 cut-sense law.
//!
//! Two guards keep the radial-pose argument true (the ball centre is
//! proved, the shank rides the radial above it):
//! - a pass never jumps in radius by more than the ball radius
//!   between neighbouring stations, nor within half a ball radius of
//!   axial travel: such a pass crosses a flight or drops into a flute,
//!   and would feed down a wall. It is refused by name at the station.
//! - a station whose nearest contact stands at or above the ball's
//!   equator about the radial is refused by name: the flank there is
//!   cut by the ball's side or the shank, which this pose cannot clear.
//!
//! Provenance: the chord walk and the radial push-out are the Rotary
//! Flow kernel's own (#2824); the equator and jump guards are
//! elementary ball geometry. Our own composition. No vendor material
//! consulted.

use crate::finishing3d::closest_pt_tri;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::rotary_flow_frame::station_radial;
use super::rotary_flow_pass::{PassOut, Walk};
use super::rotary_flow_sense::SenseCtx;
use super::rotary_guided_family::{Field, Row};
use super::rotary_guided_twist::KIND;

/// The least cosine, from the tool tip, a contact may stand at: below
/// it the contact is on the ball's equator (the sine of 0.06 degrees).
const CONTACT_FLOOR: f64 = 1e-3;

/// One walked pass: its solid runs in grid order, whether a span hit
/// the chord walk's depth cap, and how many single stations stood
/// alone between air (too short to cut, dropped).
pub(super) struct Walked {
    pub runs: Vec<Vec<Point3>>,
    pub capped: bool,
    pub lone: usize,
}

/// The axial station of a centre.
fn along(f: &Field<'_>, c: Point3) -> f64 {
    (c - f.ax.origin).dot(f.ax.dir)
}

/// The refusal of a radius jump at centre `c` of pass `k`.
fn jump(f: &Field<'_>, k: usize, h: f64, c: Point3) -> GenError {
    GenError::invalid_at(
        format!(
            "{KIND}: pass {k} jumps {h:.3} mm in radius between neighbouring stations at axial \
             station {:.3} mm, more than the {:.3} mm ball radius - the pass crosses a flight or \
             drops into a flute; pick a guide that follows the flutes",
            along(f, c),
            f.r
        ),
        c,
    )
}

/// The touch band's reach: the ball radius plus twice the chord margin
/// (the push-out leaves one margin, the guard reads a second past it).
/// The one source of the guard's reach and of the station bins' axial
/// margin (`Field::new`), so the bins hold every facet the guard reads.
pub(super) fn touch_reach(r: f64, margin: f64) -> f64 {
    r + 2.0 * margin
}

/// Refuses the centre `c` of pass `k` when a part face touches the
/// ball - stands within the ball radius plus twice the chord margin
/// (the push-out leaves one margin) - at or above its equator about
/// the station radial.
pub(super) fn contact(f: &Field<'_>, c: Point3, k: usize) -> Result<(), GenError> {
    let v = along(f, c);
    let (facets, boxes) = f.near(v);
    let Some(u) = station_radial(f.ax, f.basis, c) else {
        return Ok(());
    };
    let reach = touch_reach(f.r, f.margin);
    let mut worst = 1.0f64;
    for (t, b) in facets.iter().zip(boxes) {
        if c.x + reach < b[0] || c.x - reach > b[3] || c.y + reach < b[1] || c.y - reach > b[4]
            || c.z + reach < b[2] || c.z - reach > b[5]
        {
            continue;
        }
        let d = closest_pt_tri(c, &[t.a, t.b, t.c]) - c;
        let l = d.dot(d).sqrt();
        if l > 1e-12 && l <= reach {
            worst = worst.min(-(d.x * u[0] + d.y * u[1] + d.z * u[2]) / l);
        }
    }
    let below = worst;
    if below < CONTACT_FLOOR {
        return Err(GenError::invalid_at(
            format!(
                "{KIND}: pass {k} touches the part at or above the ball's equator at axial \
                 station {v:.3} mm ({:.1} degrees from the tool tip) - the flank there is cut by \
                 the ball's side or the shank, which a radial pose cannot clear; finish this flank \
                 with another operation",
                below.clamp(-1.0, 1.0).acos().to_degrees()
            ),
            c,
        ));
    }
    Ok(())
}

/// The guards over pass `k`'s grid `row`, read when the family takes
/// the row: no radius jump between neighbouring solid stations, no
/// contact at or above the equator.
pub(super) fn guard_row(f: &Field<'_>, row: &Row, k: usize) -> Result<(), GenError> {
    for w in row.windows(2) {
        if let (Some(a), Some(b)) = (w[0], w[1]) {
            let h = (f.rho(b) - f.rho(a)).abs();
            // A NaN height is no proof: it fails closed, refused.
            if h.is_nan() || h > f.r {
                return Err(jump(f, k, h, b));
            }
        }
    }
    row.iter().flatten().try_for_each(|&c| contact(f, c, k))
}

/// Pass `k` (1-based) at offset `off`: its grid `row` (guarded) split at
/// air, each run chorded within `tol` against the whole model, every
/// walked station guarded for contact and every run for jumps.
pub(super) fn walk_pass(
    f: &Field<'_>,
    off: f64,
    row: &Row,
    k: usize,
    tol: f64,
    model: (&[Triangle], &[[f64; 6]]),
) -> Result<Walked, GenError> {
    let mut out = Walked { runs: Vec::new(), capped: false, lone: 0 };
    let mut j = 0;
    while j < row.len() {
        if row[j].is_none() {
            j += 1;
            continue;
        }
        let j0 = j;
        while j + 1 < row.len() && row[j + 1].is_some() {
            j += 1;
        }
        let j1 = j;
        j += 1;
        if j1 == j0 {
            out.lone += 1;
            continue;
        }
        let run: Vec<Point3> = row[j0..=j1].iter().flatten().copied().collect();
        let at = |v: f64| -> Result<Point3, GenError> {
            let c = f.ball(v, f.twist.phi(v) + off)?.ok_or_else(|| {
                GenError::Invalid(format!(
                    "{KIND}: pass {k} meets air inside a span at axial station {v:.3} mm - the \
                     model has a gap narrower than the station spacing there; repair the model"
                ))
            })?;
            contact(f, c, k)?;
            Ok(c)
        };
        let what = format!("{KIND}: pass {k}");
        let walk = Walk { at: &at, facets: model.0, boxes: model.1, r: f.r, tol, what: &what, kind: KIND };
        let mut po = PassOut { centers: vec![run[0]], depth_capped: false };
        for (i, w) in run.windows(2).enumerate() {
            walk.flatten(f.grid[j0 + i], w[0], f.grid[j0 + i + 1], w[1], 0, &mut po)?;
        }
        refuse_window_jump(f, k, &po.centers)?;
        out.capped |= po.depth_capped;
        out.runs.push(po.centers);
    }
    Ok(out)
}

/// The jump law over the walked centres: no two within half a ball
/// radius of axial travel differ in radius by more than the ball radius.
fn refuse_window_jump(f: &Field<'_>, k: usize, cs: &[Point3]) -> Result<(), GenError> {
    let read: Vec<(f64, f64)> = cs.iter().map(|&c| (along(f, c), f.rho(c))).collect();
    for (i, &(v0, r0)) in read.iter().enumerate() {
        for (j, &(v1, r1)) in read.iter().enumerate().skip(i + 1) {
            if (v1 - v0).abs() > 0.5 * f.r {
                break;
            }
            let h = (r1 - r0).abs();
            if h.is_nan() || h > f.r {
                return Err(jump(f, k, h, cs[j]));
            }
        }
    }
    Ok(())
}

/// Orients pass `k`'s runs by the #6288 law: each run read walked as
/// generated and reversed when its sense is not the one `climb` asks
/// for; the run order follows the walk. A run with no sense is
/// refused by name.
pub(super) fn orient(ctx: &SenseCtx<'_>, runs: &mut [Vec<Point3>], climb: bool, k: usize) -> Result<(), GenError> {
    let mut turned = false;
    for (i, run) in runs.iter_mut().enumerate() {
        let at = run.first().copied().unwrap_or(ctx.ax.origin);
        let got = ctx.climb_as_walked(run).ok_or_else(|| {
            GenError::invalid_at(
                format!(
                    "{KIND}: pass {k} states no cut sense - its travel neither crosses the passes' \
                     advance nor turns the cutter's edge against the part, so climb or \
                     conventional cannot be set"
                ),
                at,
            )
        })?;
        if got != climb {
            run.reverse();
        }
        if i == 0 {
            turned = got != climb;
        }
    }
    if turned {
        runs.reverse();
    }
    Ok(())
}
