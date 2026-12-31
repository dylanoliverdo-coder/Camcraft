//! The scoped salt of #9019: a rings bore made a rapid move down into the
//! stock that stands over its mouth. A cache made before can hold that
//! rapid, so it reads Stale once. The stamp does not know if stock stands
//! over a mouth, so each rings bore is in scope. A helical bore and each
//! other kind keep their stamp: their paths do not change. Provenance: our
//! own staleness design (`stamp`, the #3704 law); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::BoreStrategy;

/// Whether #9019 can change the path of this op.
fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Bore { strategy: BoreStrategy::Rings, .. })
}

/// Write the #9019 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"bore-rings-over-stock-9019");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    fn bore(s: BoreStrategy) -> OpParams {
        let mut p = seed_params(OpType::Bore.ordinal());
        if let OpParams::Bore { strategy, .. } = &mut p {
            *strategy = s;
        }
        p
    }

    #[test]
    fn the_salt_moves_the_digest_of_a_rings_bore_only() {
        let digest = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        assert_ne!(digest(&bore(BoreStrategy::Rings)), empty, "an old path with the low rapid reads stale");
        for spring_pass in [false, true] {
            assert_eq!(digest(&bore(BoreStrategy::Helical { spring_pass })), empty, "a helix keeps its stamp");
        }
        for kind in [OpType::Drill, OpType::Pocket, OpType::Circular, OpType::Contour] {
            assert_eq!(digest(&seed_params(kind.ordinal())), empty, "{kind:?} keeps its stamp");
        }
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_9019::write(params, &mut h)"), "stamp_full must call the #9019 salt");
    }
}
