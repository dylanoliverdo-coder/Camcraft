//! #6594: the read-only view of a B-rep record that the face table reads
//! (`brep_view`, moved out of the thread detector) and the contract of
//! `MachiningMesh::tri_face` that it relies on. Provenance: our own pins
//! over the repo's own fixtures (`box.step`, `filleted_block.step`,
//! `Milling-test.step`). Gate map: covers camcraft_kernel::brep_view,
//! camcraft_kernel::machining_mesh.

use std::path::PathBuf;

use camcraft_kernel::CancelToken;
use camcraft_kernel::machining_mesh::machining_mesh;
use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::{StepSolid, import_step};

/// The app's chord cap (#689), mm.
const TOL: f64 = 0.005;

fn solid(file: &str) -> StepSolid {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(file);
    let bytes = std::fs::read(&path).unwrap_or_default();
    let mut import = import_step(&mut SolidcoreKernel::default(), &bytes, &CancelToken::new()).unwrap_or_else(|e| panic!("{file}: {e}"));
    assert_eq!(import.solids.len(), 1, "{file}: one solid expected");
    import.solids.remove(0)
}

/// #6594: `tri_face` is a contract. Each triangle of the welded mesh has
/// one entry, an index into the same solid's record faces, and each record
/// face keeps at least one triangle: the weld and `turn_outward` never move
/// an entry off its triangle.
#[test]
fn tri_face_is_one_record_face_per_triangle_and_covers_every_face() {
    for file in ["box.step", "filleted_block.step", "Milling-test.step"] {
        let s = solid(file);
        let m = machining_mesh(&s, TOL, &CancelToken::new()).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!(m.tri_face.len(), m.triangles.len(), "{file}: one entry per triangle");
        let mut seen = vec![false; s.record.faces.len()];
        for &f in &m.tri_face {
            let slot = seen.get_mut(f as usize).unwrap_or_else(|| panic!("{file}: face {f} is past the record"));
            *slot = true;
        }
        assert!(seen.iter().all(|x| *x), "{file}: every record face keeps a triangle");
    }
}

/// #6594: the read-only view of a record for the face table: a box is six
/// planes and twelve lines, each between two faces; a filleted block has
/// cylinders and circle arcs with a sweep in (0, 2 pi].
#[test]
fn the_record_view_reads_a_box_and_a_filleted_block() {
    use camcraft_kernel::brep_view::{EdgeKind, FaceKind, record_view};
    let b = record_view(&solid("box.step").record).expect("the box reads");
    assert_eq!(b.faces.len(), 6);
    assert!(b.faces.iter().all(|f| matches!(f, FaceKind::Plane { .. })));
    assert_eq!(b.forward.len(), 6);
    assert_eq!(b.edges.len(), 12);
    for e in &b.edges {
        assert!(matches!(e.kind, EdgeKind::Line { .. }), "{:?}", e.kind);
        assert_eq!(e.faces.len(), 2);
        assert!(!e.seam && e.tolerance.is_finite() && e.tolerance >= 0.0);
    }
    assert!(b.face_edges.iter().all(|e| e.len() == 4));
    let f = record_view(&solid("filleted_block.step").record).expect("the block reads");
    assert!(f.faces.iter().any(|k| matches!(k, FaceKind::Cylinder { .. })), "the fillets are cylinders");
    let sweeps: Vec<f64> = f.edges.iter().filter_map(|e| if let EdgeKind::Circle { sweep, .. } = e.kind { Some(sweep) } else { None }).collect();
    assert!(!sweeps.is_empty(), "the fillet ends are circle arcs");
    assert!(sweeps.iter().all(|s| *s > 0.0 && *s <= std::f64::consts::TAU + 1e-9), "{sweeps:?}");
}
