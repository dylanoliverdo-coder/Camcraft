//! The rapid law of swarf (#6264): a rapid under a lean moves the
//! flute's column between its two move ends, and a control moves G0 on
//! a straight line or as a dogleg. On the open tube of `ruling.rs` a
//! rapid under the pose [1 0 0] passed the tube's end with its column
//! through the wall, and no law judged it. Here each rapid under a lean
//! on the tube is read by an independent reader - the column of each tip
//! on the straight line and on the six dogleg orders, against the
//! tube's exact distance - and each one that the reader finds in the
//! part is a rapid that the guard (`multiaxis::rapid_in_air`) does not
//! prove, on a path that swarf refuses by name (since #6265 the tube
//! posts, with each of its rapids proved). Each pose turn that the
//! guard proves stands the tool's whole reach off the tube: the machine's
//! joints may swing the tool through any direction on a turn.
//!
//! Provenance: our own fixtures (the tube of `ruling.rs`) and design
//! notes; dogleg G0 is general machine-tool practice. No vendor material
//! consulted.
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis (stamp_rapid, stamp_between, swarf).
//! Lane shape (M4.4): seconds.

use camcraft_motion::cl::{is_vertical, MoveKind};
use camcraft_motion::geometry::Point3;
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::{rapid_in_air, swarf5d};

use super::ruling::{control, finish, tube_about, STACK};
use super::swarf_refused::{posted_or_refused, BETWEEN};

const R: f64 = 3.0;
const TOL: f64 = 0.05;
/// The reach of `STACK`: 12 + 20 + 25 long, 10 wide at the holder.
const REACH: f64 = 67.0;
/// The tube: radius 12 about X, open ends at x = -30 and 30.
const RADIUS: f64 = 12.0;
const HALF: f64 = 30.0;
/// The 32-gon's faces stand inside the circle by at most
/// 12 (1 - cos(pi / 32)) = 0.058 mm: the reader's own error.
const CHORD: f64 = 0.06;

/// The distance from `q` to the tube's surface (the circle's, exact).
pub(crate) fn tube_gap(q: Point3) -> f64 {
    let ax = (q.x.abs() - HALF).max(0.0);
    ax.hypot(q.y.hypot(q.z) - RADIUS)
}

fn lerp(a: Point3, b: Point3, t: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
}

/// The tips a rapid runs through: its straight line and each of the six
/// dogleg orders (one axis at a time), every 1/16 of a leg.
pub(crate) fn tips(a: Point3, b: Point3) -> Vec<Point3> {
    let mut out: Vec<Point3> = (0..=16).map(|k| lerp(a, b, k as f64 / 16.0)).collect();
    for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let mut at = [a.x, a.y, a.z];
        let to = [b.x, b.y, b.z];
        for axis in order {
            let from = Point3::new(at[0], at[1], at[2]);
            at[axis] = to[axis];
            let end = Point3::new(at[0], at[1], at[2]);
            out.extend((1..=16).map(|k| lerp(from, end, k as f64 / 16.0)));
        }
    }
    out
}

/// The least gap of the column of each tip (from the ball centre out
/// 100 mm, every 0.25 mm) under pose `a`.
pub(crate) fn column_low(at: &[Point3], a: [f64; 3]) -> f64 {
    let mut low = f64::INFINITY;
    for t in at {
        for k in 0..=400 {
            let s = R + 0.25 * k as f64;
            low = low.min(tube_gap(Point3::new(t.x + a[0] * s, t.y + a[1] * s, t.z + a[2] * s)));
        }
    }
    low
}

fn turn_deg(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos().to_degrees()
}

