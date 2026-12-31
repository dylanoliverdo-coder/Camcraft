//! The folded-group lines of the kinds on the operation page after the 2D
//! Adaptive (flow slices 17 and 18): the Tool, Geometry and Heights lines
//! read the fields that these kinds share; Passes and the rest are each
//! kind's own. Pure; the tests read it.
//!
//! Provenance: our own code; no vendor material involved.

use camcraft_app::cl::ThreadHand;
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::machining2d::{BoreStrategy, PocketStrategy};
use camcraft_app::operation::{Height, OpParams, Tilt};
use camcraft_app::units;

use crate::state::State;

use super::{DOT, program_z, source_text, tool_line};

/// The feed of a draft of these kinds.
fn feed_of(p: &OpParams) -> Option<f64> {
    match p {
        OpParams::Finish3D { feed, .. }
        | OpParams::Slot { feed, .. }
        | OpParams::Circular { feed, .. }
        | OpParams::Bore { feed, .. }
        | OpParams::Thread { feed, .. }
        | OpParams::Pocket3D { feed, .. }
        | OpParams::Chamfer2D { feed, .. }
        | OpParams::Deburr { feed, .. }
        | OpParams::Trace { feed, .. }
        | OpParams::Engrave { feed, .. }
        | OpParams::VCarve { feed, .. }
        | OpParams::Offset2D { feed, .. }
        | OpParams::TrochoidalSlot { feed, .. } => Some(*feed),
        OpParams::SlotUndercut(o) => Some(o.feed),
        _ => None,
    }
}

/// Where a draft of these kinds stops.
enum Bottom<'a> {
    At(&'a Height),
    /// A hole kind with no override: each hole's own floor.
    HoleFloors,
    /// A kind whose depth follows from other values (the chamfer's).
    Derived(&'static str),
}

/// The clearance, the top and the bottom of a draft of these kinds, its
/// tilted plane, and the word for its top (a hole's is the feed height).
type Heights<'a> = (&'a Height, (&'static str, &'a Height), Bottom<'a>, Option<Tilt>);

fn heights_of(p: &OpParams) -> Option<Heights<'_>> {
    let at = Bottom::At;
    match p {
        OpParams::Finish3D { clearance_z, top_z, bottom_z, .. } | OpParams::Pocket3D { clearance_z, top_z, bottom_z, .. } => {
            Some((clearance_z, ("Top", top_z), at(bottom_z), None))
        }
        OpParams::Deburr { clearance_z, top_z, bottom_z, .. } => Some((clearance_z, ("Window top", top_z), at(bottom_z), None)),
        OpParams::Slot { clearance_z, top_z, bottom_z, tilt, .. }
        | OpParams::Circular { clearance_z, top_z, bottom_z, tilt, .. }
        | OpParams::Trace { clearance_z, top_z, bottom_z, tilt, .. }
        | OpParams::Engrave { clearance_z, top_z, bottom_z, tilt, .. }
        | OpParams::VCarve { clearance_z, top_z, bottom_z, tilt, .. }
        | OpParams::Offset2D { clearance_z, top_z, bottom_z, tilt, .. } => Some((clearance_z, ("Top", top_z), at(bottom_z), *tilt)),
        OpParams::TrochoidalSlot { clearance_z, top_z, bottom_z, .. } => Some((clearance_z, ("Top", top_z), at(bottom_z), None)),
        OpParams::SlotUndercut(o) => Some((&o.clearance_z, ("Top", &o.top_z), at(&o.bottom_z), None)),
        OpParams::Chamfer2D { clearance_z, top_z, tilt, .. } => {
            Some((clearance_z, ("Top", top_z), Bottom::Derived("depth from the width and the angle"), *tilt))
        }
        OpParams::Bore { clearance_z, top_z, bottom_z, .. } | OpParams::Thread { clearance_z, top_z, bottom_z, .. } => {
            Some((clearance_z, ("Feed height", top_z), bottom_z.as_ref().map_or(Bottom::HoleFloors, at), None))
        }
        _ => None,
    }
}

/// The milling direction of a draft that has one.
fn climb_of(p: &OpParams) -> Option<bool> {
    match p {
        OpParams::Finish3D { climb, .. }
        | OpParams::Slot { climb, .. }
        | OpParams::Circular { climb, .. }
        | OpParams::Bore { climb, .. }
        | OpParams::Thread { climb, .. }
        | OpParams::Pocket3D { climb, .. }
        | OpParams::Chamfer2D { climb, .. }
        | OpParams::Trace { climb, .. }
        | OpParams::Engrave { climb, .. }
        | OpParams::Offset2D { climb, .. }
        | OpParams::TrochoidalSlot { climb, .. } => Some(*climb),
        OpParams::SlotUndercut(o) => Some(o.climb),
        _ => None,
    }
}

