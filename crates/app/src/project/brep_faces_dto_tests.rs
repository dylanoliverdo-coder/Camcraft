//! #6594: every variant the B-rep face key writes reads back equal: each
//! body kind, each surface, each curve, a seam edge and a reversed face.
//! Provenance: our own pins over our own DTO.

use super::*;

fn edge(curve: EdgeCurve, faces: Vec<u32>, seam: bool) -> BrepEdge {
    BrepEdge { curve, faces, seam, tolerance: 0.004, gap_mm: None, ends: [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]] }
}

fn face(surface: FaceSurface, forward: bool, body: u32) -> BrepFace {
    BrepFace { surface, forward, edges: vec![0, 3], body }
}

/// A table with one of everything the DTO has an arm for.
fn every_variant() -> BrepFaces {
    let mut t = BrepFaces {
        ranges: vec![FacetRange { start: 0, end: 2, face: 0 }, FacetRange { start: 2, end: 3, face: 4 }],
        faces: vec![
            face(FaceSurface::Plane { origin: [0.5, 0.0, 1.0], normal: [0.0, 0.0, 1.0] }, true, 0),
            face(FaceSurface::Cylinder { origin: [1.0, 2.0, 0.0], axis: [0.0, 0.0, 1.0], radius: 3.25 }, false, 0),
            face(FaceSurface::Cone { origin: [0.0, 1.0, 0.0], axis: [0.0, 1.0, 0.0], radius_at_origin: 2.5, half_angle: 0.3 }, true, 1),
            face(FaceSurface::Spline, false, 1),
            face(FaceSurface::Other, true, 2),
        ],
        edges: vec![
            edge(EdgeCurve::Line { a: [0.0, 0.0, 0.0], b: [1.0, 0.0, 0.0] }, vec![0, 1], false),
            edge(EdgeCurve::Circle { center: [0.0, 0.0, 1.0], axis: [0.0, 0.0, 1.0], x: [1.0, 0.0, 0.0], radius: 2.0, start: 0.25, sweep: 1.5 }, vec![1], true),
            edge(EdgeCurve::Other, vec![2, 3], false),
            edge(EdgeCurve::Unread, vec![4], false),
        ],
        bodies: vec![
            BodySpan { kind: BodyKind::Solid, facets: 0..1, faces: 0..2, edges: 0..2 },
            BodySpan { kind: BodyKind::Sheet, facets: 1..2, faces: 2..4, edges: 2..3 },
            BodySpan { kind: BodyKind::Partial, facets: 2..3, faces: 4..5, edges: 3..4 },
        ],
        chord_mm: 0.0125,
    };
    t.edges[0].gap_mm = Some(0.0025);
    t
}

#[test]
fn every_variant_the_key_writes_reads_back_equal() {
    let table = every_variant();
    let text = serde_json::to_string(&BrepFacesDto::of(&table)).expect("json");
    for tag in ["\"plane\"", "\"cylinder\"", "\"cone\"", "\"spline\"", "\"other\"", "\"line\"", "\"circle\"", "\"unread\"", "\"solid\"", "\"sheet\"", "\"partial\"", "\"seam\":true", "\"gap\":0.0025"] {
        assert!(text.contains(tag), "the key writes {tag}: {text}");
    }
    let back: BrepFacesDto = serde_json::from_str(&text).expect("reads");
    assert_eq!(back.build(), table, "each arm reads back what its write arm wrote");
    assert_eq!(serde_json::to_string(&BrepFacesDto::of(&back.build())).expect("json"), text, "and writes the same text again");
}

#[test]
fn a_seam_flag_left_out_reads_as_no_seam() {
    let mut table = every_variant();
    table.edges[1].seam = false;
    let text = serde_json::to_string(&BrepFacesDto::of(&table)).expect("json");
    assert!(!text.contains("seam"), "no seam, no key: {text}");
    let back: BrepFacesDto = serde_json::from_str(&text).expect("reads");
    assert_eq!(back.build(), table);
}

/// #6594: a gap left out reads as "not measured"; a gap that is not a
/// length reads as written, for the load check to refuse.
#[test]
fn a_gap_left_out_reads_as_not_measured_and_a_written_gap_reads_as_written() {
    let mut table = every_variant();
    table.edges[0].gap_mm = None;
    let text = serde_json::to_string(&BrepFacesDto::of(&table)).expect("json");
    assert!(!text.contains("\"gap\""), "no gap, no key: {text}");
    let back: BrepFacesDto = serde_json::from_str(&text).expect("reads");
    assert_eq!(back.build(), table);
    let hostile = text.replacen("\"tolerance\":0.004,", "\"tolerance\":0.004,\"gap\":-0.001,", 1);
    assert_ne!(hostile, text);
    let back: BrepFacesDto = serde_json::from_str(&hostile).expect("reads");
    // The read keeps the number as it is; `list_check` (its own pins in
    // `brep_faces_check`) refuses it, so `to_table` drops the table at load.
    assert_eq!(back.build().edges[0].gap_mm, Some(-0.001));
}
