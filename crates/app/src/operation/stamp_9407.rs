//! The scoped salt of #9407: after a proved `Link::KeepDown` link in the 3D
//! ladder (`Pocket3D`, `MultiAxisRough`, `RotaryOffset`), a descent that hops
//! via the retract plane to a different XY now stops its rapid at
//! `plunge_height` over the floor there (capped by the retract plane) and
//! feeds the rest, instead of rapiding straight down to the floor of the level
//! above. A cache made before reads `Stale` once; other level links and other
//! operation kinds keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7498 / #8596 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::links::Link;

/// Whether this op runs the 3D ladder with `Link::KeepDown`.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::Pocket3D { links, .. }
            | OpParams::MultiAxisRough { links, .. }
            | OpParams::RotaryOffset { links, .. }
            if links.level == Link::KeepDown
    )
}

/// Write the #9407 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"ladder-keep-down-hop-plunge-height-9407");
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

    fn with_level(kind: OpType, level: Link) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        if let Some(links) = p.links_mut() {
            links.level = level;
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
    fn only_keep_down_3d_ladder_ops_move_their_stamp() {
        let (world, _) = world();
        for kind in [OpType::Pocket3D, OpType::MultiAxisRough, OpType::RotaryOffset] {
            let kd = with_level(kind, Link::KeepDown);
            assert!(applies(&kd), "{kind:?} KeepDown runs the 3D ladder");
            let (now, old) = stamps(&world, &kd);
            assert_ne!(now, old, "{kind:?} KeepDown must change stamp");
            for level in [Link::Clearance, Link::Retract] {
                let other = with_level(kind, level);
                assert!(!applies(&other));
                let (now, old) = stamps(&world, &other);
                assert_eq!(now, old, "{kind:?} {level:?} keeps its stamp");
            }
        }
        for kind in [OpType::Pocket, OpType::Contour, OpType::RotaryFlow] {
            let kd = with_level(kind, Link::KeepDown);
            assert!(!applies(&kd));
            let (now, old) = stamps(&world, &kd);
            assert_eq!(now, old, "{kind:?} keeps its stamp");
        }
    }

    #[test]
    fn a_saved_keep_down_pocket3d_cache_reads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        let params = with_level(OpType::Pocket3D, Link::KeepDown);
        h.execute(&world, CreateOperation::new(&world, "P3D", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "P3D").expect("generate"));
        let e = crate::model::find_by_name(&world, "P3D").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("stamp").0;
        SKIP_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "P3D", op.setup.as_deref()).expect("old").0;
        SKIP_SALT.with(|c| c.set(false));
        assert_ne!(current, old);

        let path = std::env::temp_dir().join(format!("camcraft-9407-pre-salt-{}.camproj", std::process::id()));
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
        assert!(src.contains("stamp_9407::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
