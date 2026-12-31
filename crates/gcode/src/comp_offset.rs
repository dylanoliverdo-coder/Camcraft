//! Cutter-centre geometry of one G41/G42 span: offset lines and arcs, the corner joins and the gouge checks (#2223).
//! Provenance: plane offset geometry (parallel lines, concentric circles and their intersections) and the
//! start-up and cancel block behaviour of RS-274 / ISO 6983 controls as publicly described in general terms.
//!
//! The rules:
//! - The engage block (G41/G42) is a line from the uncompensated point to the point offset by the
//!   radius, perpendicular to the start of the first contour block. The cancel block (G40) is the
//!   mirror: from the point perpendicular to the end of the last contour block to its own end point.
//! - At radius 0 the centre path is the programmed path, element for element.
//! - A join that turns by no more than `TANGENT_EPS` is smooth: no corner element.
//! - An inside corner is the intersection of the two offset elements (no extra motion).
//! - An outside corner is an arc of the cutter radius about the programmed corner point, so the
//!   cutter stays at the radius from the part contour all the way around.
//! - An offset element that must run against its own direction, or an inside arc not larger than
//!   the radius, is a gouge and is refused by its line.

use camcraft_cl::cl::{CompSide, MoveKind};
use camcraft_geometry::geo2d::Point2;
use camcraft_geometry::geometry::Point3;

use crate::error::GcodeError;

/// Below this XY length (mm) a block has no XY motion.
const XY_EPS: f64 = 1e-9;
/// A trimmed element may run back by this much (mm) before it counts as reversed.
const REVERSE_EPS: f64 = 1e-7;
/// Two offset elements that miss by less than this (mm) still meet.
const MEET_TOL: f64 = 1e-6;
/// Below this cross product two unit tangents are parallel.
const PARALLEL_EPS: f64 = 1e-9;
/// A join that turns by no more than this (rad, about 0.06 degree) is smooth, and a join that
/// turns by no less than pi minus this is a cusp. NC words with three decimals put the ends of
/// a tangent join on small arcs up to a few 1e-4 rad apart.
const TANGENT_EPS: f64 = 1e-3;
/// Below this sum of curvatures (1/mm) the two elements of a cusp run back on the same curve.
const CURVE_EPS: f64 = 1e-9;

/// One programmed block (or one centre move): a line, or an XY arc with its centre and sense
/// (`true` = counter-clockwise, G3). Z runs linearly from `from.z` to `to.z`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Element {
    pub line: usize,
    pub kind: MoveKind,
    pub from: Point3,
    pub to: Point3,
    pub feed: Option<f64>,
    pub arc: Option<(Point2, bool)>,
    /// Whether the Z of the end is a machine place (#9060, `SectionBuilder::z_is_machine`).
    pub machine_z: bool,
}

impl Element {
    /// True when the block moves in XY.
    pub fn has_xy(&self) -> bool {
        self.arc.is_some() || len(sub(xy(self.to), xy(self.from))) > XY_EPS
    }

    fn at(&self, from: V, to: V, z0: f64, z1: f64) -> Element {
        Element { from: Point3::new(from.0, from.1, z0), to: Point3::new(to.0, to.1, z1), ..*self }
    }
}

type V = (f64, f64);

fn xy(p: Point3) -> V {
    (p.x, p.y)
}
fn sub(a: V, b: V) -> V {
    (a.0 - b.0, a.1 - b.1)
}
fn add(a: V, b: V) -> V {
    (a.0 + b.0, a.1 + b.1)
}
fn mul(a: V, k: f64) -> V {
    (a.0 * k, a.1 * k)
}
fn dot(a: V, b: V) -> f64 {
    a.0 * b.0 + a.1 * b.1
}
fn cross(a: V, b: V) -> f64 {
    a.0 * b.1 - a.1 * b.0
}
fn len(a: V) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: V) -> V {
    mul(a, 1.0 / len(a))
}
/// The left normal of a direction.
fn left(t: V) -> V {
    (-t.1, t.0)
}

/// The G-code word of a side.
pub(crate) fn side_code(side: CompSide) -> &'static str {
    match side {
        CompSide::Left => "G41",
        CompSide::Right => "G42",
    }
}

fn gouge(line: usize, message: String) -> GcodeError {
    GcodeError::CutterComp { line, message }
}

/// The offset of one programmed XY element.
#[derive(Clone, Copy, Debug)]
enum Geo {
    Line { d: V },
    /// Centre, offset radius, sense, start angle and sweep (> 0) of the programmed arc.
    Arc { c: V, r: f64, ccw: bool, a0: f64, sweep: f64 },
}

#[derive(Clone, Copy, Debug)]
struct Offset {
    geo: Geo,
    /// Offset start and end points.
    start: V,
    end: V,
    /// Programmed tangents at the start and the end.
    ts: V,
    te: V,
    /// Signed curvature of the programmed element (1/mm, > 0 counter-clockwise).
    k: f64,
}

