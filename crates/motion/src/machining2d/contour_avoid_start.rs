//! #8529: a whole ring beside a "Do not touch" item that starts at a new
//! place. An item lower than the first level takes the room of the lead-in
//! from one level on, so that level's ring starts where the levels above
//! left stock standing. The entry then goes down one stepdown at a time
//! there; the plane above is read as open only where the posted cuts prove
//! it (`contour_avoid_stock`).
//!
//! The bore side's helix goes down beside the ring, in the core. The item
//! can move that place also while the lead-in and the ring stay on their
//! cuts, so the orbit is proved apart: a level above landed on its plane
//! with the same orbit, or the orbit is stepped down first.
//! Provenance: our own stepdown law of #8397 on a closed ring; the input
//! of issue #8529. No vendor material consulted.

use crate::cl::{Move, MoveKind, PathBuilder};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::Link;

use super::arcs::{Seg, push_segs};
use super::contour_avoid_piece::AvoidSink;
use super::contour_avoid_stock::{Opened, stock_planes};
use super::contour_comp;
use super::contour_entry::{Engage, OpenedArc, flatten, say};
use super::contour_step::{Said, Step, engage_level};
use super::face::GenError;
use super::lead_ext::push_lead_down;
use super::ring::dist;

/// One level's ring as it was fitted: the lead-in from `e2`, the walk
/// along `poly` and the lead-out.
#[derive(Clone, Copy)]
pub(super) struct RingCut<'a> {
    pub e2: Point2,
    pub poly: &'a [Point2],
    pub lead: &'a [Seg],
    pub walk: &'a [Seg],
    pub out: &'a [Seg],
    pub z: f64,
    /// The plane of the level above.
    pub above: f64,
    /// Where a plunge at `e2` on the wall side stops: the level, or the lead
    /// height over it. Each other entry goes down to the level.
    pub lead_top: f64,
    pub arm: Entry3D,
    /// Does `e2` stand in the bore side's entry room?
    pub inside: bool,
}

/// The plane that the ring's start was stepped down to, and the plane of
/// the traverse to it.
#[derive(Clone, Copy)]
pub(super) struct Stepped {
    pub prev_z: f64,
    pub plane: f64,
}

/// Cut the lead-in and the lead-out of `c` one stepdown at a time where
/// the levels above left stock under them (the walk as well, where it is
/// not opened or does not close). `None`, and nothing posted, where the
/// level is within one stepdown of the opened stock already.
pub(super) fn step_to_start(
    b: &mut PathBuilder,
    eng: &Engage,
    c: &RingCut,
    hop_z: f64,
    sink: &mut AvoidSink,
    arc: &mut Option<OpenedArc>,
) -> Result<Option<Stepped>, GenError> {
    let p = eng.p;
    let (Some(&start), Some(&end)) = (c.poly.first(), c.poly.last()) else {
        return Ok(None);
    };
    let (lead, walk, out) = (flatten(c.e2, c.lead), flatten(start, c.walk), flatten(end, c.out));
    sink.opened.read(b.moves());
    let (top, tool_r) = (super::contour_arc_lane::stock_ceiling(p), p.tool_diameter * 0.5);
    let planes_to = |paths: &[&[Point2]], z: f64| stock_planes(&sink.opened, top, p.stepdown, tool_r, paths, z);
    let walk_shut = planes_to(&[&walk], c.z).len() > 1;
    // Each lead-in ends on the level, thus it is judged there and not at the
    // lead height (#8953). Only a sloped one that a level above cut on the
    // same line needs no judgement: it is one stepdown lower all along.
    let lead_shut = !slope_repeats(b, c, p.stepdown) && planes_to(&[&lead], c.z).len() > 1;
    if !walk_shut && !lead_shut && planes_to(&[&out], c.z).len() <= 1 {
        return Ok(None);
    }
    let orbit = new_orbit(b, eng, c);
    let paths: Vec<&[Point2]> = [&lead, &walk, &out].into_iter().chain(&orbit).map(Vec::as_slice).collect();
    let mut planes = planes_to(&paths, c.z);
    planes.pop();
    if planes.is_empty() {
        return Ok(None);
    }
    if contour_comp::wanted(p) {
        return Err(contour_comp::refused_as(
            p,
            format!(
                "the ring at Z {:.3} starts at ({:.3}, {:.3}) beside a protected 'Do not touch' item, over stock that no level above cut",
                c.z, c.e2.x, c.e2.y
            ),
        )
        .with_ghost_moves(b.moves()));
    }
    say(
        &mut sink.lead_notes,
        format!(
            "entry: the ring at Z {:.3} starts at ({:.3}, {:.3}) beside 'Do not touch', where the levels above left stock - its start is cut one stepdown at a time",
            c.z, c.e2.x, c.e2.y
        ),
    );
    let cut = if walk_shut || dist(start, end) > 1e-6 { Cut::Ring } else { Cut::Leads };
    Ok(step_down(b, eng, c, &planes, cut, hop_z, sink, arc))
}

