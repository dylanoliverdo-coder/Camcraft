//! #9377: the words of a first traverse that is held for a block at a copy, where only a cut that cannot be followed takes the proof away
//! that the copies are on one part. A higher clearance can be past the travel of the machine, so the text names the cut and a way out.
//! Provenance: our own refusal text.

use flecs_ecs::prelude::World;

use super::{OpFrame, Operation};
use crate::geometry::Point3;
use crate::rest::{OnTheTable, blocks_past_the_first};
use crate::verify::Warning;

/// The names that the text says before it counts the others.
const NAMED: usize = 3;

/// `None` for a finding with a different cause.
pub(super) fn text(world: &World, op_name: &str, op: &Operation, w: &Warning) -> Option<String> {
    let Warning::FirstTraverseLow { at, height_mm, top_mm, fixture: false, tilted, .. } = w else { return None };
    let setup = op.setup.as_deref();
    // #9727: the finding of the upright tool has world heights, and these are along the tilted one.
    if !tilted && super::first_traverse_head::tilts_head(world, setup, &op.params) {
        return None;
    }
    let frame = OpFrame::of(op).checked_frame().ok()?;
    // A start under the first part is too low without a second one too.
    let above = |p: Point3| frame.as_ref().map_or(p.z, |f| f.z_local(p) + f.origin.z);
    let own = crate::setup_stock::effective_stock_facets(world, setup).unwrap_or_default();
    if own.iter().flat_map(|t| [t.a, t.b, t.c]).any(|p| *height_mm <= above(p) + crate::verify::POSTED_ROUNDING) {
        return None;
    }
    let along = |v: [f64; 3]| frame.as_ref().map_or(v[2], |f| f.z_local(Point3::new(v[0], v[1], v[2])));
    let height = |v: [f64; 3]| along(v) - along([0.0; 3]);
    // Only a block that is higher along the tool than the first one asks for a higher start.
    let mut places = blocks_past_the_first(world, op_name, setup).ok()?;
    places.retain(|(v, _)| height(*v) > crate::verify::POSTED_ROUNDING);
    let (cuts, lower) = OnTheTable::of(world, op_name, setup).no_proof_for(&places, height)?;
    // Where the start is too low without those cuts too, the way out of this text does not help.
    if cuts.is_empty() || top_mm - lower >= *height_mm {
        return None;
    }
    let mut members: Vec<String> = crate::pattern_folder::folders(world).into_iter().flat_map(|(_, p)| p.members).collect();
    members.sort();
    members.dedup();
    Some(format!(
        "the first rapid (move {at}) comes from an unknown position at the clearance height {height_mm:.3} mm, under the stock top at \
         {top_mm:.3} mm of a second part at a copy of a pattern folder. That the copies are on one part is not proved: the cut of {} in an \
         earlier setup cannot be followed here, so all that it can have taken counts as cut away - if they are on one part, program each place \
         with no pattern folder (now in one: {})",
        named(&cuts),
        named(&members),
    ))
}

fn named(names: &[String]) -> String {
    let mut out: Vec<String> = names.iter().take(NAMED).map(|n| format!("'{n}'")).collect();
    if names.len() > NAMED {
        out.push(format!("{} more", names.len() - NAMED));
    }
    out.join(", ")
}
