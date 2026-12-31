//! The fit of a blended lap (#8184): never nearer a part wall than the fit of
//! the sharp lap, each wall edge by itself ([`Walls`], #8831). The one fit of
//! the whole blended lap comes first (off the turns it takes the sharp lap as
//! the sharp fit does); where an arc of it runs from a blend over a short
//! sharp stretch and bows past the sharp lap, the fit piece by piece between
//! the joints of the blends and the sharp lap; where that comes nearer too,
//! that fit with each arc that does so on its chords, then the one fit with
//! each such arc fitted again by itself ([`mended`]); where all come nearer,
//! or the sharp lap has no fit to measure, the blend is refused. Each fit is measured as the
//! path emits it: each arc about its centre on the lattice of the path
//! (`camcraft_cl::cl::lattice`), at the radius of its start and at that of
//! its end, the nearer of the two.
//! Provenance: the distance of a segment to an arc from the foot of the
//! centre on the segment's line and the end points, as in O'Rourke,
//! "Computational Geometry in C" (2nd ed., 1998), ch. 7; no vendor material
//! consulted.

use std::f64::consts::TAU;

use super::{Carry, ContourRefusal, fit_run};
use crate::finish::BLEND_CUTS_WALL;
use crate::fit::{FitArc, FitPart, fit_lap};
use crate::verdict::{Refusal, Stage};
use crate::{Point2, Selection};

/// Two distances of the measure this near are one (mm): the round-off of the
/// arc evaluation, far under the lattice of the geometry.
const ROUND_OFF: f64 = 1e-10;

/// How much nearer (mm) an arc can come than its fit by the way the path
/// emits it: its centre moves to the lattice by up to 0.71e-6 (half a step in
/// X and in Y), and with it each of its two radii by up to as much.
const EMITTED: f64 = 1.5e-6;

/// The parts of a fitted lap, or the refusal of the fit.
type Fitted = Result<Vec<FitPart>, ContourRefusal>;

/// The part walls with one floor each (#8831): how near (mm) the fit of a
/// blended lap may come to that edge.
pub(super) struct Walls<'a> {
    edges: &'a [(Point2, Point2)],
    floors: Vec<f64>,
}

impl<'a> Walls<'a> {
    /// The floors that the fitted `sharp` lap sets, each part as emitted: its
    /// own distance to each edge. An edge that the sharp lap stays farther off
    /// than the tool radius `reach` (an island beside the lap, an edge in a
    /// corner that the tool does not get into) has the radius as its floor,
    /// for a blend may move toward it. Each floor has the allowance of
    /// [`EMITTED`], for a blend arc has a centre that the sharp lap has not;
    /// with none, blends of a plain square would run on chords. No floor is
    /// under the least distance of the whole sharp lap.
    fn of(edges: &'a [(Point2, Point2)], sharp: &[FitPart], reach: f64) -> Self {
        let near: Vec<f64> = edges.iter().map(|e| nearest_emitted(sharp, e)).collect();
        let least = near.iter().copied().fold(f64::INFINITY, f64::min);
        Walls { edges, floors: near.into_iter().map(|d| (d.min(reach) - EMITTED).max(least - ROUND_OFF)).collect() }
    }

    /// True when the `parts`, as emitted, come no nearer to any edge than its floor.
    fn clear(&self, parts: &[FitPart]) -> bool {
        self.edges.iter().zip(&self.floors).all(|(e, floor)| nearest_emitted(parts, e) >= *floor)
    }
}