/// What a new operation of the kind cuts with no pick.
fn default_source(p: &OpParams) -> &'static str {
    match p {
        OpParams::Finish3D { .. } => "whole model (default)",
        OpParams::Slot { .. } => "typed ends A and B",
        OpParams::Circular { .. } => "typed circle",
        OpParams::TrochoidalSlot { .. } | OpParams::SlotUndercut(_) => "typed ends A and B",
        OpParams::Offset2D { .. } => "whole stock (default)",
        OpParams::Pocket3D { .. } => "whole model (default)",
        OpParams::Deburr { .. } => "every exposed edge (default)",
        _ => "no picks",
    }
}

/// The tool, the feed and the coolant.
pub(in super::super) fn tool(state: &State) -> String {
    feed_of(&state.op_ui.params).map_or_else(String::new, |f| tool_line(state, f))
}

/// What the operation cuts, and its direction where it has one.
pub(in super::super) fn geometry(state: &State) -> String {
    let p = &state.op_ui.params;
    let src = match p {
        OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => match holes.len() {
            0 => "no holes".to_owned(),
            1 => "1 hole".to_owned(),
            n => format!("{n} holes"),
        },
        OpParams::Chamfer2D { width, angle_deg, .. } => {
            format!("{}{DOT}width {}{DOT}{angle_deg:.1}\u{b0}", source_text(state, default_source(p)), units::len(*width, state.units(), 3))
        }
        OpParams::Deburr { width, .. } => format!("{}{DOT}break {}", source_text(state, default_source(p)), units::len(*width, state.units(), 3)),
        _ => source_text(state, default_source(p)),
    };
    match climb_of(p) {
        Some(true) => format!("{src}{DOT}Climb"),
        Some(false) => format!("{src}{DOT}Conventional"),
        None => src,
    }
}

/// The heights as program Z.
pub(in super::super) fn heights(state: &State) -> String {
    let Some((clearance, (word, top), bottom, tilt)) = heights_of(&state.op_ui.params) else { return String::new() };
    let tail = match bottom {
        Bottom::At(b) => return program_z(state, tilt, &[("Clearance", clearance), (word, top), ("Bottom", b)]),
        Bottom::HoleFloors => "to each hole's floor",
        Bottom::Derived(why) => why,
    };
    format!("{}{DOT}{tail}", program_z(state, tilt, &[("Clearance", clearance), (word, top)]))
}

/// The entry into material, and the start: automatic until picked.
pub(in super::super) fn leads(state: &State) -> String {
    let (entry, picked) = match &state.op_ui.params {
        OpParams::Slot { entry, picks, .. } | OpParams::Circular { entry, picks, .. } => (*entry, !picks.start.is_empty()),
        OpParams::Bore { entry, picks, .. } => (*entry, !picks.start.is_empty()),
        OpParams::Pocket3D { entry, picks, .. } | OpParams::Offset2D { entry, picks, .. } => (*entry, !picks.start.is_empty()),
        OpParams::TrochoidalSlot { picks, .. } => {
            let start = if picks.path.start.is_empty() { "the end nearest the last cut" } else { "picked" };
            return format!("loops along the slot{DOT}start {start}");
        }
        _ => return String::new(),
    };
    let start = if picked { "picked" } else { "automatic" };
    format!("{} entry{DOT}start {start}", super::super::super::lead_page::entry_name(entry))
}

/// The Slot's width, its stepover, the depth per pass and the stock it
/// leaves.
pub(in super::super) fn slot_passes(state: &State) -> String {
    let OpParams::Slot { width, stepover, stepdown, stock_to_leave, .. } = &state.op_ui.params else { return String::new() };
    let len = |v: f64| units::len(v, state.units(), 3);
    format!("width {}{DOT}stepover {}{DOT}depth {}{DOT}leave {}", len(*width), len(*stepover), len(*stepdown), len(*stock_to_leave))
}

/// The Circular's stepover, the depth per pass, the stock it leaves, and
/// the vault.
pub(in super::super) fn circular_passes(state: &State) -> String {
    let OpParams::Circular { stepover, stepdown, stock_to_leave, vault, .. } = &state.op_ui.params else { return String::new() };
    let len = |v: f64| units::len(v, state.units(), 3);
    let vault = if *vault { format!("{DOT}dome floor") } else { String::new() };
    format!("stepover {}{DOT}depth {}{DOT}leave {}{vault}", len(*stepover), len(*stepdown), len(*stock_to_leave))
}

/// The Bore's strategy, the stock it leaves and its tolerance.
pub(in super::super) fn bore_passes(state: &State) -> String {
    let OpParams::Bore { strategy, stock_to_leave, tolerance, .. } = &state.op_ui.params else { return String::new() };
    let len = |v: f64| units::len(v, state.units(), 3);
    let name = match strategy {
        BoreStrategy::Rings => "Rings",
        BoreStrategy::Helical { spring_pass: false } => "Helical",
        BoreStrategy::Helical { spring_pass: true } => "Helical, spring pass",
    };
    format!("{name}{DOT}leave {}{DOT}tol {}", len(*stock_to_leave), len(*tolerance))
}

