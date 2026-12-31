//! The scoped salt of #9441: every area kind (the law (d4) reads the
//! ones whose `Mode::Area` marks them - Pocket3D, Pocket, Slot,
//! Adaptive2D, Offset2D, Circular, TrochoidalSlot) under a tool that is
//! not centre-cutting, in a setup that stands on no declared stock, now
//! reads the part's own facets as the metal above Top of Part, and a
//! straight feed plunge into that metal is refused by name instead of
//! posting silently. A cache made before with such a tool and setup
//! reads Stale once. A posed tilted operation whose reading can hold
//! back also salts the digest of the operations-ahead chain (absent
//! while nothing ahead cuts): the held-back reading reads the part's
//! own facets with no grid to acquit against, so deleting the
//! operation ahead must leave the cache Stale. A centre-cutting tool,
//! a setup that declares stock (its own, or the carried origin's), and
//! every other kind keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #7469 pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::model;

/// Whether the #9441 reading can move this operation's verdict: one of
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

/// Whether the setup stands on a declared stock - its own, or the
/// carried origin's when it reads `StockSource::FromPrevious`. An
/// un-edited datum clone (`CopiedStock`) or no stock entity at all is
/// no declared stock: that is the #9441 case, the one the part facets
/// answer.
fn declared_stock(world: &World, setup: Option<&str>) -> bool {
    crate::setup_stock::effective_stock_entity(world, setup)
        .is_some_and(|e| !e.entity_view(world).has(crate::schema::CopiedStock))
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9441): digest as a document saved before the salt did.
    static SKIP_NO_STOCK_PART_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_NO_STOCK_PART_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

/// Write the #9441 salt into `h` where the law moved, and - for a posed
/// operation the reading can hold back - the digest of the
/// operations-ahead chain that the held-back reading now depends on.
pub(in crate::operation) fn write(world: &World, op_name: &str, tool_name: &str, setup: Option<&str>, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if skip_salt() || !applies(params) || declared_stock(world, setup) {
        return;
    }
    let not_centre_cutting = model::find_by_name(world, tool_name)
        .and_then(|e| model::tool_of(world, &e))
        .is_some_and(|t| !t.center_cutting);
    if not_centre_cutting {
        h.write(b"no-stock-part-facets-9441");
        // #9441 review (PR #9475): a posed operation that reads no prior
        // (`reads_prior` false - a tilted area kind other than Pocket3D
        // or Drill) digests no ahead term of its own: the R term falls
        // to the carried digest, and that is None in a chain that
        // crosses no setup. The reading now holds back on a program
        // ahead (`doubted`), so the verdict depends on that program.
        // Deleting it moves the chain digest: the operation reads Stale
        // and the post refuses until it is generated again (uma-tbob's
        // gap). Suppressing it does NOT move the stamp - the digest
        // reads the chain as planned - so the post gate is what refuses:
        // `active_program::suppressed_dependencies` walks the operations
        // ahead of each operation whose verdict reads the program ahead
        // (`reads_ahead_of_own_setup`), and names the suppressed program
        // (PR #9475 blocker). Write the chain's digest here, the term an
        // unposed operation's stamp already carries. The term is absent
        // while no operation ahead cuts (`prior_digest` gives None - the
        // inert-data law).
        if !super::drill_prior::reads_prior(params)
            && let Some(digest) = crate::rest::ahead::stepdown_digest(world, op_name, setup, params)
        {
            h.write(b"9441-ahead");
            h.write_u64(digest);
        }
    }
}

