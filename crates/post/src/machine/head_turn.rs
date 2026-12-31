//! #9727: the ways of the one rapid that takes an upright tool to a tilted start
//! and turns the head. X and Y of the tip stand still. The control moves Z, A and B
//! from their old words to their new words. The words are the joints that the post
//! writes ([`Chain::solve`]), not the letters of the pose: on a chain where A
//! carries B, a tilt in the two has other joints, and the head goes another way.
//!
//! A control can move the axes in proportion, or each axis at its own rapid rate.
//!
//! Provenance: our own reading of what a rapid does on a control (RS-274 `G00`:
//! the axes can go in a line, or each at its own rate); the chain is
//! [`crate::cl::tilt_chain`]. No vendor material consulted.

use super::AxisLimits;
use crate::cl::tilt_chain::Chain;
use crate::cl::{Move, MoveKind, Toolpath, axis_to_angles};
use crate::geometry::Point3;

/// The most steps from one stop of a way to the next.
const MOST_STEPS: usize = 20_000;
const DONE: Stop = [1.0; 3];

/// The share of its own travel that each of Z, A and B has made.
pub type Stop = [f64; 3];
/// A piece of a way, from one stop to the next.
pub type Step = (Stop, Stop);

/// One rapid from the upright tool at `over` to the start `start`, straight under or
/// over it, with the tool along `axis`.
#[derive(Clone, Debug)]
pub struct HeadTurn {
    over: Point3,
    start: Point3,
    joints: [f64; 2],
    chain: Chain,
}

impl HeadTurn {
    #[must_use]
    pub fn new(chain: &Chain, over: Point3, start: Point3, axis: [f64; 3]) -> Self {
        let letters = axis_to_angles(axis);
        // The post refuses a pose that the chain does not solve, by name.
        let [a, b, _] = chain.solve(letters, None, false).map_or(letters, |s| s.joints);
        Self { over, start, joints: [a, b], chain: chain.clone() }
    }

    /// The ways that a control can go, each as its stops: all axes in proportion, and
    /// each axis at its own rapid rate, where the first one that is there waits. Where
    /// `axes` does not state each rate, the two ends are read: Z before the head, and
    /// the head before Z.
    #[must_use]
    pub fn ways(&self, axes: &[AxisLimits]) -> Vec<Vec<Stop>> {
        let rate = |rotary: bool, k: usize| {
            let along = |a: &&AxisLimits| a.rotary == rotary && a.axis.map_or(!rotary && a.name.eq_ignore_ascii_case("Z"), |v| v[k].abs() > 0.9);
            axes.iter().find(along).and_then(|a| a.rapid).filter(|r| r.is_finite() && *r > 0.0)
        };
        // The time of each axis; an axis that stands still needs no rate.
        let time = |travel: f64, rate: Option<f64>| if travel.abs() < 1e-9 { Some(0.0) } else { rate.map(|r| travel.abs() / r) };
        let times = [time(self.start.z - self.over.z, rate(false, 2)), time(self.joints[0], rate(true, 0)), time(self.joints[1], rate(true, 1))];
        let mut out = vec![vec![DONE]];
        if let [Some(z), Some(a), Some(b)] = times {
            let mut ends = [z, a, b];
            ends.sort_by(f64::total_cmp);
            out.push(ends.iter().filter(|t| **t > 0.0).map(|t| [z, a, b].map(|own| if own <= *t { 1.0 } else { t / own })).collect());
        } else {
            out.extend([vec![[1.0, 0.0, 0.0], DONE], vec![[0.0, 1.0, 1.0], DONE]]);
        }
        out
    }

    /// One way as steps in which the joints go in a line. No point of a tool of the length
    /// `reach` goes farther than `step` mm in one of them. A reader that turns the tool
    /// between two poses on a way of its own is thus never more than the half of `step` off.
    #[must_use]
    pub fn steps(&self, way: &[Stop], step: f64, reach: f64) -> Vec<Step> {
        let mut out = Vec::new();
        let mut from: Stop = [0.0; 3];
        for &to in way {
            let part = |k: usize| (to[k] - from[k]).abs();
            let swing = (part(1) * self.joints[0].abs() + part(2) * self.joints[1].abs()).to_radians();
            let span = part(0) * (self.start.z - self.over.z).abs() + reach * swing;
            let n = if span.is_finite() { ((span / step).ceil() as usize).clamp(1, MOST_STEPS) } else { 1 };
            out.extend(cut((from, to), n));
            from = to;
        }
        out
    }

