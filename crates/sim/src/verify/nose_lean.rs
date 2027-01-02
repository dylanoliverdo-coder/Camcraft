//! Where the spindle nose of a leaning tool can be (#10179). No field of columns holds a nose that leans, so it is not read. Here is
//! only the question if it can come to the stock at all: a job where it can is named, and one where it cannot is clear.
//!
//! So each answer errs to the same side. A move is taken over its whole length and not at its ends. Where the axis turns in the move,
//! the bound holds for each way that a machine can turn: the letters go in even steps, and two machines go two ways between the same
//! two axes. No way to 45 degrees leans further than the end that leans the most (over that, two rotary axes can add up). Past 45
//! degrees each direction counts. A move with a stated spindle angle turns the part under the tip, and is not followed here.
//!
//! Provenance: plane trigonometry of a cylinder on a turning axis, and of a segment that
//! goes into and out of a box between its three pairs of planes. Our own code.

use super::midpose::{self, Pose};
use super::nose_cut::Nose;
use crate::cl::{Move, MoveKind, Toolpath, normalize_axis};
use crate::geometry::{Aabb, Point3};

/// The chord error of an arc, mm.
const CHORD: f64 = 1e-3;
/// The cosine of the lean up to which a turn stays between its two ends.
const EVEN: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// Two axes nearer than this are one, and float noise of a unit axis.
const SAME: f64 = 1e-9;

type V = [f64; 3];

/// Each direction that the axis can have in one move.
#[derive(Clone, Copy)]
enum Lean {
    One(V),
    /// Any direction that is not further over than this cosine.
    Within(f64),
    Any,
}

impl Lean {
    /// `None`: an end states no direction.
    fn of((from, to): (Pose, Pose)) -> Option<Self> {
        let unit = |p: Pose| p.map_or(Some([0.0, 0.0, 1.0]), normalize_axis);
        let (a, b) = (unit(from)?, unit(to)?);
        let low = a[2].min(b[2]);
        Some(match (0..3).all(|k| (a[k] - b[k]).abs() <= SAME) {
            true => Self::One(b),
            false if low >= EVEN => Self::Within(low),
            false => Self::Any,
        })
    }

    /// The box round the cylinder of radius `r` from `foot` to `far` along the axis, from the tip.
    fn reach(self, foot: f64, far: f64, r: f64) -> (V, V) {
        let all = far.hypot(r);
        match self {
            Self::One(a) => {
                let side = a.map(|a| r * (1.0 - a * a).max(0.0).sqrt() + SAME * far);
                let end = |k: usize, pick: fn(f64, f64) -> f64| pick(a[k] * foot, a[k] * far);
                ([0, 1, 2].map(|k| end(k, f64::min) - side[k]), [0, 1, 2].map(|k| end(k, f64::max) + side[k]))
            }
            Self::Within(c) => {
                let s = (1.0 - c * c).max(0.0).sqrt();
                let side = far * s + r;
                ([-side, -side, foot * c - r * s], [side, side, all])
            }
            Self::Any => ([-all; 3], [all; 3]),
        }
    }

    /// The furthest that `v` goes along the axis.
    fn along(self, v: V) -> f64 {
        let long = v[0].hypot(v[1]).hypot(v[2]);
        match self {
            Self::One(a) => (0..3).map(|k| v[k] * a[k]).sum(),
            Self::Within(c) if v[2] < c * long => v[0].hypot(v[1]) * (1.0 - c * c).max(0.0).sqrt() + v[2] * c,
            Self::Within(_) | Self::Any => long,
        }
    }
}

impl Nose {
    /// Can the nose of a path that leans, `len` long, come into `block` in any place of a move? It says only where a read is
    /// missing, and convicts nothing. What is no number counts.
    #[must_use]
    pub fn leans_into(&self, path: &Toolpath, len: f64, block: &Aabb) -> bool {
        self.comes_to(path, block, |lean, a, b, grow| {
            let (lo, hi) = lean.reach(self.foot, self.foot + len, self.radius);
            crosses(a, b, block, (lo, hi), grow - self.allow)
        })
    }

    /// Can a body whose width is not known come into `block`, where its face is at [`Self::foot`]? It is clear only where the whole
    /// block is on the tool side of the plane of that face, on the whole move: then no width reaches it. [`Self::goes_under`] says the
    /// same of an upright tool.
    #[must_use]
    pub fn any_width_leans_into(&self, path: &Toolpath, block: &Aabb) -> bool {
        self.comes_to(path, block, |_, _, _, _| true)
    }

    /// Is there a run of a move where the face is not surely over the whole block, and `near` holds? `near` gets the axis, the two
    /// ends of the run and how far the move can be from it.
    fn comes_to(&self, path: &Toolpath, block: &Aabb, near: impl Fn(Lean, V, V, f64) -> bool) -> bool {
        let corners: Vec<V> = (0..8).map(|i: usize| [0, 1, 2].map(|k| if i >> k & 1 == 0 { at(block.min)[k] } else { at(block.max)[k] })).collect();
        // A first rapid comes from a place that is not known: it is read at its end.
        let start = |i: usize, m: &Move| if i == 0 && m.kind == MoveKind::Rapid { Move { from: m.to, arc: None, ..*m } } else { *m };
        path.moves.iter().enumerate().zip(midpose::poses(path)).any(|((i, m), pose)| {
            let m = start(i, m);
            let pose = if i == 0 { (pose.1, pose.1) } else { pose };
            let Some(lean) = Lean::of(pose).filter(|_| m.rotary.is_none()) else { return true };
            let grow = if m.arc.is_some() { CHORD } else { 0.0 };
            // How far a corner goes past the face is linear along a run, or the largest of such numbers: it is largest at an end.
            let past = |tip: V| corners.iter().map(|c| lean.along([0, 1, 2].map(|k| c[k] - tip[k]))).fold(f64::NEG_INFINITY, f64::max);
            m.segments3(CHORD).into_iter().any(|(a, b)| {
                let (a, b) = (at(a), at(b));
                if ![a, b].iter().flatten().all(|v| v.is_finite()) {
                    return true;
                }
                let over = past(a).max(past(b)) + grow <= self.foot + self.allow;
                !over && near(lean, a, b, grow)
            })
        })
    }
}

fn at(p: Point3) -> V {
    [p.x, p.y, p.z]
}

/// Does a box from `lo` to `hi` round a point come into `block` while the point goes from `a` to `b`? `grow` makes it larger.
fn crosses(a: V, b: V, block: &Aabb, (lo, hi): (V, V), grow: f64) -> bool {
    let (from, to) = (at(block.min), at(block.max));
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for k in 0..3 {
        // The point is in the block, which is larger by the box.
        let (low, high) = (from[k] - hi[k] - grow, to[k] - lo[k] + grow);
        let d = b[k] - a[k];
        if d.abs() <= SAME {
            // The point stays, but for the noise.
            if a[k].max(b[k]) <= low || a[k].min(b[k]) >= high {
                return false;
            }
        } else {
            let (p, q) = ((low - a[k]) / d, (high - a[k]) / d);
            (t0, t1) = (t0.max(p.min(q)), t1.min(p.max(q)));
        }
    }
    // `min` and `max` drop what is no number, so such a run is not clear.
    t0 < t1
}

#[cfg(test)]
#[path = "nose_lean_tests.rs"]
mod tests;
