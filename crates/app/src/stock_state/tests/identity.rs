//! Provenance: stock input identity and batch parity from the #6555 design.

use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

use super::{TOOL_RADIUS, add_op, assert_grid_bits, batch, op_name, pass, verify_plan};
use crate::commands::{History, SetStock};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle, cube, quat_from_euler};
use crate::model;
use crate::operation::op_stamp;
use crate::schema::Location;
use crate::stock::StockShape;
use crate::stock_sim::{self, Backend};
use crate::tools::ToolKind;
use crate::world::new_world;

fn model_facets(top: f64) -> Arc<[Triangle]> {
    let mut facets = cube(Point3::new(-2.0, -2.0, 0.0), Point3::new(2.0, 2.0, top)).facets.to_vec();
    // Keep the highest Z and XY extents fixed while one sampled top moves.
    facets.extend(cube(Point3::new(2.5, -0.5, 0.0), Point3::new(3.5, 0.5, 5.0)).facets.iter().copied());
    facets.into()
}

#[test]
fn stock_chain_mesh_vertex_edit_with_same_stamp_and_cell_rebuilds_grid() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = new_world();
        let mut history = History::default();
        let source = model::spawn(&world, "raw mesh");
        let shape = StockShape::FromModel { source: "raw mesh".into() };
        let stock_name = crate::setup::stock_entity_name(&world, None);
        model::set_facets(&world, &source, model_facets(3.0));
        history.execute(&world, SetStock::new(&world, shape.clone(), Location::default()).unwrap());
        let stock = model::find_by_name(&world, &stock_name).unwrap();
        add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
        let consumer = add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.0, 1.0)]);
        let op = model::operation_of(&world, &consumer).unwrap();
        let name = op_name(1);
        let signature = model::geometry_signature(&world, &stock).unwrap();
        let stamp = op_stamp(&world, &op, &name).unwrap();
        let plan = verify_plan(&world, 1, TOOL_RADIUS);
        let original = plan.simulate().unwrap();
        let original_sure = plan.simulate_sure().unwrap();
        let witness = original.col(Point2::new(0.0, 1.5)).unwrap();
        assert_eq!(original.top_at(witness), 3.0);
        let (expected, expected_sure) = batch(&world, &name, TOOL_RADIUS, false);
        assert_grid_bits(&original, &expected);
        assert_grid_bits(&original_sure, &expected_sure);

        let store = super::super::store::of(&world);
        assert_eq!(store.stats(), (2, 2));
        let warm = verify_plan(&world, 1, TOOL_RADIUS).simulate().unwrap();
        assert_grid_bits(&original, &warm);
        assert_eq!(store.stats(), (2, 2));

        // The edit stays inside one feature-weld quantum and changes the raster.
        model::set_facets(&world, &source, model_facets(3.000_000_25));
        history.execute(&world, SetStock::new(&world, shape, Location::default()).unwrap());
        let stock = model::find_by_name(&world, &stock_name).unwrap();
        assert_eq!(model::geometry_signature(&world, &stock), Some(signature));
        assert_eq!(op_stamp(&world, &op, &name), Some(stamp));

        let (expected, expected_sure) = batch(&world, &name, TOOL_RADIUS, false);
        assert_eq!(original.cell.to_bits(), expected.cell.to_bits());
        assert_eq!(original.stock_z.to_bits(), expected.stock_z.to_bits());
        assert_ne!(original.top_at(witness).to_bits(), expected.top_at(witness).to_bits());
        let revised = verify_plan(&world, 1, TOOL_RADIUS);
        assert_grid_bits(&revised.simulate().unwrap(), &expected);
        assert_grid_bits(&revised.simulate_sure().unwrap(), &expected_sure);
        let mask = crate::rest::stage_prior(&world, &name, None, TOOL_RADIUS).unwrap().simulate().unwrap();
        assert_grid_bits(&mask.grid.unwrap(), &expected);
        assert_eq!(store.stats(), (4, 4), "both prefix kinds rebuild, and the mask reuses Left");
    });
}

#[test]
fn stock_chain_cylinder_orientations_match_batch_and_use_chain() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = new_world();
        let mut history = History::default();
        let radius = 0.1;
        let shape = StockShape::Cylinder { diameter: 2.0, height: 20.0 };
        let laid_cell = 20.0_f64 / 1023.0;
        let cases = [
            (0.0, 0.0, (-1.0, -1.0), (160, 160), 0.0125_f64, 20.0),
            (2.0 * FRAC_PI_2, 0.0, (-1.0, -1.0), (160, 160), 0.0125, 0.0),
            (0.0, FRAC_PI_2, (0.0, -1.0), (1023, 103), laid_cell, 1.0),
            (0.0, -FRAC_PI_2, (-20.0, -1.0), (1023, 103), laid_cell, 1.0),
            (-FRAC_PI_2, 0.0, (-1.0, 0.0), (103, 1023), laid_cell, 1.0),
            (FRAC_PI_2, 0.0, (-1.0, -20.0), (103, 1023), laid_cell, 1.0),
        ];
        add_op(&world, 0, ToolKind::EndMill, radius, vec![pass(0.0, -0.25)]);
        add_op(&world, 1, ToolKind::EndMill, radius, vec![]);
        let store = super::super::store::of(&world);
        for (i, (roll, pitch, origin, size, cell, top)) in cases.into_iter().enumerate() {
            let location = Location { rot: quat_from_euler(roll, pitch, 0.0), ..Location::default() };
            history.execute(&world, SetStock::new(&world, shape.clone(), location).unwrap());
            let plan = verify_plan(&world, 1, radius);
            let left = plan.simulate().unwrap();
            let sure = plan.simulate_sure().unwrap();
            let (expected, expected_sure) = batch(&world, &op_name(1), radius, false);
            assert_grid_bits(&left, &expected);
            assert_grid_bits(&sure, &expected_sure);
            assert_eq!((left.x0, left.y0), origin);
            assert_eq!((left.nx, left.ny), size);
            assert_eq!(left.cell.to_bits(), cell.to_bits());
            assert_eq!(left.stock_z, top);
            let n = 2 * (i + 1);
            assert_eq!(store.stats(), (n, n), "each orientation builds both prefix kinds");
            let mask = crate::rest::stage_prior(&world, &op_name(1), None, radius).unwrap().simulate().unwrap();
            assert_grid_bits(&mask.grid.unwrap(), &expected);
            assert_eq!(store.stats(), (n, n), "mask reuses Left for this orientation");
        }
    });
}

#[test]
fn flat_tip_diameter_changes_both_stock_keys_with_the_same_path_and_slope() {
    use crate::rest::{ahead_of, digest_of};
    let world = super::blank();
    add_op(&world, 0, ToolKind::Taper, TOOL_RADIUS, vec![pass(0.0, 1.0)]);
    add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![]);
    let mut ops = ahead_of(&world, &op_name(1), None, true);
    assert_eq!(ops.len(), 1);
    let mut keys = |tip_radius| {
        ops[0].cone = Some(stock_sim::Cone { cot: 1.0, tip_radius });
        (digest_of(&ops), super::super::key::next(0, &ops[0], 0, &ops[0].moves))
    };
    let narrow = keys(0.1);
    let wide = keys(0.2);
    assert_ne!(narrow.0, wide.0);
    assert_ne!(narrow.1, wide.1);
    assert_eq!(narrow, keys(0.1));
}
