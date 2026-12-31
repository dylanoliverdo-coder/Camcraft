//! Where a 3D Finish that leaves stock (#8072) stays off ground that its
//! tool fits: a groove or an inside corner that takes the real ball of
//! radius `r`, and not the ball grown by the allowance `s`. The pass then
//! keeps more than `s` there. That is right for the pass and no gouge, so
//! nothing convicts it; this reading names the place, for the finish that
//! comes after. It is a note: it changes no move and no verdict.
//!
//! From each column of the model where the pass keeps more than it should,
//! the real ball is set down: a push-out search moves it out of the facets
//! it cuts, deepest first. Where it comes to rest it touches the model. Such
//! a touch point is named when all of these hold:
//! - the tool can come down to that stand, inside the area and the bottom;
//! - the point is no higher than the top of the operation;
//! - the pattern cuts ground of that slope ([`cuts`]), so a pass that leaves
//!   nothing goes there;
//! - the point lies on the model's own facets, not on a lid over an opening;
//! - the ball grown by the allowance, set down on the same point from
//!   several sides and aimed at it again from each rest, comes to rest
//!   farther off than the gate below, or finds no rest;
//! - the finished path keeps more than `s` there, past the gate. The pass
//!   need not stand over the place: a slot that it stays out of is the case.
//!
//! The place that keeps the most is the one named, after a plain search of
//! the grown ball's stands about it (`plain`) finds none nearer than the gate
//! either; else the next place is asked, `PLAIN` times at most. What it keeps
//! is the distance to the nearest ball of this pass, read exactly. Only the
//! ball is read: not the shank, not the holder.
//!
//! So ground that is too tight for the tool itself is not named: no pass of
//! this tool cleans it, with an allowance or without.
//!
//! The gate: at a square inside corner of three faces the touch points of
//! the two balls lie `s` apart along each edge, which leaves up to
//! `s^2 / (r + s)` more at any part. That and the tolerance are not named.
//!
//! The model is read on a lattice of columns, seen from above, so a spot is
//! a place that was read, not the proof that it is the only one or the
//! worst one. A pocket under an overhang is not read.
//!
//! The ball also slides down from where it stands ([`Ground::settled`]),
//! and the points that it touches at the end are read too. So the wedge
//! point between leaning walls is found wherever the lattice falls.
//!
//! Between two walls that lean a little, pushes out of one facet at a time
//! take thousands of steps. So a push also solves the last three facets
//! together (`out_of`), which is one step for a wedge.
//!
//! Provenance: our own composition over this module's support questions; the
//! push-out search is the textbook alternating projection onto offset
//! half-spaces, and the step out of several at once is the textbook
//! least-norm solution of their active set. No vendor material consulted.

use crate::cl::Toolpath;
use crate::geo2d::{Point2, Region};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::grid::SupSet;
use super::leave::Leave;
use super::params::{Finish3DParams, FinishPattern, SPLIT_MZ, TOUCH_EPS};
use super::support::{build_sups, closest_pt_tri, column_clear, Sup};

#[path = "leave_tight_pass.rs"]
mod pass;
use pass::{columns, dist, Pass};
#[path = "leave_tight_plain.rs"]
mod plain;
#[path = "leave_tight_step.rs"]
mod step;
use step::{along, dot, out_of, Side};

/// Most pushes of one search: a ball that is not clear by then has no stand.
const MAX_PUSHES: usize = 96;
/// The pushes aim this far (mm) past touching, so a stand they reach is clear.
const AIM: f64 = 2.0e-6;
/// A ball this near (mm) to the model touches it.
const TOUCH: f64 = 1.0e-4;
/// Most steps of a slide down, and the least drop (mm) that is a step.
const SLIDES: usize = 40;
const SLID: f64 = 1.0e-3;
/// A ball sits on ground that it touches this straight under its centre.
const SITS: f64 = 0.9999;
/// How often the grown ball is aimed again at the point from where it rests.
const AIMS: usize = 8;
/// The first step of the walk toward the place, as a part of the way there,
/// and the most steps of one walk.
const WALK: f64 = 0.125;
const WALKS: usize = 48;
/// Two places that keep the same within this (mm) keep alike: the amount is
/// printed to 0.001. Places nearer than `APART` (mm) are one place.
const ALIKE: f64 = 5.0e-4;
const APART: f64 = 0.01;
/// The same amount, but for the noise of its arithmetic (mm).
const TIE: f64 = 1.0e-9;
/// Most places that the plain search is asked about. A guard of the loop
/// and no rule: the most that 4 080 jobs of the third review asked is 22.
const PLAIN: usize = 32;

