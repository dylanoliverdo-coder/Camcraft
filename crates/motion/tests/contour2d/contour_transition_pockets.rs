//! #8469 pins on a later ring's first level: an inside 2D Contour with a
//! Ramp level transition goes from the end of one ring to the start of
//! another at the first level. The tool stands over the first ring, so a
//! straight ramp to the second one would cross the wall between two
//! pockets, or an island. Each feed and plunge must hold the cutter in the
//! pocket: its centre stays a tool radius away from each wall.
//! Provenance: plane geometry of a disc in a polygon; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{Lead, contour};

use super::contour_transition_core::{params, seg_dist};

/// The half-width of each square pocket.
const HALF: f64 = 20.0;

fn square(cx: f64, half: f64, hole: bool) -> Vec<Point2> {
    let mut v = vec![(cx - half, -half), (cx + half, -half), (cx + half, half), (cx - half, half)];
    if hole {
        v.reverse();
    }
    v.into_iter().map(|(x, y)| Point2::new(x, y)).collect()
}

fn region(loops: &[Vec<Point2>]) -> Region {
    Region::new(loops.iter().map(|l| Loop::new(l.clone()).expect("loop")).collect()).expect("region")
}

/// Is `q` in the material-free area of `loops` (even-odd)?
fn inside(loops: &[Vec<Point2>], q: Point2) -> bool {
    let mut odd = false;
    for l in loops {
        for (i, a) in l.iter().enumerate() {
            let b = l[(i + 1) % l.len()];
            if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                odd = !odd;
            }
        }
    }
    odd
}

/// The deepest cut of the disc of radius `r` into a wall, over each point
/// of each cutting move, and the move that makes it. A centre outside the
/// pocket counts its whole distance plus the radius.
fn wall_cut(tp: &Toolpath, loops: &[Vec<Point2>], r: f64) -> (f64, String) {
    let mut worst = (0.0_f64, String::new());
    for (i, m) in tp.moves.iter().enumerate().filter(|(_, m)| m.kind != MoveKind::Rapid) {
        for (a, b) in m.segments3(0.005) {
            let n = ((b.x - a.x).hypot(b.y - a.y) / 0.2).ceil().max(1.0) as usize;
            for k in 0..=n {
                let t = k as f64 / n as f64;
                let q = Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                let wall = loops
                    .iter()
                    .flat_map(|l| (0..l.len()).map(move |i| seg_dist(l[i], l[(i + 1) % l.len()], q)))
                    .fold(f64::INFINITY, f64::min);
                let cut = if inside(loops, q) { r - wall } else { r + wall };
                if cut > worst.0 {
                    worst = (cut, format!("move {i} ({:?} {:?} -> {:?})", m.kind, m.from, m.to));
                }
            }
        }
    }
    worst
}

/// Each entry, level link, lead and ramp angle over `loops`; `reached`
/// says for a level feed if it is on the second ring.
fn check(name: &str, loops: &[Vec<Point2>], reached: impl Fn(Point2) -> bool) {
    let region = region(loops);
    for entry in [Entry3D::Helix, Entry3D::Plunge, Entry3D::Arc, Entry3D::Ramp] {
        for level in [Link::KeepDown, Link::Clearance, Link::Retract] {
            for lead in [Lead::None, Lead::Perpendicular { length: 3.0 }] {
                for angle in [15.0, 45.0] {
                    let mut p = params(entry, angle, 2.0, level);
                    p.lead = lead;
                    let row = format!("{name}, {entry:?} entry, {level:?}, {lead:?}, {angle} deg");
                    let tp = contour(&region, &p).unwrap_or_else(|e| panic!("{row}: {e}"));
                    for z in [32.5, 28.5] {
                        let on = |m: &&camcraft_motion::cl::Move| {
                            m.kind == MoveKind::Feed && (m.from.z - z).abs() < 1e-6 && (m.to.z - z).abs() < 1e-6 && reached(Point2::new(m.to.x, m.to.y))
                        };
                        assert!(tp.moves.iter().any(|m| on(&m)), "{row}: the second ring is not cut at Z {z}");
                    }
                    let (cut, at) = wall_cut(&tp, loops, p.tool_diameter / 2.0);
                    assert!(cut <= 0.02, "{row}: {at} cuts {cut:.3} mm into a wall");
                }
            }
        }
    }
}

#[test]
fn a_ramp_transition_never_feeds_through_the_wall_between_two_pockets() {
    // Two 40 mm square pockets with a 10 mm wall between them.
    let loops = [square(-25.0, HALF, false), square(25.0, HALF, false)];
    let (mut left, mut right) = (false, false);
    let tp = contour(&region(&loops), &params(Entry3D::Helix, 15.0, 2.0, Link::KeepDown)).expect("two pockets");
    for m in tp.moves.iter().filter(|m| m.kind == MoveKind::Feed) {
        left |= m.to.x < 0.0;
        right |= m.to.x > 0.0;
    }
    assert!(left && right, "one of the two pockets is not cut");
    check("two pockets, right", &loops, |q| q.x > 5.0);
    check("two pockets, left", &loops, |q| q.x < -5.0);
}

#[test]
fn a_ramp_transition_never_feeds_through_an_island() {
    // A 12 mm square island in the middle of one pocket.
    let loops = [square(0.0, HALF, false), square(0.0, 6.0, true)];
    check("island", &loops, |q| q.x.abs().max(q.y.abs()) < 10.0);
}
