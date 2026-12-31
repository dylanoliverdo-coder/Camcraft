//! The chain arm of the name follow (#4215): a chain pick on the model
//! follows the SolidCraft faces its edges join, in the same pass, undo
//! step, review line and re-import report as the face picks.
//!
//! Provenance: our own design (#4215, `docs/decisions/4215-sc-chain-name-follow.md`);
//! the match itself is `camcraft_geometry::source_chains`. No vendor
//! material consulted.
//!
//! The two chain revisions are built on the first chain pick that needs
//! them, from the same uncached features as the face follow, with the
//! pick graph's own edge test for what a click can land on - with the
//! record's source faces, as the pick graph reads them (#6582), so a
//! tangent chain between two faces is followed like a sharp one.

use camcraft_geometry::source_chains::{self, ChainRevision};

use crate::geometry::Triangle;
use crate::geometry::feature::{ChainId, Features};
use crate::geometry::source_faces::SourceFaces;
use crate::operation::FeatureSel;
use crate::pick::SourcePartition;
use crate::pick::feature_graph::feature_edges_in;
use crate::schema::Operation;

use super::stores;

/// The pick's kind, as the report and the review line name it.
pub(super) const NOUN: &str = "edge";

/// `op` holds a `Chain` pick on the model named `model`.
pub(super) fn holds_chain_pick(op: &Operation, model: &str) -> bool {
    let mut found = false;
    stores::for_each_pick(op, |g| {
        found |= g.entity == model && matches!(g.feature, FeatureSel::Chain(_));
    });
    found
}

/// One side of the follow: the features, the facets they were built from,
/// and the record over those facets.
pub(super) type Side<'a> = (&'a Features, &'a [Triangle], &'a SourceFaces);

/// The chain revisions of one follow, made on first need.
pub(super) struct Chains<'a> {
    old: Side<'a>,
    new: Side<'a>,
    built: Option<Option<(ChainRevision<'a>, ChainRevision<'a>)>>,
}

impl<'a> Chains<'a> {
    pub(super) fn new(old: Side<'a>, new: Side<'a>) -> Self {
        Chains {
            old,
            new,
            built: None,
        }
    }

    /// Where the chain pick `id` goes: `None` when it has nothing to
    /// follow (carried, or lost before this import), else its names and
    /// the new selection or the reason in words.
    pub(super) fn follow(
        &mut self,
        id: ChainId,
    ) -> Option<(Vec<String>, Result<FeatureSel, String>)> {
        let (old, new) = (self.old, self.new);
        let (ra, rb) = self
            .built
            .get_or_insert_with(|| {
                let side = |(f, tris, rec): Side<'a>| {
                    let part = SourcePartition::of_ranges(&rec.ranges);
                    ChainRevision::new(f, rec, &feature_edges_in(f, tris, Some(&part)))
                };
                Some((side(old)?, side(new)?))
            })
            .as_ref()?;
        let v = source_chains::follow(ra, rb, id)?;
        Some((
            v.names,
            v.to.map(FeatureSel::Chain).map_err(|why| why.reason()),
        ))
    }
}
