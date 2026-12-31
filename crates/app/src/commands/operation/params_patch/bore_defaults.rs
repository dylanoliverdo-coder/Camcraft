//! #9466: the Bore's file form leaves out `helical` and `spring_pass` when
//! false and `entry` at `plunge`, so a patch that states one of those
//! listed defaults did not come back and was refused as an unknown field.
//! The typed values are put back for the unknown-key check, and a stated
//! `spring_pass: true` that the patched Bore does not read is refused for
//! its real reason. The patched params are untouched: a stated default reads
//! the same as the key left out.
//!
//! Provenance: our own patch rule over this project's Bore parameters
//! (the #5642 / #9151 pattern for a default the file skips).

use crate::machining2d::BoreStrategy;
use crate::machining3d::Entry3D;
use crate::operation::OpParams;
use serde_json::{Map, Value, json};

/// The refusal of a stated `spring_pass: true` on a Bore that cuts rings:
/// the spring pass is read only with the helical strategy.
pub(super) fn check(next: &OpParams, patch: &Map<String, Value>) -> Result<(), String> {
    let OpParams::Bore { strategy, .. } = next else {
        return Ok(());
    };
    if patch.get("spring_pass") == Some(&Value::Bool(true)) && *strategy == BoreStrategy::Rings {
        return Err("bad params patch: spring_pass - the spring pass is a second floor circle after the helix, \
             so it belongs to the helical strategy; set helical: true with it, or leave spring_pass out"
            .into());
    }
    Ok(())
}

/// Put the Bore's omitted listed defaults back into `back` (the read-back
/// field object), at their typed values, so a patch that states them is
/// a known field.
pub(super) fn restore(next: &OpParams, back: &mut Map<String, Value>) {
    let OpParams::Bore { strategy, entry, .. } = next else {
        return;
    };
    let helical = *strategy != BoreStrategy::Rings;
    let spring = *strategy == BoreStrategy::Helical { spring_pass: true };
    back.entry("helical".to_owned()).or_insert_with(|| json!(helical));
    back.entry("spring_pass".to_owned()).or_insert_with(|| json!(spring));
    if *entry == Entry3D::Plunge {
        back.entry("entry".to_owned()).or_insert_with(|| json!("plunge"));
    }
}
