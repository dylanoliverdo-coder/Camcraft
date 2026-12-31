//! The scoped salt of #10187. The first rapid of a path is now read from the
//! clearance height down, as the post sends it. A path that opens with a rapid of no
//! length under it, inside the stock, had a clean verdict before. A cache made then
//! reads Stale once and cannot post. Two operations open that way: a Multi-Axis Contour
//! with a Retract of its own, and a cross drill, at the height of its hole.
//!
//! Provenance: our own staleness design (`stamp`, `#3704`, the `#10002` pattern);
//! no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the salt into `h` where a path can open under its clearance height.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && super::first_traverse::opens_low(params) {
        h.write(b"first-rapid-from-the-clearance-10187");
    }
}

#[cfg(test)]
thread_local! {
    static SKIP_OPENING_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_OPENING_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;
    use crate::operation::{Height, KIND_COUNT, OpType, seed_params};

    /// Whether the salt changes the digest of `params`.
    fn salted(params: &OpParams) -> bool {
        let digest = |skip: bool| {
            SKIP_OPENING_SALT.with(|c| c.set(skip));
            let mut h = std::hash::DefaultHasher::new();
            write(params, &mut h);
            SKIP_OPENING_SALT.with(|c| c.set(false));
            h.finish()
        };
        digest(false) != digest(true)
    }

    fn contour(retract: Option<Height>) -> OpParams {
        let mut p = seed_params(OpType::MultiAxisContour.ordinal());
        let OpParams::MultiAxisContour { retract_z, .. } = &mut p else { panic!("MultiAxisContour") };
        *retract_z = retract;
        p
    }

    #[test]
    fn a_contour_with_a_retract_and_a_cross_drill_read_stale_and_no_other_operation() {
        assert!(salted(&contour(Some(Height::fixed(42.0)))));
        assert!(!salted(&contour(None)), "it opens at its clearance");
        let mut drill = seed_params(OpType::Drill.ordinal());
        assert!(!salted(&drill), "an upright drill opens at its clearance");
        let OpParams::Drill { cross, .. } = &mut drill else { panic!("Drill") };
        cross.push(crate::drilling::CrossHole { origin: Point3::new(10.0, 0.0, 0.0), dir: Point3::new(-1.0, 0.0, 0.0), radius: 2.0, entry_d: 0.0, floor_d: -6.0, through: false });
        assert!(salted(&drill));
        let others = (0..KIND_COUNT).filter(|k| *k != OpType::MultiAxisContour.ordinal());
        assert!(others.map(seed_params).all(|p| !salted(&p)));
    }
}
