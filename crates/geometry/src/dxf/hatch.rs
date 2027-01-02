//! The boundary paths of a HATCH, kept beside the drawing (#10168).
//! Provenance: the HATCH group codes and boundary path data of Autodesk's published DXF Reference
//! (format only); the ellipse in its parametric form; our own implementation.
//!
//! A HATCH is skipped: it is a fill, not a contour. But its boundary can be the only outline of a
//! part, so the reader keeps it, and side Auto asks where it matters (`sketch_hatch`). A boundary
//! that cannot be read never refuses the drawing. It is kept as unread, and Auto then asks.
use super::curve_fit::Curve;
use super::entities::{coordinate, layer_name, segment};
use super::insert_place::Affine;
use super::nurbs::Nurbs;
use super::pairs::{Pairs, Record, integer, number};
use super::types::State;
use crate::drawing::{HatchVertex, LayeredEntity, SkippedHatch};
use crate::geo2d::Point2;
use std::f64::consts::{FRAC_PI_2, TAU};

const KIND: &str = "HATCH";
/// The chords of a full turn of an ellipse, and of an arc under an unequal scale.
const TURN_CHORDS: f64 = 720.0;
/// The chords of one span of a spline edge.
const SPAN_CHORDS: usize = 128;
/// Edges join in their file order. A wider step between two edges, as a part of the size of the
/// path, means that the order was not understood: the path is then kept as its bounding box.
const JOIN_PART: f64 = 1e-3;

type Path = Vec<HatchVertex>;

/// Keep the layer and the boundary of the HATCH `record`. A HATCH in paper space is no part of
/// the model, so only its count is kept.
pub(super) fn keep(record: Record<'_>, state: &mut State) {
    if record.integer(67, 0).is_ok_and(|space| space != 0) {
        return;
    }
    let layer = match record.field(8) {
        Ok(name) => name.unwrap_or("0"),
        Err(_) => "?",
    };
    let layer = if layer_name(layer, KIND).is_ok() { layer } else { "?" };
    let paths = read(record, state.hatch_room);
    push(state, SkippedHatch { layer: layer.into(), paths });
}

/// Add `hatch` while the drawing has room. Without room, the drawing gets one unread boundary
/// at its end ([`finish`]), so that nothing is dropped without a word.
fn push(state: &mut State, hatch: SkippedHatch) {
    match state.hatch_room.checked_sub(hatch.cost()) {
        Some(room) => {
            state.hatch_room = room;
            state.doc.summary.hatches.push(hatch);
        }
        None => {
            state.hatch_over.get_or_insert(hatch.layer);
        }
    }
}

/// Add the unread boundary of the hatches that had no room. Call it once, at the end of the file.
pub(super) fn finish(state: &mut State) {
    if let Some(layer) = state.hatch_over.take() {
        state.doc.summary.hatches.push(SkippedHatch { layer, paths: None });
    }
}

/// Add `hatch` of a block body as an INSERT on `layer` places it by `m`.
pub(super) fn place(state: &mut State, m: &Affine, hatch: &SkippedHatch, layer: &str) {
    let layer = if hatch.layer == "0" { layer } else { &hatch.layer };
    let paths = hatch.paths.as_ref().and_then(|paths| {
        // Do not make a copy that has no room.
        (hatch.cost() <= state.hatch_room).then_some(())?;
        let mut room = state.hatch_room;
        let mut copy = |path: &Path| {
            let path = placed(m, path, room)?;
            room = room.checked_sub(path.len())?;
            Some(path)
        };
        paths.iter().map(&mut copy).collect()
    });
    push(state, SkippedHatch { layer: layer.into(), paths });
}

fn placed(m: &Affine, path: &[HatchVertex], room: usize) -> Option<Path> {
    let map = |v: &HatchVertex, turn: f64| Some(HatchVertex { at: m.point(v.at, KIND).ok()?, bulge: v.bulge * turn });
    let out = match m.similarity() {
        Some(turn) => path.iter().map(|v| map(v, turn)).collect::<Option<Path>>()?,
        // An unequal scale makes an ellipse of an arc.
        None => chords(path, room)?.iter().map(|v| map(v, 1.0)).collect::<Option<Path>>()?,
    };
    usable(out)
}

