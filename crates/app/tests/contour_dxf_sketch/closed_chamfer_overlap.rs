//! Selection-wide overlap refusals for sketch chamfers (#4649).
//! Gate map: covers app::operation (chamfer_sketch, generate), app::posting.
//! Provenance: synthetic rectangles and circles over existing region operations.

use super::*;

#[path = "closed_chamfer_edge_depth.rs"]
mod edge_depth;

#[path = "closed_chamfer_r7b.rs"]
mod r7b;

fn rectangle(x0: f64, y0: f64, x1: f64, y1: f64, layer: &str) -> String {
    format!("0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{x0}\n20\n{y0}\n10\n{x1}\n20\n{y0}\n10\n{x1}\n20\n{y1}\n10\n{x0}\n20\n{y1}\n")
}

fn circle(x: f64, radius: f64, layer: &str) -> String {
    format!("0\nCIRCLE\n8\n{layer}\n10\n{x}\n20\n0\n40\n{radius}\n")
}

fn dxf(entities: &str) -> String {
    format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
}

pub(super) fn selection_fixture(tag: &str, a: &str, b: &str, side: Side, offset: f64, form: usize, reverse: bool)
    -> (PathBuf, World, History, Vec<String>)
{
    selection_fixture_options(tag, a, b, side, offset, (form, reverse), &DxfOptions::default())
}

fn selection_fixture_options(tag: &str, a: &str, b: &str, side: Side, offset: f64, (form, reverse): (usize, bool), second_options: &DxfOptions)
    -> (PathBuf, World, History, Vec<String>)
{
    let mut params = chamfer_params();
    if let OpParams::Chamfer2D { side: s, minimum_cone_radius, .. } = &mut params {
        *s = side;
        *minimum_cone_radius = offset;
    }
    // form 0: a whole two-chain profile; form 1: picked chains in that
    // profile; form 2: chains in two independent profiles; form 3: a hole
    // picked without its parent plus an independent Outside chain (Auto).
    let entities = match form {
        3 => format!("{}{a}", rectangle(-25.0, -20.0, 25.0, 20.0, "parent")),
        2 => a.to_owned(),
        _ => format!("{a}{b}"),
    };
    let text = dxf(&entities);
    let (dir, world, mut history) = fixture(tag, &text, params);
    if form >= 2 {
        let path = write_dxf(&dir, "other.dxf", &dxf(b));
        run(&world, &mut history, ImportDxf::new(&world, None, &path, second_options), "second profile");
    }
    let names = if form >= 2 { vec!["rim", "other"] } else { vec!["rim"] };
    let mut picks = Vec::new();
    let mut labels = Vec::new();
    for name in names {
        let (_, sk) = sketch::find(&world, name).expect("profile");
        for chain in sk.data.chains().all() {
            if chain.layer() == "parent" { continue; }
            let pick = GeoSel { entity: name.into(), feature: FeatureSel::SketchChain(chain.id()) };
            labels.push(camcraft_app::pick::geo_label(&world, &pick));
            picks.push(pick);
        }
    }
    if reverse { picks.reverse(); }
    if form != 0 {
        run(&world, &mut history, camcraft_app::commands::SetOperationGeometry::new(
            &world, "Break", picks,
        ), "selected closed chains");
    }
    (dir, world, history, labels)
}

fn refusal_case(tag: &str, a: &str, b: &str, sides: &[Side], forms: &[usize], reason: &str) {
    let failed = refusal_failures(tag, a, b, sides, forms, reason);
    assert!(failed.is_empty(), "selection must refuse before generating and name both chains: {failed:?}");
}