    /// The moves of `steps`, which join. Before them stands one move that holds the tool
    /// as it is at the start of the first step: step `k` is the move `k + 1`. The last pose
    /// is the one of the joints too, not the asked axis: B 180 and B -180 are one pose, and
    /// a reader in pose letters would see a full turn between the two.
    #[must_use]
    pub fn path(&self, steps: &[Step]) -> Toolpath {
        let tip = |s: Stop| Point3::new(self.over.x, self.over.y, self.over.z + (self.start.z - self.over.z) * s[0]);
        let pose = |s: Stop| self.chain.axis_of([self.joints[0] * s[1], self.joints[1] * s[2]]);
        let hold = steps.first().map(|(from, _)| {
            let (p, a) = (tip(*from), pose(*from));
            rapid(Point3::new(p.x + a[0], p.y + a[1], p.z + a[2]), p, a)
        });
        Toolpath::new(hold.into_iter().chain(steps.iter().map(|(from, to)| rapid(tip(*from), tip(*to), pose(*to)))).collect())
    }
}

/// `step` in `n` equal parts.
#[must_use]
pub fn cut((from, to): Step, n: usize) -> Vec<Step> {
    let at = |k: usize| if k == n { to } else { [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * (k as f64 / n as f64)) };
    (0..n).map(|k| (at(k), at(k + 1))).collect()
}