/// `path` with short chords in the place of its arcs, of at most `room` vertices.
fn chords(path: &[HatchVertex], room: usize) -> Option<Path> {
    let mut out = Path::new();
    for (i, v) in path.iter().enumerate() {
        out.push(line(v.at));
        let next = path.get(i + 1).or(path.first())?;
        if let crate::drawing::Entity2D::Arc { center, radius, start_angle, sweep_angle } = segment(v.at, next.at, v.bulge, KIND).ok()? {
            let steps = (sweep_angle.abs() / TAU * TURN_CHORDS).ceil().max(1.0) as usize;
            (out.len() + steps <= room).then_some(())?;
            out.extend((1..steps).map(|k| line(on_circle(center, radius, start_angle + sweep_angle * k as f64 / steps as f64))));
        }
    }
    Some(out)
}

fn line(at: Point2) -> HatchVertex {
    HatchVertex { at, bulge: 0.0 }
}

fn on_circle(c: Point2, r: f64, angle: f64) -> Point2 {
    Point2::new(c.x + r * angle.cos(), c.y + r * angle.sin())
}

/// The path without repeated vertices; `None` when a piece of it cannot be represented.
fn usable(path: Path) -> Option<Path> {
    let mut out = Path::with_capacity(path.len());
    for (i, v) in path.iter().enumerate() {
        // The piece to an equal vertex has no length.
        if path.get(i + 1).or(path.first())?.at != v.at {
            out.push(*v);
        }
    }
    let whole = |(i, v): (usize, &HatchVertex)| out.get(i + 1).or(out.first()).is_some_and(|next| segment(v.at, next.at, v.bulge, KIND).is_ok());
    (out.len() >= 2 && out.iter().enumerate().all(whole)).then_some(out)
}

/// The group pairs of a HATCH in their order. `None` is a boundary that is not as the DXF
/// Reference says.
struct Walk<'a>(Pairs<'a>);

impl<'a> Walk<'a> {
    fn peek(&self) -> Option<u16> {
        let mut ahead = self.0;
        Some(ahead.next().ok()??.code)
    }

    fn take(&mut self, code: u16) -> Option<&'a str> {
        let pair = self.0.next().ok()??;
        (pair.code == code).then_some(pair.value)
    }

    fn number(&mut self, code: u16) -> Option<f64> {
        number(self.take(code)?, KIND).ok()
    }

    fn integer(&mut self, code: u16) -> Option<i32> {
        integer(self.take(code)?, KIND).ok()
    }

    fn point(&mut self, x: u16, y: u16) -> Option<Point2> {
        Some(Point2::new(coordinate(self.number(x)?, KIND).ok()?, coordinate(self.number(y)?, KIND).ok()?))
    }

    /// Go to the next `code` in the same path. A path starts at 92, and the style (75), the
    /// pattern (76) or the seed points (98) end the boundary data. Before the count of the paths
    /// (91), 92 is the size of a proxy graphic.
    fn seek(&mut self, code: u16) -> Option<()> {
        loop {
            match self.peek()? {
                c if c == code => return Some(()),
                92 if code != 91 => return None,
                75 | 76 | 98 => return None,
                _ => self.0.next().ok()?,
            };
        }
    }
}

/// The boundary paths of `record` in the drawing plane, of at most `room` vertices.
fn read(record: Record<'_>, room: usize) -> Option<Vec<Path>> {
    let extrusion = [(210, 0.0), (220, 0.0), (230, 1.0)].map(|(code, usual)| record.number(code, Some(usual)).ok());
    let mirrored = match extrusion {
        [Some(0.0), Some(0.0), Some(z)] if z != 0.0 => z < 0.0,
        _ => return None,
    };
    let mut walk = Walk(record.pairs());
    walk.seek(91)?;
    let count = walk.integer(91)?;
    let (mut left, mut out) = (room, Vec::new());
    for _ in 0..count {
        walk.seek(92)?;
        let flags = walk.integer(92)?;
        let path = if flags & 2 != 0 { polyline(&mut walk, left)? } else { edges(&mut walk, left)? };
        left = left.checked_sub(path.len())?;
        // The box round a text (8) is no outline.
        if flags & 8 != 0 {
            continue;
        }
        let mut path = usable(path)?;
        if mirrored {
            // Extrusion along -Z: the X axis of the entity runs along -X (arbitrary axis rule).
            for v in &mut path {
                *v = HatchVertex { at: Point2::new(-v.at.x, v.at.y), bulge: -v.bulge };
            }
        }
        out.push(path);
    }
    // A HATCH has a boundary. One without a path is not understood.
    (count > 0).then_some(out)
}

