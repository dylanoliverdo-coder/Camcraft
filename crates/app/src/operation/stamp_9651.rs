//! The scoped salt of #9651: the drill cycle chain is seeded on the first
//! hole at `clearance.max(r_z)` and opens with the approach rapid (#690's
//! posted-program law). With the clearance at or below the R plane the
//! generator's own rapid to the R plane is a zero-length move the builder
//! drops, and the chain now states a zero-length anchor at the seed ahead of
//! the cut - the path moves, so a cache made before reads Stale once. With
//! the clearance over R the generator's own rapid has real length and the
//! chain is unchanged, so those caches keep their stamp. The salt reads the
//! two heights as the generator reads them - resolved through the same seam
//! (`resolve_params_folded`); a Drill has no tilt (`OpParams::tilt` gives
//! `None` for it), so its frame is always `None` here and the setup heights
//! resolve verbatim, as the generator resolves this op. A reference height
//! compares by the number the generator used, never by the word it stands
//! as: a Drill the panel made (reference heights) salts too.
//! A height that does not resolve cannot be compared here, so the salt is
//! written: never silent when it cannot compare.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #5766 / #7026 scoped-salt pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};

/// Write the #9651 salt into `h` for a Drill whose resolved clearance
/// stands at or below the R plane.
pub(super) fn write(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if let OpParams::Drill { .. } = params {
        // The generator's own seam: `job.rs` reads `opframe.checked_frame()`
        // into `resolve_params_folded`. A Drill has no tilt - `OpParams::tilt`
        // gives `None` for it - so the frame is always `None` here and the
        // setup heights resolve verbatim, as the generator resolves this op.
        // The frame argument keeps the call identical to the generator's.
        let frame = params.tilt().and_then(|t| t.frame());
        let salted = match super::resolve_params_folded(world, setup, Some(src), params, frame.as_ref()) {
            // Both heights resolved as the generator read them: at or under
            // the R plane the opening rapid replaced the dropped zero-length
            // move and the chain moved; over R the generator's own rapid has
            // real length and the chain is unchanged - that control keeps
            // its stamp.
            Ok(hl) => !hl.top.is_some_and(|r| hl.clearance > r),
            // A height that does not resolve cannot be compared here, so the
            // salt is written: a cache that cannot be checked never posts as
            // fresh.
            Err(_) => true,
        };
        if salted {
            h.write(b"drill-opening-rapid-9651");
        }
    }
}
