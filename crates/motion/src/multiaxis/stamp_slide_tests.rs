//! Unit tests of the axial link (#6265): a link that crosses the wall of
//! an open tube is replaced by the axial route, each of whose moves the
//! guard's proofs prove; where no route proves (the tube shut in a box)
//! the link stays as it was, for the guard to refuse by name.
//! Provenance: our own fixtures; no vendor material consulted.

use super::*;
use crate::multiaxis::stamp_rapid::lift_turns;
use crate::multiaxis::stamp_split::split_turns;

const R: f64 = 3.0;
const TOL: f64 = 0.05;
const STACK: Shank = Shank { flute_len: 12.0, shank_r: R, shank_len: 20.0, holder_r: 10.0, holder_len: 25.0 };
const X: [f64; 3] = [1.0, 0.0, 0.0];
const NX: [f64; 3] = [-1.0, 0.0, 0.0];

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// An open 32-gon tube of radius 12 about X, from x = -30 to 30.
fn tube() -> Vec<Triangle> {
    let v = |j: usize, i: usize| {
        let th = std::f64::consts::TAU * j as f64 / 32.0;
        p3(-30.0 + 60.0 * i as f64 / 8.0, 12.0 * th.cos(), 12.0 * th.sin())
    };
    let mut t = Vec::new();
    for j in 0..32 {
        for i in 0..8 {
            let (a, b, c, d) = (v(j, i), v(j + 1, i), v(j + 1, i + 1), v(j, i + 1));
            t.push(Triangle::new(a, b, c));
            t.push(Triangle::new(a, c, d));
        }
    }
    t
}

/// The 12 triangles of the box `[-h, h]^3`.
fn closed_box(h: f64) -> Vec<Triangle> {
    let c = |i: usize| p3(if i & 1 == 0 { -h } else { h }, if i & 2 == 0 { -h } else { h }, if i & 4 == 0 { -h } else { h });
    let quads = [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]];
    quads.iter().flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))]).collect()
}

fn mv(kind: MoveKind, a: Point3, b: Point3, axis: [f64; 3], feed: Option<f64>) -> Move {
    let mut m = Move::new(kind, a, b, feed);
    m.axis = Some(axis);
    m
}

/// Two cuts along the floor of the bore (ball centre at radius 9), the
/// first under [1 0 0] and the second back under [-1 0 0], linked the
/// way the normal link law linked the tube: a retract straight up
/// through the bore's crown, a swing in the air, a plunge back down.
/// The path opens in the bore under [1 0 0].
fn bore_path() -> Toolpath {
    let (e, s) = (p3(7.0, 0.0, -9.0), p3(13.0, 0.0, -9.0));
    let (up_e, up_s) = (p3(7.0, 0.0, 20.0), p3(13.0, 0.0, 20.0));
    Toolpath::new(vec![
        mv(MoveKind::Feed, p3(-13.0, 0.0, -9.0), e, X, Some(800.0)),
        mv(MoveKind::Rapid, e, up_e, X, None),
        mv(MoveKind::Rapid, up_e, up_s, NX, None),
        mv(MoveKind::Plunge, up_s, s, NX, Some(200.0)),
        mv(MoveKind::Feed, s, p3(-7.0, 0.0, -9.0), NX, Some(800.0)),
    ])
}

/// The moves of `path` (opening under [1 0 0]) that the guard's proofs
/// do not prove.
fn unproved(path: &Toolpath, facets: &[Triangle]) -> Vec<usize> {
    let boxes = facet_boxes(facets);
    let ctx = Ctx { mesh: Mesh::new(facets, &boxes), verts: Vec::new(), r: R, tol: TOL, stack: &STACK, top: None };
    let mut held = X;
    let mut out = Vec::new();
    for (i, m) in path.moves.iter().enumerate() {
        let a1 = m.axis.unwrap_or(held);
        if !ctx.proved(m.kind, m.arc.is_some(), Motion { tip0: m.from, a0: held, tip1: m.to, a1 }) {
            out.push(i);
        }
        held = a1;
    }
    out
}

#[test]
fn a_link_through_the_bore_wall_leaves_along_the_tool_axis_and_is_proved() {
    let facets = tube();
    let path = bore_path();
    // The retract through the crown and the plunge back through it.
    assert_eq!(unproved(&path, &facets), vec![1, 2, 3]);
    let (slid, n) = slide_links(&path, &facets, R, TOL, &STACK, 200.0);
    assert_eq!(n, 1);
    let (lifted, lifts) = lift_turns(&slid, &facets, R, &STACK);
    assert_eq!(lifts, 1, "the half turn is lifted over the tube");
    assert_eq!(unproved(&lifted, &facets), Vec::<usize>::new());
    // The cuts are the plan's: the same first and last move, end to end.
    assert_eq!(slid.moves.first().map(|m| (m.from, m.to)), path.moves.first().map(|m| (m.from, m.to)));
    assert_eq!(slid.moves.last().map(|m| (m.from, m.to)), path.moves.last().map(|m| (m.from, m.to)));
    assert!(slid.moves.windows(2).all(|w| w[0].to == w[1].from), "the route is not continuous");
    // It leaves past the tube's +X end under [1 0 0] and comes back in past
    // its -X end under [-1 0 0].
    assert!(slid.moves.iter().any(|m| m.axis == Some(X) && m.to.x > 30.0));
    assert!(slid.moves.iter().any(|m| m.axis == Some(NX) && m.from.x < -30.0));
    // The re-entry is a short plunge onto the cut's start, under its pose.
    let plunge = slid.moves[slid.moves.len() - 2];
    assert_eq!((plunge.kind, plunge.to, plunge.axis), (MoveKind::Plunge, p3(13.0, 0.0, -9.0), Some(NX)));
    let d = plunge.from - plunge.to;
    assert!(d.dot(d).sqrt() <= R + 1e-9);
    // The station split has nothing to do on these straight cuts.
    assert_eq!(split_turns(&lifted, &facets, R, TOL).1, 0);
}

#[test]
fn a_link_with_no_proved_route_stays_for_the_guard_to_refuse() {
    // The tube shut in a box: no slide along the axis leaves the part.
    let mut facets = tube();
    facets.extend(closed_box(45.0));
    let path = bore_path();
    let (slid, n) = slide_links(&path, &facets, R, TOL, &STACK, 200.0);
    assert_eq!(n, 0);
    assert_eq!(slid.moves, path.moves);
}

#[test]
fn a_senseless_plunge_feed_writes_no_route() {
    let facets = tube();
    let path = bore_path();
    for feed in [f64::NAN, 0.0, -1.0, f64::INFINITY] {
        let (slid, n) = slide_links(&path, &facets, R, TOL, &STACK, feed);
        assert_eq!((n, slid.moves.len()), (0, path.moves.len()), "feed {feed}");
    }
}
