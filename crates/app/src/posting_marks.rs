//! The verification gate's marking clause (#4587): every Center Punch
//! of the program is judged from its cached path - it must carry its
//! marks, and it must stand before the cuts of its setup.
//!
//! Provenance: our own law over the sheet phases of
//! `camcraft_geometry::nesting::cut_order::CutPhase` (marking is the first phase: a mark
//! made after a cut stands on a part that the cut has freed, or on a
//! slug that is gone). The behaviour is public sheet-cutting practice
//! (the SheetCam TNG manual: mark, then cut; behaviour only).
//!
//! The program posts in tree order; nothing here moves an operation.
//! A Center Punch that stands after a cut is a refusal by name, so the
//! posted order is always the order the user sees.

use std::collections::BTreeMap;

use camcraft_geometry::nesting::cut_order::CutPhase;
use crate::model;
use crate::operation::OpParams;
use flecs_ecs::prelude::*;

/// The sheet phase of an operation: a Center Punch marks, a Plasma
/// Profile cuts through. `None` for every other kind.
#[must_use]
pub fn phase_of(params: &OpParams) -> Option<CutPhase> {
    match params {
        OpParams::CenterPunch(_) => Some(CutPhase::Marking),
        OpParams::PlasmaProfile(_) => Some(CutPhase::Breakthrough),
        _ => None,
    }
}

/// The marking clause's outputs: the blocking problems and the names
/// of the Center Punch operations judged.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MarkClause {
    pub problems: Vec<String>,
    pub judged: Vec<String>,
}

/// Judge every Center Punch of the program (document order, suppressed
/// operations left out).
#[must_use]
pub fn mark_clause(world: &World) -> MarkClause {
    let mut out = MarkClause::default();
    // The latest phase seen in each setup, and the operation that set it.
    let mut seen: BTreeMap<Option<String>, (CutPhase, String)> = BTreeMap::new();
    for (name, e) in crate::setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e) else { continue };
        let Some(phase) = phase_of(&op.params).filter(|_| !op.suppressed) else { continue };
        if phase == CutPhase::Marking {
            out.judged.push(name.clone());
            if let Some((_, cut)) = seen.get(&op.setup).filter(|(p, _)| *p > CutPhase::Marking) {
                out.problems.push(format!(
                    "{name}: a center punch marks before the cuts, but it stands after {cut}, which cuts the plate - move it before the cuts of its setup"
                ));
            }
            match model::toolpath_of(world, &e) {
                None => out.problems.push(format!("{name}: the center punch has no toolpath to post - generate it first")),
                Some(cache) => {
                    let marks = cache.path.plasma.as_ref().filter(|p| p.is_sane(&cache.path.moves)).and_then(|p| p.marks.as_ref());
                    if marks.is_none_or(|m| m.at.is_empty()) {
                        out.problems.push(format!("{name}: the center punch path carries no mark record - regenerate it"));
                    }
                }
            }
        }
        let later = seen.get(&op.setup).is_none_or(|(p, _)| phase >= *p);
        if later {
            seen.insert(op.setup.clone(), (phase, name));
        }
    }
    out
}