impl Offset {
    fn of(e: &Element, side: CompSide, r: f64) -> Result<Offset, GcodeError> {
        let s = if side == CompSide::Left { 1.0 } else { -1.0 };
        let (p0, p1) = (xy(e.from), xy(e.to));
        let Some((c, ccw)) = e.arc else {
            let d = unit(sub(p1, p0));
            let n = mul(left(d), s * r);
            return Ok(Offset { geo: Geo::Line { d }, start: add(p0, n), end: add(p1, n), ts: d, te: d, k: 0.0 });
        };
        let c = (c.x, c.y);
        let (big_r, end_r) = (len(sub(p0, c)), len(sub(p1, c)));
        let toward = if ccw { s } else { -s };
        let off_r = big_r - toward * r;
        // The programmed end can lie off the circle of the start radius (within the arc
        // tolerance): the offset end is on the ray to it, at its own radius less the offset.
        let off_end = end_r - toward * r;
        if off_r.min(off_end) <= XY_EPS {
            return Err(gouge(
                e.line,
                format!(
                    "the arc radius {big_r} mm is not larger than the cutter radius {r} mm on the inside of the arc (gouge)"
                ),
            ));
        }
        let tangent = |p: V| {
            let rv = unit(sub(p, c));
            if ccw { left(rv) } else { mul(left(rv), -1.0) }
        };
        let (u0, u1) = (unit(sub(p0, c)), unit(sub(p1, c)));
        let a0 = u0.1.atan2(u0.0);
        let a1 = u1.1.atan2(u1.0);
        let raw = if ccw { a1 - a0 } else { a0 - a1 };
        let sweep = raw.rem_euclid(std::f64::consts::TAU);
        let sweep = if sweep <= 0.0 { std::f64::consts::TAU } else { sweep };
        Ok(Offset {
            geo: Geo::Arc { c, r: off_r, ccw, a0, sweep },
            start: add(c, mul(u0, off_r)),
            end: add(c, mul(u1, off_end)),
            ts: tangent(p0),
            te: tangent(p1),
            k: if ccw { 1.0 / big_r } else { -1.0 / big_r },
        })
    }