/// The fit of the blended lap `run` of lap `k`, with its `joints`, no nearer
/// to each edge of the `walls` (the segments of the selection) than the fit
/// of its `sharp` lap, or than the tool radius `reach` ([`Walls::of`]).
pub(super) fn blended_fit(c: &mut Carry, run: &[(Point2, f64)], sharp: &[(Point2, f64)], joints: &[usize], (edges, reach): (&[(Point2, Point2)], f64), k: usize) -> Fitted {
    let trial = |r: &[(Point2, f64)]| fit_lap(r).ok().and_then(|v| v.out().cloned());
    let refuse = |fix: &'static str| {
        let at = joints.first().and_then(|&j| run.get(j)).or(run.first()).map(|q| q.0);
        let r = Refusal::new(Stage::Finish, BLEND_CUTS_WALL).fix(fix);
        ContourRefusal::from(match at {
            Some(at) => r.at(at),
            None => r,
        })
    };
    // With no fit of the sharp lap there is no distance to hold the blend to.
    let Some(sharp_fit) = trial(sharp) else {
        return Err(refuse("the sharp lap has no fit to measure the blended lap against; turn the turning-point blends off"));
    };
    let walls = Walls::of(edges, &sharp_fit, reach);
    let one = |c: &mut Carry| fit_run(c, run, "the lap", k, fit_lap);
    let pieces = |c: &mut Carry| fit_pieces(c, run, joints, k);
    // An arc of the pieces that still comes nearer runs on its chords.
    let lined = |c: &mut Carry| pieces(c).map(|p| mended(run, p, &walls, |i, j| chords(&run[i..=j])));
    // The one fit, with only the arc that comes nearer fitted again between
    // the joints in its own span, and on its chords where that does too.
    let again = |c: &mut Carry| {
        let parts = one(c)?;
        Ok(mended(run, parts, &walls, |i, j| {
            let (span, inner) = (&run[i..=j], joints.iter().filter(|&&q| q > i && q < j).map(|q| q - i).collect::<Vec<_>>());
            match fit_pieces(&mut Carry::default(), span, &inner, k) {
                Ok(p) => mended(span, p, &walls, |a, b| chords(&span[a..=b])),
                Err(_) => chords(span),
            }
        }))
    };
    let tries: [&dyn Fn(&mut Carry) -> Fitted; 4] = [&one, &pieces, &lined, &again];
    for fit in tries {
        if fit(&mut Carry::default()).is_ok_and(|p| walls.clear(&p)) {
            return fit(c);
        }
    }
    Err(refuse("the fitted lap, as the path emits it, would come nearer the wall than the sharp lap; try another blend radius"))
}

/// The fit of the lap `run`, piece by piece between its `joints`; with
/// none, the one fit of the whole run.
fn fit_pieces(c: &mut Carry, run: &[(Point2, f64)], joints: &[usize], k: usize) -> Fitted {
    let inner: Vec<usize> = joints.iter().copied().filter(|&j| j > 0 && j + 1 < run.len()).collect();
    if inner.is_empty() {
        return fit_run(c, run, "the lap", k, fit_lap);
    }
    let (mut parts, mut a) = (Vec::new(), 0);
    for j in inner.into_iter().chain([run.len() - 1]) {
        if j > a {
            parts.extend(fit_run(c, &run[a..=j], "the lap", k, fit_lap)?);
            a = j;
        }
    }
    Ok(parts)
}

/// The chords of the run `r`, its points in turn, as lines.
fn chords(r: &[(Point2, f64)]) -> Vec<FitPart> {
    r.windows(2).filter(|w| w[0].0 != w[1].0).map(|w| FitPart::Line(w[0].0, w[1].0)).collect()
}

/// The `parts` of a fit of the run `r`, each arc that is not clear of the
/// `walls` as `refit` gives its span (the first and the last point of it in
/// the run). The other parts stay as they are: at a round of the lap area
/// the arc that the sharp lap runs there too can set the least distance of the
/// lap, and the chords, or a fit from another start, come up to 1e-6 mm
/// nearer than it (#8831).
/// A run whose parts do not start and end on its points in turn comes back
/// on its chords.
fn mended(r: &[(Point2, f64)], parts: Vec<FitPart>, walls: &Walls<'_>, refit: impl Fn(usize, usize) -> Vec<FitPart>) -> Vec<FitPart> {
    let (mut out, mut i) = (Vec::with_capacity(parts.len()), 0);
    for part in parts {
        let end = r.iter().enumerate().skip(i + 1).find(|(_, q)| q.0 == part.to()).map(|(j, _)| j);
        let Some(j) = end.filter(|_| r[i].0 == part.from()) else { return chords(r) };
        if part.arc().is_none() || walls.clear(std::slice::from_ref(&part)) {
            out.push(part);
        } else {
            out.extend(refit(i, j));
        }
        i = j;
    }
    if i + 1 == r.len() { out } else { chords(r) }
}

