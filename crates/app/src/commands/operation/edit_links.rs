//! Operation tool/source link retargeting command (split from `commands/operation/edit.rs`).

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::operation::SrcRef;
use crate::schema::Operation;

use super::edit::validate_spindle_rpm;
use super::gates::{area_gate, heights_gate, rotary_radial_gate, slot_gate, tool_door, tool_gate, valid_src, wire_gate};

/// Retarget an operation (tool or source). Same staleness story as a
/// parameter edit: the cache survives, the stamp drops.
pub struct EditOperationLinks {
    name: String,
    prev: Operation,
    next: Operation,
    review: crate::commands::turn_places::Review,
}

impl EditOperationLinks {
    pub fn new(
        world: &World,
        name: &str,
        tool: Option<&str>,
        src: Option<SrcRef>,
    ) -> Result<Self, CommandError> {
        let Some(entity) = model::find_by_name(world, name) else {
            return Err(CommandError::NotFound(name.to_string()));
        };
        let prev = model::stored_operation_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{name}' is not an operation")))?;
        if let Some(why) = prev.params.face_floor_stock_refusal() {
            return Err(CommandError::Invalid(why.into()));
        }
        let mut next = Operation {
            stamp: None,
            ..prev.clone()
        };
        if let Some(tool) = tool {
            tool_door(world, &next.params, tool)?;
            // Reassigning the tool meets the tool law (M10.1 B); naming
            // the tool the op already holds is no reassignment, so a
            // source-only edit never trips over a legacy mismatch.
            if tool != prev.tool {
                tool_gate(world, &next.params, tool)?;
                slot_gate(world, prev.setup.as_deref(), &prev.src, &next.params, tool)?;
                // #890: the new tool's row for the document material
                // seeds the op's milling feed; #2598: a Drill or Thread
                // op takes the new tool's stated feed (same undo step).
                if let Some(t) = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e)) {
                    // #5172: a tool that spins no spindle drops the
                    // operation's speed override; a spinning tool must
                    // accept the override that the operation keeps.
                    if !crate::posting::spins_spindle(t.kind) {
                        next.spindle_rpm = None;
                    } else if let Some(rpm) = next.spindle_rpm {
                        validate_spindle_rpm(world, tool, &next.params, rpm)?;
                    }
                    if let Some(p) = crate::cutting_rows::retargeted_params(
                        &next.params,
                        &t,
                        crate::stock_material::in_force(world, prev.setup.as_deref()),
                        crate::cutting::material_of(world),
                    ).or_else(|| crate::turn_feed::on_tool_change(world, prev.setup.as_deref(), &next.params, next.spindle_rpm, &prev.tool, &t)) {
                        next.params = p;
                    }
                }
            }
            next.tool = tool.to_string();
            wire_gate(world, prev.setup.as_deref(), tool, &next.params)?;
        }
        if let Some(src) = src {
            valid_src(world, prev.setup.as_deref(), &src, &next.params)?;
            crate::operation::reconcile_chain_rows(world, &src, &mut next.params);
            // Retargeting onto a whole-model source under Inside would
            // arm the mirror law; refused here, and backstopped at
            // generate for commands that arrive via file load.
            if let Some(msg) = crate::operation::side_sane(world, &next.params, &src) {
                return Err(CommandError::Invalid(msg));
            }
            // From: Selection heights re-resolve against the NEW source
            // (M11.3 A): one it cannot answer, or answers out of order,
            // is refused by name here. Params that never read the
            // selection pass exactly as before.
            let mut reads_sel = false;
            next.params.for_each_height(|h| reads_sel |= h.reference.is_selection());
            if reads_sel {
                heights_gate(world, prev.setup.as_deref(), &src, &next.params)?;
            }
            rotary_radial_gate(world, prev.setup.as_deref(), &src, &next.params)?;
            area_gate(world, prev.setup.as_deref(), &src, &next.params)?;
            if !next.area.do_not_touch.is_empty()
                && let Some(why) = crate::operation::avoid_overlap_issue(
                    world,
                    &next.area.do_not_touch.picks,
                    Some(&src),
                    &next.area,
                )
            {
                return Err(CommandError::Invalid(why));
            }
            next.src = src;
        }
        let review = crate::commands::turn_places::Review::edit(world, name, &prev, &next, Default::default());
        Ok(EditOperationLinks { name: name.to_string(), prev, next, review })
    }
}

impl Command for EditOperationLinks {
    fn apply(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            entity.entity_view(world).set(self.next.clone());
            self.review.write(world, &entity, true);
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            entity.entity_view(world).set(self.prev.clone());
            self.review.write(world, &entity, false);
        }
    }
}
