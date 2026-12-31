//! The body that a setup is entered with, without the tilted cuts ahead
//! (#8903). The column engine refuses a tilted cut, so [`super::entered_body`]
//! gives no body after one. A cut only removes material: the body that the
//! upright cuts leave holds the real one, and its bottom is never above the
//! real bottom.
//!
//! Only for a reader that is safe with too much material, such as the lowest
//! height that a Face may reach. A check of what the stock no longer holds
//! must not read this body.
//!
//! Provenance: our own design; plain set arithmetic, no vendor material.

use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::{chain_of, entered_by};
use crate::stock_sim::{Body, first_posed};

/// [`super::entered_body`] with each operation left out that makes a tilted
/// cut. `Ok(None)`: no carried boundary, or no tilted cut to leave out.
///
/// # Errors
/// As [`super::entered_body`]: a refused carry, or a body that the grid cannot
/// cut for another reason.
pub fn entered_upright_body(
    world: &World,
    name: &str,
    setup: Option<&str>,
    tool_r: f64,
) -> Result<Option<(String, Arc<Body>)>, String> {
    let mut chain = chain_of(world, name, setup, true)?;
    let before = chain.ops().count();
    for s in &mut chain.segments {
        s.ops.retain(|a| !a.cut || first_posed(&a.moves).is_none());
    }
    if chain.ops().count() == before {
        return Ok(None);
    }
    entered_by(world, &chain, tool_r)
}
