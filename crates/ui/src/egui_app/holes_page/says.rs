//! What the Drill page says about its feed, its peck and its automatic cycle:
//! the feed that posts (a tap's is its pitch times its speed), and the cycle
//! that Generate picks, counted as Generate counts it. The group headers and the
//! rows ask here, so they cannot differ. Provenance: our own UI over the
//! motion kernel's drill cycles; no vendor material or text.

use super::super::fields::*;
use super::super::fields::numeric::typed_in;
use super::super::layout::{list_row_wrapped, prop_row_hint};
use camcraft_app::cl::CycleKind;
use camcraft_app::drilling::{self, CycleChoice};
use camcraft_app::tools::{Tool, ToolKind};

/// The feed of a tap: its pitch at its speed. No typed feed moves it.
#[derive(Clone, Copy)]
pub(in crate::egui_app) struct TapFeed {
    pitch: f64,
    rpm: f64,
}

impl TapFeed {
    fn feed(self) -> f64 {
        self.pitch * self.rpm
    }
}

/// The tool, and the setup, of the draft.
fn tool_and_setup(state: &State) -> (Option<Tool>, Option<String>) {
    let tool = model::find_by_name(&state.world, &state.op_ui.tool).and_then(|t| model::tool_of(&state.world, &t));
    let setup = model::find_by_name(&state.world, &state.op_ui.name).and_then(|e| model::operation_of(&state.world, &e)).and_then(|o| o.setup);
    (tool, setup)
}

/// The feed of the draft when its cycle taps; `None` for another cycle.
pub(in crate::egui_app) fn tap_feed(state: &State) -> Option<TapFeed> {
    let OpParams::Drill { cycle, .. } = &state.op_ui.params else { return None };
    let (tool, setup) = tool_and_setup(state);
    let tool = tool?;
    let taps = match cycle {
        CycleChoice::Tap | CycleChoice::FloatingTap | CycleChoice::ChipBreakTap => true,
        CycleChoice::Auto => tool.kind == ToolKind::Tap,
        _ => false,
    };
    taps.then(|| TapFeed { pitch: tool.pitch, rpm: camcraft_app::cutting_rows::rpm_in(&state.world, setup.as_deref(), &tool) })
}

/// A tap has no field for the feeds that it does not read, so the draft holds
/// the stored ones: a number that is out of sight never stops Apply.
pub(in crate::egui_app) fn settle_tap_feeds(state: &mut State) {
    if tap_feed(state).is_none() {
        return;
    }
    let Some(OpParams::Drill { feed: f, plunge_feed: p, .. }) = state.op_ui.base.as_ref().map(|b| &b.params) else { return };
    let (f, p) = (*f, *p);
    if let OpParams::Drill { feed, plunge_feed, .. } = &mut state.op_ui.params {
        (*feed, *plunge_feed) = (f, p);
    }
}

/// The feed that posts, for the header of the group.
pub(in crate::egui_app) fn posted_feed(state: &State, plunge_feed: f64) -> f64 {
    tap_feed(state).map_or(plunge_feed, TapFeed::feed)
}

/// The one feed of the page. Each cycle feeds down at the plunge feed and none
/// reads `feed` (`cutting_hole::hole_feed`), so a typed number goes to both,
/// also when it is the number that stood there. The feed per revolution at the speed `rpm` stands under it. A
/// tap has no field.
pub(super) fn feed_row(ui: &mut Ui, u: Unit, (tap, rpm): (Option<TapFeed>, Option<f64>), feed: &mut f64, plunge_feed: &mut f64) {
    if let Some(tap) = tap {
        prop_row_hint(ui, "Feed", "A tap feeds at its pitch, so its feed is the pitch times the speed. Another speed or another tap changes it.", |ui| {
            list_row_wrapped(ui, format!("{} {}", units::feed(tap.feed(), u), u.feed_suffix()))
        });
        super::super::layout::result(ui, &format!("{} {}/rev, the pitch", units::len(tap.pitch, u, 4), u.suffix()));
        return;
    }
    let was = *plunge_feed;
    let typed = typed_in(ui, |ui| prop_row(ui, "Feed", |ui| num_feed(ui, u, plunge_feed)));
    if typed || was.to_bits() != plunge_feed.to_bits() {
        *feed = *plunge_feed;
    }
    if let Some(rpm) = rpm.filter(|r| r.is_finite() && *r > 0.0) {
        super::super::layout::result(ui, &format!("{} {}/rev", units::len(*plunge_feed / rpm, u, 3), u.suffix()));
    }
}

