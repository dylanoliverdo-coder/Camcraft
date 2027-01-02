//! Pins of the rotary law's flute read (#7575): the flute judged
//! against the part's own surface on every cutting sample - past the
//! budget a `Gouge`, inside it silent, along the face's normal wherever
//! the face stands (a flat off the crown, a shoulder wall normal to the
//! axis that no ray reads), the flute cylinder as well as the ball,
//! never shown over a finding of the field law, and not judged (never a pass)
//! on a budget no number holds. Our own fixtures: square bars, a
//! stepped shaft and a tapered bar; no vendor material.

use super::*;
use crate::cl::{angles_to_axis, Move};

/// A 6 mm ball on a 3 mm flute under a 10 mm shank: the shank's bottom
/// stands 3 mm above the tip, wider than the cut.
fn cutter() -> Cutter {
    Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: 3.0, shank_radius: 5.0, shank_len: 20.0, holder_radius: 5.0, holder_len: 5.0, body: None, neck: None, undercut: None, pilot: None, outline: None }
}

/// A square bar along world X from -45 to 45: four flats `h` off the
/// axis, open ends.
fn square(h: f64) -> Vec<Triangle> {
    let c = [(h, h), (-h, h), (-h, -h), (h, -h)];
    let mut f = Vec::new();
    for i in 0..4 {
        let ((ya, za), (yb, zb)) = (c[i], c[(i + 1) % 4]);
        let (a, b) = (Point3::new(-45.0, ya, za), Point3::new(-45.0, yb, zb));
        let (c2, d) = (Point3::new(45.0, yb, zb), Point3::new(45.0, ya, za));
        f.push(Triangle::new(a, b, c2));
        f.push(Triangle::new(a, c2, d));
    }
    f
}

fn feed(from: Point3, to: Point3, axis: [f64; 3]) -> Move {
    Move { rotary: None, kind: MoveKind::Feed, from, to, feed: Some(300.0), arc: None, axis: Some(axis) }
}

fn path(moves: Vec<Move>) -> Toolpath {
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() }
}

const X_AXIS: RotaryAxis = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };

/// A 6 mm ball with 10 mm of flute: the bands start 10 mm up the axis.
fn long_flute() -> Cutter {
    Cutter { flute_len: 10.0, shank_radius: 3.0, ..cutter() }
}

/// The law's warnings for one upright feed along X over the square
/// bar's top flat (Z 6), the tool standing `y` off the crown and its
/// tip `push` mm below the flat, the flute's budget `flute_allow`,
/// under 1 mm of stock (the flute cuts it: only the part is judged).
fn flat_pass(y: f64, push: f64, flute_allow: f64) -> Vec<Warning> {
    flat_pass_on(&square(6.0), y, push, flute_allow)
}

/// [`flat_pass`] over a given mesh of the same bar.
fn flat_pass_on(part: &[Triangle], y: f64, push: f64, flute_allow: f64) -> Vec<Warning> {
    let z = 6.0 - push;
    let p = path(vec![feed(Point3::new(-2.0, y, z), Point3::new(2.0, y, z), [0.0, 0.0, 1.0])]);
    both(&RotaryTurns::Letters, &p, &X_AXIS, (Some(&square(7.0)), part), &long_flute(), flute_allow)
}

#[test]
fn a_flute_below_the_parts_surface_is_a_gouge_and_at_the_budget_silent() {
    // On the crown and 4 mm off it (the flat's normal 34 degrees off
    // the ray): past the 0.01 mm budget by a cell's sag is a gouge.
    for y in [0.0, 4.0] {
        for push in [0.02, 0.05, 0.5] {
            assert_eq!(flat_pass(y, push, 0.01), vec![Warning::Gouge { at: 0 }], "y {y}, {push} mm in");
        }
        // Tangent, inside the budget, and clear of the flat: silent.
        for push in [0.0, 0.005, 0.009, -0.5] {
            let w = flat_pass(y, push, 0.01);
            assert!(w.is_empty(), "y {y}, {push} mm in: {w:?}");
        }
        // The budget is the law's own: a wider one excuses more.
        assert!(flat_pass(y, 0.05, 0.1).is_empty(), "y {y}: inside a 0.1 mm budget");
        assert_eq!(flat_pass(y, 0.15, 0.1), vec![Warning::Gouge { at: 0 }], "y {y}: past a 0.1 mm budget");
    }
}

