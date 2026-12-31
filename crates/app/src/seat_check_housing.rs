//! A block that stands in the screw housing of a plain vise (#10034, `seat_check`): the steel
//! over the floor at the front of the vise, as `vise::mesh` draws it. No block can stand there.
//! On the machine it stands on the housing or beside it, at another place than the program
//! knows. `seat_check_bed` names it in the hold of the vise, with the bed.
//!
//! - **The housing in the frame of the vise**: all across the vise, from its front end
//!   `housing_length` toward the jaws, from the floor up `housing_height`. A vise with no
//!   housing (a self-centering one) has none to read.
//! - **The depth is how far the block must go to come out**: up through the top, back through
//!   the face at the bed, out through the front end or a side. The least of those. Under the
//!   floor is the bed, read there.
//! - **A touch is not steel in steel**: a share of up to [`TOL`] is none. A stop on the
//!   housing, against its face or at the end of the vise has no finding.
//!
//! Provenance: our own geometry over the profile of `vise::mesh`; the cut at a plane is the one
//! of `seat_check_bed`.

use super::bed::{FACES, cut};
use crate::held_stock::{Range, TOL};
use crate::vise::ViseParams;

/// How deep a block with the `corners` in the frame of the vise `p` stands in its screw
/// housing; `None` for no more than a touch, and for a vise with no housing.
pub(super) fn depth(p: &ViseParams, corners: &[[f64; 3]; 8]) -> Option<f64> {
    if p.housing_length <= 0.0 || p.housing_height <= 0.0 {
        return None;
    }
    let front = p.jaw_body_depth - p.length;
    let floor = -p.seat_height();
    let housing: [Range; 3] = [(-0.5 * p.width, 0.5 * p.width), (front, front + p.housing_length), (floor, floor + p.housing_height)];
    let mut shared = [(0.0, 0.0); 3];
    for (k, s) in shared.iter_mut().enumerate() {
        // The block is convex, and the housing is a box: the part of the block within the
        // housing on the two other axes has its ends on the faces of the block.
        let mut on = (f64::INFINITY, f64::NEG_INFINITY);
        for face in FACES {
            let mut poly = face.map(|c| corners[c]).to_vec();
            for (a, r) in housing.iter().enumerate().filter(|(a, _)| *a != k) {
                poly = cut(&poly, a, r.0, 1.0);
                poly = cut(&poly, a, r.1, -1.0);
            }
            on = poly.iter().fold(on, |on, q| (on.0.min(q[k]), on.1.max(q[k])));
        }
        *s = (on.0.max(housing[k].0), on.1.min(housing[k].1));
        if s.1 - s.0 <= TOL {
            return None;
        }
    }
    let [x, y, z] = shared;
    let out = [x.1 - housing[0].0, housing[0].1 - x.0, y.1 - housing[1].0, housing[1].1 - y.0, housing[2].1 - z.0];
    let deep = out.into_iter().fold(f64::INFINITY, f64::min);
    (deep > TOL).then_some(deep)
}
