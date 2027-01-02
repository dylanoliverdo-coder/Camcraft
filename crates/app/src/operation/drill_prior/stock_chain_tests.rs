//! Provenance: fixed stock-chain and consumer-frame cases from the #6555 design.

use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::PriorCell;
use crate::cl::{Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::model;
use crate::operation::material::material_of;
use crate::operation::wcs_yaw::WcsYaw;
use crate::rest::{self, PriorState};
use crate::rest::stock_chain_test_fixtures::{TOOL_RADIUS, add_op, assert_grid_bits, batch, blank, feed, op_name, pass, verify_plan};
use crate::stock_sim::{self, Backend, Dexel};
use crate::tools::ToolKind;

fn rotated(dex: &Dexel, origin: [f64; 2], yaw: f64) -> Dexel {
    dex.rotated_z_conservative(Point2::new(origin[0], origin[1]), -yaw).unwrap()
}

fn yaw_mask(world: &World, name: &str, mask: Arc<PriorState>, frame: WcsYaw) -> Arc<PriorState> {
    let entity = model::find_by_name(world, name).unwrap();
    let op = model::operation_of(world, &entity).unwrap();
    let mut material = material_of(world, None, &op.src).unwrap();
    let mut prior = Some(Ok(mask));
    frame.enter(
        &mut material,
        &mut None,
        &mut None,
        // #9850: the round stock's slot - this mask carries no round stock.
        &mut None,
        &mut None,
        &mut None,
        &mut None,
        &mut None,
        &mut None,
        &mut None,
        &mut prior,
        &mut rest::DrillsAhead::none(),
        &mut Vec::new(),
        &mut Vec::new(),
        &mut None,
        &mut None,
        &mut op.params.clone(),
    ).unwrap();
    prior.unwrap().unwrap()
}

fn assert_prefixes(world: &World, end: u32, radius: f64, yaw: f64) {
    for cut in 1..=end {
        let name = op_name(cut);
        let (batch_left, batch_sure) = batch(world, &name, radius, false);
        let (batch_mask, _) = batch(world, &name, radius, true);
        let mut cell = PriorCell::new(Some(verify_plan(world, cut, radius)));
        let mask = Arc::new(rest::stage_prior(world, &name, None, radius).unwrap().simulate().unwrap());
        assert_eq!(mask.digest, rest::prior_digest(world, &name, None));
        assert_grid_bits(mask.grid.as_ref().unwrap(), &batch_mask);
        for yaw in [yaw, yaw + 0.61] {
            let origin = [0.25, -0.5];
            cell.set_yaw(origin, -yaw);
            assert_grid_bits(cell.get().unwrap(), &rotated(&batch_left, origin, yaw));
            assert_grid_bits(cell.sure().unwrap(), &rotated(&batch_sure, origin, yaw));
            let actual = yaw_mask(world, &name, Arc::clone(&mask), WcsYaw { origin, yaw_rad: yaw });
            assert_grid_bits(actual.grid.as_ref().unwrap(), &rotated(&batch_mask, origin, yaw));
            assert_eq!(actual.digest, mask.digest);
        }
        cell.clear_yaw();
        assert_grid_bits(cell.get().unwrap(), &batch_left);
        assert_grid_bits(cell.sure().unwrap(), &batch_sure);
        assert_grid_bits(mask.grid.as_ref().unwrap(), &batch_mask);
        assert!(rest::op_sweeps(world) > 0, "the production readers must enter the chain");
    }
}

#[test]
fn stock_chain_prefixes_match_batch_bit_for_bit() {
    stock_sim::with_carry_engine(Backend::Column, || {
        // Enumerate 32 fixed combinations with adjacent mill and drill operations.
        for case in 0..32_u32 {
            let world = blank();
            let x = f64::from(case % 7) * 0.25 - 0.75;
            let y = f64::from(case % 5) * 0.25 - 0.5;
            let z = f64::from(case % 9) * 0.125 + 0.25;
            let r = f64::from(case % 4) * 0.125 + 0.625;
            let yaw = f64::from(case) * 0.079 - 1.1;
            let arc = feed(Point3::new(x + 0.5, y, z), Point3::new(x, y + 0.5, z + 0.25))
                .with_arc(Point2::new(x, y), case % 2 == 0);
            let drill = |x, y| Move::new(MoveKind::Plunge, Point3::new(x, y, 4.0), Point3::new(x, y, z), Some(80.0));
            add_op(&world, 0, ToolKind::EndMill, r, vec![pass(y, z)]);
            add_op(&world, 1, ToolKind::BallNose, r, vec![arc]);
            add_op(&world, 2, ToolKind::Drill, r, vec![drill(x, y)]);
            add_op(&world, 3, ToolKind::Drill, r, vec![drill(y, x)]);
            add_op(&world, 4, ToolKind::BullNose, r, vec![pass(-y, z + 0.5)]);
            add_op(&world, 5, ToolKind::Taper, r, vec![arc]);
            add_op(&world, 6, ToolKind::EndMill, r, vec![]);
            assert_prefixes(&world, 6, TOOL_RADIUS, yaw);
        }
    });
}
