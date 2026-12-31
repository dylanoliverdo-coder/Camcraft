//! #6387 slice 1: what an edit did to one operation, read from the inputs
//! that the post gate's freshness clause reads (`status_of`) and from the
//! stale questions of `stale_reason` - never a second stamp or verdict.
//! Provenance: our own derivation over our own stamp and selection checks;
//! no HSMWorks material.

use flecs_ecs::prelude::{Entity, World};

use crate::model;
use crate::operation::{Height, HeightReference, OpStatus, SrcRef, status_of};

/// The edit state of one operation. Derived on each read, never stored.
///
/// Each variant comes from one `OpStatus`, so the post gate (posting.rs,
/// `gated_ops`) and this state cannot disagree: only `Current` lets the
/// freshness clause of the post pass, and every other state blocks it.
/// The gate has other clauses (tool, review, spindle, verification); a
/// `Current` state says nothing about them, and `Regenerate` says only
/// that the stamp moved: a deleted or unfit tool also reads `Regenerate`
/// here, while the gate refuses it by the tool first (slice 2 reads
/// `tool_problem_of` before it shows a word).
///
/// `RerunCheck` (slice 3) is the one refinement of `Regenerate`: it is
/// read only when a recomputation proves that nothing but the program
/// ahead moved. Every doubt reads `Regenerate`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditState {
    /// No path yet (`OpStatus::Never`): generate it.
    NoPath,
    /// The path matches every input that its stamp reads (`OpStatus::Ok`).
    Current,
    /// Stale, and the geometry that the user chose for the operation is
    /// gone: a picked feature, or the body of a body source. Choose the
    /// geometry again before a regenerate can work. Holds the reason, in
    /// the words of `stale_reason`. A stock source never reads this state:
    /// it has no pick, and a deleted stock reads `Regenerate`.
    UnresolvedSelection(String),
    /// Stale, and the chosen geometry is still there: regenerate.
    Regenerate,
    /// Stale, and ONLY the program ahead moved: an earlier operation made
    /// a new path or changed its place, and every other input of this
    /// operation reads as it did at its generation (a recomputation of
    /// the stamp with the old program-ahead term gives the stored stamp).
    /// The cumulative-stock check is out of date. It blocks the post like
    /// `Regenerate` does, because the one stamp has moved: running the
    /// operation again is what re-checks it. Read only when this thread
    /// saw the stored stamp; a reopened project reads `Regenerate`, the
    /// stricter word.
    RerunCheck,
    /// The last generation failed for the live inputs (`OpStatus::Failed`).
    Failed,
}

impl EditState {
    /// True when the freshness clause of the post refuses this operation.
    #[must_use]
    pub fn blocks_post(&self) -> bool {
        !matches!(self, EditState::Current)
    }
}

/// The edit state of `entity`. A missing operation reads `NoPath`, as
/// `status_of` reads `Never`.
#[must_use]
pub fn edit_state_of(world: &World, entity: &Entity) -> EditState {
    match status_of(world, entity) {
        OpStatus::Ok => EditState::Current,
        OpStatus::Never => EditState::NoPath,
        OpStatus::Failed => EditState::Failed,
        OpStatus::Stale => match unresolved_of(world, entity) {
            Some(why) => EditState::UnresolvedSelection(why),
            None if crate::operation::boundary_ctx::rest_term::only_rest_moved(world, entity) => EditState::RerunCheck,
            None => EditState::Regenerate,
        },
    }
}

/// The source question of `stale_reason` (one shared function), for an
/// operation that machines geometry that the user chose. A selection
/// height needs no own question (`picks_z_range`): it fails when a pick
/// is gone or carries no geometry, which the pick question answers
/// first, or when the pick list is empty, which never generates a path.
fn unresolved_of(world: &World, entity: &Entity) -> Option<String> {
    let op = model::operation_of(world, entity)?;
    if matches!(op.src, SrcRef::Stock) {
        return None;
    }
    super::source_stale_reason(world, op.setup.as_deref(), &op.src)
}

/// The heights that a re-pick keeps: typed values
/// (`HeightReference::Fixed`) of an operation that machines a selection.
/// A re-pick moves each height measured from the selection and leaves
/// these as typed. Empty for a stock or a body source, which has no
/// re-pick. The stamp digests these heights, so a changed value reads
/// `Regenerate`.
#[must_use]
pub fn kept_overrides(world: &World, entity: &Entity) -> Vec<Height> {
    let Some(op) = model::operation_of(world, entity) else {
        return Vec::new();
    };
    if !matches!(op.src, SrcRef::Selection(_)) {
        return Vec::new();
    }
    let mut kept = Vec::new();
    op.params.for_each_height(|h| {
        if h.reference == HeightReference::Fixed {
            kept.push(h);
        }
    });
    kept
}
