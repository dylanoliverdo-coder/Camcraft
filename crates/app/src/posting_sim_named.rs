//! Names the program ops whose cached moves reach a program-gouge cell (#6545).
//! Provenance: our own design - a point-to-segment distance test of each op's
//! tool atom against the cell the program sim convicts; nothing from vendor
//! material.
//!
//! The program sim judges the whole program as one stock, so its refusal
//! carries a position and a depth but no operation. This reads the same
//! plan the sim walked ([`crate::stock_sim::plan_program`]) and lists, in
//! program order, each op that has a feed or plunge move within the tool
//! radius of the cell's XY with its tip at or below the cell's sim height.
//! It only ADDS words to a refusal that already blocks: it never decides
//! whether the program is safe. A program that spans setups held
//! differently is read in a frame the cached moves are not in, so it is
//! left unnamed rather than named wrongly.

use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;

/// Slack for the tip test and the radius test, mm (a micron lattice).
const EPS: f64 = 1e-4;

/// The distance from `(x, y)` to the XY segment `a..b`.
fn seg_dist(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - (a.0 + t * dx)).hypot(p.1 - (a.1 + t * dy))
}

/// Largest chord sag allowed when an arc is read as segments, mm.
const ARC_SAG: f64 = 0.005;
/// Most chords one arc is cut into (a bound on time, not on accuracy).
const MAX_CHORDS: usize = 4096;
/// Most op names a refusal lists before it says "and N more".
const MAX_NAMES: usize = 5;

/// Points along the move's XY path: its ends, and for an XY arc enough
/// chords that the sag stays within [`ARC_SAG`]. `None` for an arc in
/// another plane (G18/G19): its centre is in that plane's word order, so
/// it is not read here and nothing is named (when unsure, name nothing).
fn path_points(m: &Move) -> Option<Vec<(f64, f64)>> {
    let (a, b) = ((m.from.x, m.from.y), (m.to.x, m.to.y));
    let Some(arc) = m.arc else { return Some(vec![a, b]) };
    if !arc.plane.is_xy() {
        return None;
    }
    let (c, r0) = ((arc.center.x, arc.center.y), (a.0 - arc.center.x).hypot(a.1 - arc.center.y));
    let a0 = (a.1 - c.1).atan2(a.0 - c.0);
    let mut sweep = (b.1 - c.1).atan2(b.0 - c.0) - a0;
    if arc.ccw && sweep <= 0.0 {
        sweep += std::f64::consts::TAU;
    }
    if !arc.ccw && sweep >= 0.0 {
        sweep -= std::f64::consts::TAU;
    }
    if !(r0.is_finite() && sweep.is_finite()) {
        return None;
    }
    let step = if r0 > ARC_SAG { 2.0 * (1.0 - ARC_SAG / r0).clamp(-1.0, 1.0).acos() } else { std::f64::consts::PI };
    let n = ((sweep.abs() / step.max(1e-6)).ceil() as usize).clamp(1, MAX_CHORDS);
    Some((0..=n).map(|i| a0 + sweep * i as f64 / n as f64).map(|t| (c.0 + r0 * t.cos(), c.1 + r0 * t.sin())).collect())
}

/// Whether `moves`, swept by a tool of `radius`, reach the cell `at`.
/// `None`: a move could not be read (an arc off the XY plane).
/// The tool is taken at its full radius at every height, so a ball, cone or
/// taper tool that only just touches the cell height may be over-named;
/// the clause therefore says "reached by", never "caused by".
fn reaches(moves: &[Move], radius: f64, at: Point3) -> Option<bool> {
    if !(radius.is_finite() && at.x.is_finite() && at.y.is_finite() && at.z.is_finite()) {
        return Some(false);
    }
    for m in moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        if m.from.z.min(m.to.z) > at.z + EPS {
            continue;
        }
        let pts = path_points(m)?;
        if pts.windows(2).any(|w| seg_dist(w[0], w[1], (at.x, at.y)) <= radius + ARC_SAG + EPS) {
            return Some(true);
        }
    }
    Some(false)
}

/// One planned op as the naming reads it.
pub(super) struct Entry<'a> {
    pub name: &'a str,
    pub setup: Option<&'a str>,
    pub moves: &'a [Move],
    pub radius: f64,
}

/// ` - reached by <ops>` text for the ops that reach `at`: `None` when none
/// does, when the entries are not all in one setup frame, or when any move
/// could not be read.
pub(super) fn names_for(entries: &[Entry], at: Point3) -> Option<String> {
    let first = entries.first()?;
    if entries.iter().any(|e| e.setup != first.setup) {
        return None;
    }
    let mut names: Vec<&str> = Vec::new();
    for e in entries {
        if reaches(e.moves, e.radius, at)? {
            names.push(e.name);
        }
    }
    if names.is_empty() {
        return None;
    }
    let more = names.len().saturating_sub(MAX_NAMES);
    names.truncate(MAX_NAMES);
    let tail = if more > 0 { format!(" and {more} more") } else { String::new() };
    Some(format!("reached by {}{tail}", names.join(", ")))
}

