//! #9408, review: the work on one side of `Body::side_reach` has a limit. The pins count
//! the steps of the work, not the time. That the side holds the metal has its pins in
//! `tests/stock_carry/side_reach.rs`.
//! Provenance: plain geometry of round passes; no vendor material consulted.

use std::cell::Cell;

use super::super::{Body, CarriedStock, CarryTurn, Dexel, SimOp};
use super::WORK;
use crate::cl::{ArcMove, ArcPlane, Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;

/// `(x, y, z) -> (x, z, -y)`: the old top is the side at +Y.
const X_M90: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]];
/// `(x, y, z) -> (z, y, -x)`: the old top is the side at +X.
const Y_90: [[f64; 3]; 3] = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
const FLOOR: f64 = 8.0;

/// A block of 24 mm that round passes with a cutter of 12 mm cut to [`FLOOR`], on its edge:
/// half circles of 3 mm radius, `pitch` apart in rows of 4 mm, as an Adaptive makes them. Each one goes `rise` mm up or down.
fn cut_round(corner: f64, pitch: f64, rise: f64) -> Body {
    let block = Dexel::block(-12.0, -12.0, 12.0, 12.0, 9.0, 0.75).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(block, 0.0));
    let half = |x: f64, y: f64, side: f64| {
        let end = |s: f64| Point3::new(x + 3.0 * s, y, FLOOR + 0.5 * rise * (1.0 + s));
        let arc = Some(ArcMove { center: Point2::new(x, y), ccw: true, plane: ArcPlane::Xy });
        Move { arc, ..Move::new(MoveKind::Feed, end(side), end(-side), Some(600.0)) }
    };
    let mut moves = Vec::new();
    for row in 0..8 {
        for i in 0..=(30.0 / pitch) as i32 {
            let (x, y) = (-15.0 + pitch * f64::from(i), -15.0 + 4.0 * f64::from(row));
            moves.extend([half(x, y, 1.0), half(x, y, -1.0)]);
        }
    }
    stock.simulate(&[SimOp { moves: &moves, radius: 6.0, ball: false, cone: None, corner: Some(corner) }]).expect("cuts");
    let turn = CarryTurn::from_matrix(X_M90, [0.0; 3]).expect("on its edge");
    stock.carry_through(&turn).expect("turned").into_body().expect("body")
}

/// The level parts of round passes cover the face: one read finds it, and the cuts show
/// that nothing stands past it. Without that, 20,000 reads were done here, each with more
/// than 10,000 steps.
#[test]
fn a_face_that_round_passes_cut_level_needs_few_reads() {
    for pitch in [4.0, 1.5] {
        let ((_, hi), (work, floors)) = cut_round(1.0, pitch, 0.0).side_reach_counted().expect("a body with its record");
        // A read beside an arc ends up to 0.004 mm past the metal.
        assert!(hi.y >= FLOOR && hi.y <= FLOOR + 0.0045, "pitch {pitch}: side {}", hi.y);
        assert!(work < 2_500_000 && floors < 100_000, "pitch {pitch}: {work} steps, {floors} floors");
    }
}

/// Far from the origin two numbers beside each other are further apart than the closest read:
/// 0.0001 mm at 1e12 mm and 0.1 mm at 1e15 mm. Each search still ends, and the side still
/// holds the metal. The offset is along the outward direction, along the side, and on both.
#[test]
fn a_side_far_from_the_origin_is_found_and_holds_the_metal() {
    let mut far = 0;
    for ball in [false, true] {
        for offset in [1e6, 1e9, 1e12, 1e13, 1e14, 1e15] {
            for (dx, dy) in [(0.0, offset), (offset, 0.0), (offset, -offset)] {
                let block = Dexel::block(-12.0, -12.0, 12.0, 12.0, 9.0, 0.75).expect("block");
                let mut stock = CarriedStock::Column(Body::on_floor(block, 0.0));
                let moves: Vec<Move> = (-3..=3).map(|i| 6.0 * f64::from(i)).map(|x| Move::new(MoveKind::Feed, Point3::new(x, -30.0, FLOOR), Point3::new(x, 30.0, FLOOR), Some(600.0))).collect();
                stock.simulate(&[SimOp { moves: &moves, radius: 6.0, ball, cone: None, corner: None }]).expect("cuts");
                let Ok(turn) = CarryTurn::from_matrix(X_M90, [dx, dy, 0.0]) else { continue };
                // A carry that refuses such numbers is an answer too.
                let Ok(body) = stock.carry_through(&turn).and_then(CarriedStock::into_body) else { continue };
                let Some((lo, hi)) = body.side_reach() else { continue };
                far += usize::from(offset >= 1e12);
                // The cusps of the ball stand 6 - sqrt(27) = 0.804 mm over the floor.
                let top = FLOOR + if ball { 6.0 - 27f64.sqrt() } else { 0.0 };
                // Some steps of the numbers there.
                let step = 4.0 * offset * f64::EPSILON + 1e-6;
                let what = format!("ball {ball}, ({dx}, {dy}): {lo:?} to {hi:?}");
                assert!(hi.y - dy >= top - step && lo.y - dy <= step, "short, {what}");
                assert!(lo.x - dx <= -12.0 + step && hi.x - dx >= 12.0 - step, "short along the side, {what}");
                assert!(hi.y - dy <= 9.0 + step, "past the uncut stock, {what}");
            }
        }
    }
    assert!(far > 0, "no body far from the origin was read");
}

