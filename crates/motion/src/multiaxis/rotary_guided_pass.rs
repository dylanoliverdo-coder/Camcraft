//! One pass of Rotary Guided (#6461): the grid row split at air into
//! solid runs, each run chorded by the shared chord walk
//! (`rotary_flow_pass::Walk`) through the same station oracle, every
//! station read for its contact side, every run read for radius
//! jumps, and the run oriented by the #6288 cut-sense law.
//!
//! Two guards (the gouge proof itself is the push-out, the contact
//! guard below and `prove_path`):
//! - the jump law catches a guide that does not follow the flutes
//!   (#6461; it is no gouge guard): a pass never makes a steep step between neighbouring stations,
//!   nor within half a ball radius of axial travel: a radius change of
//!   more than the ball radius and more than twice the travel along
//!   the cylinder (`rotary_guided_stop::steep`, #7340 - a twisting
//!   pass travels mostly around the part). Such a pass crosses a
//!   flight or drops into a flute, and would feed down a wall. It is
//!   refused by name at the station.
//!   A step the pass never comes back from (a steep end face or a
//!   shoulder, #7176) is no flight: the pass stops before it and the
//!   step and all past it are left uncut, named in the notes - the
//!   guard reads every station that is kept.
//! - a station whose nearest contact stands at or above the ball's
//!   equator about the radial is refused by name: the flank there is
//!   cut by the ball's side or the shank, which this pose cannot clear.
//!   Such a station at the end of what a pass keeps, with only air or
//!   cut-off ground past it in the row, is an end face seen from the
//!   side (#7176): the pass stops before it, named in the notes, as it
//!   stops before a step (`rotary_guided_stop`). The walk of an end
//!   span refused on the flank or by the jump law is the same face
//!   between grid stations: the pass ends one station earlier. So
//!   does a walk refused inside the row at a shoulder the pass never
//!   comes back from (#7340: the travel law can spread a shoulder's
//!   rise over two grid pairs, each under the law, so only the walk
//!   meets its wall).
//! - the contact guard keeps the radial-pose argument true (the ball
//!   centre is proved, the shank rides the radial above it).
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
use super::rotary_guided_stop::{Stop, Why, steep, travel};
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
    /// Where the pass stops before a steep step (#7176).
    pub stops: Vec<Stop>,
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
             station {:.3} mm, more than the {:.3} mm ball radius and more than twice its travel \
             along the part - the pass crosses a flight or drops into a flute; pick a guide that follows the flutes",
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

