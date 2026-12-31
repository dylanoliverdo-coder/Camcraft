//! Random paths against the machine itself (#9934): what the rule lets through is read as the machine
//! holds it, and what it refuses is not.
//! Provenance: our own forward kinematics here, a rotation about each stated line (Rodrigues), and not the
//! solver under test; the machine of the tests of #8085.

use super::*;
use crate::cl::{Move, MoveKind, angles_to_axis};
use crate::fixture::a_turn_tests::machine as a_table_with;
use crate::geometry::Point3;

type V = [f64; 3];
const X: V = [1.0, 0.0, 0.0];
const Y: V = [0.0, 1.0, 0.0];
/// How many paths of each kind.
const PATHS: usize = 2_000;
/// Two axes this close are one, radians: about the step of an angle in a program, 0.001 deg.
const SAME: f64 = 2e-5;

/// An A table under a B head that goes one way round, with these lines in its file.
fn with_lines(a: Option<V>, b: Option<V>) -> Machine {
    let mut m = a_table_with(Some("b_head"));
    for r in m.axes.iter_mut().filter(|r| r.rotary) {
        (r.axis, r.rollover) = (if r.name == "A" { a } else { b }, Some(false));
    }
    m
}

/// `v` turned by `deg` about the line `k`.
fn turned(v: V, k: V, deg: f64) -> V {
    let n = k.iter().map(|c| c * c).sum::<f64>().sqrt();
    let k = k.map(|c| c / n);
    let (s, c) = deg.to_radians().sin_cos();
    let dot = k[0] * v[0] + k[1] * v[1] + k[2] * v[2];
    let cross = [k[1] * v[2] - k[2] * v[1], k[2] * v[0] - k[0] * v[2], k[0] * v[1] - k[1] * v[0]];
    [0, 1, 2].map(|i| v[i] * c + cross[i] * s + k[i] * dot * (1.0 - c))
}

/// The tool on the part, with the head at `b` about its line and the table at `a` about its own.
fn held(lines: (V, V), [a, b]: [f64; 2]) -> V {
    turned(turned([0.0, 0.0, 1.0], lines.1, b), lines.0, a)
}

fn one(u: V, v: V) -> bool {
    (0..3).map(|k| (u[k] - v[k]).powi(2)).sum::<f64>().sqrt() < SAME
}

/// The two ways from pose to pose are one, at 33 places.
fn one_way(p: impl Fn(f64) -> V, q: impl Fn(f64) -> V) -> bool {
    (0..=32).map(|i| f64::from(i) / 32.0).all(|s| one(p(s), q(s)))
}

fn between(a: [f64; 2], b: [f64; 2], s: f64) -> [f64; 2] {
    [0, 1].map(|k| a[k] + (b[k] - a[k]) * s)
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }

    /// Steps of 5 degrees, and often one of the places where the letters change.
    fn angle(&mut self, most: usize) -> f64 {
        let edge = [0.0, 0.0, 0.0, 90.0, -90.0, 180.0, -180.0];
        let at = if self.below(2) == 0 { edge[self.below(edge.len())] } else { self.below(2 * most / 5 + 1) as f64 * 5.0 - most as f64 };
        at.clamp(-(most as f64), most as f64)
    }

    /// 2 to 4 moves. A move states no axis, holds the axis before it (at times to the last digits only), or
    /// states a new one. With `level` each axis is a turn about X alone.
    fn path(&mut self, level: bool) -> Toolpath {
        let p = Point3::new(13.0, 40.0, 3.0);
        let mut last: Option<V> = None;
        let moves = (0..2 + self.below(3)).map(|_| {
            let axis = match self.below(6) {
                0 => None,
                1 => last,
                2 => last.map(|[x, y, z]| [if level { x } else { x + 1e-13 }, y, z]),
                _ if level => {
                    let (s, c) = self.angle(180).to_radians().sin_cos();
                    Some([[0.0, -0.0][self.below(2)], -s, c])
                }
                _ => angles_to_axis([self.angle(90), self.angle(180), 0.0]),
            };
            last = axis.or(last);
            Move { axis, ..Move::new([MoveKind::Feed, MoveKind::Rapid][self.below(2)], p, p, Some(500.0)) }
        });
        Toolpath::new(moves.collect())
    }
}

/// The axis at the two ends of each move: the first one starts on its own, and none is the upright.
fn ends(path: &Toolpath) -> Vec<(V, V)> {
    let mut at = path.moves[0].axis.unwrap_or([0.0, 0.0, 1.0]);
    let turn = |mv: &Move| {
        let from = at;
        at = mv.axis.unwrap_or(at);
        (from, at)
    };
    path.moves.iter().map(turn).collect()
}

fn letters(axis: V) -> [f64; 2] {
    let [a, b, _] = axis_to_angles(axis);
    [a, b]
}

