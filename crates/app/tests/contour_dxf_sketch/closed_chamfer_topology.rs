//! Whole-region tip-offset topology pins for closed sketch chamfers (#4649).
//! Gate map: covers app::operation (chamfer_sketch, generate), app::posting.
//! Provenance: synthetic DXF circles and the existing public chamfer kernel.

use super::*;
use camcraft_app::machining2d::{ChamferParams, chamfer_with_tolerance};

fn circles_dxf(circles: &[(f64, f64, f64)]) -> String {
    let mut text = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n".to_owned();
    for (index, (x, y, radius)) in circles.iter().enumerate() {
        text.push_str(&format!("0\nCIRCLE\n8\nrim-{index}\n10\n{x}\n20\n{y}\n40\n{radius}\n"));
    }
    text.push_str("0\nENDSEC\n0\nEOF\n");
    text
}

fn offset_params(side: Side) -> OpParams {
    let mut params = chamfer_params();
    if let OpParams::Chamfer2D { minimum_cone_radius, side: s, .. } = &mut params {
        *minimum_cone_radius = 0.6;
        *s = side;
    }
    params
}

fn whole_region_result(world: &World) -> Result<camcraft_app::cl::Toolpath, camcraft_app::machining2d::GenError> {
    let entity = model::find_by_name(world, "Break").expect("operation");
    let op = model::operation_of(world, &entity).expect("operation");
    let region = operation::region_of(world, &op).expect("unoffset selected region");
    let params = ChamferParams {
        width: 0.5, angle_deg: 45.0, minimum_cone_radius: 0.6,
        clearance_z: 20.0, retract_z: None, top_z: 10.0,
        feed: 800.0, plunge_feed: 200.0, climb: true, inside: false,
    };
    chamfer_with_tolerance(&region, &params, 0.01)
}

fn assert_close_refused(tag: &str, circles: &[(f64, f64, f64)], side: Side) {
    let text = circles_dxf(circles);
    let (dir, world, _history) = fixture(tag, &text, offset_params(side));
    let control = whole_region_result(&world).expect_err("the whole-region kernel must detect merged/lost loops").to_string();
    assert!(control.contains("tip offset") && control.contains("loop count"), "{control}");
    eprintln!("whole-region control: {control}");
    let refusal = GenerateOperation::new(&world, "Break").err()
        .expect("closed sketch chains must retain the whole-region tip-offset refusal").to_string();
    let (_, sketch) = sketch::find(&world, "rim").expect("profile");
    let labels: Vec<_> = sketch.data.chains().all().map(|chain| camcraft_app::pick::geo_label(&world,
        &GeoSel { entity: "rim".into(), feature: FeatureSel::SketchChain(chain.id()) })).collect();
    let named_neighbors = (refusal.contains("neighbor") || refusal.contains("ride"))
        && labels.iter().all(|label| refusal.contains(label));
    assert!(refusal.contains("tip offset") && (refusal.contains("loop count") || named_neighbors), "{refusal}");
    let entity = model::find_by_name(&world, "Break").expect("operation");
    assert!(model::toolpath_of(&world, &entity).is_none(), "no independently-offset partial result");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn auto_close_outside_loops_keep_whole_region_refusal() {
    assert_close_refused("closed-chamfer-close-auto", &[(-4.25, 0.0, 4.0), (4.25, 0.0, 4.0)], Side::Auto);
}

#[test]
fn outside_close_loops_keep_whole_region_refusal() {
    assert_close_refused("closed-chamfer-close-outside", &[(-4.25, 0.0, 4.0), (4.25, 0.0, 4.0)], Side::Outside);
}

#[test]
fn auto_close_island_and_hole_keep_whole_region_refusal() {
    assert_close_refused("closed-chamfer-close-island", &[(0.0, 0.0, 15.0), (0.0, 0.0, 4.5), (0.0, 0.0, 4.0)], Side::Auto);
}

#[test]
fn wide_closed_regions_keep_their_whole_region_clearance() {
    for (tag, circles, side) in [
        ("outside-wide-auto", vec![(-6.0, 0.0, 4.0), (6.0, 0.0, 4.0)], Side::Auto),
        ("outside-wide-explicit", vec![(-6.0, 0.0, 4.0), (6.0, 0.0, 4.0)], Side::Outside),
        ("island-wide", vec![(0.0, 0.0, 15.0), (0.0, 0.0, 8.0), (0.0, 0.0, 4.0)], Side::Auto),
        ("island-wide-outside", vec![(0.0, 0.0, 15.0), (0.0, 0.0, 8.0), (0.0, 0.0, 4.0)], Side::Outside),
    ] {
        let text = circles_dxf(&circles);
        let (dir, world, mut history) = fixture(&format!("closed-chamfer-{tag}"), &text, offset_params(side));
        whole_region_result(&world).expect("the separated whole region must remain valid");
        let path = generate(&world, &mut history);
        if tag.starts_with("island-wide") {
            assert_eq!(path.breaks.len(), 3, "all nested edge-break records survive grouping");
            let (outside, inside) = if side == Side::Auto { ("2 outside", "1 inside") } else { ("3 outside", "0 inside") };
            assert!(path.notes.iter().any(|note| note.contains(outside) && note.contains(inside)), "{:?}", path.notes);
            let arcs: Vec<_> = path.moves.iter().filter_map(|motion| motion.arc.map(|arc|
                (arc.radius_sweep(motion.from, motion.to).0, arc.ccw))).collect();
            let hole = if side == Side::Auto { (7.4, true) } else { (8.6, false) };
            for (radius, ccw) in [(15.6, false), hole, (4.6, false)] {
                assert!(arcs.iter().any(|(actual, direction)| (actual - radius).abs() <= 0.02 && *direction == ccw),
                    "nested ride R{radius} ccw={ccw} missing: {arcs:?}");
            }
        }
        assert!(!post(&world).is_empty());
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}
