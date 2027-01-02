//! More pins of the flute pass (#7575, #7667): where a cut starts, tools
//! with no shape or little flute, and a flute that ends inside its ball
//! (#9852). Our own fixtures; no vendor material.

use super::*;

/// The flute pass alone, on the letters, over `part`.
fn alone(p: &Toolpath, part: &[Triangle], tool: &Cutter, allow: f64) -> Vec<Warning> {
    rotary_flute_hits(&RotaryTurns::Letters, p, &X_AXIS, (None, part), tool, &FluteLaw { cell: 0.25, step: 0.25, allow })
}

const UP: [f64; 3] = [0.0, 0.0, 1.0];

#[test]
fn a_tool_with_no_shape_is_not_judged_and_says_so_once() {
    // No radius: neither law can read the tool. Each fails closed on its
    // own, and the two together say it one time.
    let none = Cutter { radius: 0.0, ..long_flute() };
    let p = path(vec![feed(Point3::new(-2.0, 0.0, 20.0), Point3::new(2.0, 0.0, 20.0), UP)]);
    let closed = vec![Warning::EnvelopeUnjudged { at: 0, why: EnvelopeUnjudgedWhy::Unjudgeable }];
    assert_eq!(alone(&p, &square(6.0), &none, 0.01), closed);
    assert_eq!(both(&RotaryTurns::Letters, &p, &X_AXIS, (None, &square(6.0)), &none, 0.01), closed);
}

#[test]
fn the_start_of_the_first_cut_is_read() {
    // The flute stands 0.1 mm in the flat only where the first move
    // starts: one sample on it is out of the part.
    let p = path(vec![feed(Point3::new(0.0, 0.0, 5.9), Point3::new(0.0, 0.0, 9.0), UP)]);
    assert_eq!(alone(&p, &square(6.0), &long_flute(), 0.01), vec![Warning::Gouge { at: 0 }]);
}

#[test]
fn a_move_is_read_from_where_the_tool_stands() {
    // The second move says that it starts beside the bar, where it ends.
    // The tool stands on the other side: it goes through the bar.
    let (left, right) = (Point3::new(0.0, -12.0, 0.0), Point3::new(0.0, 12.0, 0.0));
    let p = path(vec![feed(right, right, UP), feed(left, left, UP)]);
    assert_eq!(alone(&p, &square(6.0), &long_flute(), 0.01), vec![Warning::Gouge { at: 1 }]);
}

#[test]
fn a_bull_nose_on_its_corner_is_not_read_by_the_cylinder_round_it() {
    // R 3 with a 1 mm corner, leaning 30 degrees, its corner tangent to the
    // flat: the cylinder round the tool would stand 0.37 mm in the part.
    let (s, c) = 30f64.to_radians().sin_cos();
    let bull = Cutter { corner_r: 1.0, ..long_flute() };
    let z = 6.0 + 1.0 + 2.0 * s - c;
    let p = path(vec![feed(Point3::new(-2.0, 0.0, z), Point3::new(2.0, 0.0, z), [s, 0.0, c])]);
    assert_eq!(alone(&p, &square(6.0), &bull, 0.01), vec![]);
}

#[test]
fn a_flute_shorter_than_the_budget_is_not_read_past_its_end() {
    // A flat tool with 0.05 mm of flute, 0.08 mm in the flat at a 0.1 mm
    // budget: inside the budget, and the part over the flute is not its cut.
    // 5 mm off the crown, where the slanting rays run 0.11 mm in the flute.
    let flat = Cutter { corner_r: 0.0, flute_len: 0.05, ..long_flute() };
    let p = |z: f64| path(vec![feed(Point3::new(-2.0, 5.0, z), Point3::new(2.0, 5.0, z), UP)]);
    assert_eq!(alone(&p(5.92), &square(6.0), &flat, 0.1), vec![]);
    assert_eq!(alone(&p(5.5), &square(6.0), &flat, 0.1), vec![Warning::Gouge { at: 0 }]);
}

#[test]
fn the_flute_over_a_balls_centre_keeps_its_foot_when_it_shrinks() {
    // A 0.6 mm ball at a 0.2 mm budget, lying along X in a plate 0.06 mm
    // thick: the plate meets it 0.15 mm over the ball's centre. The shrunk
    // ball ends 0.1 mm over it, and the flute cylinder goes on from there.
    let plate: Vec<Triangle> = square(6.0)
        .iter()
        .map(|t| {
            let q = |p: Point3| Point3::new(if p.x < 0.0 { 0.0 } else { 0.06 }, p.y, p.z);
            Triangle::new(q(t.a), q(t.b), q(t.c))
        })
        .collect();
    let tool = Cutter { radius: 0.3, corner_r: 0.3, ..long_flute() };
    let at = |over: f64| Point3::new(0.03 - 0.3 - over, 0.0, 4.0);
    let pass = |over: f64| alone(&path(vec![feed(at(over), at(over), [1.0, 0.0, 0.0])]), &plate, &tool, 0.2);
    assert_eq!(pass(0.15), vec![Warning::Gouge { at: 0 }]);
    // The plate 0.15 mm under the centre is not a budget deep in the ball.
    assert_eq!(pass(-0.15), vec![]);
}

