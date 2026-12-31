//! The scoped salt of #9000. Verify now reads the open stock under a shank
//! or a holder that is wider than the cutter (law (c5)). A cache made before
//! can hold a feed that takes such a band through solid stock with a clean
//! verdict, so it reads Stale once and cannot post. Only an op whose wide
//! band can go under the top of its stock is salted: its lowest level plus
//! the height of that band over the tip is under the top. A tool with an
//! imported body is read from its flutes up. An op with no known bottom or
//! top is salted, and so is each tilted or multi-axis op with a wide band, and
//! each op with one on a round bar that its setup takes (#9920). A Drill (its cycle law reads the depth), and each kind
//! that the law does not judge, keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8959
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::model;
use crate::verify::{Cutter, Mode};

/// The height over the tip where the lowest band of `tool_name` starts whose
/// radius `which` takes against that of the cutter. The bands are those that
/// the laws read: the stated ones, and the drawn neck of the tool (#852) that
/// stands in for its shank. The cutter is the stated one, and the one that the
/// op plans with (a Face takes its widest sweep, #8826). In doubt a band
/// counts. `None`: no such band, or no such tool.
fn lowest_band(world: &World, tool_name: &str, params: &OpParams, which: fn(f64, f64) -> bool) -> Option<f64> {
    let entity = model::find_by_name(world, tool_name)?;
    let tool = model::tool_of(world, &entity)?;
    if crate::tool_body::body_of(world, &entity).is_some() {
        return Some(tool.flute_len);
    }
    let cutter = Cutter::of(&tool);
    let neck = crate::tool_cutter::neck_of(world, &entity, &tool);
    let planned = super::planned_tool(tool, params).geom().radius;
    let bands = cutter.shank_bands().into_iter().chain(cutter.holder_bands()).chain(neck.iter().map(|b| (b.above, b.r, b.len)));
    bands.filter(|b| b.2 > 0.0 && b.1 > 0.0 && (which(b.1, cutter.radius) || which(b.1, planned))).map(|b| b.0).reduce(f64::min)
}

/// How far under the stated bottom the tip goes: the run past a through
/// hole of a Bore or a Thread, as `generate` reads it. `None`: a Thread that
/// takes its pitch, and so its run, from the mill.
fn run_past_bottom(params: &OpParams) -> Option<f64> {
    match params {
        OpParams::Bore { holes, break_through, .. } if holes.iter().any(|h| h.through) => {
            Some(break_through.unwrap_or(crate::drilling::THROUGH_CLEAR))
        }
        OpParams::Thread { holes, break_through, pitch, .. } if holes.iter().any(|h| h.through) => break_through.or(*pitch),
        _ => Some(0.0),
    }
}

/// Whether the laws judge the shank and the holder of this kind on a feed. A
/// Trace and an Engrave have their own condition ([`super::stamp_9814`]).
pub(in crate::operation) fn judged(params: &OpParams) -> bool {
    !matches!(
        params.kind().info().mode,
        Mode::Undercut | Mode::Engrave | Mode::Carve | Mode::Radial | Mode::Rotary | Mode::Revolve
    ) && !matches!(params, OpParams::Drill { .. })
}

/// Whether a feed of this op can take a band that `which` picks ([`lowest_band`])
/// under the top of its stock.
pub(in crate::operation) fn enters(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams, which: fn(f64, f64) -> bool) -> bool {
    judged(params) && under_the_top(world, tool_name, setup, src, params, which)
}

/// [`enters`] for a kind that the caller knows the laws judge (#9814).
pub(in crate::operation) fn under_the_top(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams, which: fn(f64, f64) -> bool) -> bool {
    let Some(above) = lowest_band(world, tool_name, params, which) else { return false };
    // A tilted op's heights are in a different frame, and a multi-axis op
    // leans: the rim of its band dips under the height it has upright.
    if params.tilt().is_some() || params.kind().info().section == super::Section::MultiAxis {
        return true;
    }
    // `judged_top` reads the mesh of a round, and the laws its true top (#9920).
    if super::stamp_9814::on_a_carried_round(world, setup) {
        return true;
    }
    let bottom = super::resolve_params(world, setup, Some(src), params).ok().and_then(|h| h.bottom);
    match (bottom.zip(run_past_bottom(params)), super::stamp_8959::judged_top(world, setup, src)) {
        (Some((bottom, run)), Some(top)) => bottom - run + above < top,
        _ => true,
    }
}

/// Whether the tool has a shank, a neck or a holder that a law can read (#9822).
pub(in crate::operation) fn has_band(world: &World, tool_name: &str, params: &OpParams) -> bool {
    lowest_band(world, tool_name, params, |_, _| true).is_some()
}

