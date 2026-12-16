//! Provenance: frame-read cost and lazy stock verification from the #6555 design.

use flecs_ecs::prelude::{Entity, World};

use super::{TOOL_RADIUS, add_op, blank, op_name, pass, set_path, verify_plan};
use crate::model;
use crate::operation::{self, Height, OpParams, OpStatus, op_stamp, status_of};
use crate::schema::Operation;
use crate::stock_sim::{self, Backend};
use crate::tools::ToolKind;

fn assert_status_reads(world: &World, face: &Entity, expected: OpStatus) {
    for _ in 0..3 {
        assert_eq!(status_of(world, face), expected);
    }
}

#[test]
fn stock_chain_status_and_raw_top_face_do_not_sweep() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = blank();
        let first = add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
        let face = add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.0, 2.0)]);
        let name = op_name(1);
        let mut op = Operation {
            params: OpParams::Face {
                floor_stock: 0.0,
                holes: Default::default(),
                blend_turns: false,
                blend_radius: None,
                tilt: None,
                stepover: 1.0,
                clearance_z: Height::fixed(5.0),
                cut_z: Height::fixed(2.0),
                top_z: Some(Height::fixed(3.0)),
                stepdown: Some(1.0),
                feed: 120.0,
                plunge_feed: 80.0,
                climb: true,
                picks: Default::default(),
            },
            ..model::operation_of(&world, &face).unwrap()
        };
        let store = super::super::store::of(&world);
        let before = super::super::read_costs();
        op.stamp = Some(op_stamp(&world, &op, &name).unwrap());
        face.entity_view(&world).set(op.clone());

        assert_status_reads(&world, &face, OpStatus::Ok);
        assert_eq!(super::super::read_costs(), before, "current status stages and copies nothing");
        assert_eq!(store.stats(), (0, 0));

        set_path(&world, first, vec![pass(-1.0, 0.75)]);
        assert_status_reads(&world, &face, OpStatus::Stale);
        assert_eq!(super::super::read_costs(), before, "stale status stages and copies nothing");
        assert_eq!(store.stats(), (0, 0));

        let (path, _) = operation::generate(&world, &op, &name).unwrap();
        assert!(!path.moves.is_empty());
        assert_eq!(store.stats(), (0, 0), "facing from raw top needs no prior sweep");

        let (stages, copies) = super::super::read_costs();
        let prior = verify_plan(&world, 1, TOOL_RADIUS);
        let (after_stages, after_copies) = super::super::read_costs();
        assert_eq!(after_stages, stages + 1);
        assert!(after_copies > copies, "a cold prior does copy predecessor moves");
        assert_eq!(store.stats(), (0, 0), "staging defers the sweep");
        prior.simulate().unwrap();
        assert_eq!(store.stats(), (1, 1), "a consumer can request the actual sweep");
    });
}
