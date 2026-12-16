//! #6594: the face table of the STEP import survives what the import does
//! to its meshes: the weld (one entry per facet), the budget retry (a table
//! of the final mesh), the edge-gap loosening, several solids with their
//! offsets, and a sheet. Each table tiles the facets, each facet's face lies
//! in its body, every vertex lies on its face, and the chord is the import's.
//! Provenance: our own pins over the repo's own fixtures (`box.step`,
//! `filleted_block.step`, `sample_ap214.step`, the edge-gap files).

use std::path::Path;

use crate::brep_faces::{BodyKind, BrepFaces, EdgeCurve, FaceSurface};
use crate::step::{self, StepMesh};

const BUDGET: usize = 30_000_000;
const CHORD: f64 = 0.005;

fn bytes(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(name)).expect("fixture")
}

fn table(m: &StepMesh) -> &BrepFaces {
    m.faces.as_ref().expect("the import builds a face table")
}

/// The pins that every table keeps.
fn kept(m: &StepMesh) -> &BrepFaces {
    let t = table(m);
    let n = m.mesh.facets.len();
    assert!(t.tiles(n), "the table tiles the {n} facets");
    assert_eq!(t.chord_mm, m.chord_mm, "the table keeps the import chord");
    assert!(!m.notes.iter().any(|n| n.contains("face table was dropped")), "{:?}", m.notes);
    for (k, body) in t.bodies.iter().enumerate() {
        for i in body.facets.clone() {
            let f = t.face_of(i).expect("a face for each facet");
            let face = t.face(f).expect("the face is in the table");
            assert_eq!(usize::try_from(face.body).ok(), Some(k), "facet {i} of body {k} has a face of body {}", face.body);
            assert!(body.faces.contains(&usize::try_from(f).expect("small")), "facet {i}: face {f} is outside body {k}'s faces");
        }
    }
    assert_eq!(t.vertex_check(&m.mesh.facets), Ok(()), "every vertex lies on its face");
    t
}

#[test]
fn a_box_is_six_planes_and_twelve_lines() {
    let m = step::parse_open(&bytes("box.step"), BUDGET, CHORD).expect("imports");
    let t = kept(&m);
    assert_eq!(t.faces.len(), 6);
    assert!(t.faces.iter().all(|f| matches!(f.surface, FaceSurface::Plane { .. })));
    assert_eq!(t.edges.len(), 12);
    assert!(t.edges.iter().all(|e| matches!(e.curve, EdgeCurve::Line { .. }) && e.faces.len() == 2 && !e.seam));
    assert_eq!(t.bodies.len(), 1);
    assert_eq!(t.bodies[0].kind, BodyKind::Solid);
    assert!(t.faces.iter().all(|f| f.edges.len() == 4));
}

#[test]
fn a_curved_solid_keeps_its_cylinders_and_arcs() {
    let m = step::parse_open(&bytes("filleted_block.step"), BUDGET, CHORD).expect("imports");
    let t = kept(&m);
    let cylinders = t.faces.iter().filter(|f| matches!(f.surface, FaceSurface::Cylinder { .. })).count();
    assert!(cylinders > 0, "the fillets are cylinders");
    let arcs: Vec<f64> = t.edges.iter().filter_map(|e| if let EdgeCurve::Circle { sweep, .. } = e.curve { Some(sweep) } else { None }).collect();
    assert!(!arcs.is_empty(), "the fillet ends are circle arcs");
    assert!(arcs.iter().all(|s| *s > 0.0 && *s <= std::f64::consts::TAU + 1e-9), "{arcs:?}");
    let unread = t.edges.iter().filter(|e| matches!(e.curve, EdgeCurve::Unread)).count();
    eprintln!("filleted_block: {} faces, {} edges, {} arcs, {unread} unread", t.faces.len(), t.edges.len(), arcs.len());
}

#[test]
fn the_budget_retry_leaves_the_table_of_the_final_mesh() {
    let data = bytes("filleted_block.step");
    let full = step::parse_open(&data, BUDGET, CHORD).expect("imports");
    let n = full.mesh.facets.len();
    assert!(n > 200, "the fixture is big enough to be forced coarser: {n}");
    let cut = step::parse_open(&data, n / 2, CHORD).expect("a coarser mesh fits");
    assert!(cut.chord_mm > CHORD, "the chord was made coarser: {}", cut.chord_mm);
    assert!(cut.mesh.facets.len() < n);
    kept(&cut);
}