/// The naming for the program in `world`, read from the plan the sim walked.
pub(super) fn gouge_ops(world: &flecs_ecs::prelude::World, at: Option<Point3>) -> Option<String> {
    let at = at?;
    let planned = crate::stock_sim::plan_program(world).ok()?;
    let entries: Vec<Entry> =
        planned.iter().map(|p| Entry { name: &p.name, setup: p.setup.as_deref(), moves: &p.moves, radius: p.radius }).collect();
    names_for(&entries, at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::ArcPlane;

    fn feed(from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
        Move::new(MoveKind::Feed, Point3::new(from.0, from.1, from.2), Point3::new(to.0, to.1, to.2), Some(100.0))
    }

    fn plunge() -> Vec<Move> {
        vec![feed((0.0, 0.0, 10.0), (0.0, 0.0, -1.0))]
    }

    #[test]
    fn a_plunge_reaches_a_cell_within_the_radius_and_below_its_height() {
        let m = plunge();
        let at = Point3::new(2.0, 0.0, -1.0);
        assert_eq!(reaches(&m, 2.75, at), Some(true), "inside the radius, tip at the cell");
        assert_eq!(reaches(&m, 1.9, at), Some(false), "outside the radius");
        assert_eq!(reaches(&m, 2.75, Point3::new(2.0, 0.0, -2.0)), Some(false), "the tip stopped above the cell");
        let rapid = [Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), Point3::new(0.0, 0.0, -1.0), None)];
        assert_eq!(reaches(&rapid, 2.75, at), Some(false), "a rapid cuts nothing");
        assert_eq!(reaches(&m, f64::NAN, at), Some(false), "a non-finite radius reaches nothing");
    }

    #[test]
    fn an_xy_arc_is_read_by_true_distance_and_an_xz_arc_is_not_read() {
        // A quarter circle of radius 50 about the origin, z -1 throughout.
        let arc = Move::new(MoveKind::Feed, Point3::new(50.0, 0.0, -1.0), Point3::new(0.0, 50.0, -1.0), Some(100.0)).with_arc(crate::geo2d::Point2::new(0.0, 0.0), true);
        let on = Point3::new(50.0 * 0.5f64.sqrt(), 50.0 * 0.5f64.sqrt(), -1.0);
        assert_eq!(reaches(&[arc], 0.5, on), Some(true), "the arc's middle is on the path");
        let off = Point3::new(50.0 * 0.5f64.sqrt() + 2.0, 50.0 * 0.5f64.sqrt() + 2.0, -1.0);
        assert_eq!(reaches(&[arc], 0.5, off), Some(false), "2.8 mm off the arc");
        let xz = arc.with_arc_in(crate::geo2d::Point2::new(0.0, 0.0), true, ArcPlane::Xz);
        assert_eq!(reaches(&[xz], 0.5, on), None, "an arc in another plane is not read");
        let e = [Entry { name: "A", setup: None, moves: &[xz], radius: 0.5 }];
        assert_eq!(names_for(&e, on), None, "so nothing is named");
    }

    #[test]
    fn ops_in_two_setups_are_not_named() {
        let m = plunge();
        let at = Point3::new(0.0, 0.0, -1.0);
        let one = [Entry { name: "A", setup: Some("Top"), moves: &m, radius: 2.0 }, Entry { name: "B", setup: Some("Top"), moves: &m, radius: 2.0 }];
        assert_eq!(names_for(&one, at).as_deref(), Some("reached by A, B"));
        let two = [Entry { name: "A", setup: Some("Top"), moves: &m, radius: 2.0 }, Entry { name: "B", setup: Some("Bottom"), moves: &m, radius: 2.0 }];
        assert_eq!(names_for(&two, at), None, "frames differ: name nothing");
        let none_vs_some = [Entry { name: "A", setup: None, moves: &m, radius: 2.0 }, Entry { name: "B", setup: Some("Top"), moves: &m, radius: 2.0 }];
        assert_eq!(names_for(&none_vs_some, at), None);
        assert_eq!(names_for(&[], at), None, "an empty plan names nothing");
    }

    #[test]
    fn a_long_list_is_capped() {
        let m = plunge();
        let names: Vec<String> = (0..8).map(|i| format!("Op{i}")).collect();
        let e: Vec<Entry> = names.iter().map(|n| Entry { name: n, setup: None, moves: &m, radius: 2.0 }).collect();
        let text = names_for(&e, Point3::new(0.0, 0.0, -1.0)).expect("named");
        assert_eq!(text, "reached by Op0, Op1, Op2, Op3, Op4 and 3 more");
    }
}
