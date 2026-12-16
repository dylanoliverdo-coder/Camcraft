//! One operation as the scripts and MCP see it: the tree row, its
//! status word and its failure (#4480, #5172). Moved out of `api.rs`;
//! callers keep `api::op_view`. Provenance: our own JSON views.

use super::{inventory, Env};
use crate::model;
use crate::operation::OpStatus;
use flecs_ecs::prelude::Entity;
use serde_json::{json, Value};

/// Every operation of the document, in program order.
pub(crate) fn ops_view(env: &Env) -> Value {
    Value::Array(
        inventory(env)
            .iter()
            .map(|(n, e, _)| op_view(env, n, e, false))
            .collect(),
    )
}

/// One operation as the script sees it: the tree row with its warning
/// counts, plus the warnings themselves when the caller is asking for a
/// verdict. #6123: a current path with a blocking warning is "unsafe".
pub(crate) fn op_view(env: &Env, name: &str, entity: &Entity, warnings: bool) -> Value {
    let op = model::operation_of(&env.world, entity);
    let status = crate::operation::status_of(&env.world, entity);
    let hold = crate::operation::post_hold(&env.world, entity);
    let mut row = json!({
        "name": model::operation_label(&env.world, name, entity),
        "key": name,
        "kind": op.as_ref().map(|o| o.params.kind().info().label).unwrap_or("?"),
        "setup": op.as_ref().and_then(|o| o.setup.clone()),
        "status": crate::operation::status_word(status, &hold),
        "warning_count": hold.warnings,
        "blocking": hold.blocking,
    });
    if let Some(rpm) = op.as_ref().and_then(|o| o.spindle_rpm) {
        row["spindle_rpm"] = json!(rpm);
    }
    let tp = model::toolpath_of(&env.world, entity);
    if warnings {
        let warns: Vec<String> = crate::operation::first_traverse_entity_warnings(&env.world, entity)
            .into_iter()
            .map(|w| w.to_string())
            .collect();
        row["warnings"] = json!(warns);
        let review = model::operation_meta_of(&env.world, entity).needs_review;
        if !review.is_empty() {
            row["needs_review"] = json!(review);
        }
    }
    if let Some(notes) = tp.filter(|t| !t.path.notes.is_empty()).map(|t| t.path.notes) {
        row["notes"] = json!(notes);
    }
    if let Some(f) = failure_view(&env.world, entity, status) {
        row["failure"] = f;
    }
    mark_incomplete(&env.world, entity, status, &mut row);
    row
}

/// #4480: why a failed operation failed (`message`, and the spot `at` or
/// null), for every operation row of MCP and the scripts; `None` unless
/// the status is Failed, so the key is absent otherwise.
pub(crate) fn failure_view(world: &flecs_ecs::prelude::World, entity: &Entity, status: OpStatus) -> Option<Value> {
    if status != OpStatus::Failed {
        return None;
    }
    crate::operation::failure_of(world, entity).map(|f| json!({ "message": f.message, "at": f.at }))
}

/// A current path reports its skipped edge count. Skips change `ok` to
/// `incomplete` (#5942). A post refusal keeps its own status word (#6123).
pub(crate) fn mark_incomplete(world: &flecs_ecs::prelude::World, entity: &Entity, status: OpStatus, row: &mut Value) {
    let skipped = crate::operation::skipped_of(world, entity);
    if status == OpStatus::Ok && skipped > 0 {
        row["skipped"] = json!(skipped);
        if row["status"].as_str() == Some("ok") {
            row["status"] = json!("incomplete");
        }
    }
}