/// One place that keeps more than the allowance: the model point that the
/// tool touches, and the stock between it and the nearest ball of the pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TightSpot {
    pub at: Point3,
    pub kept: f64,
    /// Another place that was read keeps as much.
    pub alike: bool,
}

/// Whether the operation cuts the whole of the ground that is shallow (or
/// steep). The patterns that cut chosen ground only (floors, creases, the
/// outline) cut neither as a whole: what they leave is not the allowance's
/// doing. Geodesic rings go down walls and do not read `waterlines`.
fn cuts(fp: &Finish3DParams, shallow: bool) -> bool {
    use FinishPattern::{Corner, Flat, Geodesic, Morph, Pencil, Project, Waterline};
    match fp.pattern {
        Flat | Pencil | Corner | Project => false,
        Waterline | Morph => !shallow,
        Geodesic => true,
        _ => shallow || fp.waterlines,
    }
}

/// The place of the finished `path` (upright, at its posted heights) that
/// keeps the most of those read, or `None`. `fp` is the operation as stated:
/// the real ball and heights. `area` is the region that holds the tool
/// centre, if one does. `facets` is what the pass was cut on; where that is
/// the model with lids over its openings, `own` is the model without them.
/// An allowance that prints as 0.000 mm is none.
pub fn tight_spot(facets: &[Triangle], own: Option<&[Triangle]>, path: &Toolpath, fp: &Finish3DParams, leave: Leave, area: Option<&Region>) -> Result<Option<TightSpot>, GenError> {
    read(facets, own, path, fp, leave, area, &crate::cancel::check_inner)
}

/// [`tight_spot`]; `tick` is asked before each column, before each row of
/// stands of the plain search and before a place is named. It ends the
/// reading: a cancelled reading names no place.
fn read(facets: &[Triangle], own: Option<&[Triangle]>, path: &Toolpath, fp: &Finish3DParams, leave: Leave, area: Option<&Region>, tick: &(dyn Fn() -> Result<(), GenError> + Sync)) -> Result<Option<TightSpot>, GenError> {
    let (r, s) = (fp.tool_diameter * 0.5, leave.mm());
    if s < ALIKE || !(cuts(fp, true) || cuts(fp, false)) {
        return Ok(None);
    }
    let enough = s + fp.tolerance + s * s / (r + s);
    let Some(pass) = Pass::of(path, r, r + enough) else { return Ok(None) };
    let top = facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
    let ground = Ground { sups: build_sups(facets, r + s), top: top + r + s, bottom: fp.bottom_z + r, area };
    let columns = columns(facets, &pass, r);
    let rows: Vec<&[(Point3, Point3)]> = columns.chunks(256).collect();
    // One row of columns, without the places within the gate of a stand of
    // the grown ball that the plain search found.
    let read_row = |row: &[(Point3, Point3)], stands: &[Point3]| {
        let mut found = Found::default();
        for &(q, n) in row {
            tick()?;
            if pass.kept(q, r, enough, enough) <= enough {
                continue;
            }
            let Some(c) = ground.stand(q, n, r) else { continue };
            // Where it stands, and where it comes to rest when it slides down.
            let low = ground.settled(c, r);
            let spots = |c: Point3| ground.touched(c, r, |shallow| cuts(fp, shallow)).into_iter().map(move |at| (at, c));
            for (at, c) in spots(c).chain(spots(low).filter(|_| low != c)) {
                let kept = pass.kept(at, r, enough, f64::INFINITY);
                if at.z > fp.top_z + TOUCH || kept <= enough || !found.asks(at, kept) || stands.iter().any(|g| dist(at, *g) <= r + enough) {
                    continue;
                }
                // A point of a lid is no ground. And where the grown ball gets too, the miss is the pattern's own.
                if own.is_none_or(|m| plain::on(m, at)) && ground.gap(at, c, r + s, enough - s) > enough - s {
                    found.take(at, kept);
                }
            }
        }
        Ok(found)
    };
    let mut parts = crate::parallel::map_parts(&rows, |row| read_row(row, &[]))?;
    let mut stands = Vec::new();
    for _ in 0..PLAIN {
        let all = parts.iter().fold(Found::default(), |mut all, part| {
            all.next = all.next.max(part.next);
            if let Some(t) = part.worst {
                all.take(t.at, t.kept);
            }
            all
        });
        let Some((t, k)) = all.worst.and_then(|t| Some((t, parts.iter().position(|part| part.worst.is_some_and(|w| w.at == t.at))?))) else { break };
        let (near, stand) = ground.plain(t.at, r + s, enough - s, tick)?;
        if near > enough - s {
            tick()?;
            return Ok(all.spot());
        }
        // The grown ball gets there: the row is read again without the
        // places that this stand of it reaches.
        stands.push(stand);
        parts[k] = read_row(rows[k], &stands)?;
    }
    Ok(None)
}