/// Does the wall side's plunge go down a sloped lead-in that an earlier cut
/// ran along, move for move, at most one `step` higher at each end? Z falls
/// in proportion to the length in both, so no point of it is deeper. The
/// stock proof cannot see this: it reads a sloped cut at its higher end.
pub(super) fn slope_repeats(b: &PathBuilder, c: &RingCut, step: f64) -> bool {
    if c.inside || c.arm != Entry3D::Plunge || c.lead_top <= c.z {
        return false;
    }
    let mut now = PathBuilder::new(Point3::new(c.e2.x, c.e2.y, c.lead_top));
    push_lead_down(&mut now, c.lead, c.lead_top, c.z, 1.0);
    let now = now.moves();
    let over = |was: Point3, is: Point3| (was.x - is.x).hypot(was.y - is.y) <= 1e-6 && was.z <= is.z + step + 1e-6;
    let bend = |was: &Move, is: &Move| match (&was.arc, &is.arc) {
        (None, None) => true,
        (Some(s), Some(t)) => s.ccw == t.ccw && (s.center.x - t.center.x).hypot(s.center.y - t.center.y) <= 1e-6,
        _ => false,
    };
    let same = |(was, is): (&Move, &Move)| {
        was.kind != MoveKind::Rapid && over(was.from, is.from) && over(was.to, is.to) && bend(was, is)
    };
    !now.is_empty() && b.moves().windows(now.len()).any(|w| w.iter().zip(now).all(same))
}

/// Cut the helix of `c` (its orbit and its link to the lead-in) one
/// stepdown at a time where no level above flew that orbit. `None`, and
/// nothing posted, where the column is open to the level above. The ring
/// itself is proved before this ([`step_to_start`]). The passes stand
/// before the lead-in, as the helix does, so a compensated span is whole.
pub(super) fn step_to_orbit(
    b: &mut PathBuilder,
    eng: &Engage,
    c: &RingCut,
    hop_z: f64,
    sink: &mut AvoidSink,
    arc: &mut Option<OpenedArc>,
) -> Option<Stepped> {
    let p = eng.p;
    let orbit = new_orbit(b, eng, c);
    if orbit.is_empty() {
        return None;
    }
    sink.opened.read(b.moves());
    let paths: Vec<&[Point2]> = orbit.iter().map(Vec::as_slice).collect();
    let mut planes = stock_planes(&sink.opened, super::contour_arc_lane::stock_ceiling(p), p.stepdown, p.tool_diameter * 0.5, &paths, c.z);
    planes.pop();
    if planes.is_empty() {
        return None;
    }
    say(
        &mut sink.lead_notes,
        format!(
            "entry: the helix onto Z {:.3} at ({:.3}, {:.3}) goes down at a new place beside 'Do not touch', where no level above cut - it is cut one stepdown at a time",
            c.z, c.e2.x, c.e2.y
        ),
    );
    step_down(b, eng, c, &planes, Cut::Descent, hop_z, sink, arc)
}

