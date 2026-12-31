//! The facets of the preview's model (#3894, #4452): a meridian spun into
//! triangles, and which part each facet belongs to. Display only: no law,
//! check or post reads it.
//! Provenance: our own; general surface-of-revolution practice, as
//! `app::tool_body_view::revolve`. No vendor material consulted.

use std::sync::Arc;

use camcraft_app::geometry::{Point3, Triangle};

use super::model::RING;
use crate::egui_app::tool_model_view::Part;

/// #4452: the parts of a mesh made of the facets `steel`, then `holder`
/// holder facets: a steel facet below the flute length (by its centre)
/// is the cutting part, the rest of the steel the shank.
pub(super) fn parts_of(steel: &[Triangle], holder: usize, flute_len: f64) -> Arc<[Part]> {
    let cut = |t: &Triangle| (t.a.z + t.b.z + t.c.z) / 3.0 < flute_len;
    let steel = steel.iter().map(|t| if cut(t) { Part::Flute } else { Part::Shank });
    steel.chain(std::iter::repeat_n(Part::Holder, holder)).collect()
}

/// A `(z, r)` meridian spun about +Z into triangles; rings at r = 0 close
/// to a point, flat steps make annuli. Non-finite points are skipped.
pub(super) fn revolve(prof: &[(f64, f64)]) -> Vec<Triangle> {
    let at = |z: f64, r: f64, k: usize| {
        let a = std::f64::consts::TAU * k as f64 / RING as f64;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let mut out = Vec::new();
    for w in prof.windows(2) {
        let ((z0, r0), (z1, r1)) = (w[0], w[1]);
        let finite = [z0, r0, z1, r1].iter().all(|v| v.is_finite());
        if !finite || ((z0 - z1).abs() < 1e-12 && (r0 - r1).abs() < 1e-12) {
            continue;
        }
        for k in 0..RING {
            let (a, b, c, d) = (at(z0, r0, k), at(z0, r0, k + 1), at(z1, r1, k + 1), at(z1, r1, k));
            if r0 > 1e-12 {
                out.push(Triangle::new(a, b, c));
            }
            if r1 > 1e-12 {
                out.push(Triangle::new(a, c, d));
            }
        }
    }
    out
}