    /// Distance along the element from its offset start to `p` (mm, signed).
    fn param(&self, p: V) -> f64 {
        match self.geo {
            Geo::Line { d } => dot(sub(p, self.start), d),
            Geo::Arc { c, r, ccw, a0, sweep } => {
                let q = sub(p, c);
                let a = q.1.atan2(q.0);
                let signed = if ccw { a - a0 } else { a0 - a };
                let half = sweep / 2.0;
                let x = (signed - half + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
                (x + half) * r
            }
        }
    }

    /// The length of the offset element (mm).
    fn length(&self) -> f64 {
        match self.geo {
            Geo::Line { d } => dot(sub(self.end, self.start), d),
            Geo::Arc { r, sweep, .. } => r * sweep,
        }
    }
}

/// The points where two offset elements meet.
fn meet_points(a: &Offset, b: &Offset) -> Vec<V> {
    match (a.geo, b.geo) {
        (Geo::Line { d: d1 }, Geo::Line { d: d2 }) => {
            let den = cross(d1, d2);
            if den.abs() < PARALLEL_EPS {
                return Vec::new();
            }
            let t = cross(sub(b.start, a.start), d2) / den;
            vec![add(a.start, mul(d1, t))]
        }
        (Geo::Line { d }, Geo::Arc { c, r, .. }) => line_circle(a.start, d, c, r),
        (Geo::Arc { c, r, .. }, Geo::Line { d }) => line_circle(b.start, d, c, r),
        (Geo::Arc { c: c1, r: r1, .. }, Geo::Arc { c: c2, r: r2, .. }) => circle_circle(c1, r1, c2, r2),
    }
}

fn line_circle(p: V, d: V, c: V, r: f64) -> Vec<V> {
    let foot = add(p, mul(d, dot(sub(c, p), d)));
    let dist = len(sub(c, foot));
    if dist > r + MEET_TOL {
        return Vec::new();
    }
    let half = (r * r - dist * dist).max(0.0).sqrt();
    vec![add(foot, mul(d, half)), sub(foot, mul(d, half))]
}

fn circle_circle(c1: V, r1: f64, c2: V, r2: f64) -> Vec<V> {
    let dv = sub(c2, c1);
    let dl = len(dv);
    if dl < XY_EPS || dl > r1 + r2 + MEET_TOL || dl < (r1 - r2).abs() - MEET_TOL {
        return Vec::new();
    }
    let a = (r1 * r1 - r2 * r2 + dl * dl) / (2.0 * dl);
    let h = (r1 * r1 - a * a).max(0.0).sqrt();
    let u = unit(dv);
    let base = add(c1, mul(u, a));
    vec![add(base, mul(left(u), h)), sub(base, mul(left(u), h))]
}

/// One corner: the end of the first element, an optional join arc (centre, counter-clockwise),
/// and the start of the second element.
type Corner = (V, Option<(V, bool)>, V);

/// The turn at a join: `Some(true)` left, `Some(false)` right, `None` a straight reversal.
/// At a cusp the tangents are opposed and cannot tell the sense; the curvatures can. The path
/// turns left when the next element bends to the right of the last element run back.
fn turn_left(a: &Offset, b: &Offset) -> Option<bool> {
    let cr = cross(a.te, b.ts);
    let bend = a.k + b.k;
    let cusp = std::f64::consts::PI - cr.atan2(dot(a.te, b.ts)).abs() <= TANGENT_EPS;
    if cusp && bend.abs() > CURVE_EPS {
        return Some(bend < 0.0);
    }
    (cr.abs() > PARALLEL_EPS).then_some(cr > 0.0)
}

/// The corner between two consecutive XY elements that meet at `at`.
fn corner(side: CompSide, a: &Offset, b: &Offset, at: V, lines: (usize, usize)) -> Result<Corner, GcodeError> {
    if cross(a.te, b.ts).atan2(dot(a.te, b.ts)).abs() <= TANGENT_EPS {
        return Ok((a.end, None, b.start));
    }
    let inside = turn_left(a, b).is_some_and(|l| l == (side == CompSide::Left));
    if !inside {
        return Ok((a.end, Some((at, side == CompSide::Right)), b.start));
    }
    // An intersection on both elements trims both; the other one of a pair extends both.
    let off_either = |p: &V| a.param(*p) > a.length() + MEET_TOL || b.param(*p) < -MEET_TOL;
    let x = meet_points(a, b)
        .into_iter()
        .min_by(|p, q| off_either(p).cmp(&off_either(q)).then(len(sub(*p, at)).total_cmp(&len(sub(*q, at)))))
        .ok_or_else(|| {
            gouge(lines.1, format!("the offset paths of lines {} and {} do not meet on the inside corner (gouge)", lines.0, lines.1))
        })?;
    Ok((x, None, x))
}

/// Expand one span to cutter-centre moves: the engage line, the contour `body` (lines, XY
/// arcs and Z-only blocks) and the cancel line, for a cutter of radius `r` on `side`.
///
/// # Errors
/// Refuses by line an engage or cancel shorter than the radius, a span with no XY contour,
/// an inside arc not larger than the radius, and an offset element that reverses (gouge).
pub(crate) fn expand(side: CompSide, r: f64, engage: &Element, body: &[Element], cancel: Option<&Element>) -> Result<Vec<Element>, GcodeError> {
    for (e, code) in std::iter::once((engage, side_code(side))).chain(cancel.into_iter().map(|c| (c, "G40"))) {
        let l = len(sub(xy(e.to), xy(e.from)));
        if l < r - REVERSE_EPS {
            return Err(gouge(e.line, format!("the {code} block moves {l} mm in XY, shorter than the cutter radius {r} mm")));
        }
    }
    let offsets: Vec<(usize, Offset)> = body
        .iter()
        .enumerate()
        .filter(|(_, e)| e.has_xy())
        .map(|(i, e)| Offset::of(e, side, r).map(|o| (i, o)))
        .collect::<Result<_, _>>()?;
    let Some(&(first, first_off)) = offsets.first() else {
        return Err(gouge(cancel.map_or(engage.line, |c| c.line), format!("no contour block with XY motion between the {} block on line {} and the G40 block", side_code(side), engage.line)));
    };
    if r <= 0.0 {
        return Ok(std::iter::once(engage).chain(body).chain(cancel).copied().collect());
    }
    let mut out = Vec::with_capacity(body.len() * 2 + 2);
    let mut at = first_off.start;
    out.push(engage.at(xy(engage.from), at, engage.from.z, engage.to.z));
    let z_only = |out: &mut Vec<Element>, range: std::ops::Range<usize>, p: V| {
        for e in &body[range] {
            out.push(e.at(p, p, e.from.z, e.to.z));
        }
    };
    z_only(&mut out, 0..first, at);
    for (k, &(i, off)) in offsets.iter().enumerate() {
        let e = &body[i];
        let next = offsets.get(k + 1);
        let (end, join, next_start) = match next {
            Some(&(j, ref nxt)) => corner(side, &off, nxt, xy(e.to), (e.line, body[j].line))?,
            None => (off.end, None, off.end),
        };
        if off.param(end) < off.param(at) - REVERSE_EPS {
            return Err(gouge(
                e.line,
                format!("the segment is too short for the cutter radius {r} mm: the offset path reverses here (gouge)"),
            ));
        }
        out.push(e.at(at, end, e.from.z, e.to.z));
        if let Some((c, ccw)) = join {
            let arc = Element { arc: Some((Point2::new(c.0, c.1), ccw)), ..e.at(end, next_start, e.to.z, e.to.z) };
            out.push(arc);
        }
        let stop = next.map_or(body.len(), |&(j, _)| j);
        z_only(&mut out, i + 1..stop, next_start);
        at = next_start;
    }
    if let Some(cancel) = cancel {
        let z = out.last().map_or(engage.to.z, |m| m.to.z);
        out.push(cancel.at(at, xy(cancel.to), z, cancel.to.z));
    }
    Ok(out)
}