/// The place that keeps the most so far, and the most that another keeps.
/// A tie keeps the first.
#[derive(Default)]
struct Found {
    worst: Option<TightSpot>,
    next: f64,
}

impl Found {
    /// Whether a place that keeps `kept` can change the answer: it keeps
    /// more, or it is the first other place that keeps as much.
    fn asks(&self, at: Point3, kept: f64) -> bool {
        self.worst.is_none_or(|w| kept > w.kept + TIE || (kept >= w.kept - ALIKE && self.next < w.kept - ALIKE && dist(at, w.at) > APART))
    }

    /// The answer: the place, and whether another keeps as much.
    fn spot(&self) -> Option<TightSpot> {
        self.worst.map(|t| TightSpot { alike: self.next >= t.kept - ALIKE, ..t })
    }

    fn take(&mut self, at: Point3, kept: f64) {
        match self.worst {
            Some(w) if kept > w.kept + TIE => (self.worst, self.next) = (Some(TightSpot { at, kept, alike: false }), self.next.max(w.kept)),
            Some(w) if dist(at, w.at) > APART => self.next = self.next.max(kept),
            Some(_) => {}
            None => self.worst = Some(TightSpot { at, kept, alike: false }),
        }
    }
}

/// The model, and what holds a ball besides it.
struct Ground<'a> {
    sups: SupSet,
    /// A centre height above everything: the way down starts there.
    top: f64,
    /// The lowest centre height.
    bottom: f64,
    area: Option<&'a Region>,
}