/// Whether this operation's verdict reads the program ahead in its own
/// setup: the structural conditions of [`write`]'s ahead term - an area
/// kind, no declared stock, a tool that is not centre-cutting, an
/// operation that reads no prior grid (`reads_prior` false). The post
/// gate asks this per operation (PR #9475 blocker): suppressing the
/// program ahead does not move the stamp, so the gate is what refuses
/// the job - and it may name the suppressed program only for an
/// operation whose verdict reads it. The test seam (`skip_salt`) is not
/// here: the reading fires on every generation that meets the
/// conditions, also a document whose stamp was made before the salt,
/// and the gate mirrors the reading, not the stamp. The digest
/// condition of [`write`] adds nothing: when no operation ahead cuts,
/// `crate::rest::suppressed_cuts_ahead` names nothing either (it
/// filters the chain it walks), and a program added ahead after
/// generation moves the stamp itself (the chain digest), so the
/// operation reads Stale before the gate sees it.
pub(crate) fn reads_ahead_of_own_setup(world: &World, tool_name: &str, setup: Option<&str>, params: &OpParams) -> bool {
    applies(params)
        && !declared_stock(world, setup)
        && !super::drill_prior::reads_prior(params)
        && model::find_by_name(world, tool_name)
            .and_then(|e| model::tool_of(world, &e))
            .is_some_and(|t| !t.center_cutting)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
    use crate::operation::{OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;
    use crate::tools::{catalog, Tool};

    /// The issue's own tool, marked not centre-cutting (a catalog
    /// EM-0600-4FL with the flag flipped), and the catalog tool as it
    /// ships. A 25 mm router surfacing mill does not fit the issue's
    /// 30 x 22 block; the 6 mm EM does.
    const NON_CC: &str = "P9441-NC";
    const CC: &str = "EM-0600-4FL";

    /// The #9441 world: the issue's block, the tool that is not
    /// centre-cutting, the catalog tool. No stock declared.
    fn world_no_stock() -> flecs_ecs::prelude::World {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(
            &world,
            ImportModel::from_mesh(
                "part",
                crate::geometry::cube(crate::geometry::Point3::new(-15.0, -11.0, 10.0), crate::geometry::Point3::new(15.0, 11.0, 25.0)),
            ),
        );
        let em = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, NON_CC, Tool { center_cutting: false, ..em(CC) }).expect("tool"));
        h.execute(&world, AddTool::new(&world, CC, em(CC)).expect("tool"));
        let _ = h;
        world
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

    /// The digest of `p` now, and as a cache made before #9441 holds it.
    /// The source is the part entity: with no stock declared, `SrcRef::Stock`
    /// digests to no stamp at all, and the part is what the #9441 reading
    /// reads in this world.
    fn stamps(world: &flecs_ecs::prelude::World, tool: &str, p: &OpParams) -> (u64, u64) {
        let src = SrcRef::Entity("part".into());
        let at = |before: bool| {
            SKIP_NO_STOCK_PART_SALT.with(|c| c.set(before));
            let s = current_stamp(world, tool, &src, p, "P", None).expect("digest").0;
            SKIP_NO_STOCK_PART_SALT.with(|c| c.set(false));
            s
        };
        (at(false), at(true))
    }

    #[test]
    fn only_the_area_kinds_under_a_tool_that_is_not_centre_cutting_with_no_declared_stock_read_stale() {
        let world = world_no_stock();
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
    fn a_setup_that_declares_stock_keeps_its_stamp() {
        let world = world_no_stock();
        let mut h = History::default();
        let stock = StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let p = kind_params(OpType::Pocket);
        let (now, old) = stamps(&world, NON_CC, &p);
        assert_eq!(now, old, "a declared stock reads its own stock, not the part facets: the stamp stays");
    }

    #[test]
    fn a_non_centre_cutting_pocket_cache_saved_before_9441_loads_stale_and_refuses_to_post() {
        // The #9441 world: a part block, no stock, the tool that is not
        // centre-cutting. Top of Part at the true top: the verdict does
        // not change, the op generates and posts, and the only thing the
        // salt moves is the stamp of a cache made before it.
        let world = world_no_stock();
        let mut h = History::default();
        let mut params = seed_params(OpType::Pocket.ordinal());
        if let OpParams::Pocket { clearance_z, top_z, bottom_z, stepover, stepdown, .. } = &mut params {
            *clearance_z = crate::operation::Height::fixed(35.0);
            *top_z = crate::operation::Height::fixed(25.0);
            *bottom_z = crate::operation::Height::fixed(12.0);
            *stepover = 4.0;
            *stepdown = 4.0;
        }
        h.execute(&world, CreateOperation::new(&world, "P1", NON_CC, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate"));

        let e = crate::model::find_by_name(&world, "P1").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("generated stamp").0;
        SKIP_NO_STOCK_PART_SALT.with(|c| c.set(true));
        let old = current_stamp(&world, &op.tool, &op.src, &op.params, "P1", op.setup.as_deref()).expect("old digest").0;
        SKIP_NO_STOCK_PART_SALT.with(|c| c.set(false));
        assert_ne!(current, old, "the #9441 salt must change the Pocket stamp");

        let path = std::env::temp_dir().join(format!("camcraft-9441-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read saved project");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1, "one stamp on P1");
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load pre-#9441 project");
        let _ = std::fs::remove_file(&path);
        let e = crate::model::find_by_name(&back, "P1").expect("reloaded op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale, "a saved pre-#9441 Pocket cache must read Stale");
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale Pocket cache must refuse to post");
        assert!(err.contains("P1: inputs moved since generation"), "{err}");

        History::default().execute(&back, GenerateOperation::new(&back, "P1").expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
        crate::posting::post_setup_unwritten(&back).expect("Top of Part at the true top: the regenerated world posts");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_9441::write(world, op_name, tool_name, setup, params, &mut h)"), "stamp.rs must call the #9441 salt");
    }
}