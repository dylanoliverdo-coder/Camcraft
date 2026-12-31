//! The scoped salt of #8596: a 2D Contour with pass link Keep down and
//! carried stock (`stock_top > top_z`) took its second level for the first,
//! and fed ring to ring through the carried stock plus one stepdown. That
//! link needs a proof now. A Keep down cache saved before #8596 can hold a deep
//! ring-to-ring feed on the second level under `OpStatus::Ok`, so it reads
//! Stale once.
//!
//! Scope: `OpParams::Contour` with `links.pass == Link::KeepDown`. All other
//! contours and operation kinds keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8368 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::links::Link;

/// Whether this op is a 2D Contour whose path #8596 can change.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Contour { links, .. } if links.pass == Link::KeepDown)
}

/// Write the #8596 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-keep-down-carried-stock-8596");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8596): digest as a document saved before the salt did.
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
    use crate::machining2d::Side;
    use crate::operation::{OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;
    use crate::tools::catalog;

    const TOOL: &str = "EM-1000-4FL";

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let stock = StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        (world, h)
    }

    fn contour(side: Side, pass: Link) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        let OpParams::Contour { side: s, links, .. } = &mut p else {
            unreachable!("seed of a 2D Contour");
        };
        *s = side;
        links.pass = pass;
        p
    }

    fn stamps(world: &flecs_ecs::prelude::World, p: &OpParams) -> (u64, u64) {
        let part = SrcRef::Entity("part".into());
        let at = |before: bool| {
            SKIP_SALT.with(|c| c.set(before));
            let s = current_stamp(world, TOOL, &part, p, "C", None).expect("digest").0;
            SKIP_SALT.with(|c| c.set(false));
            s
        };
        (at(false), at(true))
    }

    #[test]
    fn only_keep_down_contours_change_stamp() {
        let (world, _) = world();
        for side in [Side::Outside, Side::Inside, Side::Auto] {
            let kd = contour(side, Link::KeepDown);
            assert!(applies(&kd));
            let (now, old) = stamps(&world, &kd);
            assert_ne!(now, old, "{side:?} KeepDown must change stamp");
            for pass in [Link::Retract, Link::Clearance] {
                let p = contour(side, pass);
                assert!(!applies(&p));
                let (now, old) = stamps(&world, &p);
                assert_eq!(now, old, "{side:?} {pass:?} keeps its stamp");
            }
        }
    }

    #[test]
    fn a_saved_keep_down_cache_reads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        let mut params = contour(Side::Outside, Link::KeepDown);
        if let OpParams::Contour { stepdown, .. } = &mut params {
            *stepdown = 4.0;
        }
        h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
        let e = crate::model::find_by_name(&world, "C1").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("stamp").0;
        SKIP_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref()).expect("old").0;
        SKIP_SALT.with(|c| c.set(false));
        assert_ne!(current, old);

        let path = std::env::temp_dir().join(format!("camcraft-8596-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1);
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "C1").expect("op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale);
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("stale must refuse");
        assert!(err.contains("C1: inputs moved since generation"), "{err}");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8596::write(params, &mut h)"));
    }
}
