//! STEP short edges (#3252). The front bottom edge of the unit box is split
//! at x = 0.0007 mm. Its long segment is a clamped cubic spline. Both
//! faces share the segments. Each split endpoint is offset in Y.
//! Provenance: our own modification of box.step, ISO 10303-21 and -42.
//! The #3252 pins state a tolerance of 0.001 mm, so the vertex gap limit is
//! the default 0.001 mm. The #5119 pins state other tolerances and units.
//! The #6655 pins hold two bodies, each in a context that states its own
//! tolerance (module `two_contexts`).
//! A heal that removes edges is never kept when it widens the largest
//! vertex gap (#3252, `a_heal_that_widens_the_vertex_gap_is_not_kept`).
//! Gate map (M4.4): covers camcraft_kernel::solidcore_step (import_step,
//! build_record), camcraft_kernel::step_vertex_gap (VertexGapLimit) and
//! camcraft_kernel::solidcore_import (vertex_gaps).

use camcraft_kernel::machining_mesh::machining_mesh;
use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::import_step;
use solidcore::kernel::CancelToken;

const SPLIT_X: f64 = 0.0007;
const BOX: &str = include_str!("../../../testdata/models/box.step");

#[path = "step_short_edge/two_contexts.rs"]
mod two_contexts;

/// Offset the two topological vertices normal to the split edge. Keep the
/// adjoining curves closed at their geometric endpoints. Use a bounded
/// spline for #122 so its trim ends at the geometric corner of the box.
fn split_box(vertex_offset: f64, spline_start: f64) -> String {
    split_box_stating(vertex_offset, spline_start, "0.001")
}

/// [`split_box`] whose context states the distance uncertainty `stated`
/// (a STEP real, in the file's length unit).
fn split_box_stating(vertex_offset: f64, spline_start: f64, stated: &str) -> String {
    let vertex_y = -vertex_offset;
    let entities = format!(
        "#166 = CARTESIAN_POINT('', ({SPLIT_X},{vertex_y},0.));
#167 = VERTEX_POINT('', #166);
#168 = CARTESIAN_POINT('', ({spline_start},0.,0.));
#169 = EDGE_CURVE('', #167,#73,#172,.T.);
#170 = ORIENTED_EDGE('',*,*,#169,.T.);
#171 = ORIENTED_EDGE('',*,*,#169,.T.);
#172 = B_SPLINE_CURVE_WITH_KNOTS('',3,(#168,#173,#174,#159),.UNSPECIFIED.,.F.,.F.,(4,4),(0.,1.),.UNSPECIFIED.);
#173 = CARTESIAN_POINT('', (0.34,0.,0.));
#174 = CARTESIAN_POINT('', (0.67,0.,0.));"
    );
    BOX.replace("1.0E-6, #12", &format!("{stated}, #12"))
        .replace("#158 = CARTESIAN_POINT('', (0.0, 0.0, 0.0));", &format!("#158 = CARTESIAN_POINT('', (0.0, {vertex_y}, 0.0));"))
        .replace("#122 = LINE('', #123, #124);", "#122 = B_SPLINE_CURVE_WITH_KNOTS('',1,(#123,#111),.UNSPECIFIED.,.F.,.F.,(2,2),(0.,1.),.UNSPECIFIED.);")
        .replace("#72, #73, #110", "#72, #167, #110")
        .replace("#21, #22", "#21, #170, #22")
        .replace("#28, #29", "#28, #171, #29")
        .replace(
            "#165 = CARTESIAN_POINT",
            &format!("{entities}\n#165 = CARTESIAN_POINT"),
        )
}

