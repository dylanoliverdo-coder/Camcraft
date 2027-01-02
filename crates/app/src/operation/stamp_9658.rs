//! The scoped salt of #9658. The rapid law reads now the peak that a ball or a bull nose
//! leaves between its passes (`verify::peak`). A cache made before under the stock top can
//! hold a rapid through such a peak with a clean verdict, so it reads `Stale` once and
//! cannot post before it is generated again. Each tool with a flat or a pointed end, the
//! undercut, rotary, radial and lathe modes, the operations with a law of their own, and an
//! operation wholly at or above the stock top keep their stamp: the read names nothing there.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9318
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::model;
use crate::tools::ToolKind;
use crate::verify::Mode;

/// The kinds that `generate` judges by a law of their own.
fn own_law(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::Probe { .. }
            | OpParams::PlasmaProfile(_)
            | OpParams::WaterjetProfile(_)
            | OpParams::LaserProfile(_)
            | OpParams::CenterPunch(_)
            | OpParams::WireContour(_)
            | OpParams::SinkerBurn(_)
            | OpParams::SinkerSideBurn(_)
    )
}

/// Whether this op's rapid/rest verdict can change under #9658.
fn applies(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    let round_end = model::find_by_name(world, tool_name)
        .and_then(|e| model::tool_of(world, &e))
        .is_some_and(|t| t.kind == ToolKind::BallNose || t.corner_r > 0.0);
    if !round_end || matches!(params.kind().info().mode, Mode::Radial | Mode::Rotary | Mode::Revolve | Mode::Undercut) || own_law(params) {
        return false;
    }
    let excess = super::material::judged_excess(world, setup, src).max(0.0);
    !super::stamp_9001::lowest_and_top(world, setup, src, params).is_some_and(|(low, top)| low - excess >= top)
}

/// Write the #9658 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(
    world: &World,
    tool_name: &str,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    h: &mut std::hash::DefaultHasher,
) {
    if !skip_salt() && applies(world, tool_name, setup, src, params) {
        h.write(b"round-end-peak-9658");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the #9658 salt did.
    pub(in crate::operation) static SKIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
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
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
    use crate::operation::{Height, OpStatus, OpType, current_stamp, seed_params, status_of};
    use crate::schema::Location;
    use crate::stock::StockShape;
    use crate::tools::Tool;

    fn world(h: &mut History) -> World {
        let world = crate::world::new_world();
        let base = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1200-2FL").map(|(_, t)| t).expect("base tool");
        let full_bull = Tool { kind: ToolKind::BullNose, diameter: 10.0, corner_r: 5.0, shank_d: 10.0, ..base.clone() };
        let flat = Tool { kind: ToolKind::EndMill, diameter: 10.0, corner_r: 0.0, shank_d: 10.0, ..base };
        h.execute(&world, AddTool::new(&world, "BULL5", full_bull).expect("bull"));
        h.execute(&world, AddTool::new(&world, "FLAT10", flat).expect("flat"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 }, Location::default()).expect("stock"));
        world
    }

    fn as_before<T>(f: impl FnOnce() -> T) -> T {
        SKIP_SALT.with(|c| c.set(true));
        let out = f();
        SKIP_SALT.with(|c| c.set(false));
        out
    }

    fn circular(top: f64, bottom: f64, retract: f64) -> OpParams {
        let mut p = seed_params(OpType::Circular.ordinal());
        if let OpParams::Circular { radius, stepover, stepdown, clearance_z, retract_z, top_z, bottom_z, .. } = &mut p {
            (*radius, *stepover, *stepdown) = (12.0, 4.0, 1.5);
            (*clearance_z, *retract_z) = (Height::fixed(20.0), Some(Height::fixed(retract)));
            (*top_z, *bottom_z) = (Height::fixed(top), Height::fixed(bottom));
        }
        p
    }

    #[test]
    fn only_a_round_end_under_the_stock_top_moves_its_stamp() {
        let w = world(&mut History::default());
        let p = circular(7.0, 4.0, 7.2);
        let bull_now = current_stamp(&w, "BULL5", &SrcRef::Stock, &p, "C1", None).expect("bull");
        let bull_old = as_before(|| current_stamp(&w, "BULL5", &SrcRef::Stock, &p, "C1", None).expect("bull old"));
        assert_ne!(bull_now, bull_old, "full-radius bull under stock top must move its stamp");

        let flat_now = current_stamp(&w, "FLAT10", &SrcRef::Stock, &p, "C1", None).expect("flat");
        let flat_old = as_before(|| current_stamp(&w, "FLAT10", &SrcRef::Stock, &p, "C1", None).expect("flat old"));
        assert_eq!(flat_now, flat_old, "a flat end leaves no peak and keeps its stamp");

        let undercut = seed_params(OpType::SlotUndercut.ordinal());
        assert_eq!(undercut.kind().info().mode, Mode::Undercut);
        let under_now = current_stamp(&w, "BULL5", &SrcRef::Stock, &undercut, "C1", None);
        let under_old = as_before(|| current_stamp(&w, "BULL5", &SrcRef::Stock, &undercut, "C1", None));
        assert!(under_now.is_some() && under_now == under_old, "no cut clears stock in the undercut law");

        let above = circular(12.0, 11.0, 13.0);
        let above_now = current_stamp(&w, "BULL5", &SrcRef::Stock, &above, "C1", None).expect("above");
        let above_old = as_before(|| current_stamp(&w, "BULL5", &SrcRef::Stock, &above, "C1", None).expect("above old"));
        assert_eq!(above_now, above_old, "operation wholly above stock top keeps its stamp");
    }

    #[test]
    fn a_saved_pre_9658_bull_nose_cache_reads_stale_and_cannot_post() {
        let mut h = History::default();
        let w = world(&mut h);
        h.execute(&w, CreateOperation::new(&w, "C1", "BULL5", SrcRef::Stock, circular(7.0, 4.0, 7.2)).expect("create"));
        h.execute(&w, GenerateOperation::new(&w, "C1").expect("generate"));
        let e = model::find_by_name(&w, "C1").expect("op");
        let op = model::operation_of(&w, &e).expect("op");
        let current = op.stamp.expect("stamp").0;
        let old = as_before(|| {
            current_stamp(&w, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref()).expect("old")
        })
        .0;
        assert_ne!(current, old);

        let path = std::env::temp_dir().join(format!("camcraft-9658-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&w, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1);
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite");

        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load");
        let _ = std::fs::remove_file(&path);
        let e = model::find_by_name(&back, "C1").expect("op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale);
        let err = crate::posting::post_setup_unwritten(&back).expect_err("pre-#9658 cache must not post");
        assert!(err.contains("C1") && err.contains("regenerate"), "{err}");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_9658::write(world, tool_name, setup, src, params, &mut h)"), "stamp_full must call stamp_9658");
    }
}
