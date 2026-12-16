//! The B-rep face table of a STEP import (#6594): built from the final
//! meshes and the reader's records at the end of the import, so a retry of
//! the loop (a budget coarsening, an edge-gap loosening) never leaves a
//! table of an earlier pass. The table never refuses an import: a body whose
//! record and mesh do not fit drops the whole table with a reason, and the
//! import goes on without it.
//! Provenance: our own glue over `camcraft_kernel::brep_view` and the
//! machining mesh's `tri_face`; no HSMWorks material consulted.

use camcraft_kernel::brep_view::{EdgeKind, FaceKind, record_view};
use camcraft_kernel::machining_mesh::MachiningMesh;
use camcraft_kernel::solidcore_step::StepModel;

use crate::brep_faces::{BodyKind, BodySpan, BrepEdge, BrepFace, BrepFaces, EdgeCurve, FaceSurface};
use crate::face_ranges;

fn surface(kind: &FaceKind) -> FaceSurface {
    match kind {
        FaceKind::Plane { origin, normal } => FaceSurface::Plane { origin: *origin, normal: *normal },
        FaceKind::Cylinder { origin, axis, radius } => FaceSurface::Cylinder { origin: *origin, axis: *axis, radius: *radius },
        FaceKind::Cone { origin, axis, radius_at_origin, half_angle } => FaceSurface::Cone {
            origin: *origin,
            axis: *axis,
            radius_at_origin: *radius_at_origin,
            half_angle: *half_angle,
        },
        FaceKind::Spline => FaceSurface::Spline,
        FaceKind::Other => FaceSurface::Other,
    }
}

fn curve(kind: &EdgeKind) -> EdgeCurve {
    match kind {
        EdgeKind::Line { start, end } => EdgeCurve::Line { a: *start, b: *end },
        EdgeKind::Circle { center, axis, x_axis, radius, start, sweep } => EdgeCurve::Circle {
            center: *center,
            axis: *axis,
            x: *x_axis,
            radius: *radius,
            start: *start,
            sweep: *sweep,
        },
        EdgeKind::Other => EdgeCurve::Other,
        EdgeKind::Unread => EdgeCurve::Unread,
    }
}

/// A body-local id moved by the body's offset.
fn moved(offset: usize, local: u32) -> Result<u32, String> {
    usize::try_from(local)
        .ok()
        .and_then(|l| offset.checked_add(l))
        .and_then(|g| u32::try_from(g).ok())
        .ok_or_else(|| "the table has more ids than a 32-bit number holds".to_owned())
}

/// The table of the final `meshes` (one for each solid of `import`, then one
/// for each sheet, in that order, as the import loop makes them) over
/// `facet_count` facets at `chord_mm`. `Err` names why the table was dropped.
pub(super) fn build(
    import: &StepModel,
    meshes: &[(String, MachiningMesh)],
    facet_count: usize,
    chord_mm: f64,
) -> Result<BrepFaces, String> {
    let records = import.solids.iter().map(|s| &s.record).chain(import.sheets.iter().map(|s| &s.record));
    if meshes.len() != import.solids.len().saturating_add(import.sheets.len()) {
        return Err(format!("{} meshes for {} solids and {} sheets", meshes.len(), import.solids.len(), import.sheets.len()));
    }
    let mut table = BrepFaces { ranges: Vec::new(), faces: Vec::new(), edges: Vec::new(), bodies: Vec::new(), chord_mm };
    let mut tri_face: Vec<u32> = Vec::with_capacity(facet_count);
    for (k, ((label, mesh), record)) in meshes.iter().zip(records).enumerate() {
        if mesh.tri_face.len() != mesh.triangles.len() {
            return Err(format!("{label}: {} face entries for {} triangles", mesh.tri_face.len(), mesh.triangles.len()));
        }
        let view = record_view(record).map_err(|e| format!("{label}: {e}"))?;
        let (face_off, edge_off, facet_off) = (table.faces.len(), table.edges.len(), tri_face.len());
        let mut covered = vec![false; view.faces.len()];
        for &f in &mesh.tri_face {
            let seen = usize::try_from(f).ok().and_then(|i| covered.get_mut(i));
            *seen.ok_or_else(|| format!("{label}: a triangle names face {f}, the record has {}", view.faces.len()))? = true;
            tri_face.push(moved(face_off, f)?);
        }
        let kind = if k >= import.solids.len() {
            BodyKind::Sheet
        } else if covered.iter().all(|c| *c) {
            BodyKind::Solid
        } else {
            BodyKind::Partial
        };
        let body = u32::try_from(k).map_err(|_| "more bodies than a 32-bit number holds".to_owned())?;
        for ((fk, forward), edges) in view.faces.iter().zip(&view.forward).zip(&view.face_edges) {
            let edges = edges.iter().map(|e| moved(edge_off, *e)).collect::<Result<Vec<u32>, String>>()?;
            table.faces.push(BrepFace { surface: surface(fk), forward: *forward, edges, body });
        }
        // #6594: the import measured the edges of each solid; a sheet's stay `None`.
        // A list that is not one entry for each edge is not used at all.
        let gaps = import.solids.get(k).map_or(&[][..], |s| &s.edge_gaps[..]);
        let gaps = if gaps.len() == view.edges.len() { gaps } else { &[] };
        for (i, e) in view.edges.iter().enumerate() {
            let faces = e.faces.iter().map(|f| moved(face_off, *f)).collect::<Result<Vec<u32>, String>>()?;
            let gap_mm = gaps.get(i).copied().flatten();
            table.edges.push(BrepEdge { curve: curve(&e.kind), faces, seam: e.seam, tolerance: e.tolerance, gap_mm, ends: e.ends });
        }
        table.bodies.push(BodySpan {
            kind,
            facets: facet_off..tri_face.len(),
            faces: face_off..table.faces.len(),
            edges: edge_off..table.edges.len(),
        });
    }
    table.ranges = face_ranges::from_tri_face(&tri_face, table.faces.len()).ok_or("a facet names a face past the table")?;
    if tri_face.len() != facet_count || !table.tiles(facet_count) {
        return Err(format!("the table covers {} facets, the mesh has {facet_count}", tri_face.len()));
    }
    Ok(table)
}

#[cfg(test)]
mod tests;