fn rapid(from: Point3, to: Point3, axis: [f64; 3]) -> Move {
    Move { axis: Some(axis), ..Move::new(MoveKind::Rapid, from, to, None) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::angles_to_axis;

    fn axis(name: &str, axis: [f64; 3], rapid: Option<f64>) -> AxisLimits {
        AxisLimits { name: name.into(), rotary: name != "Z", axis: Some(axis), rapid, ..AxisLimits::default() }
    }

    /// A head whose A carries B, or whose B carries A.
    fn head(a_outer: bool) -> Chain {
        let rotary = |name: &str, direction: [f64; 3], parent: Option<&str>| serde_json::json!({ "name": name, "direction": direction, "parent": parent, "turnsPart": false, "travel": [-120.0, 120.0] });
        let (of_a, of_b) = if a_outer { (None, Some("A")) } else { (Some("B"), None) };
        Chain::from_rotaries(&serde_json::json!([rotary("A", [1.0, 0.0, 0.0], of_a), rotary("B", [0.0, 1.0, 0.0], of_b)]))
    }

    /// Z goes 20 mm down to the pose of the letters `a` and `b`.
    fn turn(chain: &Chain, a: f64, b: f64) -> HeadTurn {
        HeadTurn::new(chain, Point3::new(0.0, 0.0, 50.0), Point3::new(0.0, 0.0, 30.0), angles_to_axis([a, b, 0.0]).unwrap())
    }

    fn ways_at(z: Option<f64>, a: Option<f64>, b: Option<f64>) -> Vec<Vec<Stop>> {
        let axes = [axis("Z", [0.0, 0.0, 1.0], z), axis("A", [1.0, 0.0, 0.0], a), axis("B", [0.0, 1.0, 0.0], b)];
        turn(&head(false), 30.0, 60.0).ways(&axes)
    }

    #[test]
    fn each_axis_at_its_own_rate_stops_when_it_is_there() {
        // Z needs 1 s, A 2 s and B 4 s.
        let read = ways_at(Some(20.0), Some(15.0), Some(15.0));
        let near = |a: &Stop, b: Stop| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
        assert_eq!(read[0], [DONE]);
        let [first, second, last] = read[1][..] else { panic!("{read:?}") };
        assert!(near(&first, [1.0, 0.5, 0.25]) && near(&second, [1.0, 1.0, 0.5]) && last == DONE, "{read:?}");
    }

    #[test]
    fn a_rate_that_is_not_stated_reads_the_two_ends() {
        let ends = [vec![DONE], vec![[1.0, 0.0, 0.0], DONE], vec![[0.0, 1.0, 1.0], DONE]];
        for (z, a, b) in [(None, Some(15.0), Some(15.0)), (Some(20.0), None, Some(15.0)), (Some(20.0), Some(15.0), Some(0.0)), (Some(f64::NAN), Some(1.0), Some(1.0))] {
            assert_eq!(ways_at(z, a, b), ends);
        }
    }

    /// The end of each way is the asked pose (to the 0.001 deg of the word), and the poses between are those of the
    /// joints on the chain. For A84 B-88 on a head whose A carries B, the joints are
    /// A89.79 B-5.996: the tool goes over -Y, and not over -X as the letters do.
    #[test]
    fn a_tilt_in_two_letters_goes_the_way_of_the_joints() {
        let t = turn(&head(true), 84.0, -88.0);
        assert!((t.joints[0] - 89.79).abs() < 2e-3 && (t.joints[1] + 5.996).abs() < 2e-3, "{:?}", t.joints);
        let path = t.path(&t.steps(&[DONE], 1.0, 100.0));
        let (end, asked) = (path.moves.last().unwrap(), angles_to_axis([84.0, -88.0, 0.0]).unwrap());
        assert_eq!(end.to, t.start);
        assert!(end.axis.unwrap().iter().zip(asked).all(|(u, v)| (u - v).abs() < 2e-5), "{end:?}");
        let half = path.moves[path.moves.len() / 2].axis.unwrap();
        assert!(half[0].abs() < 0.1 && half[1] < -0.6 && half[2] > 0.6, "{half:?}");
        let letters = turn(&head(false), 84.0, -88.0);
        assert!((letters.joints[0] - 84.0).abs() < 1e-3 && (letters.joints[1] + 88.0).abs() < 1e-3, "{:?}", letters.joints);
        // The last step comes to the asked pose without a jump, on each of the two.
        for t in [t, letters] {
            let m = t.path(&t.steps(&[DONE], 0.05, 100.0)).moves;
            let (u, v) = (m[m.len() - 2].axis.unwrap(), m[m.len() - 1].axis.unwrap());
            let gap = (0..3).map(|k| (u[k] - v[k]).abs()).fold(0.0, f64::max);
            assert!(gap < 1e-3, "{gap}");
        }
    }

    /// Past the horizontal, the joints turn A alone; the letters turn B half round.
    #[test]
    fn a_tilt_past_the_horizontal_turns_the_joint_that_is_posted() {
        let t = turn(&head(true), 60.0, 180.0);
        assert!((t.joints[0] - 120.0).abs() < 2e-3 && t.joints[1].abs() < 2e-3, "{:?}", t.joints);
        for m in t.path(&t.steps(&[DONE], 0.5, 100.0)).moves {
            let a = m.axis.unwrap();
            assert!(a[0].abs() < 1e-4 && a[1] < 1e-9, "{a:?}");
        }
    }

    /// B 180 and B -180 are one pose. No way goes from the one to the other: a reader in
    /// pose letters takes that for a full turn (the pre-read of #9905).
    #[test]
    fn no_way_goes_over_the_seam_of_the_pose_letters() {
        for a_outer in [true, false] {
            for (a, b) in [(60.0, 180.0), (60.0, -180.0), (75.0, -180.0), (80.0, -180.0), (75.0, -179.9999), (-75.0, -180.0)] {
                let t = turn(&head(a_outer), a, b);
                let letters: Vec<f64> = t.path(&t.steps(&[DONE], 0.5, 100.0)).moves.iter().map(|m| axis_to_angles(m.axis.unwrap())[1]).collect();
                let most = letters.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
                assert!(most <= 180.0 + 1e-6, "A{a} B{b}, A outer {a_outer}: B turns {most}");
            }
        }
    }

    /// A part of a way is read on the poses that the whole way has there.
    #[test]
    fn the_parts_of_a_step_are_on_the_way() {
        let t = turn(&head(true), 84.0, -88.0);
        let steps = t.steps(&[DONE], 1.0, 100.0);
        let whole = t.path(&steps);
        assert_eq!(whole.moves.len(), steps.len() + 1);
        let k = steps.len() / 2;
        let parts = t.path(&cut(steps[k], 4));
        assert_eq!(parts.moves.len(), 5);
        let (first, last) = (&parts.moves[0], &parts.moves[4]);
        assert_eq!((first.to, first.axis), (whole.moves[k].to, whole.moves[k].axis));
        assert_eq!((last.to, last.axis), (whole.moves[k + 1].to, whole.moves[k + 1].axis));
    }

    #[test]
    fn no_step_is_longer_than_asked_and_the_steps_join() {
        for (a, b) in [(90.0, 0.0), (0.0, 90.0), (30.0, 60.0)] {
            let t = turn(&head(true), a, b);
            for way in t.ways(&[]) {
                let m = t.path(&t.steps(&way, 0.5, 100.0)).moves;
                assert!(m.windows(2).all(|m| m[0].to == m[1].from), "A{a} B{b}");
                for w in m.windows(2) {
                    let (u, v) = (w[0].axis.unwrap(), w[1].axis.unwrap());
                    let far = |p: Point3, u: [f64; 3]| Point3::new(p.x + 100.0 * u[0], p.y + 100.0 * u[1], p.z + 100.0 * u[2]);
                    let d = far(w[1].to, v) - far(w[0].to, u);
                    assert!(d.x.hypot(d.y).hypot(d.z) <= 0.5 + 1e-3, "A{a} B{b}");
                }
            }
        }
    }
}