impl Ground<'_> {
    /// The facets that a ball at `c` can meet.
    fn near(&self, c: Point3) -> impl Iterator<Item = &Sup> + '_ {
        self.sups.near(c.x, c.y).filter(move |f| c.x >= f.xmin && c.x <= f.xmax && c.y >= f.ymin && c.y <= f.ymax)
    }

    /// Where a ball of radius `rho` that starts on `q` comes to rest.
    fn stand(&self, q: Point3, n: Point3, rho: f64) -> Option<Point3> {
        self.rest(along(q, n, rho), rho)
    }

    /// Where a ball of radius `rho` with its centre at `c` comes to rest:
    /// pushed out of the facets it cuts, deepest first, and out of the two
    /// before it with the same step where that is the shorter way. `None`
    /// when it finds no rest, or one that the tool cannot come down to.
    fn rest(&self, mut c: Point3, rho: f64) -> Option<Point3> {
        let mut held: [Option<Side>; 2] = [None; 2];
        for _ in 0..MAX_PUSHES {
            c.z = c.z.max(self.bottom);
            let near = self.near(c).map(|f| closest_pt_tri(c, &f.tri)).map(|p| (dist(c, p), p)).min_by(|a, b| a.0.total_cmp(&b.0));
            match near {
                Some((d, p)) if d < rho - TOUCH_EPS => {
                    if d <= TOUCH_EPS {
                        return None; // the centre stands in the facet: no side to push to
                    }
                    let n = Point3::new((c.x - p.x) / d, (c.y - p.y) / d, (c.z - p.z) / d);
                    let side = (n, dot(n, p) + rho + AIM);
                    c = out_of(c, side, held);
                    held = [Some(side), held[0]];
                }
                _ => {
                    let open = self.area.is_none_or(|a| a.contains(Point2::new(c.x, c.y)));
                    return (open && column_clear(c.x, c.y, c.z, self.top, rho - TOUCH_EPS, &self.sups)).then_some(c);
                }
            }
        }
        None
    }

    /// Where the ball that rests at `c` ends when it slides down the model:
    /// it is lowered by a step and comes to rest again, with smaller steps
    /// when it gets no lower. Between leaning walls that is the wedge point,
    /// which no column of the lattice need stand under.
    ///
    /// Only a ball that leans on steep ground slides, and not one that has
    /// ground straight under it: a ball on a floor or on a gentle slope
    /// stays, and the lattice reads such ground closely enough.
    fn settled(&self, mut c: Point3, rho: f64) -> Point3 {
        let rise = |p: Point3| (c.z - p.z) / dist(c, p);
        let (mut leans, mut sits) = (false, false);
        for p in self.near(c).map(|f| closest_pt_tri(c, &f.tri)).filter(|p| dist(c, *p) <= rho + TOUCH) {
            (leans, sits) = (leans || rise(p) < SPLIT_MZ, sits || rise(p) > SITS);
        }
        let mut step = if leans && !sits { rho * 0.5 } else { 0.0 };
        for _ in 0..SLIDES {
            if step < SLID {
                break;
            }
            match self.rest(Point3::new(c.x, c.y, c.z - step), rho).filter(|low| low.z < c.z - SLID) {
                Some(low) => c = low,
                None => step *= 0.25,
            }
        }
        c
    }

    /// The points that the ball of radius `r` at `c` touches, on ground that
    /// `cut` takes (asked: is it shallow).
    fn touched(&self, c: Point3, r: f64, cut: impl Fn(bool) -> bool) -> Vec<Point3> {
        let mut out: Vec<Point3> = Vec::new();
        for p in self.near(c).map(|f| closest_pt_tri(c, &f.tri)) {
            let d = dist(c, p);
            if d <= r + TOUCH && cut((c.z - p.z) / d >= SPLIT_MZ) && !out.iter().any(|o| dist(*o, p) < TOUCH) {
                out.push(p);
            }
        }
        out
    }

    /// How near a ball of radius `rho` comes to the point `p` that a smaller
    /// one at `c` touches; endless when it finds no rest there. One search
    /// finds the rest nearest to its start, not to `p`. So the ball starts
    /// on `p` toward `c`, straight up, and along each facet of `p`, and from
    /// each rest it is set on `p` again toward that rest, while that brings
    /// it nearer. Then the nearest rest walks toward `p` in short steps, each
    /// one pushed out again: in a slot that gets wider the ball comes
    /// nearest from the wide side. A gap of `fits` or less ends the search.
    fn gap(&self, p: Point3, c: Point3, rho: f64, fits: f64) -> f64 {
        let (mut best, mut at) = self.aimed(p, c, rho, fits);
        let mut step = WALK;
        for _ in 0..WALKS {
            let Some(g) = at.filter(|_| best > fits && step > WALK / 64.0) else { break };
            let to = Point3::new(g.x + (p.x - g.x) * step, g.y + (p.y - g.y) * step, g.z + (p.z - g.z) * step);
            match self.rest(to, rho).map(|h| (dist(h, p) - rho, h)) {
                Some((d, h)) if d < best - 1.0e-6 => (best, at) = (d, Some(h)),
                _ => step *= 0.5,
            }
        }
        best
    }

    /// The first part of [`Self::gap`], before the walk: the nearest rest of
    /// the ball that is set on `p` from each side, and how near it is.
    fn aimed(&self, p: Point3, c: Point3, rho: f64, fits: f64) -> (f64, Option<Point3>) {
        let l = dist(c, p);
        let mut starts = vec![Point3::new((c.x - p.x) / l, (c.y - p.y) / l, (c.z - p.z) / l), Point3::new(0.0, 0.0, 1.0)];
        starts.extend(self.near(p).filter(|f| f.m.is_finite() && dist(closest_pt_tri(p, &f.tri), p) < TOUCH).map(|f| f.m));
        let (mut best, mut at) = (f64::INFINITY, None);
        for (k, &start) in starts.iter().enumerate() {
            if starts.iter().take(k).any(|o| dot(*o, start) > 1.0 - 1.0e-9) {
                continue;
            }
            let (mut n, mut last) = (start, f64::INFINITY);
            for _ in 0..AIMS {
                let Some(g) = self.rest(along(p, n, rho), rho) else { break };
                let d = dist(g, p);
                if d - rho < best {
                    (best, at) = (d - rho, Some(g));
                }
                if best <= fits {
                    return (best, at);
                }
                if d - rho > last - 1.0e-6 || d <= 0.0 {
                    break;
                }
                (n, last) = (Point3::new((g.x - p.x) / d, (g.y - p.y) / d, (g.z - p.z) / d), d - rho);
            }
        }
        (best, at)
    }
}

#[cfg(test)]
#[path = "leave_tight_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "leave_tight_pins.rs"]
mod pins;