#[test]
fn preserve_short_edge_when_healing_would_make_the_gap_exceed_the_limit() {
    let gap = 0.0008;
    let bytes = split_box(gap, SPLIT_X);
    let stop = CancelToken::new();
    let imported = import_step(&mut SolidcoreKernel::default(), bytes.as_bytes(), &stop)
        .expect("the split box has a source gap below the import limit");
    let [solid] = imported.solids.as_slice() else {
        panic!("expected one solid");
    };
    assert_eq!(solid.record.edges.len(), 13);
    assert_eq!(
        solid.brep.edges().iter().count(),
        13,
        "the short edge was lost"
    );
    assert_eq!(solid.brep.vertices().iter().count(), 9);
    assert!(
        (solid.vertex_gap - gap).abs() < 1e-12,
        "{}",
        solid.vertex_gap
    );
    assert!(
        solid
            .notes
            .iter()
            .any(|note| note.contains("before healing: 13 edges")
                && note.contains("after healing: 12 edges")),
        "{:?}",
        solid.notes
    );
    let chord = 0.005;
    let mesh = machining_mesh(solid, chord, &stop).expect("split box meshes at the import chord");
    assert!(!mesh.triangles.is_empty());
    assert!(mesh.report.deviation.largest() <= chord);
}

/// #3252 repro: the healer removes the short edge and leaves a healed box
/// whose gap (9.2e-4 mm) meets the 0.001 mm limit, but is wider than the
/// file's own gap (6.0e-4 mm). A repair must not make the model worse than
/// the file: the heal is not kept, and the file's own edges, which meet the
/// limit and the validity check, are kept with a note of both readings.
/// Before #3252's rule the healed body (12 edges, 9.2e-4 mm) was kept.
#[test]
fn a_heal_that_widens_the_vertex_gap_is_not_kept() {
    let bytes = split_box(0.0006, SPLIT_X);
    let imported = import_step(
        &mut SolidcoreKernel::default(),
        bytes.as_bytes(),
        &CancelToken::new(),
    )
    .expect("the file's own edges meet the limit and the validity check");
    let [solid] = imported.solids.as_slice() else {
        panic!("expected one solid");
    };
    assert_eq!(solid.brep.edge_list().len(), 13, "keep the file's own edges: {:?}", solid.notes);
    assert!((solid.vertex_gap - 0.0006).abs() < 1e-9, "the source gap is kept: {}", solid.vertex_gap);
    assert!(
        solid.notes.iter().any(|note| note.starts_with("Kept the original STEP edges")
            && note.contains("before healing: 13 edges, maximum vertex-to-endpoint gap 6.000e-4 mm")
            && note.contains("after healing: 12 edges, maximum gap 9.220e-4 mm")),
        "name both readings: {:?}",
        solid.notes
    );
}

/// #3252: a heal that widens the gap inside the limit, over a file whose own
/// edges fail the validity check. Neither body may be kept: the solid is
/// refused by name, with the widening and the readings before and after
/// healing. Before #3252's rule the widened heal was kept in silence.
/// The validity check of solidcore 3e0426aa (#6304) judges these vertices at
/// 2.5e-4 mm, so a source gap of 5.5e-4 mm is refused as well.
#[test]
fn a_widening_heal_over_an_invalid_source_is_refused_by_name() {
    for (offset, source, healed) in [(0.0003, "3.000e-4", "7.616e-4"), (0.00055, "5.500e-4", "8.902e-4")] {
        let bytes = split_box(offset, SPLIT_X);
        let reason = import_step(
            &mut SolidcoreKernel::default(),
            bytes.as_bytes(),
            &CancelToken::new(),
        )
        .expect_err("neither the widened heal nor the invalid source is kept")
        .to_string();
        for part in [
            format!("The healing removed 1 edge(s) and widened the maximum vertex gap from {source} mm to {healed} mm"),
            format!("before healing: 13 edges, maximum vertex-to-endpoint gap {source} mm"),
            format!("after healing: 12 edges, maximum gap {healed} mm"),
            "source validation failed".to_string(),
        ] {
            assert!(reason.contains(&part), "missing {part:?}: {reason}");
        }
    }
}

#[test]
fn refuse_short_edge_model_when_its_source_gap_exceeds_the_limit() {
    // Only the start of the long spline (STEP edge #169, input record edge 3)
    // has both the 0.0012 mm X gap and the 0.0005 mm Y offset: 0.0013 mm.
    let bytes = split_box(0.0005, SPLIT_X + 0.0012);
    let reason = import_step(
        &mut SolidcoreKernel::default(),
        bytes.as_bytes(),
        &CancelToken::new(),
    )
    .expect_err("the source gap exceeds the existing 0.001 mm limit")
    .to_string();
    assert!(
        reason.contains("The source endpoint gap is 0.001300 mm, above the 0.001 mm limit."),
        "name the check that refused the source: {reason}"
    );
    assert!(
        reason.contains(
            "Input-record edge index 3 (zero-based), vertex (0.000700, -0.000500, 0.000000) mm"
        ),
        "locate the source edge and the affected vertex: {reason}"
    );
    assert!(
        reason.contains("after healing: 12 edges, maximum gap 0.001965 mm"),
        "name the healed gap: {reason}"
    );
}

