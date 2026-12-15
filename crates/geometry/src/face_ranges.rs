//! The runs of facets that each source face became (#3915, #6594), shared by
//! the SolidCraft name record (`source_faces`) and the STEP face table
//! (`brep_faces`): the one rule for turning "facet `i` came from face
//! `tri_face[i]`" into ranges, for checking that ranges tile a mesh and for
//! finding a facet's face. Plain data and slice functions: nothing here
//! reads a file, the kernel or the world.
//! Provenance: our own design (#3915), lifted out of `source_faces`
//! unchanged. No HSMWorks material consulted.

/// Facets `start..end` of the mesh came from record face `face`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FacetRange {
    pub start: usize,
    pub end: usize,
    pub face: u32,
}

/// One range for each run of equal faces in `tri_face`: facet `i` came from
/// face `tri_face[i]`. `None` when a face is not below `face_count`.
#[must_use]
pub fn from_tri_face(tri_face: &[u32], face_count: usize) -> Option<Vec<FacetRange>> {
    let mut ranges: Vec<FacetRange> = Vec::new();
    for (i, &face) in tri_face.iter().enumerate() {
        if !usize::try_from(face).is_ok_and(|f| f < face_count) {
            return None;
        }
        let next = i.checked_add(1)?;
        match ranges.last_mut() {
            Some(r) if r.face == face && r.end == i => r.end = next,
            _ => ranges.push(FacetRange {
                start: i,
                end: next,
                face,
            }),
        }
    }
    Some(ranges)
}

/// True when `ranges` cover `0..facet_count` once, in order, each one
/// non-empty, and each names a face below `face_count`.
#[must_use]
pub fn tiles(ranges: &[FacetRange], facet_count: usize, face_count: usize) -> bool {
    let mut at = 0_usize;
    for r in ranges {
        let named = usize::try_from(r.face).is_ok_and(|f| f < face_count);
        if r.start != at || r.end <= r.start || r.end > facet_count || !named {
            return false;
        }
        at = r.end;
    }
    at == facet_count
}

/// The face of facet `facet`, by a binary search over `ranges`. Trust it
/// only for ranges that [`tiles`] the facets they are held beside.
#[must_use]
pub fn face_of(ranges: &[FacetRange], facet: usize) -> Option<u32> {
    let i = ranges.partition_point(|r| r.end <= facet);
    ranges
        .get(i)
        .filter(|r| r.start <= facet && facet < r.end)
        .map(|r| r.face)
}
