//! The scoped salt of #8692: #8625 re-budgeted the adaptive channel check
//! (the average half-width of a pocket), so a level that fell back to
//! Offset rings under the old budget can now get the adaptive plan. A
//! saved rings path of a kind that reaches this planner is then not what
//! today's program posts, and the stamp had no term for the choice: it
//! read Ok once. The choice depends on the geometry, so no input subset
//! bounds it: the salt covers the forms that reach the planner - 2D
//! Adaptive under the Spiral method without rest machining (the
//! Trochoidal method plans with `adaptive_troch` and rest machining
//! with `rest_adaptive_previous`, and neither calls the planner), and
//! the 3D roughing family (Pocket3D, MultiAxisRough, RotaryOffset)
//! under the Adaptive strategy, Pocket3D not with the shell on (its
//! levels return the rings before the planner). A 2D Pocket is not in
//! the set: #1517 retired its Adaptive strategy, and a document that
//! holds the retired combination migrates to 2D Adaptive on load, as
//! Spiral without rest, which the salt covers. The strategies and the
//! forms that never call the planner keep their stamps.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8181 / #8137 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::{AdaptiveMethod, PocketStrategy};

/// Whether this op's plan can have changed: the forms that reach the
/// adaptive planner whose channel budget #8625 moved. 2D Adaptive
/// reaches it as the Spiral method without rest machining: the
/// Trochoidal method plans with `adaptive_troch` and rest machining
/// with `rest_adaptive_previous` (`operation::generate`), and neither
/// calls the planner. The 3D family reaches it only under the Adaptive
/// strategy - `machining3d`'s `plan_level` returns the ring level for
/// any other strategy before it calls the planner - and a Pocket3D
/// level with the shell on returns its rings there too, so those keep
/// their stamp. A 2D Pocket never reaches it: #1517 retired its
/// Adaptive strategy (the create and edit doors refuse the combination,
/// and a document saved before v69 migrates to 2D Adaptive on load, as
/// Spiral without rest, which the salt covers), and its other
/// strategies never call the planner.
fn applies(params: &OpParams) -> bool {
    match params {
        OpParams::Adaptive2D { method, rest, .. } => {
            matches!(method, AdaptiveMethod::Spiral) && rest.is_none()
        }
        OpParams::Pocket3D { strategy, shell, .. } => *strategy == PocketStrategy::Adaptive && !*shell,
        OpParams::MultiAxisRough { strategy, .. } | OpParams::RotaryOffset { strategy, .. } => {
            *strategy == PocketStrategy::Adaptive
        }
        _ => false,
    }
}

