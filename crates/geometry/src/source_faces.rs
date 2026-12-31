//! The source faces of an imported mesh (#3915): for a model read from a
//! Solidcraft design, SolidCraft's name of each face of the body record,
//! and the runs of facets that each record face became. Plain data, held
//! beside the mesh: nothing here reads a file, the kernel or the world, so
//! it builds for the browser too.
//! Provenance: our own design (#3915). The names are SolidCraft's, read by
//! `camcraft_kernel::solidcraft` from its published model-cache layout; the
//! record face of each facet is the machining mesh's `tri_face`. No
//! HSMWorks material consulted.

/// One record face's name as SolidCraft gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceName {
    /// The face's name, for example `F2:side:l4`.
    pub name: String,
    /// The name follows exact history; `false`: worked out from geometry.
    pub verified: bool,
    /// The name a Split Face piece had before, when it had one.
    pub former: Option<String>,
}

pub use crate::face_ranges::FacetRange;

/// The names of a body's record faces (`names[f]` is record face `f`) and
/// the facets each record face became. The ranges run in facet order; one
/// record face can have several ranges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFaces {
    pub names: Vec<FaceName>,
    pub ranges: Vec<FacetRange>,
}

impl SourceFaces {
    /// The record of `names` over a mesh whose facet `i` came from record
    /// face `tri_face[i]`: one range for each run of equal faces. `None`
    /// when a face is not below `names.len()`.
    #[must_use]
    pub fn from_tri_face(tri_face: &[u32], names: Vec<FaceName>) -> Option<Self> {
        let ranges = crate::face_ranges::from_tri_face(tri_face, names.len())?;
        Some(SourceFaces { names, ranges })
    }

    /// True when the ranges cover `0..facet_count` once, in order, each
    /// one non-empty, and each names a face below `names.len()`. A record
    /// is only kept beside a mesh it tiles.
    #[must_use]
    pub fn tiles(&self, facet_count: usize) -> bool {
        crate::face_ranges::tiles(&self.ranges, facet_count, self.names.len())
    }

    /// The record face of facet `facet`, by a binary search over the
    /// ranges. Trust it only for a record that [`tiles`](Self::tiles) the
    /// facets it is held beside.
    #[must_use]
    pub fn face_of(&self, facet: usize) -> Option<u32> {
        crate::face_ranges::face_of(&self.ranges, facet)
    }

    /// The SolidCraft name of facet `facet`'s record face.
    #[must_use]
    pub fn name_of(&self, facet: usize) -> Option<&FaceName> {
        let face = usize::try_from(self.face_of(facet)?).ok()?;
        self.names.get(face)
    }
}
