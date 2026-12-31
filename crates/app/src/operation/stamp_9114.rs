//! The scoped salt of #9114: a tilted (3+2) frame reads the stock's own top
//! along the tool axis - the first level engages over it, and the path
//! carries the note of the frame's cap. A cache made before reads Stale
//! once. The scope is the operation's own tilt
//! (`OpParams::tilt`, the 3+2 index) in a mill section, the two facts the
//! generator's note arm reads besides the stock: the section guard of the call
//! and the index itself. The stock is not in the parameters, so each such
//! operation takes the salt (the #9115 and #9133 reading). An upright
//! operation, and a kind without the index, keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9115
//! and #9133 patterns); no vendor material.

use std::hash::Hasher;

use super::{OpParams, Section};

/// Whether #9114 can change the path of this operation: a mill kind with a
/// tilted 3+2 index. The generator reads the stock cap only in a mill section
/// (`generate.rs`'s note arm), and the index is the operation's own
/// declaration, so the scope reads from the parameters alone.
fn applies(params: &OpParams) -> bool {
    params.tilt().is_some() && matches!(params.kind().info().section, Section::Mill2D | Section::Mill3D)
}

/// Write the #9114 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-tilted-entry-stock-9114");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9114): digest as a document saved before the salt did.
    pub(in crate::operation) static SKIP_9114: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9114.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, Tilt, seed_params};

    fn tilted(tilt: Option<Tilt>) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { tilt: t, .. } = &mut p {
            *t = tilt;
        }
        p
    }

    /// The operation's own stamp moves with the salt, and only in its scope.
    #[test]
    fn only_a_tilted_mill_operation_reads_stale() {
        let salted = |p: &OpParams| {
            let digest = |before: bool| {
                SKIP_9114.set(before);
                let mut h = std::hash::DefaultHasher::new();
                write(p, &mut h);
                SKIP_9114.set(false);
                h.finish()
            };
            digest(true) != digest(false)
        };
        let t = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 10.0, origin: [0.0; 3] };
        assert!(salted(&tilted(Some(t))), "a tilted contour reads stale once");
        assert!(!salted(&tilted(None)), "an upright contour keeps its stamp");
        assert!(!salted(&seed_params(OpType::Pocket.ordinal())), "an upright pocket keeps its stamp");
        // The scope is the tilt of any planar mill kind, not only Contour:
        // a tilted pocket salts as well (the catalog's three tilted pockets
        // moved with the salt). A kind without the index answers
        // `tilt() == None` by law (`params_tilt.rs`), so it keeps its stamp.
        let tp = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 20.0, origin: [0.0; 3] };
        let mut pocket = seed_params(OpType::Pocket.ordinal());
        if let OpParams::Pocket { tilt: saved, .. } = &mut pocket {
            *saved = Some(tp);
        }
        assert!(salted(&pocket), "a tilted pocket reads stale once");
        assert!(!salted(&seed_params(OpType::Drill.ordinal())), "a kind without the index keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_9114_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_9114::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