/// #8835: does a transition's helix into a column that no level opened leave
/// its link to the lead-in over more than one stepdown? Each of its turns
/// drops at most one stepdown (`contour_bore`), so only that link can cut
/// deeper. It is read over the stock that the helix itself leaves, flown on
/// a copy of the path. Where this is false the plain helix stands: extra
/// passes would only add moves beside the item.
pub(super) fn transition_link_is_deep(b: &PathBuilder, eng: &Engage, c: &RingCut) -> bool {
    if !c.inside || c.arm != Entry3D::Helix {
        return false;
    }
    let (p, from) = (eng.p, b.moves_len());
    let trial = fly(b, eng, c, false);
    let moves = trial.moves();
    let Some(last) = moves.iter().rposition(|m| turn(m).is_some()).filter(|&i| i >= from) else {
        return false;
    };
    let (helix, link) = moves.split_at(last + 1);
    // #8870: a helix that cut its link on the way down read it deep itself.
    let cut = |m: &Move| m.kind == MoveKind::Feed && m.arc.is_none() && m.from.z == m.to.z && m.to.z > c.z;
    if helix.iter().skip(from).any(cut) {
        return true;
    }
    let mut opened = Opened::default();
    opened.read(helix);
    let feeds: Vec<Vec<Point2>> = link.iter().filter(|m| m.kind != MoveKind::Rapid).map(polyline).collect();
    let paths: Vec<&[Point2]> = feeds.iter().map(Vec::as_slice).collect();
    stock_planes(&opened, super::contour_arc_lane::stock_ceiling(p), p.stepdown, p.tool_diameter * 0.5, &paths, c.z).len() > 1
}

/// A copy of the path with the engagement onto `c` flown at its end, in a
/// column that is `opened` to the level above or not.
fn fly(b: &PathBuilder, eng: &Engage, c: &RingCut, opened: bool) -> PathBuilder {
    let step = Step {
        arm: c.arm,
        e2: c.e2,
        z: c.z,
        prev_z: c.above,
        first: false,
        opened,
        inside: true,
        tabbed: false,
        lead_top: c.lead_top,
        uncut: None,
        rzi: 1,
        shallow: false,
        traverse: None,
    };
    let mut trial = b.clone();
    engage_level(&mut trial, eng, &step, c.lead, c.walk, &mut Said::default(), &mut None);
    trial
}

/// The center of a helix's turn: an arc that feeds down.
fn turn(m: &Move) -> Option<(f64, f64)> {
    m.arc.as_ref().filter(|_| m.kind == MoveKind::Feed && m.to.z < m.from.z).map(|a| (a.center.x, a.center.y))
}

/// The tool centers of one move.
fn polyline(m: &Move) -> Vec<Point2> {
    let ends = m.segments3(0.005).into_iter().map(|(_, q)| Point2::new(q.x, q.y));
    std::iter::once(Point2::new(m.from.x, m.from.y)).chain(ends).collect()
}

/// The cuts of the bore side's helix onto `c`, each a polyline of tool
/// centers, or none where a level above landed on its plane with the same
/// orbit (or where the entry is not that helix). The descent is read from
/// the engagement itself, flown on a copy of the path.
fn new_orbit(b: &PathBuilder, eng: &Engage, c: &RingCut) -> Vec<Vec<Point2>> {
    if !c.inside || c.arm != Entry3D::Helix {
        return Vec::new();
    }
    let trial = fly(b, eng, c, true);
    let flown = trial.moves().get(b.moves_len()..).unwrap_or_default();
    // The last turn of an orbit lands on its start, at the level's plane.
    let Some((last, center)) = flown.iter().rev().find_map(|m| turn(m).map(|q| (m, q))) else {
        return Vec::new();
    };
    let same = |m: &Move| {
        turn(m) == Some(center) && m.to.x == last.to.x && m.to.y == last.to.y && m.to.z <= c.above + 1e-9
    };
    if b.moves().iter().any(same) {
        return Vec::new();
    }
    let mut out: Vec<Vec<Point2>> = Vec::new();
    let mut cutting = false;
    for m in flown {
        let feeds = m.kind != MoveKind::Rapid;
        if feeds && !cutting {
            out.push(vec![Point2::new(m.from.x, m.from.y)]);
        }
        cutting = feeds;
        if let Some(path) = out.last_mut().filter(|_| feeds) {
            path.extend(m.segments3(0.005).into_iter().map(|(_, q)| Point2::new(q.x, q.y)));
        }
    }
    out
}

/// What each extra pass cuts after its descent.
#[derive(Clone, Copy, PartialEq)]
enum Cut {
    /// Nothing: the descent alone was not opened.
    Descent,
    /// The lead-in and the lead-out.
    Leads,
    /// The two leads and the walk between them.
    Ring,
}

