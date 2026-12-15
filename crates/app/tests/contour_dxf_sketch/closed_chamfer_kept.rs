//! Existing kept-part checks still judge closed sketch chamfers (#4649).
//! Gate map: covers app::operation (chamfer_sketch, generate), app::verify,
//! app::posting.
//! Provenance: synthetic boxes and sketch rectangles over existing verification.

use super::*;
use camcraft_app::verify::Warning;

fn add_kept(world: &World, history: &mut History, half_x: f64, half_y: f64) {
    history.execute(world, ImportModel::from_mesh("body", cube(
        Point3::new(-half_x, -half_y, 0.0), Point3::new(half_x, half_y, 10.0),
    )));
}

fn assert_keep_blocks_normal_post(world: &World, history: &mut History) {
    run(world, history, GenerateOperation::new(world, "Break"), "generate for existing keep checks");
    let entity = model::find_by_name(world, "Break").expect("operation");
    let cache = model::toolpath_of(world, &entity).expect("generated toolpath");
    let finding = cache.warnings.iter().find(|warning| matches!(warning, Warning::StockChamferGouge { .. }));
    assert!(finding.is_some(), "existing keep checks must identify StockChamferGouge: {:?}", cache.warnings);
    let finding = finding.expect("typed stock-source chamfer gouge finding");
    assert!(finding.blocks_post(), "a StockChamferGouge finding must block posting: {finding:?}");
    posting::post_set(world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    let refused = posting::post_setup_unwritten(world).expect_err("normal post must reject the kept-part gouge");
    eprintln!("existing keep refusal: {refused}");
}

pub(super) fn assert_kept_part_blocks_both_sides() {
    for side in [Side::Inside, Side::Outside] {
        let mut params = chamfer_params();
        if let OpParams::Chamfer2D { side: s, .. } = &mut params { *s = side; }
        let (dir, world, mut history) = fixture(&format!("closed-chamfer-retained-{side:?}"), rectangle_dxf(), params);
        // The identical operation, without a retained body, generates and posts.
        generate(&world, &mut history);
        assert!(!post(&world).is_empty());
        add_kept(&world, &mut history, 25.0, 20.0);
        assert_keep_blocks_normal_post(&world, &mut history);
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

fn offset_params(side: Side, top: f64) -> OpParams {
    let mut params = chamfer_params();
    if let OpParams::Chamfer2D { side: s, minimum_cone_radius, top_z, .. } = &mut params {
        *s = side;
        *minimum_cone_radius = 0.6;
        *top_z = Height::fixed(top);
    }
    params
}

#[test]
fn correct_outside_ride_clears_the_retained_body() {
    let (dir, world, mut history) = fixture("closed-chamfer-retained-clear", rectangle_dxf(), offset_params(Side::Outside, 10.0));
    // The nominal ride reaches inward to x/y = 19.5/14.5 at Z10.
    // A retained body at 19.4/14.4 leaves a 0.1 mm gap.
    add_kept(&world, &mut history, 19.4, 14.4);
    generate(&world, &mut history);
    assert!(!post(&world).is_empty());
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn wrong_side_sketch_ride_is_a_blocking_kept_part_gouge() {
    let (dir, world, mut history) = fixture("closed-chamfer-retained-wrong-side", rectangle_dxf(), offset_params(Side::Inside, 10.0));
    add_kept(&world, &mut history, 19.4, 14.4);
    assert_keep_blocks_normal_post(&world, &mut history);
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn too_deep_sketch_ride_is_a_blocking_kept_part_gouge() {
    let (dir, world, mut history) = fixture("closed-chamfer-retained-too-deep", rectangle_dxf(), offset_params(Side::Outside, 9.5));
    add_kept(&world, &mut history, 19.4, 14.4);
    assert_keep_blocks_normal_post(&world, &mut history);
    std::fs::remove_dir_all(dir).expect("remove fixture");
}