/// The cosine, from the tool tip about the station radial, of the
/// highest contact a part face makes with the ball at centre `c` -
/// a face within the ball radius plus twice the chord margin (the
/// push-out leaves one margin). 1 when nothing touches or the centre
/// has no radial.
fn touch_cos(f: &Field<'_>, c: Point3) -> f64 {
    let v = along(f, c);
    let (facets, boxes) = f.near(v);
    let Some(u) = station_radial(f.ax, f.basis, c) else {
        return 1.0;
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
    worst
}

/// Whether a part face touches the ball at centre `c` at or above its
/// equator about the station radial (a NaN reads as touching: it fails
/// closed).
pub(super) fn on_flank(f: &Field<'_>, c: Point3) -> bool {
    let below = touch_cos(f, c);
    below.is_nan() || below < CONTACT_FLOOR
}

/// Refuses the centre `c` of pass `k` when a part face touches the
/// ball at or above its equator about the station radial ([`touch_cos`]).
pub(super) fn contact(f: &Field<'_>, c: Point3, k: usize) -> Result<(), GenError> {
    let v = along(f, c);
    let below = touch_cos(f, c);
    if below.is_nan() || below < CONTACT_FLOOR {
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

/// The guards over pass `k`'s grid `row`: no [`steep`] step between
/// neighbouring solid stations, no contact at or above the equator.
pub(super) fn guard_row(f: &Field<'_>, row: &Row, k: usize) -> Result<(), GenError> {
    let phi = f.phis();
    for (j, w) in row.windows(2).enumerate() {
        if let (Some(a), Some(b)) = (w[0], w[1]) {
            let (ra, rb) = (f.rho(a), f.rho(b));
            let s = travel(f.grid[j + 1] - f.grid[j], phi[j + 1] - phi[j], ra, rb);
            // A NaN height is no proof: it fails closed, refused.
            let h = (rb - ra).abs();
            if steep(f.r, h, s) {
                return Err(jump(f, k, h, b));
            }
        }
    }
    row.iter().flatten().try_for_each(|&c| contact(f, c, k))
}

/// Pass `k` (1-based) at offset `off`: its grid `row` (guarded) split at
/// air, each run chorded within `tol` against the whole model, every
/// walked station guarded for contact and every run for jumps. Where
/// the walk between the last two stations a pass keeps (or the first
/// two) meets the flank or a jump, nothing past it is kept: that is the
/// end face between grid stations (#7176), and the pass stops one
/// station earlier, named as a flank stop. A walk refused inside the
/// row stops the pass there too when the whole row past the failure
/// (or before it, for a rise) stays more than a ball radius under the
/// other side's top - a shoulder the pass never comes back from
/// (#7340); nothing on its low side is cut.
pub(super) fn walk_pass(
    f: &Field<'_>,
    off: f64,
    row: &Row,
    k: usize,
    tol: f64,
    model: (&[Triangle], &[[f64; 6]]),
) -> Result<Walked, GenError> {
    // The row is already stopped short of its steep steps (`Field::row`).
    let stops = f.row_stops(off, k)?.1;
    let mut out = Walked { runs: Vec::new(), capped: false, lone: 0, stops };
    let head = row.iter().position(Option::is_some);
    let tail = row.iter().rposition(Option::is_some);
    let mut j = 0;
    // Whether the row past the current run is still cut.
    let mut rest = true;
    while j < row.len() {
        if row[j].is_none() {
            j += 1;
            continue;
        }
        let mut j0 = j;
        while j + 1 < row.len() && row[j + 1].is_some() {
            j += 1;
        }
        let mut j1 = j;
        j += 1;
        if j1 == j0 {
            out.lone += 1;
            continue;
        }
        let po = loop {
            let fail = match walk_run(f, off, row, (j0, j1), k, tol, model) {
                Ok(po) => break po,
                Err(fail) => fail,
            };
            // Only an end span of the pass, with a station kept before
            // it, stops there; every other refusal stands.
            let (e, span) = match fail {
                RunFail::Other(e) => return Err(e),
                RunFail::End(e, span) => (e, span),
            };
            if j1 - j0 < 2 {
                return Err(e);
            }
            // The highest radius over the stations `a..b` of the row.
            let top = |a: usize, b: usize| {
                (a..b).filter_map(|i| row[i].map(|c| f.rho(c))).fold(f64::NEG_INFINITY, f64::max)
            };
            // The wall's own top: the failing span and the touch band on
            // its high side (before it for a fall, `down`) - never a
            // distant thicker feature of the row (#7176, #7340).
            let reach = touch_reach(f.r, f.margin);
            let wall = |down: bool| {
                if down {
                    let a = (j0..=span.0).find(|&i| f.grid[span.0] - f.grid[i] <= reach).unwrap_or(span.0);
                    top(a, span.1 + 1)
                } else {
                    let b = (span.1..=j1).rev().find(|&i| f.grid[i] - f.grid[span.1] <= reach).unwrap_or(span.1);
                    top(span.0, b + 1)
                }
            };
            // Past the end there is a station (air or cut off): the
            // part falls away there, it is not the area's own end.
            if Some(j1) == tail && j1 + 1 < row.len() && (span.1 == j1 || top(span.0 + 1, j1 + 1) < wall(true) - f.r) {
                // The end span, or a descent past which the pass never
                // comes back within `r` of the wall's top: an end.
                j1 = if span.1 == j1 { j1 - 1 } else { span.0.max(j0 + 1) };
                out.stops.retain(|t| t.v < f.grid[j1]);
                out.stops.push(Stop { k, v: f.grid[j1], h: 0.0, why: Why::Flank });
            } else if Some(j0) == head && j0 > 0 && (span.0 == j0 || top(j0, span.1) < wall(false) - f.r) {
                j0 = if span.0 == j0 { j0 + 1 } else { span.1.min(j1 - 1) };
                out.stops.retain(|t| t.v > f.grid[j0]);
                out.stops.insert(0, Stop { k, v: f.grid[j0], h: 0.0, why: Why::Flank });
            } else if top(span.0 + 1, row.len()) < wall(true) - f.r {
                // A shoulder inside the row (#7340): past the span the
                // row stays more than `r` under the wall's own top (the
                // #7176 end law). The pass stops before it, nothing past
                // it is cut; a lobe or flute it comes back from stays
                // refused.
                j1 = span.0.max(j0 + 1);
                rest = false;
                out.stops.retain(|t| t.v < f.grid[j1]);
                out.stops.push(Stop { k, v: f.grid[j1], h: 0.0, why: Why::Flank });
            } else if top(0, span.1) < wall(false) - f.r {
                // The same shoulder met rising: nothing before it is cut.
                j0 = span.1.min(j1 - 1);
                out.runs.clear();
                out.stops.retain(|t| t.v > f.grid[j0]);
                out.stops.insert(0, Stop { k, v: f.grid[j0], h: 0.0, why: Why::Flank });
            } else {
                return Err(e);
            }
        };
        out.capped |= po.depth_capped;
        out.runs.push(po.centers);
        if !rest {
            break;
        }
    }
    Ok(out)
}

/// Why the walk of one run failed: on the flank or at a jump, between
/// the grid stations `span` (first and last row index the failure
/// reaches), or any other refusal.
enum RunFail {
    End(GenError, (usize, usize)),
    Other(GenError),
}

/// The walk of the run of `row` over the grid stations `j0..=j1`.
fn walk_run(
    f: &Field<'_>,
    off: f64,
    row: &Row,
    (j0, j1): (usize, usize),
    k: usize,
    tol: f64,
    model: (&[Triangle], &[[f64; 6]]),
) -> Result<PassOut, RunFail> {
    let run: Vec<Point3> = row[j0..=j1].iter().flatten().copied().collect();
    let flank = std::cell::Cell::new(false);
    let at = |v: f64| -> Result<Point3, GenError> {
        let c = f.ball(v, f.twist.phi(v) + off)?.ok_or_else(|| {
            GenError::Invalid(format!(
                "{KIND}: pass {k} meets air inside a span at axial station {v:.3} mm - the \
                 model has a gap narrower than the station spacing there; repair the model"
            ))
        })?;
        contact(f, c, k).inspect_err(|_| flank.set(true))?;
        Ok(c)
    };
    let what = format!("{KIND}: pass {k}");
    let walk = Walk { at: &at, facets: model.0, boxes: model.1, r: f.r, tol, what: &what, kind: KIND };
    let mut po = PassOut { centers: vec![run[0]], depth_capped: false };
    // The grid station each walked centre stands at or after, and
    // whether it is that station.
    let (mut from, mut on) = (vec![j0], vec![true]);
    for (i, w) in run.windows(2).enumerate() {
        flank.set(false);
        if let Err(e) = walk.flatten(f.grid[j0 + i], w[0], f.grid[j0 + i + 1], w[1], 0, &mut po) {
            return Err(if flank.get() { RunFail::End(e, (j0 + i, j0 + i + 1)) } else { RunFail::Other(e) });
        }
        let n = po.centers.len();
        from.resize(n - 1, j0 + i);
        on.resize(n - 1, false);
        from.push(j0 + i + 1);
        on.push(true);
    }
    refuse_window_jump(f, k, &po.centers).map_err(|(e, a, b)| {
        // The stations the two centres read lie between.
        let lo = from.get(a).copied().unwrap_or(j0);
        let hi = match (from.get(b), on.get(b)) {
            (Some(&s), Some(true)) => s,
            (Some(&s), _) => (s + 1).min(j1),
            _ => j1,
        };
        RunFail::End(e, (lo, hi))
    })?;
    Ok(po)
}

/// The jump law over the walked centres (#7340): no two within half a
/// ball radius of axial travel make a [`steep`] step over their travel
/// along the cylinder. A refusal names the two centres (indices) it
/// read.
fn refuse_window_jump(f: &Field<'_>, k: usize, cs: &[Point3]) -> Result<(), (GenError, usize, usize)> {
    let read: Vec<(f64, f64, f64)> = cs
        .iter()
        .map(|&c| {
            let v = along(f, c);
            (v, f.rho(c), f.twist.phi(v))
        })
        .collect();
    for (i, &(v0, r0, p0)) in read.iter().enumerate() {
        for (j, &(v1, r1, p1)) in read.iter().enumerate().skip(i + 1) {
            // Travel along the cylinder is never less than along the
            // axis: no pair past here is within the window.
            if (v1 - v0).abs() > 0.5 * f.r {
                break;
            }
            let h = (r1 - r0).abs();
            if steep(f.r, h, travel(v1 - v0, p1 - p0, r0, r1)) {
                return Err((jump(f, k, h, cs[j]), i, j));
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
