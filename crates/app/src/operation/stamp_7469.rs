//! The scoped salt of #7469: every area kind (the law (d4) reads the
//! ones whose `Mode::Area` marks them - Pocket3D, Pocket, Slot,
//! Adaptive2D, Offset2D, Circular, TrochoidalSlot) under a tool that is
//! not centre-cutting now refuses a straight feed descent into stock the
//! cuts before it left standing (the whole footprint read, a prism
//! stock's included). A cache made before with such a tool reads Stale
//! once. A centre-cutting tool, and every other kind, keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8136 pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::model;

/// Whether the #7469 reading can move this operation's verdict: one of
/// the area kinds the thin stock law (d4) reads (every `Mode::Area`
/// kind), under a tool that is not centre-cutting.
fn applies(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::Pocket3D { .. }
            | OpParams::Pocket { .. }
            | OpParams::Slot { .. }
            | OpParams::Adaptive2D { .. }
            | OpParams::Offset2D { .. }
            | OpParams::Circular { .. }
            | OpParams::TrochoidalSlot { .. }
    )
}

#[cfg(test)]
thread_local! {
    /// Test seam (#7469): digest as a document saved before the salt did.
    static SKIP_PLUNGE_STOCK_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_PLUNGE_STOCK_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

/// Write the #7469 salt into `h` where the law moved.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if skip_salt() || !applies(params) {
        return;
    }
    let not_centre_cutting = model::find_by_name(world, tool_name)
        .and_then(|e| model::tool_of(world, &e))
        .is_some_and(|t| !t.center_cutting);
    if not_centre_cutting {
        h.write(b"non-cc-plunge-stock-7469");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
    use crate::operation::{OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;
    use crate::tools::catalog;

    /// A catalog tool that does not cut at its centre (a router
    /// surfacing mill), and one that does.
    const NON_CC: &str = "Router surfacing 25 mm";
    const CC: &str = "EM-0600-4FL";

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        let stock = StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        for name in [NON_CC, CC] {
            let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
            h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
        }
        (world, h)
    }

    /// The area kinds the law reads, seeded.
    fn kind_params(kind: OpType) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        if let OpParams::Pocket { clearance_z, top_z, bottom_z, .. } = &mut p {
            *clearance_z = crate::operation::Height::fixed(35.0);
            *top_z = crate::operation::Height::fixed(20.0);
            *bottom_z = crate::operation::Height::fixed(12.0);
        }
        p
    }

    /// The digest of `p` now, and as a cache made before #7469 holds it.
    fn stamps(world: &flecs_ecs::prelude::World, tool: &str, p: &OpParams) -> (u64, u64) {
        let src = SrcRef::Stock;
        let at = |before: bool| {
            SKIP_PLUNGE_STOCK_SALT.with(|c| c.set(before));
            let s = current_stamp(world, tool, &src, p, "P", None).expect("digest").0;
            SKIP_PLUNGE_STOCK_SALT.with(|c| c.set(false));
            s
        };
        (at(false), at(true))
    }

    #[test]
    fn only_the_area_kinds_under_a_tool_that_is_not_centre_cutting_read_stale() {
        let (world, _) = world();
        // Every kind the law reads: each one is `Mode::Area` in kinds.rs.
        for kind in [
            OpType::Pocket3D,
            OpType::Pocket,
            OpType::Slot,
            OpType::Adaptive2D,
            OpType::Offset2D,
            OpType::Circular,
            OpType::TrochoidalSlot,
        ] {
            let p = kind_params(kind);
            assert!(applies(&p), "{kind:?}: the law reads this kind");
            let (now, old) = stamps(&world, NON_CC, &p);
            assert_ne!(now, old, "{kind:?}: a non-centre-cutting cache made before must read stale");
            let (now, old) = stamps(&world, CC, &p);
            assert_eq!(now, old, "{kind:?}: a centre-cutting tool keeps its stamp");
        }
        for kind in [OpType::Face, OpType::Contour, OpType::Drill] {
            let p = kind_params(kind);
            assert!(!applies(&p), "{kind:?}: another kind keeps its stamp");
            let (now, old) = stamps(&world, NON_CC, &p);
            assert_eq!(now, old, "{kind:?}: another kind keeps its stamp");
        }
    }

    #[test]
    fn a_non_centre_cutting_pocket_cache_saved_before_7469_loads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        let mut params = seed_params(OpType::Pocket.ordinal());
        if let OpParams::Pocket { clearance_z, top_z, bottom_z, stepover, stepdown, .. } = &mut params {
            *clearance_z = crate::operation::Height::fixed(35.0);
            *top_z = crate::operation::Height::fixed(20.0);
            *bottom_z = crate::operation::Height::fixed(12.0);
            *stepover = 4.0;
            *stepdown = 4.0;
        }
        h.execute(&world, CreateOperation::new(&world, "P1", NON_CC, SrcRef::Stock, params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate"));

        let e = crate::model::find_by_name(&world, "P1").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("generated stamp").0;
        SKIP_PLUNGE_STOCK_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "P1", op.setup.as_deref()).expect("old digest").0;
        SKIP_PLUNGE_STOCK_SALT.with(|c| c.set(false));
        assert_ne!(current, old, "the #7469 salt must change the Pocket stamp");

        let path = std::env::temp_dir().join(format!("camcraft-7469-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read saved project");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1, "one stamp on P1");
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load pre-#7469 project");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "P1").expect("reloaded op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale, "a saved pre-#7469 Pocket cache must read Stale");
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale Pocket cache must refuse to post");
        assert!(err.contains("P1: inputs moved since generation"), "{err}");

        History::default().execute(&back, GenerateOperation::new(&back, "P1").expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
        // The regenerated cache is current, so the stale verdict is gone
        // and the post carries no refusal. This world's pocket is the
        // class the pre-push blocker measured: a Zigzag pocket whose only
        // metal at the wall hand-off dive is the planner's own sliver, at
        // most 0.0142 mm across. The law's feed read keeps a rim margin
        // wider than that sliver (FEED_RIM_MARGIN), so the program posts.
        // A dive into metal wider than the margin is still refused: the
        // CLI fixture pin (non_cc_plunge_7469) and the sim pin
        // (reach_laws thin_stock) hold that direction, and the refusal
        // names the fault there.
        crate::posting::post_setup_unwritten(&back)
            .expect("the wall hand-off sliver is not the plunge's fault: the regenerated world posts");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_7469::write(world, tool_name, params, &mut h)"), "stamp.rs must call the #7469 salt");
    }
}