pub(super) fn named_refusal(world: &World, history: &mut History, labels: &[String], reason: &str, case: &str) -> bool {
    let named = match GenerateOperation::new(world, "Break") {
        Err(error) => {
            let message = error.to_string();
            eprintln!("{case}: REFUSED {message}");
            labels.iter().all(|label| message.contains(label)) && message.contains(reason)
                && !message.contains("set the operation's material side")
                && !message.contains("set a per-chain side")
        }
        Ok(command) => {
            history.execute(world, command);
            let entity = model::find_by_name(world, "Break").expect("operation");
            let cache = model::toolpath_of(world, &entity).expect("generated path");
            posting::post_set(world, &camcraft_app::schema::PostRef::Named("Haas".into()));
            let result = posting::post_setup_unwritten(world).map(|output| output.program.lines().count());
            eprintln!("{case}: GENERATED {} moves; warnings {:?}; post {result:?}", cache.path.moves.len(), cache.warnings);
            false
        }
    };
    let entity = model::find_by_name(world, "Break").expect("operation");
    let no_path = model::toolpath_of(world, &entity).is_none();
    posting::post_set(world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    named && no_path && posting::post_setup_unwritten(world).is_err()
}

fn refusal_failures(tag: &str, a: &str, b: &str, sides: &[Side], forms: &[usize], reason: &str) -> Vec<String> {
    let mut failed = Vec::new();
    for side in sides {
        for offset in [0.0, 0.6] {
            for form in forms {
                for reverse in [false, true] {
                    let case = format!("{tag}-{side:?}-{offset}-{form}-{reverse}");
                    let (dir, world, mut history, labels) = selection_fixture(
                        &case, a, b, *side, offset, *form, reverse,
                    );
                    assert_eq!(labels.len(), 2, "two distinct chains required: {case}");
                    if !named_refusal(&world, &mut history, &labels, reason, &case) { failed.push(case); }
                    std::fs::remove_dir_all(dir).expect("remove fixture");
                }
            }
        }
    }
    failed
}

#[test]
fn shared_segment_partial_rectangles_refuse_at_every_tip_offset() {
    refusal_case("overlap-review-rect", &rectangle(-15.0, -5.0, 5.0, 5.0, "first"),
        &rectangle(-5.0, -5.0, 15.0, 5.0, "second"), &[Side::Outside, Side::Inside, Side::Auto], &[0, 1, 2], "sampled boundaries conflict");
}

#[test]
fn other_shared_segment_rectangles_refuse_before_planning() {
    refusal_case("overlap-other-rect", &rectangle(0.0, 0.0, 20.0, 10.0, "first"),
        &rectangle(10.0, 0.0, 30.0, 10.0, "second"), &[Side::Outside], &[0, 1], "sampled boundaries conflict");
}

#[test]
fn crossing_rectangles_refuse_before_planning() {
    refusal_case("overlap-cross-rect", &rectangle(-12.0, -3.0, 12.0, 3.0, "first"),
        &rectangle(-3.0, -12.0, 3.0, 12.0, "second"), &[Side::Outside, Side::Inside, Side::Auto], &[0, 1, 2], "sampled boundaries conflict");
}

#[test]
fn crossing_circles_refuse_before_planning() {
    refusal_case("overlap-cross-circle", &circle(-3.0, 4.0, "first"),
        &circle(3.0, 4.0, "second"), &[Side::Outside, Side::Inside, Side::Auto], &[0, 1, 2], "sampled boundaries conflict");
}

#[test]
fn curve_precision_sliver_is_a_known_sampled_region_limit() {
    // The analytic circles overlap by 0.0001 mm, below their chord-error
    // allowance. This is deliberately not a true-curve overlap guarantee.
    for side in [Side::Outside, Side::Auto] {
        let (dir, world, mut history, _) = selection_fixture(
            &format!("overlap-circle-sliver-known-limit-{side:?}"), &circle(-3.99995, 4.0, "first"),
            &circle(3.99995, 4.0, "second"), side, 0.0, 2, false,
        );
        let path = generate(&world, &mut history);
        assert_eq!(path.breaks.len(), 2);
        let program = post(&world);
        assert!(!program.is_empty(), "known sub-allowance overlap remains postable");
        eprintln!("known sampled-region limit {side:?}: {} moves, {} posted lines", path.moves.len(), program.lines().count());
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn curve_precision_tangent_circles_generate_at_zero_offset() {
    for side in [Side::Outside, Side::Auto] {
        let (dir, world, mut history, _) = selection_fixture(
            &format!("overlap-tangent-circle-{side:?}"), &circle(-4.0, 4.0, "first"),
            &circle(4.0, 4.0, "second"), side, 0.0, 2, false,
        );
        assert_eq!(generate(&world, &mut history).breaks.len(), 2);
        assert!(!post(&world).is_empty());
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn positive_area_sliver_is_not_forgiven_by_operation_tolerance() {
    refusal_case("overlap-sliver", &rectangle(-10.0, -5.0, 0.0001, 5.0, "first"),
        &rectangle(0.0, -5.0, 10.0, 5.0, "second"), &[Side::Outside, Side::Inside], &[0, 1, 2], "sampled boundaries conflict");
}

#[test]
fn identical_closed_chains_refuse_duplicate_passes() {
    refusal_case("overlap-identical", &rectangle(-10.0, -5.0, 10.0, 5.0, "first"),
        &rectangle(-10.0, -5.0, 10.0, 5.0, "second"), &[Side::Outside, Side::Inside, Side::Auto], &[0, 1, 2], "coincident sampled boundaries");
}

#[test]
fn mixed_inside_hole_and_outside_chain_obey_the_same_overlap_rule() {
    let mut failed = Vec::new();
    for (tag, a, b, reason) in [
        ("mixed-partial", rectangle(-15.0, -5.0, 5.0, 5.0, "first"), rectangle(-5.0, -5.0, 15.0, 5.0, "second"), "sampled boundaries conflict"),
        ("mixed-identical", rectangle(-10.0, -5.0, 10.0, 5.0, "first"), rectangle(-10.0, -5.0, 10.0, 5.0, "second"), "coincident sampled boundaries"),
        ("mixed-contained", rectangle(-15.0, -10.0, 15.0, 10.0, "first"), rectangle(-15.0, -5.0, 5.0, 5.0, "second"), "contained sampled boundaries share an edge"),
    ] {
        failed.extend(refusal_failures(tag, &a, &b, &[Side::Auto], &[3], reason));
    }
    assert!(failed.is_empty(), "all mixed-side cases need named early refusals: {failed:?}");
}

#[test]
fn contained_chains_sharing_a_boundary_refuse_duplicate_passes() {
    refusal_case("overlap-contained-edge", &rectangle(-15.0, -10.0, 15.0, 10.0, "first"),
        &rectangle(-15.0, -5.0, 5.0, 5.0, "second"), &[Side::Outside, Side::Inside, Side::Auto], &[0, 1, 2], "contained sampled boundaries share an edge");
}

#[test]
fn contained_strip_sharing_two_boundaries_refuses() {
    refusal_case("overlap-contained-strip", &rectangle(-15.0, -10.0, 15.0, 10.0, "first"),
        &rectangle(-5.0, -10.0, 5.0, 10.0, "second"), &[Side::Outside, Side::Inside, Side::Auto], &[0, 1, 2], "contained sampled boundaries share an edge");
}

#[test]
fn auto_island_in_a_hole_generates_at_zero_offset() {
    let text = dxf(&format!("{}{}{}", circle(0.0, 15.0, "outer"), circle(0.0, 8.0, "hole"), circle(0.0, 4.0, "island")));
    let (dir, world, mut history) = fixture("overlap-zero-island", &text, chamfer_params());
    let path = generate(&world, &mut history);
    assert_eq!(path.breaks.len(), 3);
    assert!(path.notes.iter().any(|note| note.contains("2 outside, 1 inside")));
    assert!(!post(&world).is_empty());
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn separate_nested_edge_and_point_touching_generate_at_zero_offset() {
    for (tag, a, b) in [
        ("separate", rectangle(-15.0, -5.0, -5.0, 5.0, "first"), rectangle(5.0, -5.0, 15.0, 5.0, "second")),
        ("nested", rectangle(-15.0, -10.0, 15.0, 10.0, "first"), rectangle(-5.0, -4.0, 5.0, 4.0, "second")),
        ("edge-touch", rectangle(-10.0, -5.0, 0.0, 5.0, "first"), rectangle(0.0, -5.0, 10.0, 5.0, "second")),
        ("point-touch", rectangle(-10.0, -10.0, 0.0, 0.0, "first"), rectangle(0.0, 0.0, 10.0, 10.0, "second")),
    ] {
        for side in [Side::Outside, Side::Inside, Side::Auto] {
            // Auto reads nesting per profile. Separate profiles also cover
            // valid touching bosses without ambiguous imported nesting.
            let (dir, world, mut history, _) = selection_fixture(
                &format!("overlap-control-{tag}-{side:?}"), &a, &b, side, 0.0, 2, false,
            );
            let path = generate(&world, &mut history);
            assert_eq!(path.breaks.len(), 2, "both selected chains remain: {tag}");
            assert!(!post(&world).is_empty());
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
}

#[test]
fn thin_needle_and_blunt_tip_inside_a_boss_refuse_in_both_pick_orders() {
    let mut failures = Vec::new();
    for blunt in [false, true] {
        let tongue = if blunt {
            "0\nLWPOLYLINE\n8\nsecond\n90\n4\n70\n1\n10\n-500\n20\n-0.025\n10\n-500\n20\n0.025\n10\n-0.5\n20\n0.000025\n10\n-0.5\n20\n-0.000025\n"
        } else {
            "0\nLWPOLYLINE\n8\nsecond\n90\n3\n70\n1\n10\n-500\n20\n-0.025\n10\n-500\n20\n0.025\n10\n0\n20\n0\n"
        };
        let options = DxfOptions { join_tolerance: blunt.then_some(1e-5), ..Default::default() };
        for reverse in [false, true] {
            let case = format!("thin-tongue-blunt-{blunt}-reverse-{reverse}");
            let (dir, world, mut history, labels) = selection_fixture_options(
                &case, &circle(0.0, 4.0, "first"), tongue, Side::Outside, 0.0, (2, reverse), &options,
            );
            run(&world, &mut history, SetStock::new(&world,
                StockShape::Box { dx: 1040.0, dy: 60.0, dz: 10.0 }, Location::default()), "needle stock");
            let (_, sk) = sketch::find(&world, "other").expect("tongue profile");
            let chain = sk.data.chains().all().next().expect("tongue chain");
            assert_eq!(sk.data.chains().all().count(), 1);
            assert_eq!(chain.segments().len(), if blunt { 4 } else { 3 }, "the tiny blunt edge must survive chaining");
            let apex_radius = if blunt { 0.5_f64.hypot(0.000025) } else { 0.0 };
            let apothem = 4.0 * (std::f64::consts::PI / 199.0).cos();
            assert!(apothem - apex_radius > 3.49, "a selected boundary lies millimetres inside the sampled boss");
            if !named_refusal(&world, &mut history, &labels, "sampled boundaries conflict", &case) { failures.push(case); }
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
    assert!(failures.is_empty(), "thin overlap cannot forgive a deeply internal selected edge: {failures:?}");
}

#[test]
fn fifty_grid_unit_overlap_refuses_at_the_origin_and_translated_in_both_axes() {
    let mut failures = Vec::new();
    for at in [0.0, 2968.0] {
        for reverse in [false, true] {
            let case = format!("translated-fifty-unit-overlap-{at}-{reverse}");
            let (dir, world, mut history, labels) = selection_fixture(
                &case, &rectangle(at - 10.0, at - 10.0, at + 0.00005, at + 0.00005, "first"),
                &rectangle(at, at, at + 10.0, at + 10.0, "second"), Side::Outside, 0.0, 2, reverse,
            );
            run(&world, &mut history, SetStock::new(&world,
                StockShape::Box { dx: 6000.0, dy: 6000.0, dz: 10.0 }, Location::default()), "translated synthetic stock");
            // The 50-grid-unit square exceeds the 16-unit straight allowance.
            if !named_refusal(&world, &mut history, &labels, "sampled boundaries conflict", &case) { failures.push(case); }
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
    assert!(failures.is_empty(), "translation cannot hide a nonempty Boolean intersection: {failures:?}");
}

#[test]
fn translated_boundary_touches_and_strict_nesting_still_generate_and_post() {
    for at in [0.0, 2968.0] {
        for (tag, a, b) in [
            ("edge", rectangle(at - 10.0, at - 5.0, at, at + 5.0, "first"), rectangle(at, at - 5.0, at + 10.0, at + 5.0, "second")),
            ("point", rectangle(at - 10.0, at - 10.0, at, at, "first"), rectangle(at, at, at + 10.0, at + 10.0, "second")),
            ("nested", rectangle(at - 10.0, at - 10.0, at + 10.0, at + 10.0, "first"), rectangle(at - 5.0, at - 5.0, at + 5.0, at + 5.0, "second")),
        ] {
            let (dir, world, mut history, _) = selection_fixture(
                &format!("translated-valid-{tag}-{at}"), &a, &b, Side::Outside, 0.0, 2, false,
            );
            run(&world, &mut history, SetStock::new(&world,
                StockShape::Box { dx: 6000.0, dy: 6000.0, dz: 10.0 }, Location::default()), "translated control stock");
            assert_eq!(generate(&world, &mut history).breaks.len(), 2);
            assert!(!post(&world).is_empty());
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
}
