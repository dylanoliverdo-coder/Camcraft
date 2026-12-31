//! The sample points of the tool tip along one move of the stock check.
//! Provenance: our own even split of a line or an arc (split from `stock` for #9577).

use camcraft_sim::cl::Move;
use camcraft_sim::geometry::Point3;

/// The most sample points along one move.
pub(super) const MAX_SAMPLES: usize = 20_000;

/// The sample points of the tool tip along `mv`, about `step` apart,
/// the two ends exact. `false`: the limit is reached, and the points
/// stop before the end of the move or are more than `step` apart.
pub(super) fn samples(mv: &Move, step: f64) -> (Vec<Point3>, bool) {
    let mut out = vec![mv.from];
    let mut whole = true;
    let mut segments = mv.segments3(step * 0.25).into_iter().peekable();
    while let Some((a, b)) = segments.next() {
        let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt();
        let need = (len / step).ceil();
        whole &= need <= MAX_SAMPLES as f64;
        let n = need.clamp(1.0, MAX_SAMPLES as f64) as usize;
        for k in 1..=n {
            let f = k as f64 / n as f64;
            out.push(Point3::new(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f, a.z + (b.z - a.z) * f));
        }
        if out.len() > MAX_SAMPLES && segments.peek().is_some() {
            return (out, false);
        }
    }
    (out, whole)
}