fn polyline(walk: &mut Walk<'_>, room: usize) -> Option<Path> {
    walk.integer(72)?;
    walk.integer(73)?;
    let count = usize::try_from(walk.integer(93)?).ok().filter(|n| *n <= room)?;
    let mut path = Path::new();
    for _ in 0..count {
        let at = walk.point(10, 20)?;
        let bulge = if walk.peek() == Some(42) { walk.number(42)? } else { 0.0 };
        path.push(HatchVertex { at, bulge });
    }
    Some(path)
}

/// The edges of a path, joined end to end.
fn edges(walk: &mut Walk<'_>, room: usize) -> Option<Path> {
    let count = walk.integer(93)?;
    let (mut left, mut runs) = (room, Vec::new());
    for _ in 0..count {
        walk.seek(72)?;
        let run = match walk.integer(72)? {
            1 => vec![line(walk.point(10, 20)?), line(walk.point(11, 21)?)],
            2 => arc(walk)?,
            3 => ellipse(walk)?,
            4 => spline(walk, left)?,
            _ => return None,
        };
        left = left.checked_sub(run.len())?;
        if run.iter().any(|v| v.at != run[0].at) {
            runs.push(run);
        }
    }
    join(runs)
}

/// The start and the turn, in degrees, of the angles of an arc or ellipse edge. A clockwise edge
/// (group 73 is 0) has its angles measured clockwise.
fn angles(walk: &mut Walk<'_>) -> Option<(f64, f64)> {
    let (a, b) = (walk.number(50)?, walk.number(51)?);
    let (a, b) = if walk.integer(73)? == 0 { (-b, -a) } else { (a, b) };
    let sweep = if (b - a).abs() >= 360.0 - 1e-6 { 360.0 } else { (b - a).rem_euclid(360.0) };
    (sweep > 0.0).then_some((a.rem_euclid(360.0), sweep))
}

fn arc(walk: &mut Walk<'_>) -> Option<Path> {
    let c = walk.point(10, 20)?;
    let r = walk.number(40).filter(|r| *r > 0.0)?;
    let (start, sweep) = angles(walk)?;
    let (start, sweep) = (start.to_radians(), sweep.to_radians());
    let pieces = (sweep / FRAC_PI_2).ceil().clamp(1.0, 4.0);
    let bulge = (sweep / pieces / 4.0).tan();
    let mut run: Path = (0..=pieces as usize).map(|k| HatchVertex { at: on_circle(c, r, start + sweep * k as f64 / pieces), bulge }).collect();
    // The end of a full turn is its start, without the rounding of the sine.
    let end = if sweep == TAU { run.first()?.at } else { run.last()?.at };
    *run.last_mut()? = line(end);
    Some(run)
}

fn ellipse(walk: &mut Walk<'_>) -> Option<Path> {
    let (c, m) = (walk.point(10, 20)?, walk.point(11, 21)?);
    let ratio = walk.number(40).filter(|r| *r > 0.0)?;
    let (start, sweep) = angles(walk)?;
    // The parameter of the point that is seen at an angle from the major axis.
    let parameter = |deg: f64| {
        let (sin, cos) = deg.to_radians().sin_cos();
        (sin / ratio).atan2(cos)
    };
    let (from, turn) = if sweep == 360.0 { (0.0, TAU) } else { (parameter(start), (parameter(start + sweep) - parameter(start)).rem_euclid(TAU)) };
    let steps = (turn / TAU * TURN_CHORDS).ceil().max(1.0) as usize;
    let at = |k: usize| {
        let (sin, cos) = (from + turn * k as f64 / steps as f64).sin_cos();
        line(Point2::new(c.x + m.x * cos - m.y * ratio * sin, c.y + m.y * cos + m.x * ratio * sin))
    };
    Some((0..=steps).map(at).collect())
}

