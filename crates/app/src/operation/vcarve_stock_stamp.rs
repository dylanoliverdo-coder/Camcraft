//! The stamp of a V-Carve that reads the parts in its stock (#9170, #9193).
//!
//! Provenance: our own glue over the document. No vendor material consulted.

use std::hash::{Hash, Hasher};

use flecs_ecs::prelude::World;

use super::super::super::{OpParams, SrcRef};
use super::{on_stock, parts};
use crate::{model, setup_align};

/// The stamp term of `check` and `check_picks`: a V-Carve of the stock, or of a
/// pick on it, reads the parts, so their poses and shapes are its inputs. Each
/// other operation writes nothing.
/// The parts are digested in the order of their hashes: neither the order of
/// the rows nor a new name makes the path stale.
pub(in crate::operation) fn stamp(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut impl Hasher) {
    let reads = match src {
        SrcRef::Stock => true,
        SrcRef::Selection(items) => on_stock(world, setup, items),
        SrcRef::Entity(_) => false,
    };
    if !reads || !matches!(params, OpParams::VCarve { .. }) {
        return;
    }
    let mut digests: Vec<u64> = parts(world)
        .iter()
        .filter_map(|(_, e)| {
            let shape = model::geometry_signature(world, e)?;
            let at = setup_align::pose_in(world, e, setup).unwrap_or_default();
            let mut one = std::hash::DefaultHasher::new();
            shape.hash(&mut one);
            for v in [at.pos.x, at.pos.y, at.pos.z, at.rot[0], at.rot[1], at.rot[2], at.rot[3]] {
                one.write(&v.to_bits().to_le_bytes());
            }
            Some(one.finish())
        })
        .collect();
    digests.sort_unstable();
    h.write(b"v-carve-stock-parts-9170");
    if matches!(src, SrcRef::Selection(_)) {
        // #9229: a path saved before can cut a steep face in the picked recess.
        h.write(b"v-carve-stock-pick-cone-9229");
    }
    digests.hash(h);
}
