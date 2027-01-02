//! The scoped salt of #10184: a 3D Pocket or a Multi-Axis Rough with entry
//! Ramp and no ramp angle posted one straight feed into the stock at whatever
//! angle its length gave; it now goes down at the default ramp angle or less.
//! A cache made before reads `Stale` once; each other entry, a ramp with its
//! angle set and each other operation kind keep their stamp (Rotary Offset
//! states an angle for each level itself).
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9407
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining3d::Entry3D;

/// Whether this op runs the 3D ladder from a Ramp entry with no angle.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::Pocket3D { entry: Entry3D::Ramp, links, .. } | OpParams::MultiAxisRough { entry: Entry3D::Ramp, links, .. }
            if !links.approach.ramp_zigs()
    )
}

/// Write the #10184 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"ladder-ramp-default-angle-10184");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;
    use crate::tools::catalog;

    const TOOL: &str = "BN-0600";

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let stock = StockShape::Box { dx: 20.0, dy: 20.0, dz: 10.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        (world, h)
    }

    fn with_ramp(kind: OpType, arm: Entry3D, angle: f64) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        match &mut p {
            OpParams::Pocket3D { entry, links, .. }
            | OpParams::MultiAxisRough { entry, links, .. }
            | OpParams::RotaryOffset { entry, links, .. }
            | OpParams::Pocket { entry, links, .. } => (*entry, links.approach.ramp_angle) = (arm, angle),
            _ => unreachable!("{kind:?} has no entry here"),
        }
        p
    }

    fn stamps(world: &flecs_ecs::prelude::World, p: &OpParams) -> (u64, u64) {
        let part = SrcRef::Entity("part".into());
        let at = |before: bool| {
            SKIP_SALT.with(|c| c.set(before));
            let s = current_stamp(world, TOOL, &part, p, "Op", None).expect("digest").0;
            SKIP_SALT.with(|c| c.set(false));
            s
        };
        (at(false), at(true))
    }

    #[test]
    fn only_a_3d_ladder_ramp_with_no_angle_moves_its_stamp() {
        let (world, _) = world();
        for (kind, arm, angle, moves) in [
            (OpType::Pocket3D, Entry3D::Ramp, 0.0, true),
            (OpType::MultiAxisRough, Entry3D::Ramp, 0.0, true),
            (OpType::Pocket3D, Entry3D::Ramp, 3.0, false),
            (OpType::Pocket3D, Entry3D::Helix, 0.0, false),
            (OpType::MultiAxisRough, Entry3D::Plunge, 0.0, false),
            (OpType::RotaryOffset, Entry3D::Ramp, 0.0, false),
            (OpType::Pocket, Entry3D::Ramp, 0.0, false),
        ] {
            let p = with_ramp(kind, arm, angle);
            assert_eq!(applies(&p), moves, "{kind:?} {arm:?} {angle}");
            let (now, old) = stamps(&world, &p);
            assert_eq!(now != old, moves, "{kind:?} {arm:?} {angle}");
        }
    }

    #[test]
    fn a_saved_steep_ramp_reads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        let params = with_ramp(OpType::Pocket3D, Entry3D::Ramp, 0.0);
        h.execute(&world, CreateOperation::new(&world, "P3D", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "P3D").expect("generate"));
        let e = crate::model::find_by_name(&world, "P3D").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("stamp").0;
        SKIP_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "P3D", op.setup.as_deref()).expect("old").0;
        SKIP_SALT.with(|c| c.set(false));
        assert_ne!(current, old);

        let path = std::env::temp_dir().join(format!("camcraft-10184-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1);
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "P3D").expect("op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale);
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("stale must refuse");
        assert!(err.contains("P3D: inputs moved since generation"), "{err}");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_10184::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