/// The 6 mm ball lying across the top flat of [`square`], its axis along Y
/// and its middle `deep` mm in the flat, with `flute` mm of flute.
fn lying(flute: f64, deep: f64) -> (Toolpath, Cutter) {
    let at = |x: f64| Point3::new(x, -3.0, 6.0 + 3.0 - deep);
    (path(vec![feed(at(-2.0), at(2.0), [0.0, 1.0, 0.0])]), Cutter { flute_len: flute, ..long_flute() })
}

#[test]
fn a_ball_over_the_end_of_its_flute_is_the_shanks_to_judge() {
    // 0.1 mm deep at the middle of the ball. The flute ends 1 mm under the
    // middle, where the ball is 0.17 mm narrower: it stands clear.
    let (p, short) = lying(2.0, 0.1);
    assert_eq!(alone(&p, &square(6.0), &short, 0.01), vec![]);
    // The shank is in the part, and the field law says so: one finding.
    let w = both(&RotaryTurns::Letters, &p, &X_AXIS, (None, &square(6.0)), &short, 0.01);
    assert!(matches!(w.as_slice(), [Warning::ShankHit { at: 0, part: true, .. }]), "{w:?}");
    // With the whole ball in the flute the same pass is a gouge.
    let (p, whole) = lying(6.0, 0.1);
    assert_eq!(alone(&p, &square(6.0), &whole, 0.01), vec![Warning::Gouge { at: 0 }]);
}

/// A ball of R 3 with `flute` mm of flute at a budget of 1 mm, lying along X
/// over a plate from `x0` to `x1`, its middle at X 0 and 1.15 mm deep.
fn over_a_plate(flute: f64, x0: f64, x1: f64) -> Vec<Warning> {
    let q = |p: Point3| Point3::new(if p.x < 0.0 { x0 } else { x1 }, p.y, p.z);
    let plate: Vec<Triangle> = square(6.0).iter().map(|t| Triangle::new(q(t.a), q(t.b), q(t.c))).collect();
    let at = Point3::new(-3.0, 0.0, 6.0 + 3.0 - 1.15);
    alone(&path(vec![feed(at, at, [1.0, 0.0, 0.0])]), &plate, &Cutter { flute_len: flute, ..long_flute() }, 1.0)
}

#[test]
fn the_part_of_a_ball_that_is_in_the_flute_is_read_by_its_depth() {
    let short = |flute: f64| Cutter { flute_len: flute, ..long_flute() };
    let upright = |y: f64, push: f64, flute: f64| {
        let (a, b) = (Point3::new(-2.0, y, 6.0 - push), Point3::new(2.0, y, 6.0 - push));
        alone(&path(vec![feed(a, b, UP)]), &square(6.0), &short(flute), 0.1)
    };
    // Off the crown, where the slanting ray reads 0.122 mm for 0.09 mm.
    assert_eq!(upright(5.5, 0.09, 2.0), vec![], "along the normal, inside the budget");
    assert_eq!(upright(5.5, 0.12, 2.0), vec![Warning::Gouge { at: 0 }]);
    // Less flute than the budget: nothing of it is left when it shrinks.
    assert_eq!(upright(0.0, 0.5, 0.05), vec![Warning::Gouge { at: 0 }]);
    // Lying across the bar, the flute ends 1 mm under the middle of the ball
    // and 0.97 mm deep; the middle is 1.2 mm deep. Budget 1 mm.
    let at = |x: f64| Point3::new(x, 1.0, 6.0 + 3.0 - 1.2);
    let lying = |flute: f64| alone(&path(vec![feed(at(-2.0), at(2.0), [0.0, 1.0, 0.0])]), &square(6.0), &short(flute), 1.0);
    assert_eq!(lying(2.0), vec![], "the ball over the flute is not read");
    assert_eq!(lying(6.0), vec![Warning::Gouge { at: 0 }]);
}

#[test]
fn a_flute_that_ends_in_the_ball_shrinks_at_its_skin_only() {
    // The flute ends 0.1 mm under the middle; the plate is 0.3 to 0.5 mm
    // under it: the end of the flute is no skin, so it is read to the end.
    assert_eq!(over_a_plate(2.9, -0.5, -0.3), vec![Warning::Gouge { at: 0 }]);
    // The flute ends 2.9 mm over the middle: the cylinder starts at the
    // middle also when it shrinks, and is wider there than the shrunk ball.
    assert_eq!(over_a_plate(5.9, 0.8, 1.0), vec![Warning::Gouge { at: 0 }]);
}