#[test]
fn refuse_an_unhealed_source_with_an_open_gap_between_curves() {
    // Recede the long spline from its neighbour. The source vertices still
    // pass the endpoint limit, but the two curves now end 0.0008 mm apart.
    let bytes = split_box(0., SPLIT_X + 0.0008);
    let reason = import_step(
        &mut SolidcoreKernel::default(),
        bytes.as_bytes(),
        &CancelToken::new(),
    )
    .expect_err("an unhealed source must pass the full validity check")
    .to_string();
    assert!(reason.contains("source validation failed"), "{reason}");
    assert!(reason.contains("Edge/Edge Gap"), "{reason}");
}

/// Millimetres per inch.
const INCH: f64 = 25.4;

/// The unit box in inch units, its corner vertex #72 moved `gap_mm` off
/// the ends of its edges (in -Y), as the reporter's file of #5119: the
/// healer keeps every edge. The context states `stated` (a STEP real, in
/// inches), or no uncertainty at all when `stated` is `None`.
fn inch_box(gap_mm: f64, stated: Option<&str>) -> String {
    let y = -gap_mm / INCH;
    let t = BOX
        .replace("1.0E-6, #12", &format!("{}, #12", stated.unwrap_or("1.0E-6")))
        .replace("#158 = CARTESIAN_POINT('', (0.0, 0.0, 0.0));", &format!("#158 = CARTESIAN_POINT('', (0.0, {y}, 0.0));"));
    assert!(t.contains(&format!("(0.0, {y}, 0.0)")), "the vertex edit applies");
    let t = t.replace(
        "#12 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );",
        "#12 = ( CONVERSION_BASED_UNIT('INCH', #900) LENGTH_UNIT() NAMED_UNIT(*) );\n\
         #900 = LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4), #901);\n\
         #901 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );",
    );
    assert!(t.contains("CONVERSION_BASED_UNIT('INCH'"), "the inch edit applies");
    match stated {
        Some(_) => t,
        None => {
            let u = t.replace("    GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#15))\n", "");
            assert_ne!(u, t, "the uncertainty edit applies");
            u
        }
    }
}

fn import_inch(gap_mm: f64, stated: Option<&str>) -> Result<f64, String> {
    let bytes = inch_box(gap_mm, stated);
    let imported = import_step(&mut SolidcoreKernel::default(), bytes.as_bytes(), &CancelToken::new())
        .map_err(|e| e.to_string())?;
    let [solid] = imported.solids.as_slice() else {
        return Err(format!("expected one solid, got {}", imported.solids.len()));
    };
    Ok(solid.vertex_gap)
}

/// The refusal names the limit (mm) and where it came from, on either
/// check of `build_record` (the healed body or its source topology).
fn names_limit(reason: &str, limit: &str, source: &str) {
    assert!(
        reason.contains(&format!("limit {limit} mm;")) || reason.contains(&format!("above the {limit} mm limit.")),
        "name the {limit} mm limit: {reason}"
    );
    assert!(reason.contains(source), "say where the limit came from ({source}): {reason}");
}

/// 0.01 mm in inches, as Fusion writes it (#5119).
const STATED_0_01_MM: &str = "0.000393700787401575";

#[test]
fn an_inch_file_imports_a_vertex_gap_inside_its_stated_tolerance() {
    // 0.005 mm: five times the default limit, half the stated 0.01 mm.
    let gap = import_inch(0.005, Some(STATED_0_01_MM)).expect("the gap is inside the stated tolerance");
    assert!((gap - 0.005).abs() < 1e-9, "the gap reads in mm: {gap}");
}

#[test]
fn an_inch_file_that_states_no_tolerance_keeps_the_default_limit() {
    let reason = import_inch(0.005, None).expect_err("no stated tolerance: the 0.001 mm limit applies");
    names_limit(&reason, "0.001", "the file states no tolerance");
}

