//! A stepover that the strategy never reads (#5619). Offset rings and
//! Adaptive space their passes by `optimal_load` x tool diameter, so a
//! `stepover` that a caller states for them does nothing. The two operation
//! doors refuse that call by name, and say what to set. A stepover that an
//! earlier call stored (a default, or a kind or strategy change after it) is
//! not refused: only the number that THIS call states.
//!
//! Provenance: our own door law over `PocketStrategy::steps_by_load`; no
//! vendor material.

use serde_json::Value;

use crate::operation::OpParams;
use crate::machining2d::PocketStrategy;

/// The strategy that spaces the passes of `params`, where the operation has
/// a strategy that reads `optimal_load`.
fn load_strategy(params: &OpParams) -> Option<PocketStrategy> {
    let strategy = match params {
        OpParams::Pocket { strategy, .. } | OpParams::Pocket3D { strategy, .. } => *strategy,
        OpParams::Adaptive2D { .. } => PocketStrategy::Adaptive,
        _ => return None,
    };
    strategy.steps_by_load().then_some(strategy)
}

/// Does the patch state a `stepover`, flat or inside one kind wrapper?
fn states_stepover(patch: &Value) -> bool {
    let Some(map) = patch.as_object() else { return false };
    map.contains_key("stepover") || map.values().any(|v| v.as_object().is_some_and(|o| o.contains_key("stepover")))
}

/// `Err` when the call states a stepover that the resulting strategy never reads.
pub(super) fn refuse_unread(next: &OpParams, patch: &Value) -> Result<(), String> {
    match load_strategy(next) {
        Some(strategy) if states_stepover(patch) => Err(format!(
            "stepover is not read by {strategy:?}: it spaces the passes by optimal_load x tool diameter. Set optimal_load (stepover / tool diameter, at most 0.5) and leave stepover out"
        )),
        _ => Ok(()),
    }
}