#[test]
fn the_flute_depth_is_read_along_the_flats_normal_not_the_ray() {
    // 5.5 mm off the crown the ray out of the axis meets the flat 43
    // degrees off its normal: 0.09 mm into the flat is 0.122 mm along
    // the ray. Read along the ray it would be a false gouge of a cut
    // that keeps its 0.1 mm budget.
    let w = flat_pass(5.5, 0.09, 0.1);
    assert!(w.is_empty(), "0.09 mm into the flat keeps the 0.1 mm budget: {w:?}");
    assert_eq!(flat_pass(5.5, 0.12, 0.1), vec![Warning::Gouge { at: 0 }], "0.12 mm does not");
}

#[test]
fn the_flute_read_does_not_hang_on_the_facets_winding() {
    // The same bar wound the other way round (every normal turned
    // inward), and with one flat's facets wound against each other: the
    // depth along the normal is the same depth.
    let inward: Vec<Triangle> = square(6.0).iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect();
    let mixed: Vec<Triangle> = square(6.0).iter().enumerate().map(|(i, t)| if i % 2 == 0 { *t } else { Triangle::new(t.a, t.c, t.b) }).collect();
    for part in [&inward, &mixed] {
        for y in [-4.0, 0.0, 4.0] {
            assert_eq!(flat_pass_on(part, y, 0.05, 0.01), vec![Warning::Gouge { at: 0 }], "y {y}");
            assert!(flat_pass_on(part, y, 0.009, 0.01).is_empty(), "y {y}");
        }
    }
}

#[test]
fn a_flute_budget_no_number_holds_fails_closed() {
    // The tool a full 14 mm clear of the bar: nothing to read, and still
    // never a pass on a budget that is no budget - the law cannot judge
    // the flute, so the path reads not judged (#7156's rule), which
    // holds the post.
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.01] {
        let w = flat_pass(0.0, -14.0, bad);
        assert_eq!(w, vec![Warning::EnvelopeUnjudged { at: 0, why: EnvelopeUnjudgedWhy::Unjudgeable }], "flute_allow {bad}");
        assert!(w.iter().all(Warning::blocks_post), "flute_allow {bad}: the post is held");
    }
    assert!(flat_pass(0.0, -14.0, 0.0).is_empty(), "a zero budget is a budget");
}

/// A plunge to `z` at X 10, then a feed 40 mm along X while the head
/// leans 60 degrees the other way, beside a flange of stock standing
/// 40 mm off the axis: the coordinated samples keep every band clear of
/// the flange, a head that finishes its lean early does not.
fn lean_away_from_a_flange(z: f64) -> Vec<Warning> {
    let lean = angles_to_axis([0.0, 60.0, 0.0]).unwrap_or([0.0, 0.0, 1.0]);
    let s = lean[0].signum();
    assert!(lean[0].abs() > 0.8 && lean[1].abs() < 1e-9, "the lean stands in XZ: {lean:?}");
    let mut stock = square(6.0);
    // The flange: X 20..24 on the side the head leans to.
    for t in square(40.0) {
        let q = |p: Point3| Point3::new(s * if p.x < 0.0 { 20.0 } else { 24.0 }, p.y, p.z);
        stock.push(Triangle::new(q(t.a), q(t.b), q(t.c)));
    }
    let up = [0.0, 0.0, 1.0];
    let moves = vec![
        feed(Point3::new(s * 10.0, 0.0, 20.0), Point3::new(s * 10.0, 0.0, z), up),
        feed(Point3::new(s * 10.0, 0.0, z), Point3::new(-s * 30.0, 0.0, z), lean),
    ];
    both(&RotaryTurns::Letters, &path(moves), &X_AXIS, (Some(&stock), &square(6.0)), &long_flute(), 0.01)
}

#[test]
fn a_finding_of_the_field_law_stays_the_one_shown() {
    // Tip 2 mm above the flat: the flute stays clear through the lean,
    // and the one finding is the sweep's.
    let w = lean_away_from_a_flange(8.0);
    assert!(matches!(w.as_slice(), [Warning::SweepHit { at: 1, .. }]), "the fixture's sweep finding: {w:?}");
    // Tip 0.5 mm in the flat: both moves gouge. The turning move keeps the
    // sweep's finding, the plunge has none and is named for the flute.
    let w = lean_away_from_a_flange(5.5);
    assert!(matches!(w.as_slice(), [Warning::SweepHit { at: 1, .. }, Warning::Gouge { at: 0 }]), "{w:?}");
}