fn spline(walk: &mut Walk<'_>, room: usize) -> Option<Path> {
    let degree = usize::try_from(walk.integer(94)?).ok()?;
    walk.integer(73)?;
    walk.integer(74)?;
    let (knots, controls) = (walk.integer(95)?, walk.integer(96)?);
    let knots: Vec<f64> = (0..knots).map(|_| walk.number(40)).collect::<Option<_>>()?;
    let (mut points, mut weights) = (Vec::new(), Vec::new());
    for _ in 0..controls {
        points.push(walk.point(10, 20)?);
        if walk.peek() == Some(42) {
            weights.push(walk.number(42)?);
        }
    }
    // Some files have all the weights after all the points.
    while weights.len() < points.len() && walk.peek() == Some(42) {
        weights.push(walk.number(42)?);
    }
    let curve = Nurbs::new(degree, knots, points, weights).ok()?;
    let breaks = curve.breaks();
    (breaks.len().checked_mul(SPAN_CHORDS)? <= room).then_some(())?;
    let mut run = vec![line(curve.point(*breaks.first()?))];
    for span in breaks.windows(2) {
        run.extend((1..=SPAN_CHORDS).map(|k| line(curve.point(span[0] + (span[1] - span[0]) * k as f64 / SPAN_CHORDS as f64))));
    }
    run.iter().all(|v| coordinate(v.at.x, KIND).is_ok() && coordinate(v.at.y, KIND).is_ok()).then_some(run)
}

fn gap(a: &HatchVertex, b: &HatchVertex) -> f64 {
    (a.at.x - b.at.x).hypot(a.at.y - b.at.y)
}

/// `run` from its end to its start.
fn turned(run: &[HatchVertex]) -> Path {
    let bulge = |i: usize| if i == 0 { 0.0 } else { run.get(i - 1).map_or(0.0, |v| -v.bulge) };
    run.iter().enumerate().rev().map(|(i, v)| HatchVertex { at: v.at, bulge: bulge(i) }).collect()
}

/// One closed path from `runs` in their order, each one turned so that it starts at the end of
/// the one before it. A small step is bridged by a line. See [`JOIN_PART`] for a wide one.
fn join(runs: Vec<Path>) -> Option<Path> {
    let (lo, hi) = bounds(&runs)?;
    let mut path = runs.first()?.clone();
    if let (Some(next), Some(first), Some(last)) = (runs.get(1), path.first(), path.last()) {
        let to = |v: &HatchVertex| next.first().map_or(f64::INFINITY, |a| gap(v, a)).min(next.last().map_or(f64::INFINITY, |b| gap(v, b)));
        if to(first) < to(last) {
            path = turned(&path);
        }
    }
    let mut widest = 0.0_f64;
    for run in runs.iter().skip(1) {
        let (end, first, last) = (path.last()?, run.first()?, run.last()?);
        let ahead = gap(end, first) <= gap(end, last);
        widest = widest.max(if ahead { gap(end, first) } else { gap(end, last) });
        path.extend(if ahead { run.clone() } else { turned(run) });
    }
    widest = widest.max(gap(path.last()?, path.first()?));
    if widest <= JOIN_PART * (hi.x - lo.x).hypot(hi.y - lo.y) {
        return Some(path);
    }
    let corners = [(lo.x, lo.y), (hi.x, lo.y), (hi.x, hi.y), (lo.x, hi.y)];
    Some(corners.map(|(x, y)| line(Point2::new(x, y))).to_vec())
}

fn bounds(runs: &[Path]) -> Option<(Point2, Point2)> {
    let pieces = runs.iter().flat_map(|run| run.windows(2)).filter(|w| w[0].at != w[1].at);
    let pieces: Vec<LayeredEntity> = pieces
        .map(|w| Some(LayeredEntity { layer: String::new(), primitive: segment(w[0].at, w[1].at, w[0].bulge, KIND).ok()? }))
        .collect::<Option<_>>()?;
    crate::sketch_data::bounds(&pieces)
}