/// Ball grooves along Y, 6 mm apart, seen from their side: a line along them has metal where
/// the circles of the ball leave it, and nowhere else. The exact read spends its budget on some
/// of the lines beside a groove. The coarse read settles each one, and it loses no metal.
#[test]
fn a_line_that_the_exact_read_refuses_is_read_coarsely() {
    let (tip, r) = (4.0, 6.0);
    let block = Dexel::block(-12.0, -20.0, 12.0, 20.0, 9.0, 0.75).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(block, 0.0));
    let at = |i: i32| -17.375 + 6.0 * f64::from(i);
    let moves: Vec<Move> = (0..7).map(|i| Move::new(MoveKind::Feed, Point3::new(at(i), -35.0, tip), Point3::new(at(i), 35.0, tip), Some(600.0))).collect();
    stock.simulate(&[SimOp { moves: &moves, radius: r, ball: true, cone: None, corner: None }]).expect("cuts");
    let turn = CarryTurn::from_matrix(X_M90, [0.0; 3]).expect("on its edge");
    let body = stock.carry_through(&turn).expect("turned").into_body().expect("body");
    let top = |x: f64| (0..7).map(|i| r * r - (x - at(i)).powi(2)).filter(|d| *d > 0.0).map(|d| tip + r - d.sqrt()).fold(9.0, f64::min);
    // Lines over the whole section. The edge itself is no question there: a read ends less
    // than 0.01 mm past the metal.
    let spread = (0..=110).flat_map(|i| (0..=100).map(move |j| (-11.93 + 0.217 * f64::from(i), 3.013 + 0.0597 * f64::from(j))));
    // Lines 0.0002 mm beside a groove: in the metal, and in the air that the next groove made.
    let beside = (0..7).flat_map(|i| (-29..=29).map(move |j| (i, 0.2 * f64::from(j)))).map(|(i, dx)| (at(i) + dx, tip + r - ((r + 0.0002).powi(2) - dx * dx).sqrt()));
    let (mut air, mut metal) = (0, 0);
    for (x, y) in spread.filter(|(x, y)| (y - top(*x)).abs() >= 0.01).chain(beside).filter(|(x, y)| x.abs() < 11.99 && *y < 8.99) {
        let read = body.settled_spans_at(x, y, &Cell::new(usize::MAX)).expect("each line is settled");
        let long: f64 = read.iter().map(|(lo, hi)| hi - lo).sum();
        let stands = y < top(x);
        assert!((long - if stands { 40.0 } else { 0.0 }).abs() < 0.01, "({x}, {y}), top {}: {read:?}", top(x));
        if body.continuous_spans_at(x, y).is_err() {
            *if stands { &mut metal } else { &mut air } += 1;
        }
    }
    assert!(air > 10 && metal > 10, "lines that the exact read refuses: {air} in air, {metal} in metal");
}

/// Round passes that also go up and down leave ridges over all of the face, and a ray beside
/// them is slow: the reads come to their limit. What is open then counts as metal up to the
/// limit of the cuts, so the side holds the ridges and does not go to the uncut stock.
#[test]
fn the_work_on_a_side_of_ridges_has_a_limit() {
    let body = cut_round(3.0, 6.0, 0.3);
    let ((_, hi), (work, _)) = body.side_reach_counted().expect("a body with its record");
    // The read that comes to the limit is still finished: 25 rays at the most.
    assert!((WORK..WORK + 40_000_000).contains(&work), "{work} steps");
    // The tool profiles on a grid of 0.25 mm, in the plane of the first setup.
    let cuts = &body.dex.history.as_ref().expect("a record").cuts;
    let left = |x: f64, y: f64| cuts.iter().map(|c| c.profile.floor(x, y)).fold(9.0, f64::min);
    let at = |i: i32| -12.0 + 0.25 * f64::from(i);
    let metal = (0..=96).flat_map(|i| (0..=96).map(move |j| left(at(i), at(j)))).fold(f64::NEG_INFINITY, f64::max);
    assert!(metal > FLOOR + 0.01 && hi.y >= metal - 1e-9 && hi.y <= metal + 0.1, "side {}, metal to {metal}", hi.y);
}

