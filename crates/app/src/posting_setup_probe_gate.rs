//! Post-gate checks for a setup's managed "Probe work offset" operation (#6645, #8619).
//! Provenance: our own post-gate safety checks for setup-managed work-offset probing; general CNC probing practice.

use flecs_ecs::prelude::{Entity, World};

use crate::model;
use crate::operation::OpParams;

/// Safety floor (#6645): if a setup has a managed "Probe work offset"
/// operation in the document, every active program that posts operations
/// from that setup must include that probe as the setup's first operation
/// (never suppressed, never after a cut).
pub(super) fn check_order(world: &World, ops: &[(String, Entity)]) -> Result<(), String> {
    for (probe_name, probe_e) in crate::setup::operation_order(world) {
        if !model::operation_meta_of(world, &probe_e).setup_work_offset_probe {
            continue;
        }
        let Some(probe_op) = model::operation_of(world, &probe_e) else {
            continue;
        };
        let setup_name =
            crate::setup::effective(world, probe_op.setup.as_deref()).unwrap_or_default();
        let mut setup_ops = ops.iter().filter(|(_, e)| {
            model::operation_of(world, e)
                .is_some_and(|op| crate::setup::belongs(world, op.setup.as_deref(), &setup_name))
        });
        if let Some((first_name, _)) = setup_ops.next() {
            let probe_present =
                first_name == &probe_name || ops.iter().any(|(n, _)| n == &probe_name);
            if !probe_present {
                return Err(format!(
                    "{probe_name}: setup '{setup_name}' has 'Probe work offset' enabled, so '{probe_name}' cannot be suppressed or omitted before posting"
                ));
            }
            if first_name != &probe_name {
                return Err(format!(
                    "{first_name}: appears before setup '{setup_name}'s work-offset probe '{probe_name}' - move '{probe_name}' first or turn 'Probe work offset' off"
                ));
            }
        }
    }
    Ok(())
}

/// Safety floor (#6645): a setup's work-offset probe must set the setup's
/// current work offset (never post a stale `G10 P<old>`).
pub(super) fn check_work_offset(world: &World, name: &str, entity: &Entity) -> Result<(), String> {
    if model::operation_meta_of(world, entity).setup_work_offset_probe
        && let Some(op) = model::operation_of(world, entity)
        && let OpParams::Probe { set_wcs, .. } = op.params
    {
        let expected = u8::try_from(crate::setup::wcs_slot(world, op.setup.as_deref())).ok();
        if set_wcs != expected {
            return Err(format!(
                "{name}: probe work offset does not match setup's work offset - update the setup's work offset or recreate 'Probe work offset'"
            ));
        }
    }
    Ok(())
}
