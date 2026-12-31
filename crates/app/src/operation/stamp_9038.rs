//! The scoped salt of #9038: a 2D Contour with the transition Arc that starts
//! a ring again in a later depth band could cut the arc through stock that no
//! arc above had opened, up to two stepdowns deep. A cache made before reads
//! Stale once; a contour with another transition, or with each ring on the
//! bore side, keeps its stamp. The bands come from the whole plan, so the
//! parameters cannot say which contour has two.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::{ChainSide, OpParams};
use crate::machining2d::Side;
use crate::machining3d::Entry3D;

/// Whether an older build could post the deep arc: the transition Arc, or the
/// entry Arc (the first ring of each depth band enters by it), and a ring that
/// can be cut on the wall side.
fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { entry, links, side, chain_overrides, .. } = params else {
        return false;
    };
    let wall = *side != Side::Inside || chain_overrides.iter().any(|o| o.side == Some(ChainSide::Outside));
    wall && (*entry == Entry3D::Arc || links.arm(*entry) == Entry3D::Arc)
}

/// Write the #9038 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"contour-band-arc-lane-9038");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn contour(arm: Entry3D, on: Side) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { links, side, .. } = &mut p {
            (links.transition, *side) = (Some(arm), on);
        }
        p
    }

    #[test]
    fn only_a_wall_side_contour_with_the_arc_takes_the_9038_salt() {
        let salted = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish() != std::hash::DefaultHasher::new().finish()
        };
        for side in [Side::Outside, Side::Auto] {
            assert!(salted(&contour(Entry3D::Arc, side)), "{side:?}: an old path with the deep arc reads stale");
            for arm in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix] {
                assert!(!salted(&contour(arm, side)), "{side:?}, {arm:?}: no arc keeps its stamp");
            }
        }
        assert!(!salted(&contour(Entry3D::Arc, Side::Inside)), "the bore side has its own arc");
        let mut follows = contour(Entry3D::Arc, Side::Outside);
        if let OpParams::Contour { links, entry, .. } = &mut follows {
            (links.transition, *entry) = (None, Entry3D::Arc);
        }
        assert!(salted(&follows), "the transition follows the entry");
        for arm in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix] {
            let mut enters = contour(arm, Side::Outside);
            if let OpParams::Contour { entry, .. } = &mut enters {
                *entry = Entry3D::Arc;
            }
            assert!(salted(&enters), "entry Arc, transition {arm:?}: the first ring of each band enters by the arc");
        }
        assert!(!salted(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_9038_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_9038::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