#[test]
fn a_band_hit_on_the_same_move_keeps_its_named_finding() {
    // The short-fluted cutter 3.5 mm into the flat: the flute is deep in
    // the part and the shank behind it is too. The band's finding, with
    // its spot and depth, is the one kept.
    let p = path(vec![feed(Point3::new(-2.0, 0.0, 2.5), Point3::new(2.0, 0.0, 2.5), [0.0, 0.0, 1.0])]);
    let w = both(&RotaryTurns::Letters, &p, &X_AXIS, (None, &square(6.0)), &cutter(), 0.01);
    assert!(matches!(w.as_slice(), [Warning::ShankHit { at: 0, part: true, point: Some(_), .. }]), "{w:?}");
}

/// A stepped shaft along world X from -4 to 10: a square bar with
/// flats 4 off the axis everywhere, and a square shoulder with flats 8
/// off it for X below `w`. The wall at `w` is a face normal to the
/// axis: no ray out of the axis reads it, only the steps either side.
fn shoulder(w: f64) -> Vec<Triangle> {
    let block = |h: f64, x0: f64, x1: f64| {
        let c = [(h, h), (-h, h), (-h, -h), (h, -h)];
        let mut f = Vec::new();
        for i in 0..4 {
            let ((ya, za), (yb, zb)) = (c[i], c[(i + 1) % 4]);
            let (a, b) = (Point3::new(x0, ya, za), Point3::new(x0, yb, zb));
            let (c2, d) = (Point3::new(x1, yb, zb), Point3::new(x1, ya, za));
            f.push(Triangle::new(a, b, c2));
            f.push(Triangle::new(a, c2, d));
        }
        // The wall's own face at x1, for a closed step.
        let q = |(y, z): (f64, f64)| Point3::new(x1, y, z);
        f.push(Triangle::new(q(c[0]), q(c[1]), q(c[2])));
        f.push(Triangle::new(q(c[0]), q(c[2]), q(c[3])));
        f
    };
    let mut f = block(4.0, -4.0, 10.0);
    f.extend(block(8.0, -4.0, w));
    f
}

/// How many of 50 wall stations, 0.005 mm apart across one 0.25 mm
/// cell, convict an upright 6 mm ball (10 mm of flute) standing on the
/// low step's top flat with its side `into` mm into the shoulder's wall,
/// fed 2 mm across the crown, at a flute budget `budget`.
fn shoulder_sweep(budget: f64, into: f64) -> usize {
    (0..50)
        .filter(|&i| {
            let w = 0.005 * i as f64;
            let x = w + 3.0 - into;
            let p = path(vec![feed(Point3::new(x, -1.0, 4.0), Point3::new(x, 1.0, 4.0), [0.0, 0.0, 1.0])]);
            let got = both(&RotaryTurns::Letters, &p, &X_AXIS, (None, &shoulder(w)), &long_flute(), budget);
            assert!(got.iter().all(|g| *g == Warning::Gouge { at: 0 }), "wall at {w}: only the flute is read: {got:?}");
            !got.is_empty()
        })
        .count()
}

#[test]
fn a_flute_against_a_shoulder_wall_is_read_by_its_depth_into_the_wall() {
    // Inside the budget against a wall normal to the axis - tangent, or
    // 0.03 mm in at a 0.05 mm budget, 0.08 mm at 0.1 - is the cut
    // itself, wherever the wall stands between the rays: silent.
    for (budget, into) in [(0.01, 0.005), (0.05, 0.0), (0.05, 0.03), (0.1, 0.08)] {
        assert_eq!(shoulder_sweep(budget, into), 0, "{into} mm into the wall at a {budget} mm budget");
    }
    // A cell or more past the budget: a gouge at every wall station.
    // (Between the budget and a cell past it, the wall is read only
    // where a ray's station falls inside the shrunk flute's reach past
    // the wall: the field's cell width, stated in the decision file.)
    for (budget, into) in [(0.01, 0.26), (0.05, 0.3), (0.1, 0.35)] {
        assert_eq!(shoulder_sweep(budget, into), 50, "{into} mm into the wall at a {budget} mm budget");
    }
}