/// Write the salt into `h` where a band wider than the cutter [`enters`] the stock.
pub(in crate::operation) fn write(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && enters(world, tool_name, setup, src, params, |band, cutter| band > cutter) {
        h.write(b"wide-band-open-stock-9000");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    pub(in crate::operation) static SKIP_WIDE_BAND_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_WIDE_BAND_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::{Height, OpType, seed_params};
    use crate::stock::StockShape;

    fn salted(world: &World, tool: &str, p: &OpParams) -> bool {
        let mut h = std::hash::DefaultHasher::new();
        write(world, tool, None, &SrcRef::Stock, p, &mut h);
        h.finish() != std::hash::DefaultHasher::new().finish()
    }

    fn slot(bottom: f64) -> OpParams {
        let mut p = seed_params(OpType::Slot.ordinal());
        if let OpParams::Slot { clearance_z, top_z, bottom_z, .. } = &mut p {
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(50.0), Height::fixed(30.0), Height::fixed(bottom));
        }
        p
    }

    /// A block 30 high. The wide band of "Wide" starts 12 over the tip.
    #[test]
    fn only_an_op_whose_wide_band_can_enter_the_stock_reads_stale() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("end mill");
        let mut wide = mill.clone();
        (wide.flute_len, wide.shank_d, wide.shank_len, wide.holder_d, wide.holder_len) = (8.0, 6.0, 4.0, 20.0, 25.0);
        let mut narrow = wide.clone();
        narrow.holder_d = 6.0;
        for (name, tool) in [("Wide", wide), ("Narrow", narrow)] {
            h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
        }
        assert!(salted(&world, "Wide", &slot(29.0)), "no stock, so no known top: stale");
        let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        assert!(salted(&world, "Wide", &slot(10.0)), "the holder ends at Z22: stale");
        assert!(!salted(&world, "Wide", &slot(18.0)), "the holder ends at the top: kept");
        assert!(!salted(&world, "Narrow", &slot(10.0)), "nothing wider than the cutter: kept");
        assert!(!salted(&world, "None", &slot(10.0)), "no such tool: kept");
        assert!(!salted(&world, "Wide", &seed_params(OpType::Drill.ordinal())), "a Drill: kept");
        // A lean dips the rim of the band under its upright height.
        let swarf = |z: f64| {
            let mut p = seed_params(OpType::Swarf.ordinal());
            if let OpParams::Swarf { clearance_z, top_z, bottom_z, .. } = &mut p {
                (*clearance_z, *top_z, *bottom_z) = (Height::fixed(50.0), Height::fixed(30.0), Height::fixed(z));
            }
            p
        };
        assert!(salted(&world, "Wide", &swarf(19.0)), "the holder ends at Z31 upright, but it leans: stale");
        assert!(!salted(&world, "Narrow", &swarf(19.0)), "nothing wider than the cutter: kept");
    }

    /// The tip of a Bore or a Thread runs past the stated bottom in a
    /// through hole, and takes the wide band down with it.
    #[test]
    fn the_run_past_a_through_hole_counts() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("end mill");
        let wide = crate::tools::Tool { flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 20.0, holder_len: 25.0, ..mill };
        h.execute(&world, AddTool::new(&world, "Wide", wide).expect("tool"));
        let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let hole = |through: bool| crate::drilling::Hole {
            xy: crate::geo2d::Point2::new(0.0, 0.0),
            radius: 5.0,
            entry_z: 30.0,
            floor_z: 18.5,
            through,
            stepped: false,
        };
        let heights = |clearance: &mut Height, top: &mut Height, bottom: &mut Option<Height>| {
            (*clearance, *top, *bottom) = (Height::fixed(50.0), Height::fixed(30.0), Some(Height::fixed(18.5)));
        };
        // The holder ends at Z 30.5 at the bottom, over the top of the stock.
        let bore = |through: bool, run: Option<f64>| {
            let mut p = seed_params(OpType::Bore.ordinal());
            if let OpParams::Bore { clearance_z, top_z, bottom_z, holes, break_through, .. } = &mut p {
                heights(clearance_z, top_z, bottom_z);
                (*holes, *break_through) = (vec![hole(through)], run);
            }
            p
        };
        assert!(!salted(&world, "Wide", &bore(false, None)), "a blind hole: kept");
        assert!(salted(&world, "Wide", &bore(true, None)), "1 mm past the bottom, the default: stale");
        assert!(!salted(&world, "Wide", &bore(true, Some(0.25))), "0.25 mm past it: kept");
        let thread = |through: bool, pitch_mm: Option<f64>| {
            let mut p = seed_params(OpType::Thread.ordinal());
            if let OpParams::Thread { clearance_z, top_z, bottom_z, holes, break_through, pitch, .. } = &mut p {
                heights(clearance_z, top_z, bottom_z);
                (*holes, *break_through, *pitch) = (vec![hole(through)], None, pitch_mm);
            }
            p
        };
        assert!(!salted(&world, "Wide", &thread(false, Some(1.5))), "a blind thread: kept");
        assert!(salted(&world, "Wide", &thread(true, Some(1.5))), "one pitch past the bottom: stale");
        assert!(!salted(&world, "Wide", &thread(true, Some(0.4))), "a fine pitch: kept");
        assert!(salted(&world, "Wide", &thread(true, None)), "the pitch of the mill: stale");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_9000::write(world, tool_name, setup, src, params, &mut h)"));
    }
}

#[cfg(test)]
#[path = "stamp_9920_tests.rs"]
mod carried_round_tests;