/// What the rule says of `PATHS` random paths on `m`, against `right`: passed, and refused.
fn agree(m: &Machine, joints: bool, level: bool, right: impl Fn(&Toolpath, Option<&Swings>) -> bool) -> (usize, usize) {
    let mut random = Random(0x9934_9964);
    let (mut passed, mut refused) = (0, 0);
    let (mut wrong, mut held) = (Vec::new(), Vec::new());
    for _ in 0..PATHS {
        let path = random.path(level);
        let swings = crate::pole_swing::of(m, &path, joints);
        let ok = readable(m, &path, swings.as_ref(), joints).is_ok();
        *(if ok { &mut passed } else { &mut refused }) += 1;
        match (ok, right(&path, swings.as_ref())) {
            (true, false) => wrong.push(path),
            (false, true) => held.push(path),
            _ => {}
        }
    }
    let axes = |p: Option<&Toolpath>| p.map(|p| p.moves.iter().map(|mv| mv.axis).collect::<Vec<_>>());
    println!("joints {joints}: {passed} passed ({} wrong), {refused} refused ({} right)", wrong.len(), held.len());
    assert!(wrong.is_empty(), "{} wrong ones pass, the first {:?}", wrong.len(), axes(wrong.first()));
    assert!(held.is_empty(), "{} right ones are refused, the first {:?}", held.len(), axes(held.first()));
    (passed, refused)
}

/// With no pair the post writes the letters, and the machine has A outside. Held tilts, starts with no axis
/// and turns: each path that passes is held as the letters say, and each one that is refused is not.
#[test]
fn letters_that_pass_are_what_the_machine_holds() {
    for (a, b) in [(None, Some(Y)), (Some(X), None)] {
        let (passed, refused) = agree(&with_lines(a, b), true, false, |path, _| {
            ends(path).into_iter().map(|(u, v)| (letters(u), letters(v))).all(|(u, v)| {
                let posted = |l: [f64; 2]| l.map(lattice_angle);
                one_way(|s| angles_to_axis([between(u, v, s)[0], between(u, v, s)[1], 0.0]).expect("an axis"), |s| held((X, Y), between(posted(u), posted(v), s)))
            })
        });
        assert!(passed > PATHS / 20 && refused > PATHS / 20, "{passed} and {refused}");
    }
}

/// The same for a post that writes A alone: A takes the short way about X, and at a half turn each side.
#[test]
fn a_alone_that_passes_is_what_the_machine_holds() {
    let (passed, refused) = agree(&with_lines(Some(X), None), false, true, |path, _| {
        ends(path).into_iter().all(|(u, v)| {
            let about_x = |[_, y, z]: V| (-y).atan2(z).to_degrees();
            let short = (about_x(v) - about_x(u) + 540.0).rem_euclid(360.0) - 180.0;
            let ways = if short.abs() > 180.0 - 1e-3 { vec![180.0, -180.0] } else { vec![short] };
            let (lu, lv) = (letters(u), letters(v));
            // A table that stands still is on the end of the way that is read, whatever the sign of a zero.
            u == v || ways.into_iter().all(|way| {
                one_way(|s| angles_to_axis([between(lu, lv, s)[0], between(lu, lv, s)[1], 0.0]).expect("an axis"), |s| held((X, Y), [about_x(u) + way * s, 0.0]))
            })
        })
    });
    assert!(passed > PATHS / 20 && refused > PATHS / 20, "{passed} and {refused}");
}

/// With a pair, one line 2.3 deg off: refused where that rotary is off zero on a turn with a way of its own,
/// and on no other path. A line that leans out of level is read on each pose and each turn (#10211).
#[test]
fn a_line_a_little_off_is_refused_where_a_turn_uses_it() {
    const OFF_X: V = [0.9992, 0.04, 0.0];
    const OFF_Y: V = [0.04, 0.9992, 0.0];
    const LEANS: V = [0.0, 0.9992, 0.04];
    for lines in [(OFF_X, Y), (X, OFF_Y), (X, LEANS)] {
        let m = with_lines(Some(lines.0), Some(lines.1));
        let (passed, refused) = agree(&m, true, false, |path, swings| {
            let mut track = tilt_chain::JointTrack::new(&m);
            let mut at = [0.0; 2];
            let joints: Vec<[f64; 2]> = path.moves.iter().map(|mv| {
                if let Some(step) = track.step(mv).or_else(|| track.step_upright(mv)) {
                    let j = step.expect("solved").joints;
                    at = [j[0], j[1]];
                }
                at
            }).collect();
            let own = |s: &Swings| (0..s.posted.path.moves.len()).filter_map(|i| s.posted.source(i)).collect::<std::collections::BTreeSet<_>>();
            let asked = if lines.1 == LEANS { (0..joints.len()).collect() } else { swings.map(own).unwrap_or_default() };
            asked.into_iter().all(|i| {
                let way = |s: f64| between(joints[i.saturating_sub(1)], joints[i], s);
                one_way(|s| held((X, Y), way(s)), |s| held(lines, way(s)))
            })
        });
        assert!(passed > PATHS / 20 && refused > PATHS / 20, "{passed} and {refused}");
    }
}
