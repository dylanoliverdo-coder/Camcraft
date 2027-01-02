//! The one-line summaries of the plan-B page's folded groups (#5502),
//! from the draft (`state.op_ui`): what a folded group would show if it
//! were open, in a few words. Pure; the tests read it.
//!
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::machining2d::{AdaptiveMethod, FaceHoles, Lead, PocketStrategy, Side};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, Tilt};
use camcraft_app::units;

use crate::state::State;

use super::super::heights_row::Reading;
use super::super::holes_page::says;

const DOT: &str = " \u{b7} ";

// The kinds after the 2D Adaptive (the 400-line law).
#[path = "summary_kinds.rs"]
pub(super) mod kinds;

/// The tool, the feed and the coolant.
pub(super) fn contour_tool(state: &State) -> String {
    let OpParams::Contour { feed, .. } = &state.op_ui.params else { return String::new() };
    tool_line(state, *feed)
}

/// The tool, `feed` and the coolant of the draft.
fn tool_line(state: &State, feed: f64) -> String {
    let u = state.units();
    let tool = if state.op_ui.tool.is_empty() { "no tool" } else { state.op_ui.tool.as_str() };
    let mut s = format!("{tool}{DOT}F {}", units::feed(feed, u));
    // The coolant is a field of the draft (slice 19): the page's, not the document's.
    s.push_str(DOT);
    s.push_str(state.op_ui.coolant.label());
    s
}

/// What the draft cuts, as the Geometry body reads it (#7528: geo_page.rs),
/// so a default source is not "no picks".
fn source_text(state: &State, default: &str) -> String {
    let ui = &state.op_ui;
    if ui.src_kind == 1 && !ui.src_name.is_empty() {
        format!("whole of '{}'", ui.src_name)
    } else if ui.src_kind != 2 {
        default.to_owned()
    } else {
        match ui.geo.len() {
            0 => "no picks".to_owned(),
            1 => "1 pick".to_owned(),
            n => format!("{n} picks"),
        }
    }
}

/// The picks, the side and the direction.
pub(super) fn contour_geometry(state: &State) -> String {
    let OpParams::Contour { side, climb, .. } = &state.op_ui.params else { return String::new() };
    let picks = source_text(state, "whole stock contour (default)");
    let side = match side {
        Side::Auto => "Auto",
        Side::Inside => "Inside",
        Side::Outside => "Outside",
    };
    let dir = if *climb { "Climb" } else { "Conventional" };
    format!("{picks}{DOT}{side}{DOT}{dir}")
}

/// `heights` as program Z, each after its word, and the reading's tail.
fn program_z(state: &State, tilt: Option<Tilt>, heights: &[(&str, &Height)]) -> String {
    let setup = model::find_by_name(&state.world, &state.op_ui.name)
        .and_then(|e| model::operation_of(&state.world, &e))
        .and_then(|o| o.setup);
    let src = state.op_ui.src();
    let (mut world_z, mut axis) = (false, false);
    let mut parts = Vec::with_capacity(heights.len());
    for (word, h) in heights {
        let (t, reading) = super::super::heights_row::summary_z(&state.world, setup.as_deref(), Some(&src), tilt, h);
        world_z |= reading == Reading::World;
        axis |= reading == Reading::Axis;
        parts.push(format!("{word} {t}"));
    }
    let tail = match (world_z, axis) {
        (true, _) => " (world Z)",
        (false, true) => " (tool axis)",
        (false, false) => "",
    };
    format!("{}{tail}", parts.join(DOT))
}

/// The heights, as a program Z.
pub(super) fn contour_heights(state: &State) -> String {
    let OpParams::Contour { clearance_z, top_z, bottom_z, tilt, .. } = &state.op_ui.params else { return String::new() };
    program_z(state, *tilt, &[("Clearance", clearance_z), ("Top", top_z), ("Bottom", bottom_z)])
}

/// The Face's tool, feed and coolant.
pub(super) fn face_tool(state: &State) -> String {
    let OpParams::Face { feed, .. } = &state.op_ui.params else { return String::new() };
    tool_line(state, *feed)
}

/// What the Face cuts, and its start and exit (automatic or picked).
pub(super) fn face_geometry(state: &State) -> String {
    let OpParams::Face { picks, .. } = &state.op_ui.params else { return String::new() };
    let word = |set: bool| if set { "picked" } else { "automatic" };
    let area = source_text(state, "whole stock top (default)");
    format!("{area}{DOT}start {}{DOT}exit {}", word(!picks.start.is_empty()), word(!picks.exit.is_empty()))
}