/// The peck depth. A chip-break tap has no automatic peck (Generate refuses
/// it), so its row is a plain field.
pub(super) fn peck_row(ui: &mut Ui, u: Unit, cycle: &CycleChoice, peck: &mut f64) {
    match cycle {
        // #897: a spot cycle never pecks, so it shows no peck row.
        CycleChoice::Spot | CycleChoice::SpotTo { .. } => return,
        CycleChoice::ChipBreakTap => {
            prop_row(ui, "Peck depth", |ui| num(ui, u, peck));
            consequence(ui, super::peck_hint(cycle));
            return;
        }
        _ => {
            auto_value(ui, "Peck depth", "Auto", peck, "by the cycle", super::PECK_SEED, |ui, v| num(ui, u, v));
        }
    }
    hint(ui, super::peck_hint(cycle));
}

/// What Auto picks for the draft's holes.
pub(in crate::egui_app) enum AutoCycle {
    /// Every hole gets this cycle, down to `depth` for the deepest; `None` for
    /// a spot, which does not go to the end of its hole.
    One { name: &'static str, depth: Option<f64> },
    /// It differs from hole to hole, or it needs what only Generate knows.
    EachHole,
}

/// The cycle that Auto picks, by the kernel's own rule (`drilling::auto_kind`)
/// over the depth that Generate counts: from the mouth to the stated Bottom or the
/// hole's own end. How much stock is left over a mouth only Generate knows, and
/// without a stock box it reads the part: both give [`AutoCycle::EachHole`].
pub(in crate::egui_app) fn auto_cycle(state: &State) -> AutoCycle {
    pick(state).unwrap_or(AutoCycle::EachHole)
}

fn pick(state: &State) -> Option<AutoCycle> {
    let OpParams::Drill { holes, cross, top_z, bottom_z, break_through, break_through_from, .. } = &state.op_ui.params else { return None };
    // A radial hole starts at the R standoff, which the page would only guess.
    if !cross.is_empty() || holes.is_empty() {
        return None;
    }
    let (tool, setup) = tool_and_setup(state);
    let (tool, setup, src) = (tool?, setup.as_deref(), state.op_ui.src());
    let z = |h: &Height| crate::height_memo::height(&state.world, setup, Some(&src), None, *h).ok();
    let stated = match bottom_z {
        Some(b) => Some(z(b)?),
        None => None,
    };
    let r_plane = z(top_z)?;
    // With no stock box Generate reads the part, which the page does not.
    let stock_top = camcraft_app::setup_stock::effective_stock_aabb(&state.world, setup)?.max.z;
    // A lathe's drill always counts to its tip.
    let lathe = camcraft_app::setup_mount::kind_of_setup(&state.world, setup) == camcraft_app::machine::Kind::Lathe;
    let from = if lathe { drilling::BreakThroughFrom::Tip } else { *break_through_from };
    let run = if stated.is_none() && holes.iter().any(|h| h.through) {
        let clear = break_through.unwrap_or(drilling::THROUGH_CLEAR);
        drilling::through_tip_run(&tool, CycleChoice::Auto, clear, from).ok()?
    } else {
        0.0
    };
    let kind = |depth: f64| drilling::auto_kind(tool.kind, depth, tool.diameter);
    let mut found: Option<(CycleKind, f64)> = None;
    for h in holes {
        let end = stated.unwrap_or(h.floor_z - if h.through { run } else { 0.0 });
        let mouth = h.entry_z.min(r_plane);
        let depth = mouth - end;
        let one = kind(depth);
        // Uncut stock over the mouth: the depth is not the one of the hole. A spot
        // names no depth.
        if (one != CycleKind::Spot && stock_top.min(r_plane) > mouth + 1e-6) || found.is_some_and(|(k, _)| k != one) {
            return None;
        }
        found = Some((one, found.map_or(depth, |(_, d)| d.max(depth))));
    }
    found.map(|(k, depth)| AutoCycle::One { name: crate::operations::cycle_kind_name(k), depth: (k != CycleKind::Spot).then_some(depth) })
}