/// The segments of the chains of the `selection`: the part walls.
pub(super) fn wall_edges(selection: &Selection) -> Vec<(Point2, Point2)> {
    let chain = |ch: &crate::selection::Chain| {
        let p = ch.points().to_vec();
        let n = if ch.is_closed() { p.len() } else { p.len().saturating_sub(1) };
        (0..n).map(move |i| (p[i], p[(i + 1) % p.len()]))
    };
    selection.chains().iter().flat_map(chain).collect()
}

/// The least distance (mm) of the `parts` to the `edges`: exact for lines
/// and for the arcs of the fit (the measure that the emitted one is held to).
#[cfg(test)]
pub(super) fn nearest(parts: &[FitPart], edges: &[(Point2, Point2)]) -> f64 {
    let part = |f: &FitPart| {
        let to = |&(c, d): &(Point2, Point2)| match f.arc() {
            Some(a) => arc_seg(&Circ::of(&a), c, d),
            None => seg_seg(f.from(), f.to(), c, d),
        };
        edges.iter().map(to).fold(f64::INFINITY, f64::min)
    };
    parts.iter().map(part).fold(f64::INFINITY, f64::min)
}

/// The lattice (mm) of the arc centres of a path: `camcraft_cl::cl::lattice`,
/// which `Move::with_arc` applies to each centre it emits.
fn lattice(v: f64) -> f64 {
    if v.is_finite() { (v * 1e6).round() / 1e6 } else { v }
}

/// The chord (mm) under which the path emits an arc of at most a half turn
/// as its line: `camcraft_cl::cl::ARC_FLOOR_CHORD`.
const ARC_FLOOR_CHORD: f64 = 0.001;

/// The least distance (mm) of the `parts` to the edge `e` as the path emits
/// them: a line as it is; an arc about its centre on the lattice, from its
/// start to its end, at the radius of its start and at that of its end (a
/// control may run either), the nearer; an arc under the chord floor also
/// as its line. Exact for each of these.
fn nearest_emitted(parts: &[FitPart], e: &(Point2, Point2)) -> f64 {
    let part = |f: &FitPart| {
        let line = || seg_seg(f.from(), f.to(), e.0, e.1);
        let Some(a) = f.arc() else {
            return line();
        };
        let circs = Circ::emitted(&a);
        let short = a.sweep().abs() <= std::f64::consts::PI && dist(a.from(), a.to()) < ARC_FLOOR_CHORD;
        let arcs = circs.iter().map(|k| arc_seg(k, e.0, e.1)).fold(f64::INFINITY, f64::min);
        if short || circs.is_empty() { arcs.min(line()) } else { arcs }
    };
    parts.iter().map(part).fold(f64::INFINITY, f64::min)
}

/// An arc to measure: its centre, radius, start angle, signed sweep and ends.
struct Circ {
    o: Point2,
    r: f64,
    a0: f64,
    sw: f64,
    from: Point2,
    to: Point2,
}

impl Circ {
    /// The arc of the fit itself.
    #[cfg(test)]
    fn of(a: &FitArc) -> Self {
        Circ { o: a.centre(), r: a.radius(), a0: a.start_angle(), sw: a.sweep(), from: a.from(), to: a.to() }
    }

    /// The arc as the path emits it: its centre on the lattice, the sweep
    /// from its start to its end about that centre in its sense, at the
    /// radius of its start and at that of its end.
    fn emitted(a: &FitArc) -> Vec<Self> {
        let o = Point2::new(lattice(a.centre().x), lattice(a.centre().y));
        let (from, to) = (a.from(), a.to());
        let (a0, a1) = ((from.y - o.y).atan2(from.x - o.x), (to.y - o.y).atan2(to.x - o.x));
        let mut sw = if a.ccw() { (a1 - a0).rem_euclid(TAU) } else { -(a0 - a1).rem_euclid(TAU) };
        if sw == 0.0 {
            sw = if a.ccw() { TAU } else { -TAU };
        }
        [dist(from, o), dist(to, o)].into_iter().filter(|r| *r > 0.0 && r.is_finite()).map(|r| Circ { o, r, a0, sw, from, to }).collect()
    }
}