/// A square bar whose top flat rises 0.05 mm per mm along +X (Z 6 at
/// X 30), from X -45 to 45.
fn taper() -> Vec<Triangle> {
    let h = |x: f64| 6.0 + 0.05 * (x - 30.0);
    let c = |x: f64| [(h(x), h(x)), (-h(x), h(x)), (-h(x), -h(x)), (h(x), -h(x))];
    let (l, r) = (c(-45.0), c(45.0));
    let mut f = Vec::new();
    for i in 0..4 {
        let (a, b) = (Point3::new(-45.0, l[i].0, l[i].1), Point3::new(-45.0, l[(i + 1) % 4].0, l[(i + 1) % 4].1));
        let (c2, d) = (Point3::new(45.0, r[(i + 1) % 4].0, r[(i + 1) % 4].1), Point3::new(45.0, r[i].0, r[i].1));
        f.push(Triangle::new(a, b, c2));
        f.push(Triangle::new(a, c2, d));
    }
    f
}

/// The tool lying along +X over the rising flat (tip at X 27, the
/// ball's centre at X 30, the flute cylinder to X 37, a 1.5 mm neck and
/// holder past it), its flute's far end `into` mm into the flat along
/// the flat's normal; the ball stays 0.35 mm clear of it. Fed 2 mm
/// across the crown at a 0.01 mm budget.
fn lying_flute(into: f64) -> Vec<Warning> {
    let lie = angles_to_axis([0.0, 90.0, 0.0]).unwrap_or([0.0, 0.0, 1.0]);
    assert!((lie[0] - 1.0).abs() < 1e-9, "the tool lies along +X: {lie:?}");
    let z = 6.0 + 0.05 * 7.0 + 3.0 - into * (1.0f64 + 0.05 * 0.05).sqrt();
    let p = path(vec![feed(Point3::new(27.0, -1.0, z), Point3::new(27.0, 1.0, z), lie)]);
    let tool = Cutter { flute_len: 10.0, shank_radius: 1.5, holder_radius: 1.5, ..cutter() };
    both(&RotaryTurns::Letters, &p, &X_AXIS, (None, &taper()), &tool, 0.01)
}

#[test]
fn a_flute_cylinder_in_the_part_is_a_gouge_with_the_ball_clear() {
    // Only the flute cylinder's far end meets the rising flat: the ball
    // is 0.3 mm and more clear of it. Past the budget it is the flute in
    // the part.
    for into in [0.02, 0.05, 0.2] {
        assert_eq!(lying_flute(into), vec![Warning::Gouge { at: 0 }], "{into} mm in");
    }
    for into in [-0.1, 0.0, 0.009] {
        let w = lying_flute(into);
        assert!(w.is_empty(), "{into} mm in: {w:?}");
    }
}

/// `p` turned `deg` degrees about the bar's axis (world X).
fn turned(p: Point3, deg: f64) -> Point3 {
    let (s, c) = deg.to_radians().sin_cos();
    Point3::new(p.x, p.y * c - p.z * s, p.y * s + p.z * c)
}

/// [`flat_pass`]'s feed with the ball's centre at (0, `y`, 9 - `push`)
/// and the tool axis `a`, the bar and the whole pass turned `deg`
/// degrees about the bar's axis.
fn turned_pass(deg: f64, y: f64, push: f64, a: [f64; 3]) -> Vec<Warning> {
    let c = Point3::new(0.0, y, 9.0 - push);
    let tip = |x: f64| turned(Point3::new(c.x + x - 3.0 * a[0], c.y - 3.0 * a[1], c.z - 3.0 * a[2]), deg);
    let ax = turned(Point3::new(a[0], a[1], a[2]), deg);
    let part: Vec<Triangle> = square(6.0).iter().map(|t| Triangle::new(turned(t.a, deg), turned(t.b, deg), turned(t.c, deg))).collect();
    both(&RotaryTurns::Letters, &path(vec![feed(tip(-2.0), tip(2.0), [ax.x, ax.y, ax.z])]), &X_AXIS, (None, &part), &long_flute(), 0.01)
}

