//! #6123: does an operation hold the post with its own findings, and the
//! status word that says so. One predicate for MCP, the job scripts and
//! the app's operation rows. Provenance: this repo's own Prime Directive
//! ("a result that a check finds unsafe must never read as ok") and the
//! post's per-op law in `posting.rs` (`stream_records`, `review_problems`);
//! no vendor material.
//!
//! The generation status (`OpStatus`) says whether the path is current
//! with its inputs. It does not say whether the post takes it. The post
//! refuses an operation in the program (not suppressed) when one of its
//! live warnings blocks the post (a gouge, a fixture hit, a rapid into
//! the part), or while it carries `needs_review` notes. Such a current
//! operation reads "unsafe" or "needs_review", never "ok".

use super::{GenStamp, OpStatus};
use crate::model;
use crate::schema::{Operation, OperationMeta};
use flecs_ecs::core::EntityViewGet; // not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::{Entity, World};

/// What one operation brings to the post: its live warnings (the cached
/// ones plus the first-traverse recheck, as verify and the post read
/// them), the ones that block the post, and its review notes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PostHold {
    pub warnings: usize,
    pub blocking: usize,
    pub review: usize,
    pub suppressed: bool,
}

impl PostHold {
    /// The post refuses this operation for its own findings.
    #[must_use]
    pub fn holds(&self) -> bool {
        !self.suppressed && (self.blocking > 0 || self.review > 0)
    }
}

/// Read the hold of one operation from the world.
#[must_use]
pub fn post_hold(world: &World, entity: &Entity) -> PostHold {
    let warns = super::first_traverse_entity_warnings(world, entity);
    PostHold {
        warnings: warns.len(),
        blocking: warns.iter().filter(|w| w.blocks_post()).count(),
        review: model::operation_meta_of(world, entity).needs_review.len(),
        suppressed: model::operation_of(world, entity).is_some_and(|op| op.suppressed),
    }
}

/// What a hold is computed from, read in place (no clone of the path or
/// the operation): the operation's stamp, suppression, review notes, move
/// count and cached warnings, and the modified time of the post file its
/// setup mounts (the live recheck reads that file's rotary order, and an
/// edit outside the app bumps no revision). The first-traverse revision
/// also tracks changes made directly to its world inputs (#5886).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoldInputs {
    pub stamp: Option<GenStamp>,
    pub suppressed: bool,
    pub review: usize,
    pub moves: usize,
    pub cached: usize,
    pub post_file: Option<(u64, u32)>,
    pub first_traverse_revision: u64,
}

/// Read the [`HoldInputs`] of one operation.
#[must_use]
pub fn hold_inputs(world: &World, entity: &Entity) -> HoldInputs {
    let view = entity.entity_view(world);
    let (stamp, suppressed, setup) = view.try_get::<&Operation>(|o| (o.stamp, o.suppressed, o.setup.clone())).unwrap_or_default();
    let review = view.try_get::<&OperationMeta>(|m| m.needs_review.len()).unwrap_or(0);
    let (moves, cached) = model::with_toolpath(world, entity, |tp| (tp.path.len(), tp.warnings.len())).unwrap_or((0, 0));
    HoldInputs {
        stamp, suppressed, review, moves, cached,
        post_file: post_file_time(world, setup.as_deref()),
        first_traverse_revision: super::first_traverse_live::cache_revision(world),
    }
}

/// The modified time of the post file a setup mounts, if it mounts a file.
fn post_file_time(world: &World, setup: Option<&str>) -> Option<(u64, u32)> {
    let crate::schema::PostRef::File(path) = crate::setup_mount::post_of(world, setup) else { return None };
    let at = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    let d = at.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some((d.as_secs(), d.subsec_nanos()))
}

/// The status word of an operation row: the generation status, except
/// that a current path the post refuses reads "unsafe" (a blocking
/// warning) or "needs_review" (review notes only).
#[must_use]
pub fn status_word(status: OpStatus, hold: &PostHold) -> &'static str {
    match status {
        OpStatus::Ok if hold.holds() && hold.blocking > 0 => "unsafe",
        OpStatus::Ok if hold.holds() => "needs_review",
        OpStatus::Ok => "ok",
        OpStatus::Stale => "stale",
        OpStatus::Never => "never",
        OpStatus::Failed => "failed",
    }
}