/// Write the #8692 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(params) {
        h.write(b"adaptive-channel-budget-8692");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_ADAPTIVE_CHANNEL_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_ADAPTIVE_CHANNEL_SALT.with(std::cell::Cell::get)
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
    use crate::machining2d::{RestParams, RestSource};
    use crate::operation::{OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;
    use crate::tools::catalog;

    const TOOL: &str = "EM-1000-4FL";
    /// The catalog ball the two ball-only kinds cut with: their table
    /// entry is `tk::BALL` alone (kinds.rs), so the create door refuses
    /// the flat mill for them by name (tool_gate).
    const BALL: &str = "BN-0600";

    /// A world with the tool and the stock, and the op `A1` of `params`.
    /// The op carries the tool its kind's family accepts: the flat mill
    /// for the 2D kinds and the 3D Pocket, the catalog ball for
    /// Multi-Axis Rough and Rotary Offset.
    fn world(params: &OpParams) -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let stock = StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = match params.kind() {
            OpType::MultiAxisRough | OpType::RotaryOffset => BALL,
            _ => TOOL,
        };
        let def = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, tool, def).expect("tool"));
        let src = SrcRef::Entity("part".into());
        h.execute(&world, CreateOperation::new(&world, "A1", tool, src, params.clone()).expect("create"));
        (world, h)
    }

    /// The stamp of `A1` now, and as a build before the salt wrote it.
    fn stamps(world: &flecs_ecs::prelude::World) -> (u64, u64) {
        let e = crate::model::find_by_name(world, "A1").expect("A1");
        let op = crate::model::operation_of(world, &e).expect("operation");
        let read = || current_stamp(world, &op.tool, &op.src, &op.params, "A1", op.setup.as_deref()).expect("stamp").0;
        let now = read();
        SKIP_ADAPTIVE_CHANNEL_SALT.with(|c| c.set(true));
        let before = read();
        SKIP_ADAPTIVE_CHANNEL_SALT.with(|c| c.set(false));
        (now, before)
    }

    fn set_strategy(p: &mut OpParams, strategy: PocketStrategy) {
        match p {
            OpParams::Pocket { strategy: s, .. }
            | OpParams::Pocket3D { strategy: s, .. }
            | OpParams::MultiAxisRough { strategy: s, .. }
            | OpParams::RotaryOffset { strategy: s, .. } => *s = strategy,
            _ => unreachable!(),
        }
    }

    #[test]
    fn only_the_kinds_that_reach_the_planner_move_their_stamp() {
        // 2D Adaptive as the Spiral method without rest is the form
        // that plans through the channel-budget planner: it is covered.
        let (now, before) = stamps(&world(&seed_params(OpType::Adaptive2D.ordinal())).0);
        assert_ne!(now, before, "2D Adaptive: the kind is covered");
        // The Trochoidal method plans with `adaptive_troch`, which does
        // not call the planner: its stamp is kept.
        let mut p = seed_params(OpType::Adaptive2D.ordinal());
        if let OpParams::Adaptive2D { method, .. } = &mut p {
            *method = AdaptiveMethod::Trochoidal;
        }
        let (now, before) = stamps(&world(&p).0);
        assert_eq!(now, before, "2D Adaptive Trochoidal: never calls the planner, kept");
        // Rest machining plans with `rest_adaptive_previous`: kept too.
        let mut p = seed_params(OpType::Adaptive2D.ordinal());
        if let OpParams::Adaptive2D { rest, .. } = &mut p {
            *rest = Some(RestParams {
                source: RestSource::PreviousOperations,
                previous_tool_diameter: 16.0,
                previous_corner_radius: 0.0,
                previous_stock_to_leave: 0.0,
                allowance: 0.0,
            });
        }
        let (now, before) = stamps(&world(&p).0);
        assert_eq!(now, before, "2D Adaptive with rest: never calls the planner, kept");
        // The planner kinds move under the Adaptive strategy only.
        for kind in [OpType::Pocket3D, OpType::MultiAxisRough, OpType::RotaryOffset] {
            let mut p = seed_params(kind.ordinal());
            set_strategy(&mut p, PocketStrategy::Adaptive);
            let (now, before) = stamps(&world(&p).0);
            assert_ne!(now, before, "{kind:?} Adaptive: the planner kind moves");
            let mut p = seed_params(kind.ordinal());
            set_strategy(&mut p, PocketStrategy::OffsetRings);
            let (now, before) = stamps(&world(&p).0);
            assert_eq!(now, before, "{kind:?} OffsetRings: never calls the planner, kept");
        }
        // A Pocket3D level with the shell on returns its rings before
        // the planner: its stamp is kept.
        let mut p = seed_params(OpType::Pocket3D.ordinal());
        set_strategy(&mut p, PocketStrategy::Adaptive);
        if let OpParams::Pocket3D { shell, .. } = &mut p {
            *shell = true;
        }
        let (now, before) = stamps(&world(&p).0);
        assert_eq!(now, before, "Pocket3D Adaptive with the shell on: rings before the planner, kept");
        // A kind that never reaches the planner keeps its stamp. A 2D
        // Pocket is one now: #1517 retired its Adaptive strategy (the
        // create door refuses the combination, and a document saved
        // before v69 migrates to 2D Adaptive on load), so the Offset
        // rings and the other strategies are all it can hold.
        let mut p = seed_params(OpType::Pocket.ordinal());
        set_strategy(&mut p, PocketStrategy::OffsetRings);
        let (now, before) = stamps(&world(&p).0);
        assert_eq!(now, before, "Pocket: the planner strategy is retired, kept");
        // The seeded 4 mm slot refuses the 10 mm mill at the slot gate
        // (the tool must fit the width); the width is no part of what
        // this arm pins - the stamp is kept - so widen it past the tool,
        // the room the trochoidal seed states for a 10 mm cutter.
        let mut p = seed_params(OpType::Slot.ordinal());
        if let OpParams::Slot { width, .. } = &mut p {
            *width = 16.0;
        }
        let (now, before) = stamps(&world(&p).0);
        assert_eq!(now, before, "another kind: kept");
    }

    #[test]
    fn a_cache_saved_before_the_salt_reads_stale_and_does_not_post() {
        // The issue's shape: a saved Offset rings path of a planner kind
        // (the plan #8625's channel budget no longer chooses) reads Stale
        // once, and the post refuses it until the op is generated again.
        let (world, mut h) = world(&seed_params(OpType::Adaptive2D.ordinal()));
        h.execute(&world, GenerateOperation::new(&world, "A1").expect("generate"));
        let (now, before) = stamps(&world);
        let path = std::env::temp_dir().join(format!("camcraft-8692-{}.camproj", std::process::id()));
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read");
        let stamp = format!("\"stamp\": {now}");
        assert_eq!(text.matches(&stamp).count(), 1, "the file holds the stamp one time");
        let status = |text: &str| {
            std::fs::write(&path, text).expect("write");
            let back = crate::world::new_world();
            crate::project::load(&back, &path).expect("load");
            let e = crate::model::find_by_name(&back, "A1").expect("A1");
            (status_of(&back, &e), back)
        };
        assert_ne!(status(&text).0, OpStatus::Stale, "control: a cache of this build is current");
        let (old, back) = status(&text.replace(&stamp, &format!("\"stamp\": {before}")));
        let _ = std::fs::remove_file(&path);
        assert_eq!(old, OpStatus::Stale);
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale path does not post");
        assert!(err.contains("A1: inputs moved since generation"), "{err}");
    }
}
