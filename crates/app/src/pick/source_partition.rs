//! The source faces of a model's facets, for the pick rule (#6582): which
//! face of the imported design each facet came from. A STEP model has its
//! B-rep face table (#6594, `brep_faces`), a SolidCraft model its face
//! record (#3915, `source_faces`). The pick graph and the viewport wire
//! read it to make the boundary between two source faces an edge, also
//! where the faces are tangent; with none, both keep the mesh rule (#692).
//!
//! Provenance: our own design (#6582) over the records this repo already
//! lands beside the facets. No vendor material consulted.
//!
//! ## The law here
//!
//! - [`source_partition`] is the one place that picks the record: the B-rep
//!   table first, then the SolidCraft record. Each is handed out only while
//!   it is fresh for the facets that stand (its own `of` law), so a stale
//!   record never speaks.
//! - A partition is read only over facets it tiles; over any other facets it
//!   is no partition (`tiles`), and the caller keeps the mesh rule.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use camcraft_geometry::face_ranges::{self, FacetRange};
use flecs_ecs::prelude::{Entity, World};

use crate::geometry::brep_faces::BrepFaces;
use crate::geometry::source_faces::SourceFaces;

/// The record a partition reads.
#[derive(Clone, Debug)]
enum Record {
    Brep(Arc<BrepFaces>),
    Named(Arc<SourceFaces>),
    Ranges(Arc<[FacetRange]>),
}

/// Facet -> source face, as runs of facets (cheap to clone: one `Arc`).
#[derive(Clone, Debug)]
pub struct SourcePartition(Record);

impl SourcePartition {
    /// The partition of a STEP model's B-rep face table.
    #[must_use]
    pub fn of_brep(table: Arc<BrepFaces>) -> Self {
        SourcePartition(Record::Brep(table))
    }

    /// The partition of a SolidCraft model's face record.
    #[must_use]
    pub fn of_names(record: Arc<SourceFaces>) -> Self {
        SourcePartition(Record::Named(record))
    }

    /// The partition where facet `i` came from face `tri_face[i]`.
    #[must_use]
    pub fn of_tri_face(tri_face: &[u32]) -> Self {
        let faces = tri_face.iter().max().map_or(0, |&m| m as usize + 1);
        Self::of_ranges(&face_ranges::from_tri_face(tri_face, faces).unwrap_or_default())
    }

    /// The partition of borrowed runs (a copy of them).
    #[must_use]
    pub fn of_ranges(ranges: &[FacetRange]) -> Self {
        SourcePartition(Record::Ranges(ranges.into()))
    }

    /// The runs of facets, in facet order.
    #[must_use]
    pub fn ranges(&self) -> &[FacetRange] {
        match &self.0 {
            Record::Brep(t) => &t.ranges,
            Record::Named(r) => &r.ranges,
            Record::Ranges(r) => r,
        }
    }

    /// True when the runs cover `0..facet_count` once, in order: only then
    /// does the partition speak for those facets.
    #[must_use]
    pub fn tiles(&self, facet_count: usize) -> bool {
        face_ranges::tiles(self.ranges(), facet_count, u32::MAX as usize)
    }

    /// The source face of facet `facet`.
    #[must_use]
    pub fn face_of(&self, facet: usize) -> Option<u32> {
        face_ranges::face_of(self.ranges(), facet)
    }

    /// True when facets `a` and `b` came from two different source faces.
    #[must_use]
    pub fn splits(&self, a: usize, b: usize) -> bool {
        matches!((self.face_of(a), self.face_of(b)), (Some(x), Some(y)) if x != y)
    }

    /// Both read the same record allocation: equal by identity, no walk.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Record::Brep(a), Record::Brep(b)) => Arc::ptr_eq(a, b),
            (Record::Named(a), Record::Named(b)) => Arc::ptr_eq(a, b),
            (Record::Ranges(a), Record::Ranges(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Content digest of the runs (the graph caches' key). Walks the runs,
    /// one per source face run, never the facets.
    #[must_use]
    pub fn digest(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for r in self.ranges() {
            (r.start, r.end, r.face).hash(&mut h);
        }
        h.finish()
    }
}

/// The source faces of `entity`'s facets as they stand now: the B-rep face
/// table of a STEP import first, else the face record of a `.sc` import,
/// else none (STL, OBJ, a reopened STEP project before its table is saved,
/// or any record made stale by a later landing).
#[must_use]
pub fn source_partition(world: &World, entity: &Entity) -> Option<SourcePartition> {
    crate::brep_faces::of(world, entity)
        .map(SourcePartition::of_brep)
        .or_else(|| crate::source_faces::of(world, entity).map(SourcePartition::of_names))
}