/// The Face's heights as program Z: the cut level, the first level when it
/// stages down, and the clearance.
pub(super) fn face_heights(state: &State) -> String {
    let OpParams::Face { clearance_z, cut_z, top_z, stepdown, tilt, .. } = &state.op_ui.params else { return String::new() };
    match top_z {
        Some(top) => program_z(state, *tilt, &[("Clearance", clearance_z), ("From", top), ("Cut", cut_z)]),
        // It stages from the top of the stock.
        None if stepdown.is_some() => format!("{}{DOT}from the stock top", program_z(state, *tilt, &[("Clearance", clearance_z), ("Cut", cut_z)])),
        None => program_z(state, *tilt, &[("Clearance", clearance_z), ("Cut", cut_z)]),
    }
}

/// The Face's stepover, its levels and the holes rule.
pub(super) fn face_passes(state: &State) -> String {
    let OpParams::Face { stepover, stepdown, holes, .. } = &state.op_ui.params else { return String::new() };
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    let levels = stepdown.map_or_else(|| "one level".to_owned(), |d| format!("levels of {}", len(d)));
    let holes = match holes {
        FaceHoles::Lift => "lift over holes",
        FaceHoles::CutAir => "cut across air",
        FaceHoles::Through => "cut through holes",
    };
    format!("stepover {}{DOT}{levels}{DOT}{holes}", len(*stepover))
}

/// The stock that stays, the tabs and the finish.
pub(super) fn contour_passes(state: &State) -> String {
    let OpParams::Contour { stock_to_leave, tab_count, finish, .. } = &state.op_ui.params else { return String::new() };
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    let tabs = match tab_count {
        0 => "no tabs".to_owned(),
        1 => "1 tab".to_owned(),
        n => format!("{n} tabs"),
    };
    let fin = if finish.is_some() { format!("{DOT}finish") } else { String::new() };
    format!("leave {}{DOT}{tabs}{fin}", len(*stock_to_leave))
}

/// The lead and the entry.
pub(super) fn contour_leads(state: &State) -> String {
    let OpParams::Contour { lead, entry, .. } = &state.op_ui.params else { return String::new() };
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    let lead = match lead {
        Lead::None => "no lead".to_owned(),
        Lead::Linear { length } => format!("Linear {}", len(*length)),
        Lead::Perpendicular { length } => format!("Perpendicular {}", len(*length)),
        Lead::Arc { radius } => format!("Arc {}", len(*radius)),
        Lead::Tangential { radius } => format!("Tangential {}", len(*radius)),
    };
    format!("{lead}{DOT}{} entry", super::super::lead_page::entry_name(*entry))
}

/// The tolerance and the cutter compensation.
pub(super) fn contour_accuracy(state: &State) -> String {
    let OpParams::Contour { tolerance, links, .. } = &state.op_ui.params else { return String::new() };
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    format!("tol {}{DOT}{}", len(*tolerance), super::super::approach_page::compensation_name(links.approach.compensation))
}

/// The Pocket's tool, feed and coolant.
pub(super) fn pocket_tool(state: &State) -> String {
    let OpParams::Pocket { feed, .. } = &state.op_ui.params else { return String::new() };
    tool_line(state, *feed)
}

/// What the Pocket clears, and its direction.
pub(super) fn pocket_geometry(state: &State) -> String {
    let OpParams::Pocket { climb, .. } = &state.op_ui.params else { return String::new() };
    let dir = if *climb { "Climb" } else { "Conventional" };
    format!("{}{DOT}{dir}", source_text(state, "whole stock (default)"))
}

/// The Pocket's heights as program Z.
pub(super) fn pocket_heights(state: &State) -> String {
    let OpParams::Pocket { clearance_z, top_z, bottom_z, tilt, .. } = &state.op_ui.params else { return String::new() };
    program_z(state, *tilt, &[("Clearance", clearance_z), ("Top", top_z), ("Bottom", bottom_z)])
}

/// The Pocket's radial step, its strategy, the depth per pass and the
/// stock it leaves.
pub(super) fn pocket_passes(state: &State) -> String {
    let OpParams::Pocket { stepover, optimal_load, strategy, stepdown, stock_to_leave, rest, .. } = &state.op_ui.params else {
        return String::new();
    };
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    let step = if strategy.steps_by_load() { format!("load {:.0} %", optimal_load * 100.0) } else { format!("stepover {}", len(*stepover)) };
    let name = match strategy {
        PocketStrategy::Zigzag => "Zigzag",
        PocketStrategy::Waterline => "Waterline",
        PocketStrategy::Auto => "Auto",
        // F3: a value from a file or an agent reads by its own name.
        PocketStrategy::Adaptive => "Adaptive",
        PocketStrategy::OffsetRings => "Offset rings",
    };
    let rest = if rest.is_some() { format!("{DOT}rest") } else { String::new() };
    format!("{name}{DOT}{step}{DOT}depth {}{DOT}leave {}{rest}", len(*stepdown), len(*stock_to_leave))
}

