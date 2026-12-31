//! #7091: the model's through bores, recognised on the verdict's own
//! facets, for the program verdict's chord-band credit
//! (`credit_through_bores`), and the line that names what it left
//! unjudged. Provenance: the hole recogniser's circle fit to the wall's
//! vertices (`drilling::analyze`); no vendor material.

use super::{Deviation, Dexel, credit_through_bores};
use crate::geometry::Triangle;
use camcraft_sim::stock_sim::ThroughBore;
use flecs_ecs::prelude::World;

pub(super) type Credits = Vec<(ThroughBore, usize)>;

/// The vertical through holes of `facets` (already in the verdict's
/// frame), as bores the credit can check against the same facets.
fn through_bores(facets: &[Triangle]) -> Vec<ThroughBore> {
    let (holes, _, _) = crate::drilling::analyze(facets);
    holes
        .into_iter()
        .filter(|h| h.through)
        .map(|h| ThroughBore { x: h.xy.x, y: h.xy.y, r: h.radius, z_lo: h.floor_z, z_hi: h.entry_z })
        .collect()
}

/// Credit the chord band on the same lattice and model face that were judged.
pub(super) fn credit_face(dev: &mut Deviation, dex: &Dexel, facets: &[Triangle], credited: &mut Credits) {
    if dev.gouge_cells > 0 {
        credited.extend(credit_through_bores(dev, dex, facets, &through_bores(facets)));
    }
}

/// The not-judged line for the columns the credit cleared, one entry per
/// bore; `None` when it cleared none.
pub(super) fn credit_note(world: &World, credited: &[(ThroughBore, usize)]) -> Option<String> {
    if credited.is_empty() {
        return None;
    }
    let u = crate::units::of(world);
    let each: Vec<String> = credited
        .iter()
        .map(|(b, n)| {
            format!(
                "{n} cell(s) at the wall of the through hole Ø{} {} at ({}, {})",
                crate::units::len(2.0 * b.r, u, 2),
                u.suffix(),
                crate::units::len(b.x, u, 2),
                crate::units::len(b.y, u, 2)
            )
        })
        .collect();
    Some(format!(
        "{} not judged: the model's facets there are chords of the round wall, not the part",
        each.join(", ")
    ))
}

/// `a` and `b` as one line, either alone, or nothing.
pub(super) fn join(a: Option<String>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(format!("{a}; {b}")),
        (a, b) => a.or(b),
    }
}