#[test]
fn the_flute_read_holds_at_every_station_angle_and_lean() {
    // Across the column wrap (179.9, 180, -179.9) and between rays, on
    // the crown and off it, upright and leaning 30 degrees forward, to
    // the side and 75 degrees forward: 0.05 mm past the flat is a gouge,
    // 0.009 mm (inside the 0.01 mm budget) silent.
    let (s30, c30) = 30f64.to_radians().sin_cos();
    let (s75, c75) = 75f64.to_radians().sin_cos();
    for a in [[0.0, 0.0, 1.0], [s30, 0.0, c30], [0.0, s30, c30], [s75, 0.0, c75]] {
        for deg in [45.0, 135.3, 179.9, 180.0, -179.9] {
            for y in [0.0, 4.0] {
                assert_eq!(turned_pass(deg, y, 0.05, a), vec![Warning::Gouge { at: 0 }], "{deg} deg, y {y}, axis {a:?}");
                let w = turned_pass(deg, y, 0.009, a);
                assert!(w.is_empty(), "{deg} deg, y {y}, axis {a:?}: {w:?}");
            }
        }
    }
}

#[test]
fn a_flat_end_mills_bottom_is_read_by_its_depth_too() {
    // A 6 mm flat end mill upright on the top flat: its flat bottom is a
    // free face, shrunk upward by the budget like its side inward.
    let flat = Cutter { corner_r: 0.0, flute_len: 10.0, shank_radius: 3.0, ..cutter() };
    let pass = |push: f64| both(&RotaryTurns::Letters, &path(vec![feed(Point3::new(-2.0, 1.0, 6.0 - push), Point3::new(2.0, 1.0, 6.0 - push), [0.0, 0.0, 1.0])]), &X_AXIS, (None, &square(6.0)), &flat, 0.01);
    for push in [0.0, 0.005, 0.009] {
        assert!(pass(push).is_empty(), "{push} mm in: {:?}", pass(push));
    }
    for push in [0.02, 0.5] {
        assert_eq!(pass(push), vec![Warning::Gouge { at: 0 }], "{push} mm in");
    }
}

#[test]
fn a_tool_no_wider_than_the_budget_is_read_by_its_distance_from_the_skin() {
    // A 0.08 mm ball at a 0.05 mm budget cannot be shrunk: its points on
    // the rays are read by their distance from the part's skin. Fed with its
    // samples on the row centres over the crown column, past the budget
    // it is a gouge, inside it silent.
    let tool = Cutter { radius: 0.04, corner_r: 0.04, flute_len: 10.0, shank_radius: 3.0, holder_radius: 5.0, ..cutter() };
    let pass = |push: f64| {
        let z = 6.0 - push;
        let p = path(vec![feed(Point3::new(-1.875, 0.0, z), Point3::new(2.125, 0.0, z), [0.0, 0.0, 1.0])]);
        both(&RotaryTurns::Letters, &p, &X_AXIS, (None, &square(6.0)), &tool, 0.05)
    };
    for push in [0.06, 0.2, 2.0] {
        assert_eq!(pass(push), vec![Warning::Gouge { at: 0 }], "{push} mm in");
    }
    for push in [0.0, 0.03, 0.045] {
        let w = pass(push);
        assert!(w.is_empty(), "{push} mm in: {w:?}");
    }
}

#[test]
fn a_ball_across_the_axis_is_read_where_the_part_is_thinner_than_the_budget() {
    // A rod 0.005 mm off the axis, thinner than the 0.01 mm budget on
    // every ray: no ray's whole-piece entry stands a budget below `P`,
    // so only the on-axis arm admits the read. The ball's centre on
    // the axis holds the rod deep inside the shrunk ball: a gouge. The
    // ball's tip on the axis (0.005 mm into the rod): silent.
    let pass = |z: f64| both(&RotaryTurns::Letters, &path(vec![feed(Point3::new(-2.0, 0.0, z), Point3::new(2.0, 0.0, z), [0.0, 0.0, 1.0])]), &X_AXIS, (None, &square(0.005)), &long_flute(), 0.01);
    assert_eq!(pass(-3.0), vec![Warning::Gouge { at: 0 }], "the ball's centre on the axis");
    let w = pass(0.0);
    assert!(w.is_empty(), "the ball's tip on the axis: {w:?}");
}

#[path = "rotary_flute_edge_tests.rs"]
mod edges;
