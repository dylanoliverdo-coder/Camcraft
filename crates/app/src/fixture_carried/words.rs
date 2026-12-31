//! What the line of a hold says of its judge: the box round a fixture, or its real faces (#8432, #8467).
//! Provenance: the same as the parent module.

use flecs_ecs::prelude::{Entity, World};

use super::MESH_JUDGE_MAX_CHORD;
use crate::stock_sim::Body;

pub(super) fn judged_by_the_box(world: &World, fe: &Entity, body: &Body, mesh_judged: bool) -> String {
    // #8432: when the box was judged for a fidelity reason, the
    // refusal says what was judged and what brings the mesh in.
    // #8467's review: the advice follows the recorded cause
    // (#4670, #6546), the error shows three decimals, and a
    // stock without history names its own reason.
    match crate::model_fidelity::chord_of(world, fe) {
        Some(c) if crate::model_fidelity::is_unknown(c) => {
            String::from("; the box was judged: nobody knows how exact its mesh is - re-import the model to verify it")
        }
        Some(c) if c > MESH_JUDGE_MAX_CHORD => {
            format!("; the box was judged: its mesh error of {c:.3} mm is past the {MESH_JUDGE_MAX_CHORD} mm the real faces are judged with - {}", crate::model_fidelity::advice_with_tolerance(crate::model_fidelity::cause_of(world, fe), crate::model_fidelity::file_tolerance_of(world, fe)))
        }
        Some(_) if !body.has_continuous_history() => {
            String::from("; the box was judged: the carried stock has no continuous history, so the real faces are not read against it - a side wall between the column lines would not be seen; the recorded error keeps the box, and a stock with history judges the real faces")
        }
        _ if !mesh_judged => String::from("; the box was judged: the mesh did not run to its end - it is not a closed mesh, it has no facets, or its visit budget ran out - so the real faces are not read against it; re-import the model as a closed mesh, or simplify the fixture mesh"),
        _ => String::new(),
    }
}
