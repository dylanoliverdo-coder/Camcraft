//! The modeled workpiece of each operation of an Agie Wire EDM job: one work, a group of two to
//! nine independently captured punches (#2961, #2980), or two openings of one die plate (#2977).
//! Provenance: CAMCraft's Wire Contour workflow.

use flecs_ecs::prelude::World;

use super::AgieJob;
use crate::operation::{self, OpParams, SrcRef, WireSide};
use crate::{model, schema::Operation};

/// The nominal jobs of the active operations, in program order.
///
/// One operation needs exactly one modeled workpiece. A group needs one
/// complete modeled punch for each operation, a different model for each,
/// and no other model or placed drawing, so that no unowned part can meet a
/// controller path.
/// A die group needs one retained plate, with one through-opening for each
/// operation, as the only model and no placed drawing.
pub(super) fn jobs(
    world: &World,
    operations: &[(&str, Operation)],
) -> Result<Vec<AgieJob>, String> {
    let models = model::model_entities(world);
    if let [(name, op)] = operations {
        let [(source, _)] = models.as_slice() else {
            return Err("The Agie Wire EDM job requires exactly one modeled workpiece; additional parts or fixture models can intersect the controller path".into());
        };
        return Ok(vec![operation::agie_job(world, op, name, source, 1)?]);
    }
    let is_die = |op: &Operation| matches!(&op.params, OpParams::WireContour(wire) if wire.side == WireSide::Die);
    if operations.iter().all(|(_, op)| is_die(op)) {
        return die_group(world, operations, &models);
    }
    let mut owners: Vec<&str> = Vec::with_capacity(operations.len());
    for (_, op) in operations {
        let SrcRef::Entity(owner) = &op.src else {
            return Err("Select one complete modeled punch for each work of a punch group".into());
        };
        if owners.contains(&owner.as_str()) {
            return Err("The works of a punch group must cut different modeled punches".into());
        }
        owners.push(owner);
    }
    if models.len() != owners.len()
        || models
            .iter()
            .any(|(model, _)| !owners.contains(&model.as_str()))
    {
        return Err("Each modeled workpiece of a punch group must be the punch of one work; additional parts or fixture models can intersect the controller path".into());
    }
    let setup = operations.first().and_then(|(_, op)| op.setup.as_deref());
    if !crate::sketch::placed_in(world, setup).is_empty() {
        return Err("The modeled punches of a punch group must be the only workpieces; remove the placed drawing".into());
    }
    operations
        .iter()
        .zip(owners)
        .map(|((name, op), owner)| operation::agie_job(world, op, name, owner, 1))
        .collect()
}

/// Why a die group rejects any count other than two operations (#2977).
pub(super) const DIE_GROUP_TWO_ONLY: &str =
    "A die group holds two openings of one plate. The control checked die groups of two openings only";

/// The jobs of a die group: each operation selects one through-opening of the
/// same retained plate. Each selected rim must match one opening. The post
/// refuses two works whose cutting areas meet, so a group cannot select the
/// same opening twice and leave the other opening uncut.
fn die_group(
    world: &World,
    operations: &[(&str, Operation)],
    models: &[(String, flecs_ecs::prelude::Entity)],
) -> Result<Vec<AgieJob>, String> {
    if operations.len() != 2 {
        return Err(DIE_GROUP_TWO_ONLY.into());
    }
    let [(plate, _)] = models else {
        return Err("The operations of a die group must select through-openings of the same retained plate, with no other model".into());
    };
    let setup = operations.first().and_then(|(_, op)| op.setup.as_deref());
    if !crate::sketch::placed_in(world, setup).is_empty() {
        return Err("The retained plate of a die group must be the only workpiece; remove the placed drawing".into());
    }
    operations
        .iter()
        .map(|(name, op)| operation::agie_job(world, op, name, plate, operations.len()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::types::{AfterOperation, AreaControls, CoolantMode, Height};
    use crate::operation::{WireContourOp, WireSide};

    #[test]
    fn a_punch_group_sharing_a_modeled_punch_is_refused() {
        let world = crate::world::new_world();
        let make = || Operation {
            tool: "EDM-W025".into(),
            src: SrcRef::Entity("Retained1".into()),
            params: OpParams::WireContour(WireContourOp {
                top_z: Height::fixed(20.0),
                bottom_z: Height::fixed(0.0),
                condition: String::new(),
                side: WireSide::Punch,
                picks: crate::path_picks::PathPicks::default(),
                tabs: None,
                capture: true,
                both_pieces_restrained: false,
                stock_centered_in_xy_travel: false,
                taper_deg: 0.0,
                four_axis: None,
                burnout: None,
                clearance: 10.0,
                skims: Vec::new(),
                sharp_corners: false,
                overlap: 0.0,
                lead_arc_radius: None,
                compensation: Default::default(),
            }),
            stamp: None,
            setup: None,
            area: AreaControls::default(),
            coolant: CoolantMode::default(),
            after: AfterOperation::default(),
            suppressed: false,
            spindle_rpm: None,
        };
        let err = jobs(&world, &[("Punch1", make()), ("Punch2", make())])
            .err()
            .expect("shared modeled punch must be refused");
        assert!(err.contains("different modeled punches"), "{err}");
    }
}
