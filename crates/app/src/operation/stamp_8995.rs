//! The scoped salt of #8995: where a depth band of a whole-model 2D Contour
//! starts under the tab top, its leads and its cuts went through the tabs
//! that the band above left, up to 20 mm deep at a stepdown of 5 mm. A cache
//! made before reads Stale once; a contour without tabs keeps its stamp. The
//! bands come from the whole plan, so the parameters cannot say which
//! contour has two.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #8995 salt into `h` for a 2D Contour with tabs.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Contour { tab_count, .. } if *tab_count > 0) {
        h.write(b"contour-band-tabs-8995");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    #[test]
    fn only_a_contour_with_tabs_takes_the_8995_salt() {
        let salted = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish() != std::hash::DefaultHasher::new().finish()
        };
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { tab_count, .. } = &mut p {
            *tab_count = 0;
        }
        assert!(!salted(&p), "no tabs keep its stamp");
        if let OpParams::Contour { tab_count, .. } = &mut p {
            *tab_count = 2;
        }
        assert!(salted(&p), "an old path with tabs reads stale");
        assert!(!salted(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_8995_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8995::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