#[test]
fn a_gap_over_the_stated_tolerance_is_refused_by_name() {
    // 0.0001 in is 0.00254 mm: the tolerance is converted from inches.
    let reason = import_inch(0.005, Some("0.0001")).expect_err("the gap is over the stated tolerance");
    names_limit(&reason, "0.00254", "the file states a tolerance of 0.00254 mm");
}

#[test]
fn a_loose_stated_tolerance_cannot_raise_the_limit_over_its_cap() {
    // The file states 0.05 mm; the cap is 0.01 mm.
    let stated = format!("{}", 0.05 / INCH);
    let gap = import_inch(0.008, Some(&stated)).expect("a gap under the cap imports");
    assert!((gap - 0.008).abs() < 1e-9, "{gap}");
    let reason = import_inch(0.015, Some(&stated)).expect_err("a gap over the cap is refused");
    names_limit(&reason, "0.01", "the file states a tolerance of 0.05 mm, over the cap of 0.01 mm");
}

/// #3252: the source of the refusal test above, in a file that states
/// 0.005 mm. Its 0.0013 mm gap is inside the file's limit (0.005 mm, #5119),
/// so the limit does not refuse it. The original edges must still pass the
/// full validity check (1.25e-3 mm here), and they do not: the model stays
/// refused by name, with the readings before and after healing.
#[test]
fn a_source_gap_inside_the_stated_tolerance_still_meets_the_validity_check() {
    let bytes = split_box_stating(0.0005, SPLIT_X + 0.0012, "0.005");
    let reason = match import_step(&mut SolidcoreKernel::default(), bytes.as_bytes(), &CancelToken::new()) {
        Ok(_) => panic!("the source edges fail the validity check"),
        Err(e) => e.to_string(),
    };
    assert!(reason.contains("maximum vertex-to-endpoint gap 1.300e-3 mm"), "{reason}");
    assert!(reason.contains("after healing: 12 edges"), "{reason}");
    assert!(reason.contains("source validation failed"), "{reason}");
}

/// The unit box with its corner #158 moved `d` mm along each axis: the
/// corner sits `d * sqrt(2)` mm off each of its three edges. The file
/// states the distance uncertainty `stated` (mm).
fn moved_corner(stated: &str, d: f64) -> String {
    let t = BOX.replace("1.0E-6, #12", &format!("{stated}, #12")).replace(
        "#158 = CARTESIAN_POINT('', (0.0, 0.0, 0.0));",
        &format!("#158 = CARTESIAN_POINT('', ({d}, {d}, {d}));"),
    );
    assert!(t.contains(&format!("({d}, {d}, {d})")), "the corner edit applies");
    t
}

/// #3252: a corner 2.8e-3 mm off its edges, in a file that states 0.01 mm
/// (limit 0.01 mm, #5119), reads. The gap is kept, noted with the limit
/// that passed it, and counted apart from the edge gap for the mesher.
#[test]
fn a_vertex_gap_inside_the_stated_tolerance_reads_with_a_note() {
    let d = 0.002;
    let gap = d * 2f64.sqrt();
    let imported = import_step(
        &mut SolidcoreKernel::default(),
        moved_corner("0.01", d).as_bytes(),
        &CancelToken::new(),
    )
    .expect("a 2.8e-3 mm vertex gap is inside the stated 0.01 mm");
    let [solid] = imported.solids.as_slice() else {
        panic!("expected one solid");
    };
    assert!((solid.vertex_gap - gap).abs() < 1e-9, "vertex gap {}", solid.vertex_gap);
    assert!(
        solid.notes.iter().any(|n| n.starts_with("a vertex sits 2.828e-3 mm off its edges, over the 0.001 mm default")
            && n.contains("limit 0.01 mm; the file states a tolerance of 0.01 mm")),
        "{:?}",
        solid.notes
    );
    // The vertex gap is kept apart from the edge gap (each note names its
    // own measurement): the box's edges lie on their surfaces.
    assert!((imported.edge_gap.vertex_mm - solid.vertex_gap).abs() < 1e-12, "{:?}", imported.edge_gap);
    assert!(imported.edge_gap.widest_mm < 1e-3, "{:?}", imported.edge_gap);
}
