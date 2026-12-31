//! #8072: the step of `leave_tight`'s push-out search. A ball centre is
//! moved out of the half-spaces that hold it, out of up to three with one
//! step.
//!
//! Provenance: our own; the textbook least-norm solution of an active set
//! of half-spaces, by elimination. No vendor material consulted.

use crate::geometry::Point3;

/// A half-space that holds a ball centre `x`: `n . x >= b`, `n` of length 1.
pub(super) type Side = (Point3, f64);

/// The centre `c` moved out of `side`, and with the same step out of the
/// sides `held` from the pushes before: the shortest move that puts it on
/// all of them, where each one pushes (no side pulls the ball back). The
/// largest such set is taken; `side` alone always is one.
pub(super) fn out_of(c: Point3, side: Side, held: [Option<Side>; 2]) -> Point3 {
    let sets: [&[Option<Side>]; 4] = [&[Some(side), held[0], held[1]], &[Some(side), held[0]], &[Some(side), held[1]], &[Some(side)]];
    for set in sets {
        let Some(set) = set.iter().copied().collect::<Option<Vec<Side>>>() else { continue };
        // The Gram matrix of the normals, and how far each side is off.
        let mut m: Vec<Vec<f64>> = set.iter().map(|(a, b)| set.iter().map(|(o, _)| dot(*a, *o)).chain([b - dot(*a, c)]).collect()).collect();
        if let Some(push) = solve(&mut m).filter(|push| push.iter().all(|l| *l >= 0.0)) {
            return set.iter().zip(push).fold(c, |c, ((n, _), l)| along(c, *n, l));
        }
    }
    along(c, side.0, side.1 - dot(side.0, c))
}

/// The answer of the linear system `m` (each row: the factors, then the
/// right side), by elimination; `None` when its sides are not independent.
fn solve(m: &mut [Vec<f64>]) -> Option<Vec<f64>> {
    let n = m.len();
    for k in 0..n {
        let pivot = (k..n).max_by(|a, b| m[*a][k].abs().total_cmp(&m[*b][k].abs()))?;
        m.swap(k, pivot);
        if m[k][k].abs() < 1.0e-9 {
            return None;
        }
        for i in (0..n).filter(|i| *i != k) {
            let f = m[i][k] / m[k][k];
            // `i` is never `k`. The pivot row is its own value, so the two
            // rows are walked together. The factors are the same as `m[k][j]`.
            let row = m[k][k..=n].to_vec();
            for (cell, coeff) in m[i][k..=n].iter_mut().zip(row) {
                *cell -= f * coeff;
            }
        }
    }
    Some((0..n).map(|k| m[k][n] / m[k][k]).collect())
}

pub(super) fn dot(a: Point3, b: Point3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// The point `l` from `p` along `n`.
pub(super) fn along(p: Point3, n: Point3, l: f64) -> Point3 {
    Point3::new(p.x + n.x * l, p.y + n.y * l, p.z + n.z * l)
}
