//! Operation-level post-review refusals (#1517, #4718).

use flecs_ecs::prelude::*;

use crate::model;

/// Review refusal for an operation saved with parameters that need repair.
pub(crate) fn review_problem_of(world: &World, key: &str, entity: &Entity) -> Option<String> {
    if let Some(op) = model::operation_of(world, entity) {
        if let Some(why) = op.params.face_floor_stock_refusal() {
            return Some(format!("{key}: {why}"));
        }
        if let Some(why) =
            crate::operation::floor_stock_depth_refusal(world, op.setup.as_deref(), Some(&op.src), &op.params)
        {
            return Some(format!("{key}: {why}"));
        }
    }
    let meta = model::operation_meta_of(world, entity);
    if meta.needs_review.is_empty() {
        return None;
    }
    let label = meta.label.unwrap_or_else(|| key.to_owned());
    Some(format!(
        "{label}: needs review before posting ({}) - inspect the operation and mark it reviewed",
        meta.needs_review.join("; ")
    ))
}

/// Every unsuppressed operation still carrying migration `needs_review` notes (#1517).
pub(super) fn review_problems(world: &World) -> Vec<String> {
    crate::active_program::active(world)
        .into_iter()
        .filter_map(|(name, e)| review_problem_of(world, &name, &e))
        .collect()
}