/// A block of 80 x 40 mm that a 12 mm ball finished to [`FLOOR`] in passes along X, `pitch` apart
/// and in moves of 1 mm that are in line but for the last digits, turned by `turn`. `keep`: is the move at this pass and place made?
fn ball_finish(pitch: f64, turn: [[f64; 3]; 3], keep: impl Fn(i32, i32) -> bool) -> Body {
    let block = Dexel::block(-40.0, -20.0, 40.0, 20.0, 9.0, 0.75).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(block, 0.0));
    let passes = (0..=(40.0 / pitch) as i32 + 1).flat_map(|i| (-40..40).map(move |j| (i, j)));
    let moves: Vec<Move> = passes.filter(|(i, j)| keep(*i, *j)).map(|(i, j)| {
        let at = |x: i32| Point3::new(f64::from(x), -20.0 + pitch * f64::from(i) + 1e-14 * f64::from(x % 3), FLOOR);
        Move::new(MoveKind::Feed, at(j), at(j + 1), Some(600.0))
    }).collect();
    stock.simulate(&[SimOp { moves: &moves, radius: 6.0, ball: true, cone: None, corner: None }]).expect("cuts");
    let turn = CarryTurn::from_matrix(turn, [0.0; 3]).expect("on its edge");
    stock.carry_through(&turn).expect("turned").into_body().expect("body")
}

/// #9408, review: a ball finish of a level face. Seen across the passes, a ray meets each
/// ridge. The reads came to their limit and the side was the uncut stock, so a clear rapid
/// was refused. The ridges are the same at each place of the side: one strip shows them all.
#[test]
fn a_ball_finish_across_the_side_needs_few_reads() {
    for pitch in [0.3_f64, 0.5, 1.0] {
        let ridge = FLOOR + 6.0 - (36.0 - 0.25 * pitch * pitch).sqrt();
        let ((_, hi), (work, floors)) = ball_finish(pitch, X_M90, |_, _| true).side_reach_counted().expect("a body with its record");
        assert!(hi.y >= ridge && hi.y <= ridge + 0.005, "pitch {pitch}: side {}, ridge {ridge}", hi.y);
        assert!(work < 1_000_000 && floors < 200_000, "pitch {pitch}: {work} steps, {floors} floors");
        let ((_, hi), _) = ball_finish(pitch, Y_90, |_, _| true).side_reach_counted().expect("a body with its record");
        assert!(hi.x >= ridge && hi.x <= ridge + 0.007, "pitch {pitch}, along the passes: side {}, ridge {ridge}", hi.x);
    }
}

/// Moves that are not made leave a bump on the face. A pass is joined only where the tool goes
/// on without a gap, so no strip hides the bump: the side holds it at each place and size.
#[test]
fn a_gap_in_a_ball_finish_is_held() {
    for (n, (from, passes, long)) in [(-3, 1..40, 14), (-20, 0..30, 9), (11, 20..90, 9), (2, 10..60, 13)].into_iter().enumerate() {
        for turn in [X_M90, Y_90] {
            let body = ball_finish(0.5, turn, |i, j| !(passes.contains(&i) && (from..from + long).contains(&j)));
            let ((_, hi), _) = body.side_reach_counted().expect("a body with its record");
            let side = if turn == X_M90 { hi.y } else { hi.x };
            let cuts = &body.dex.history.as_ref().expect("a record").cuts;
            let left = |x: f64, y: f64| cuts.iter().map(|c| c.profile.floor(x, y)).fold(9.0, f64::min);
            // The bump is where the moves are missing.
            let near = |i: i32| (f64::from(from) + 0.5 * f64::from(i), -20.0 + 0.5 * f64::from(i));
            let metal = (0..=2 * long).flat_map(|i| (0..=80).map(move |j| (near(i).0, near(j).1))).map(|(x, y)| left(x, y)).fold(f64::NEG_INFINITY, f64::max);
            assert!(metal > FLOOR + 0.02, "gap {n} must leave a bump: {metal}");
            assert!(side >= metal - 1e-9, "gap {n}, {turn:?}: side {side}, metal to {metal}");
        }
    }
}
