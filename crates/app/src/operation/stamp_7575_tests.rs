//! Pins of the #7575 stamp salt: a rotary cache judged without the flute
//! read is Stale, no other kind's stamp moves, and a mounted machine
//! moves none (#7667: the live gate reads its chain). Our own fixtures.

use flecs_ecs::prelude::World;

use super::*;
use crate::commands::{AddTool, History, ImportModel, LoadMachine};
use crate::geometry::{Point3, cube};
use crate::operation::{GenStamp, OpType, SrcRef, current_stamp, seed_params};

const ROTARY: [OpType; 5] = [OpType::RotaryContour, OpType::RotaryParallel, OpType::RotaryOffset, OpType::RotaryFlow, OpType::RotaryGuided];

fn world() -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    world
}

fn stamp(world: &World, kind: OpType) -> GenStamp {
    let part = SrcRef::Entity("part".into());
    current_stamp(world, "BN-0600", &part, &seed_params(kind.ordinal()), "Op", None).expect("digest")
}

#[test]
fn a_rotary_cache_judged_before_the_flute_read_is_stale() {
    let world = world();
    let before = |kind| {
        SKIP_SALT.with(|c| c.set(true));
        let s = stamp(&world, kind);
        SKIP_SALT.with(|c| c.set(false));
        s
    };
    for kind in ROTARY {
        assert_ne!(before(kind), stamp(&world, kind), "{kind:?}");
    }
    for kind in [OpType::Pocket, OpType::Finish3D] {
        assert_eq!(before(kind), stamp(&world, kind), "{kind:?} keeps its stamp");
    }
}

#[test]
fn a_mounted_chain_moves_no_stamp() {
    let world = world();
    let bare = ROTARY.map(|k| stamp(&world, k));
    let m = crate::machine::parse_mch(include_str!("../../../../assets/machines/tilthead.mch")).expect("tilt head");
    History::default().execute(&world, LoadMachine::new(&world, "a.mch".into(), Some(m)).expect("mount"));
    assert_eq!(bare, ROTARY.map(|k| stamp(&world, k)));
}
