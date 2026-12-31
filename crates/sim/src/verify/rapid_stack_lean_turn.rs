//! Law (d7) ([`super::rapid_stack_lean`]): the turns of the tool axis that a machine can make either way round (#8085, #9729), for a rapid that the law reads and for a cut before it (#9769). Provenance: plane geometry of the rotary letters (RS-274 states an end angle, not a way round); our own reading, no vendor material consulted.

use super::midpose::{self, Pose};

use crate::cl::{axis_to_angles, normalize_axis, MoveKind, Toolpath};

/// The least turn in B, or about X, that a machine can make either way round, degrees: 180
/// less the step of an angle in a program. The posts write three decimals, so each of the
/// two letters is up to 0.0005 off. The walls of an STL (32-bit numbers) are some 1e-6
/// degrees off the vertical, and the program then has the same half turn.
const HALF_TURN: f64 = 180.0 - TURN_STEP;
/// The step of an angle in a program, degrees.
const TURN_STEP: f64 = 1e-3;
/// The least sweep of the axis by its B, degrees, that the words of a finding call a turn. At
/// A 90 the B is rounding, and a half turn in it moves nothing (#9823).
const B_TURN: f64 = 5.0;

/// The unit axis of a pose, `None` for one that is no direction.
pub(super) fn unit(a: Pose) -> Option<[f64; 3]> {
    a.map_or(Some([0.0, 0.0, 1.0]), normalize_axis)
}

/// Whether the turn from `a` to `b` is a half turn in B or more.
pub(super) fn half_turn_in_b(a: [f64; 3], b: [f64; 3]) -> bool {
    (axis_to_angles(b)[1] - axis_to_angles(a)[1]).abs() >= HALF_TURN
}

/// The angles about X of a turn between two poses in the YZ plane that is a half turn
/// or more: B does not show it.
fn half_turn_about_x(a: [f64; 3], b: [f64; 3]) -> Option<(f64, f64)> {
    midpose::turn_about_x(a, b).filter(|(from, to)| (to - from).abs() >= HALF_TURN)
}

/// How many of the [`ways_about_x`], from the first, go over the tip and under it.
pub(super) const OVER_AND_UNDER: usize = 2;

/// The ways of a [`half_turn_about_x`] as letters, from and to; none for another turn. The
/// first [`OVER_AND_UNDER`] hold B at 0.
///
/// B held at 0 goes over the tip or under it. Where the two poses are at A 90 and A -90, B does
/// not move the axis, and the sign of a rounding error in X makes it 90 or -90 (#10007). So the
/// turn is read past each side in X too (B 90), and with the letters of the poses themselves and
/// A the other way round. Where the rounding differs at the two ends, B makes a half turn too, and
/// each of the two letters can go either way: A the other way round is read with each way of B.
/// The caller reads the two ways of B with the canonical A.
pub(super) fn ways_about_x(a: [f64; 3], b: [f64; 3]) -> Vec<([f64; 3], [f64; 3])> {
    let Some((from, to)) = half_turn_about_x(a, b) else { return Vec::new() };
    let round = |from: f64, to: f64| if to >= from { to - 360.0 } else { to + 360.0 };
    let held = |b: f64| [to, round(from, to)].map(|end| ([from, b, 0.0], [end, b, 0.0]));
    let mut ways = held(0.0).to_vec();
    if [from, to].iter().all(|a| (a.abs() - 90.0).abs() <= TURN_STEP) {
        ways.extend(held(90.0));
        let (la, lb) = (axis_to_angles(a), axis_to_angles(b));
        let a_round = round(la[0], lb[0]);
        ways.push((la, [a_round, lb[1], lb[2]]));
        if half_turn_in_b(a, b) {
            ways.push((la, [a_round, round(la[1], lb[1]), lb[2]]));
        }
    }
    ways
}

/// Whether a machine can turn from `a` to `b` either way round.
pub(super) fn two_ways(a: [f64; 3], b: [f64; 3]) -> bool {
    half_turn_in_b(a, b) || half_turn_about_x(a, b).is_some()
}

/// Whether move `at` is a rapid that turns the tool axis by a half turn or more, so that a
/// machine can go either way round and this law reads the two ways (#9729). The words of a
/// finding on it name the turn and the way out. A half turn in B that leaves the axis where it
/// is ([`B_TURN`]) is no turn in these words; the law still reads its two ways.
#[must_use]
pub fn turns_two_ways(path: &Toolpath, at: usize) -> bool {
    let Some(m) = path.moves.get(at).filter(|m| m.kind == MoveKind::Rapid) else { return false };
    // The modal pose, as `midpose::poses` reads it: the first move starts on its own.
    let held = path.moves.iter().take(at).rev().find_map(|m| m.axis).or(if at == 0 { m.axis } else { None });
    let (Some(a), Some(b)) = (unit(held), unit(m.axis.or(held))) else { return false };
    (half_turn_in_b(a, b) && midpose::b_sweep(a, b) >= B_TURN) || half_turn_about_x(a, b).is_some()
}
