//! The scoped salt of #9257: a ring that the tab fit holds whole now stands
//! whole under the tab top, and a ring of the band above that lies near its
//! line, but not on it, lines its keeps up away from the wall. A cache made
//! before this change reads Stale once; a contour without tabs keeps its
//! stamp. The bands come from the whole plan, so the parameters cannot say
//! which contour has two.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #9257 salt into `h` for a 2D Contour with tabs.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Contour { tab_count, .. } if *tab_count > 0) {
        h.write(b"contour-tab-rings-9257");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    #[test]
    fn only_a_contour_with_tabs_takes_the_9257_salt() {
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
    fn the_stamp_writes_the_9257_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_9257::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}