/// Enter `c` at each of `planes`, from the top of the material down.
#[allow(clippy::too_many_arguments)]
fn step_down(
    b: &mut PathBuilder,
    eng: &Engage,
    c: &RingCut,
    planes: &[f64],
    cut: Cut,
    hop_z: f64,
    sink: &mut AvoidSink,
    arc: &mut Option<OpenedArc>,
) -> Option<Stepped> {
    let p = eng.p;
    let plane = if p.links.level == Link::Retract && !sink.first_entry { hop_z } else { p.clearance_z };
    let mut prev = None;
    for &z in planes {
        let step = Step {
            arm: c.arm,
            e2: c.e2,
            z,
            prev_z: prev.unwrap_or(p.clearance_z),
            first: sink.first_entry,
            opened: prev.is_some() && c.arm != Entry3D::Arc,
            inside: c.inside,
            tabbed: false,
            lead_top: z,
            uncut: None,
            rzi: usize::from(prev.is_some()),
            shallow: c.arm == Entry3D::Helix && p.entry != Entry3D::Helix,
            traverse: Some(plane),
        };
        engage_level(b, eng, &step, c.lead, c.walk, &mut sink.said, arc);
        sink.first_entry = false;
        if cut != Cut::Descent {
            push_segs(b, c.lead, z, p.links.approach.lead_feed(p.feed));
            if cut == Cut::Ring {
                push_segs(b, c.walk, z, p.feed);
            }
            push_segs(b, c.out, z, p.feed);
        }
        prev = Some(z);
    }
    prev.map(|prev_z| Stepped { prev_z, plane })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quarter arc from `(8, -21)` to `(0, -13)`, the lead-in of a level.
    fn lead(ccw: bool) -> Vec<Seg> {
        vec![Seg::Arc { center: Point2::new(8.0, -13.0), ccw, to: Point2::new(0.0, -13.0) }]
    }

    fn ring(lead: &[Seg], z: f64) -> RingCut<'_> {
        let (arm, e2) = (Entry3D::Plunge, Point2::new(8.0, -21.0));
        RingCut { e2, poly: &[], lead, walk: &[], out: &[], z, above: z + 4.0, lead_top: z + 4.0, arm, inside: false }
    }

    /// The level at Z-4 went down the lead-in from Z0 to Z-4.
    #[test]
    fn a_slope_repeats_only_on_the_same_line_one_stepdown_lower() {
        let (cut, other) = (lead(false), lead(true));
        let mut b = PathBuilder::new(Point3::new(8.0, -21.0, 0.0));
        push_lead_down(&mut b, &cut, 0.0, -4.0, 800.0);
        assert!(slope_repeats(&b, &ring(&cut, -8.0), 4.0));
        assert!(!slope_repeats(&b, &ring(&cut, -12.0), 4.0), "two stepdowns lower");
        assert!(!slope_repeats(&b, &ring(&other, -8.0), 4.0), "the arc of the other hand");
        let chord = [Seg::Line(vec![Point2::new(0.0, -13.0)])];
        assert!(!slope_repeats(&b, &ring(&chord, -8.0), 4.0), "the same ends, a different line");
        let e2 = Point2::new(8.0, -20.99);
        assert!(!slope_repeats(&b, &RingCut { e2, ..ring(&cut, -8.0) }, 4.0), "a different start");
        assert!(!slope_repeats(&b, &RingCut { arm: Entry3D::Ramp, ..ring(&cut, -8.0) }, 4.0), "a ramp lands on the level");
        assert!(!slope_repeats(&b, &RingCut { inside: true, ..ring(&cut, -8.0) }, 4.0), "the bore side lands on the level");
    }

    #[test]
    fn a_rapid_over_the_line_is_no_cut() {
        let line = [Seg::Line(vec![Point2::new(0.0, -13.0)])];
        let mut b = PathBuilder::new(Point3::new(8.0, -21.0, 0.0));
        b.push(MoveKind::Rapid, Point3::new(0.0, -13.0, -4.0), None);
        assert!(!slope_repeats(&b, &ring(&line, -8.0), 4.0));
    }
}