/// The Thread's pitch, its hand and the infeed per pass.
pub(in super::super) fn thread_passes(state: &State) -> String {
    let OpParams::Thread { pitch, hand, infeed, external, .. } = &state.op_ui.params else { return String::new() };
    let len = |v: f64| units::len(v, state.units(), 3);
    let pitch = pitch.map_or_else(|| "pitch from the tool".to_owned(), |p| format!("pitch {}", len(p)));
    let hand = if matches!(hand, ThreadHand::Left) { "left hand" } else { "right hand" };
    let side = if *external { "external" } else { "internal" };
    format!("{side}{DOT}{pitch}{DOT}{hand}{DOT}infeed {}", len(*infeed))
}

/// The 3D Pocket's strategy, its step, the depth per pass and the stock it
/// leaves.
pub(in super::super) fn pocket3d_passes(state: &State) -> String {
    let OpParams::Pocket3D { strategy, stepover, optimal_load, stepdown, stock_to_leave, .. } = &state.op_ui.params else { return String::new() };
    let len = |v: f64| units::len(v, state.units(), 3);
    let step = if strategy.steps_by_load() { format!("load {:.0} %", optimal_load * 100.0) } else { format!("stepover {}", len(*stepover)) };
    let name = match strategy {
        PocketStrategy::Zigzag => "Zigzag",
        PocketStrategy::Waterline => "Waterline",
        PocketStrategy::Adaptive => "Adaptive",
        PocketStrategy::Auto => "Auto",
        PocketStrategy::OffsetRings => "Offset rings",
    };
    format!("{name}{DOT}{step}{DOT}depth {}{DOT}leave {}", len(*stepdown), len(*stock_to_leave))
}

/// The 2D Offset's stepover, the depth per pass and the stock it leaves.
pub(in super::super) fn offset_passes(state: &State) -> String {
    let OpParams::Offset2D { stepover, stepdown, stock_to_leave, .. } = &state.op_ui.params else { return String::new() };
    let len = |v: f64| units::len(v, state.units(), 3);
    format!("stepover {}{DOT}depth {}{DOT}leave {}", len(*stepover), len(*stepdown), len(*stock_to_leave))
}

/// The Trochoidal slot's forward step, its engagement limit and the depth
/// per pass.
pub(in super::super) fn trochoid_passes(state: &State) -> String {
    let OpParams::TrochoidalSlot { step, max_engagement, stepdown, stock_to_leave, .. } = &state.op_ui.params else { return String::new() };
    let len = |v: f64| units::len(v, state.units(), 3);
    format!("step {}{DOT}engagement {max_engagement:.0}\u{b0}{DOT}depth {}{DOT}leave {}", len(*step), len(*stepdown), len(*stock_to_leave))
}

/// The Slot undercut's widening step and its width.
pub(in super::super) fn undercut_passes(state: &State) -> String {
    let OpParams::SlotUndercut(o) = &state.op_ui.params else { return String::new() };
    let len = |v: f64| units::len(v, state.units(), 3);
    format!("stepover {}{DOT}width {}", len(o.stepover), len(o.width))
}

/// The V-Carve's floor clearing.
pub(in super::super) fn vcarve_passes(state: &State) -> String {
    let OpParams::VCarve { flat_clear, flat_stepover, .. } = &state.op_ui.params else { return String::new() };
    if *flat_clear { format!("flat clearing{DOT}floor stepover {}", units::len(*flat_stepover, state.units(), 3)) } else { "no flat clearing".to_owned() }
}

/// The 3D Finish's pattern, its cusp height and its stepover.
pub(in super::super) fn finish3d_passes(state: &State) -> String {
    let OpParams::Finish3D { pattern, tolerance, stepover, stepdown, .. } = &state.op_ui.params else { return String::new() };
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    let name = super::super::super::mill3d_page::pattern_row::name(*pattern);
    let step = match (pattern, stepover) {
        (FinishPattern::Waterline, _) => stepdown.map_or_else(|| "levels from the cusp".to_owned(), |d| format!("levels of {}", len(d))),
        (_, Some(s)) => format!("stepover {}", len(*s)),
        (_, None) => "stepover automatic".to_owned(),
    };
    format!("{name}{DOT}cusp {}{DOT}{step}", len(*tolerance))
}

/// The 3D Finish's chord tolerance.
pub(in super::super) fn finish3d_accuracy(state: &State) -> String {
    let OpParams::Finish3D { chord_tolerance, pattern, .. } = &state.op_ui.params else { return String::new() };
    if !super::super::super::mill3d_page::pattern_row::fits_chords(*pattern) {
        return "no tolerance for this pattern".to_owned();
    }
    let u = state.units();
    match chord_tolerance {
        Some(t) => format!("tolerance {}", units::len(*t, u, 4)),
        None => "tolerance automatic".to_owned(),
    }
}