#[test]
fn the_edge_gap_loosening_leaves_the_table_of_the_loose_mesh() {
    let m = step::parse_open(&bytes("edge_gap/edge_gap_018_stated_010.step"), BUDGET, CHORD).expect("imports at reduced fidelity");
    assert!(m.loosened);
    kept(&m);
}

#[test]
fn several_solids_keep_their_offsets() {
    let m = step::parse_open(&bytes("sample_ap214.step"), BUDGET, CHORD).expect("imports");
    let t = kept(&m);
    assert!(t.bodies.len() >= 2, "the sample holds several solids: {}", t.bodies.len());
    assert_eq!(t.bodies.len(), m.mesh.solid_ranges().len(), "one body for each facet range of the mesh");
    let mut at = 0;
    for b in &t.bodies {
        assert_eq!(b.facets.start, at, "the bodies follow each other");
        at = b.facets.end;
    }
    assert_eq!(at, m.mesh.facets.len());
}

#[test]
fn a_sheet_is_a_sheet_body() {
    let text = String::from_utf8(bytes("box.step")).expect("text");
    let solid = "#16 = MANIFOLD_SOLID_BREP('', #17);";
    let shell = "#17 = CLOSED_SHELL('', (#18, #25, #32, #39, #46, #53));";
    assert!(text.contains(solid) && text.contains(shell), "fixture layout changed");
    let sheet = text
        .replace(solid, "#16 = SHELL_BASED_SURFACE_MODEL('', (#17));")
        .replace(shell, "#17 = OPEN_SHELL('', (#18, #25, #32, #39, #46));");
    let m = step::parse_open(sheet.as_bytes(), BUDGET, CHORD).expect("the sheet lands");
    let t = table(&m);
    assert!(t.tiles(m.mesh.facets.len()));
    assert_eq!(t.bodies.len(), 1);
    assert_eq!(t.bodies[0].kind, BodyKind::Sheet);
    assert_eq!(t.faces.len(), 5);
}

/// #6594 (owner decision O4): each edge of a solid carries the gap that the
/// import measured, on the right edge of the right body; a sheet's edges are
/// not measured. A measured gap is never under the true gap of the file.
#[test]
fn each_solid_edge_carries_its_measured_gap() {
    let m = step::parse_open(&bytes("box.step"), BUDGET, CHORD).expect("imports");
    let gaps: Vec<Option<f64>> = kept(&m).edges.iter().map(|e| e.gap_mm).collect();
    assert_eq!(gaps.len(), 12);
    assert!(gaps.iter().all(|g| g.is_some_and(|g| (0.0..1e-3).contains(&g))), "a clean box has a near-zero gap on each edge: {gaps:?}");
    let m = step::parse_open(&bytes("sample_ap214.step"), BUDGET, CHORD).expect("imports");
    let t = kept(&m);
    for b in &t.bodies {
        let measured = t.edges[b.edges.clone()].iter().filter(|e| e.gap_mm.is_some()).count();
        assert!(measured > 0, "body {b:?} has no measured edge");
    }
    let m = step::parse_open(&bytes("edge_gap/edge_gap_018_stated_010.step"), BUDGET, CHORD).expect("imports at reduced fidelity");
    let widest = kept(&m).edges.iter().filter_map(|e| e.gap_mm).fold(0.0, f64::max);
    assert!(widest >= 0.018 - 1e-6, "the measured gaps are never under the true 0.018 mm gap: {widest}");
}

#[test]
fn a_sheet_edge_is_not_measured() {
    let text = String::from_utf8(bytes("box.step")).expect("text");
    let sheet = text
        .replace("#16 = MANIFOLD_SOLID_BREP('', #17);", "#16 = SHELL_BASED_SURFACE_MODEL('', (#17));")
        .replace("#17 = CLOSED_SHELL('', (#18, #25, #32, #39, #46, #53));", "#17 = OPEN_SHELL('', (#18, #25, #32, #39, #46));");
    let m = step::parse_open(sheet.as_bytes(), BUDGET, CHORD).expect("the sheet lands");
    let t = table(&m);
    assert!(!t.edges.is_empty());
    assert!(t.edges.iter().all(|e| e.gap_mm.is_none()), "a sheet edge is marked not measured");
}
