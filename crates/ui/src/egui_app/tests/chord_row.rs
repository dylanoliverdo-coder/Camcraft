//! #4627 review F2: the Chord tolerance row must show only for the 3D
//! Finish patterns whose fit or march reads `chord_budget` (the ring
//! fits, the shadow march and its drape, the raster, the polar family,
//! morph and flow). Pencil, Corner and Geodesic never read the field,
//! so the row - and its hint - stays off there. Provenance: our own
//! regression pin over the mill3d page's draft params.

use super::*;

#[test]
fn the_chord_tolerance_row_shows_only_for_the_patterns_that_read_it() {
    use camcraft_app::finishing3d::FinishPattern;
    let reads_chord = |p: FinishPattern| {
        matches!(
            p,
            FinishPattern::Waterline
                | FinishPattern::Parallel
                | FinishPattern::ParallelMulti
                | FinishPattern::Scallop
                | FinishPattern::SteepShallow
                | FinishPattern::Ramp
                | FinishPattern::Radial
                | FinishPattern::Spiral
                | FinishPattern::MorphSpiral
                | FinishPattern::Contour
                | FinishPattern::Project
                | FinishPattern::Flat
                | FinishPattern::Blend
                | FinishPattern::Morph
                | FinishPattern::Flow
        )
    };
    let mut harness = shell_harness();
    rack(&mut harness.state_mut().state, &["BN-0600"]);
    crate::actions::add_operation(
        &mut harness.state_mut().state,
        camcraft_app::operation::OpType::Finish3D as usize,
    );
    // Flow slice 17: the row is in Accuracy and output.
    harness.state_mut().state.op_tab = crate::egui_app::op_tabs::SEC_ACCURACY;
    harness.run_steps(2);
    for pat in [
        FinishPattern::Waterline,
        FinishPattern::Parallel,
        FinishPattern::ParallelMulti,
        FinishPattern::Scallop,
        FinishPattern::SteepShallow,
        FinishPattern::Ramp,
        FinishPattern::Radial,
        FinishPattern::Spiral,
        FinishPattern::MorphSpiral,
        FinishPattern::Contour,
        FinishPattern::Project,
        FinishPattern::Flat,
        FinishPattern::Pencil,
        FinishPattern::Corner,
        FinishPattern::Geodesic,
        FinishPattern::Blend,
        FinishPattern::Morph,
        FinishPattern::Flow,
    ] {
        if let OpParams::Finish3D { pattern, .. } = &mut harness.state_mut().state.op_ui.params {
            *pattern = pat;
        }
        harness.run();
        assert_eq!(
            harness.query_by_label("Chord tolerance").is_some(),
            reads_chord(pat),
            "{pat:?}: the row must show iff the pattern reads the field"
        );
    }
}