/// The Pocket's entry; the planner places the start until it is picked.
pub(super) fn pocket_leads(state: &State) -> String {
    let OpParams::Pocket { entry, picks, .. } = &state.op_ui.params else { return String::new() };
    let start = if picks.start.is_empty() { "automatic" } else { "picked" };
    format!("{} entry{DOT}start {start}", super::super::lead_page::entry_name(*entry))
}

/// The Drill's tool, the feed that posts and the coolant.
pub(super) fn drill_tool(state: &State) -> String {
    let OpParams::Drill { plunge_feed, .. } = &state.op_ui.params else { return String::new() };
    tool_line(state, says::posted_feed(state, *plunge_feed))
}

/// How many holes the Drill cuts, and its order.
pub(super) fn drill_geometry(state: &State) -> String {
    let OpParams::Drill { holes, cross, picks, .. } = &state.op_ui.params else { return String::new() };
    let n = holes.len() + cross.len();
    let holes = match n {
        0 => "no holes".to_owned(),
        1 => "1 hole".to_owned(),
        n => format!("{n} holes"),
    };
    let order = if picks.start.is_empty() && picks.exit.is_empty() { "list order" } else { "order picked" };
    format!("{holes}{DOT}{order}")
}

/// The Drill's heights as program Z; with no override each hole stops at
/// its own floor.
pub(super) fn drill_heights(state: &State) -> String {
    let OpParams::Drill { clearance_z, top_z, bottom_z, .. } = &state.op_ui.params else { return String::new() };
    match bottom_z {
        Some(b) => program_z(state, None, &[("Clearance", clearance_z), ("Feed height", top_z), ("Bottom", b)]),
        None => format!("{}{DOT}to each hole's floor", program_z(state, None, &[("Clearance", clearance_z), ("Feed height", top_z)])),
    }
}

/// The Drill's cycle by name; Auto says what it picks, as generation does.
pub(super) fn drill_passes(state: &State) -> String {
    let OpParams::Drill { cycle, .. } = &state.op_ui.params else { return String::new() };
    if !matches!(cycle, camcraft_app::drilling::CycleChoice::Auto) {
        let name = crate::operations::cycle_names().get(crate::operations::cycle_index(cycle)).copied().unwrap_or("");
        return format!("Cycle {name}");
    }
    match says::auto_cycle(state) {
        says::AutoCycle::One { name, .. } => format!("Cycle Auto: {name}"),
        says::AutoCycle::EachHole => "Cycle Auto: from the tool and each hole's depth".to_owned(),
    }
}

/// The 2D Adaptive's tool, feed and coolant.
pub(super) fn adaptive_tool(state: &State) -> String {
    let OpParams::Adaptive2D { feed, .. } = &state.op_ui.params else { return String::new() };
    tool_line(state, *feed)
}

/// What the 2D Adaptive clears, and its direction.
pub(super) fn adaptive_geometry(state: &State) -> String {
    let OpParams::Adaptive2D { climb, .. } = &state.op_ui.params else { return String::new() };
    let dir = if *climb { "Climb" } else { "Conventional" };
    format!("{}{DOT}{dir}", source_text(state, "whole stock (default)"))
}

/// The 2D Adaptive's heights as program Z.
pub(super) fn adaptive_heights(state: &State) -> String {
    let OpParams::Adaptive2D { clearance_z, top_z, bottom_z, tilt, .. } = &state.op_ui.params else { return String::new() };
    program_z(state, *tilt, &[("Clearance", clearance_z), ("Top", top_z), ("Bottom", bottom_z)])
}

/// The 2D Adaptive's method, its load, the depth per pass and the stock it
/// leaves.
pub(super) fn adaptive_passes(state: &State) -> String {
    let OpParams::Adaptive2D { method, optimal_load, stepdown, stock_to_leave, .. } = &state.op_ui.params else { return String::new() };
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    let method = match method {
        AdaptiveMethod::Spiral => "Spiral",
        AdaptiveMethod::Trochoidal => "Trochoidal",
    };
    format!("{method}{DOT}load {:.0} %{DOT}depth {}{DOT}leave {}", optimal_load * 100.0, len(*stepdown), len(*stock_to_leave))
}

/// The 2D Adaptive's entry, and its start (automatic or picked).
pub(super) fn adaptive_leads(state: &State) -> String {
    let OpParams::Adaptive2D { entry, picks, .. } = &state.op_ui.params else { return String::new() };
    let start = if picks.start.is_empty() { "automatic" } else { "picked" };
    format!("{} entry{DOT}start {start}", super::super::lead_page::entry_name(*entry))
}