#[test]
fn every_rapid_under_a_lean_on_the_open_tube_is_in_air_or_refused_by_name() {
    let tube = tube_about(32, 8, RADIUS, HALF);
    let got = swarf5d(&tube, &finish(11.0, -11.0), &control(15.0, 0.0, None), &STACK);
    let refused = matches!(&got, Err(GenError::Ghosted { msg, .. }) if msg.contains(BETWEEN));
    let path = posted_or_refused(got);
    let floor = R - TOL;
    let (mut leaned, mut crossing, mut unproved, mut swings, mut swings_proved) = (0, 0, 0, 0, 0);
    let mut held = [0.0, 0.0, 1.0];
    for (i, m) in path.moves.iter().enumerate() {
        let a0 = held;
        let a1 = m.axis.unwrap_or(held);
        held = a1;
        if m.kind != MoveKind::Rapid || (is_vertical(&a0) && is_vertical(&a1)) {
            continue;
        }
        leaned += 1;
        let proved = rapid_in_air(m.from, a0, m.to, a1, &tube, R, TOL, &STACK);
        unproved += usize::from(!proved);
        let turn = turn_deg(a0, a1);
        if turn < 1e-4 {
            let low = column_low(&tips(m.from, m.to), a0);
            if low < floor - CHORD {
                crossing += 1;
                assert!(!proved, "move {i}: the column stands {:.3} in, and the guard proved it", floor - low);
            }
        } else {
            swings += usize::from(turn > 30.0);
            if proved {
                // The joints may swing the tool through any direction on a
                // turn: each tip of it stands the tool's reach off the tube.
                swings_proved += usize::from(turn > 30.0);
                let low = tips(m.from, m.to).into_iter().map(tube_gap).fold(f64::INFINITY, f64::min);
                assert!(low >= REACH - TOL - CHORD, "move {i}: a proved turn {low:.3} off the tube, within the reach");
            }
        }
    }
    eprintln!(
        "open tube: {leaned} rapids under a lean, {crossing} cross the wall by the reader, {unproved} not \
         proved by the guard; {swings} swings past 30 deg, {swings_proved} proved; refused: {refused}"
    );
    assert!(leaned >= 10, "only {leaned} rapids under a lean on the tube");
    assert!(unproved == 0 || refused, "{unproved} rapids not proved, and swarf posted the tube");
}

/// The rapid of the finding: from beside the tube's end under the pose
/// [1 0 0], down across the end. The reader finds the column through
/// the wall; the guard does not prove it.
#[test]
fn the_rapid_past_the_tube_end_under_a_lying_pose_is_not_proved() {
    let tube = tube_about(32, 8, RADIUS, HALF);
    let a = [1.0, 0.0, 0.0];
    let (from, to) = (Point3::new(-33.540, -3.215, 8.419), Point3::new(-37.961, 3.804, -14.720));
    let low = column_low(&tips(from, to), a);
    assert!(low < R - TOL - CHORD, "the reader finds the column in the wall: {low:.3}");
    assert!(!rapid_in_air(from, a, to, a, &tube, R, TOL, &STACK));
    // The same rapid far beside the tube is proved.
    let far = |p: Point3| Point3::new(p.x, p.y + 200.0, p.z);
    assert!(rapid_in_air(far(from), a, far(to), a, &tube, R, TOL, &STACK));
}

/// The review's class (PR #6282): a turn between two up poses over the
/// tube's top, at a tip height the old rule proved (the floor over the
/// top). A head's joints can swing the tool down through the tube on the
/// way, so the turn is proved only the tool's reach over the top.
#[test]
fn a_turn_between_two_up_poses_over_the_tube_is_proved_only_by_the_reach() {
    let tube = tube_about(32, 8, RADIUS, HALF);
    let (a0, a1) = ([0.939693, 0.059391, 0.336824], [0.173648, -0.171010, 0.969846]);
    let at = |z: f64| Point3::new(0.0, 0.0, z);
    // 5 over the top: the floor (2.95) holds, the reach does not.
    assert!(!rapid_in_air(at(RADIUS + 5.0), a0, at(RADIUS + 5.0), a1, &tube, R, TOL, &STACK));
    assert!(!rapid_in_air(at(RADIUS + REACH - 1.0), a0, at(RADIUS + REACH - 1.0), a1, &tube, R, TOL, &STACK));
    assert!(rapid_in_air(at(RADIUS + REACH), a0, at(RADIUS + REACH), a1, &tube, R, TOL, &STACK));
}