fn sub(a: Point2, b: Point2) -> Point2 {
    Point2::new(a.x - b.x, a.y - b.y)
}

fn cross(a: Point2, b: Point2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// The parameter of the foot of `q` on the line of `a b` (0 at `a`, 1 at `b`).
fn foot(q: Point2, a: Point2, b: Point2) -> f64 {
    let (d, w) = (sub(b, a), sub(q, a));
    let n = d.x * d.x + d.y * d.y;
    if n > 0.0 { (w.x * d.x + w.y * d.y) / n } else { 0.0 }
}

/// The parameter (0 to 1) of the nearest point of the segment `a b` to `q`.
fn param(q: Point2, a: Point2, b: Point2) -> f64 {
    foot(q, a, b).clamp(0.0, 1.0)
}

fn at(a: Point2, b: Point2, t: f64) -> Point2 {
    Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn pt_seg(q: Point2, a: Point2, b: Point2) -> f64 {
    dist(q, at(a, b, param(q, a, b)))
}

fn seg_seg(a: Point2, b: Point2, c: Point2, d: Point2) -> f64 {
    let (d1, d2) = (cross(sub(b, a), sub(c, a)), cross(sub(b, a), sub(d, a)));
    let (d3, d4) = (cross(sub(d, c), sub(a, c)), cross(sub(d, c), sub(b, c)));
    if (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0) && d1 * d2 * d3 * d4 != 0.0 {
        return 0.0;
    }
    pt_seg(a, c, d).min(pt_seg(b, c, d)).min(pt_seg(c, a, b)).min(pt_seg(d, a, b))
}

/// True when the direction of `q` from the centre lies in the sweep.
fn in_sweep(a: &Circ, q: Point2) -> bool {
    let t = (q.y - a.o.y).atan2(q.x - a.o.x);
    let s = a.sw;
    if s > 0.0 { (t - a.a0).rem_euclid(TAU) <= s } else { (a.a0 - t).rem_euclid(TAU) <= -s }
}

/// The distance of `q` to the arc: radial in the sweep, else to the nearer
/// end. The ends count in the sweep too: on an emitted arc they may sit
/// off its radius.
fn pt_arc(q: Point2, a: &Circ) -> f64 {
    let ends = dist(q, a.from).min(dist(q, a.to));
    if in_sweep(a, q) && dist(q, a.o) > 0.0 { (dist(q, a.o) - a.r).abs().min(ends) } else { ends }
}

fn arc_seg(a: &Circ, c: Point2, d: Point2) -> f64 {
    let (o, r) = (a.o, a.r);
    // A crossing of the segment and the arc.
    let (e, f) = (sub(d, c), sub(c, o));
    let (qa, qb, qc) = (e.x * e.x + e.y * e.y, 2.0 * (f.x * e.x + f.y * e.y), f.x * f.x + f.y * f.y - r * r);
    let disc = qb * qb - 4.0 * qa * qc;
    if qa > 0.0 && disc >= 0.0 {
        for t in [(-qb - disc.sqrt()) / (2.0 * qa), (-qb + disc.sqrt()) / (2.0 * qa)] {
            if (0.0..=1.0).contains(&t) && in_sweep(a, at(c, d, t)) {
                return 0.0;
            }
        }
    }
    let ends = pt_arc(c, a).min(pt_arc(d, a)).min(pt_seg(a.from, c, d)).min(pt_seg(a.to, c, d));
    // The inner case: the arc point on the normal of the segment through the
    // centre, when the foot of the centre falls inside the segment.
    let t = foot(o, c, d);
    let g = at(c, d, t);
    let (h, toward) = (dist(g, o), sub(g, o));
    if (0.0..=1.0).contains(&t) && h > 0.0 {
        let p = Point2::new(o.x + toward.x * r / h, o.y + toward.y * r / h);
        if in_sweep(a, p) {
            return ends.min((h - r).abs());
        }
    }
    ends
}

#[cfg(test)]
mod tests;
