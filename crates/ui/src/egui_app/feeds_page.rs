//! The operation page's "Cutting data" group on the Feeds tab (M13.2):
//! which values run for the material of the stock (a click shows the stock), the warning where the
//! tool has none for it, the tool's edge material (read only) and flute count, and the suggestion
//! with its buttons. Every write is a command - `ChangeTool`, `UseSuggestion` (this operation
//! alone), `ApplyCuttingData` (the tool too) - so undo puts each back; nothing here overwrites a
//! number on its own, and the buttons wait until the page's own draft is applied (a suggestion
//! never clobbers typing).
//!
//! Provenance: our own UI over the handbook formulas in
//! `camcraft_tools::cutting` (public sources named there); no vendor
//! material or text.

use egui::Ui;

use camcraft_app::cutting;
use camcraft_app::model;
use camcraft_app::operation::recipe;
use camcraft_app::tools::ToolMaterial;
use camcraft_app::units;

use super::fields::combo;
use super::layout::{button_enabled, group, hint, list_row, list_row_wrapped, prop_row_hint};
use crate::state::{CommandKind, State};

/// The flute counts the combo offers (a stated odd count outside it is
/// shown as its own row, never rewritten).
const FLUTES: [u32; 7] = [1, 2, 3, 4, 5, 6, 8];

/// Draw the group for the operation `name` (the live one; a page whose
/// op is gone draws nothing).
pub(super) fn cutting_group(ui: &mut Ui, state: &mut State, name: &str) {
    let Some(op) = model::find_by_name(&state.world, name).and_then(|e| model::operation_of(&state.world, &e))
    else {
        return;
    };
    group(ui, "Cutting data", None, |ui| body(ui, state, name, &op));
}

fn body(ui: &mut Ui, state: &mut State, name: &str, op: &camcraft_app::schema::Operation) {
    // The rows show the tool and the speed of the page; what is not applied
    // yet holds the suggestion back.
    let dirty = state.has_page_edits();
    let shown = state.drafted_operation(name, op.clone());
    let op = &shown;
    let u = state.units();
    recipe_rows(ui, state, name, op);

    // The op's tool: edge material and flutes, edited through ChangeTool
    // (the tool is shared by every op that names it - the hover says so).
    let tool_name = op.tool.clone();
    if let Some(tool) = model::find_by_name(&state.world, &tool_name).and_then(|t| model::tool_of(&state.world, &t)) {
        // The library has no field for it on an insert, so that one is stated here.
        let tm = if super::tool_library_dialog::recipes_fill::rotating(tool.kind) {
            prop_row_hint(ui, "Tool material", "What the cutting edge is made of. It is set in the tool library, and the suggested values depend on it.", |ui| {
                list_row_wrapped(ui, tool.tool_material.map_or("Not stated", ToolMaterial::label))
            });
            tool.tool_material
        } else {
            let names = ["Not stated", ToolMaterial::Hss.label(), ToolMaterial::Carbide.label()];
            let mut idx = tool.tool_material.map_or(0, |m| m as usize + 1);
            prop_row_hint(ui, "Tool material", &format!("What the cutting edge is made of; the suggested values depend on it. A change is for the tool '{tool_name}' and each operation that uses it."), |ui| {
                combo(ui, "cut.tool_material", &mut idx, &names)
            });
            idx.checked_sub(1).and_then(|i| ToolMaterial::ALL.get(i).copied())
        };
        // A combo, not a drag: one discrete pick is one command.
        let mut z_idx = tool.flutes.and_then(|z| FLUTES.iter().position(|f| *f == z)).map_or(0, |i| i + 1);
        let z_names: Vec<String> = std::iter::once("Not stated".to_owned())
            .chain(FLUTES.iter().map(u32::to_string))
            .chain(tool.flutes.filter(|z| !FLUTES.contains(z)).map(|z| z.to_string()))
            .collect();
        if tool.flutes.is_some_and(|z| !FLUTES.contains(&z)) {
            z_idx = z_names.len() - 1;
        }
        let z_refs: Vec<&str> = z_names.iter().map(String::as_str).collect();
        let flutes_help = format!("The number of cutting edges of the tool. Feed per tooth is counted with it; \"Not stated\" shows none. A change is for the tool '{tool_name}' and each operation that uses it.");
        prop_row_hint(ui, "Flutes", &flutes_help, |ui| combo(ui, "cut.flutes", &mut z_idx, &z_refs));
        let flutes = match z_idx {
            0 => None,
            i => z_names.get(i).and_then(|n| n.parse::<u32>().ok()),
        };
        if flutes != tool.flutes || tm != tool.tool_material {
            state.pending.push_back(CommandKind::ChangeTool {
                name: tool_name.clone(),
                tool: camcraft_app::tools::Tool { tool_material: tm, flutes, ..tool.clone() },
            });
        } else {
            // #225: the spindle speed, editable as rpm or surface speed.
            // (Skipped on a frame that already queued a tool change, so
            // two ChangeTools never race on one tool.)
            super::spindle_row::row(ui, state, &tool_name, &tool, op);
            // #8143: the speed that posts, not the tool's own, is what the op row names.
            let posted = camcraft_app::cutting_rows::rpm_in(&state.world, op.setup.as_deref(), &tool);
            super::spindle_row::op_row(ui, state, name, op, &camcraft_app::tools::Tool { rpm: posted, ..tool.clone() });
            for note in cutting::spindle_override_notes(&state.world, op, &tool) {
                hint(ui, &note);
            }
            // Vc and fz of this operation read the speed it runs at: its
            // own spindle speed when set (#5172), else the tool's.
            let op_tool = camcraft_app::tools::Tool { rpm: op.spindle_rpm.unwrap_or_else(|| camcraft_app::cutting_rows::rpm_in(&state.world, op.setup.as_deref(), &tool)), ..tool.clone() };
            op_chip_load_rows(ui, state, &op_tool, u);
        }
    }

    // The suggestion readout, then the one explicit Apply.
    // The table speaks for the operation as the document has it: with edits on
    // the page (another tool, another diameter) its numbers would be those of the
    // tool that the page no longer shows.
    let suggestion = if dirty { Err("the page has edits that are not applied: apply or revert them first".to_owned()) } else { cutting::suggest(&state.world, name) };
    match suggestion {
        Err(why) => {
            list_row(ui, egui::RichText::new(format!("No suggestion: {why}")).weak());
        }
        Ok(s) => {
            let thin = s.thinning.map_or(String::new(), |f| {
                format!(", feed raised x{:.2} for radial chip thinning (hex = fz sin phi)", 1.0 / f)
            });
            // #891: a turning suggestion speaks surface speed and feed
            // per REV, read at the stock's swing diameter.
            // #897: a drill suggestion speaks feed per REV too, read at
            // the diameter that bears the chip.
            let per_rev_at = s.turning.map(|t| t.diameter).or(s.hole.map(|h| h.diameter));
            let readout = match per_rev_at {
                Some(dia) => format!(
                    "Vc {:.0} m/min · f {} {}/rev at Ø {} {}",
                    s.vc,
                    units::len(s.fz, u, 3),
                    u.suffix(),
                    units::len(dia, u, 1),
                    u.suffix()
                ),
                None => format!("Vc {:.0} m/min · fz {} {}", s.vc, units::len(s.fz, u, 3), u.suffix()),
            };
            prop_row_hint(
                ui,
                "Suggested",
                &format!("Start values from the chip table, for {} and a tool of {}{thin}. Nothing changes until you click a button.", s.material.label(), s.tool_material.label()),
                |ui| list_row_wrapped(ui, readout),
            );
            let (feed_now, rpm_now, _) = runs_now(state, op, &s);
            // #7529: a suggestion row says what it is. "Spindle" and "Feed"
            // here repeated the group's own "Spindle speed" and "Feed" rows,
            // so two rows of one group carried one label; a reader of the
            // pane and a screen reader could not tell them apart.
            prop_row_hint(ui, "Suggested speed", "The speed that this operation runs now, and the one that is suggested. Nothing changes until you click a button.", |ui| list_row_wrapped(ui, format!("{rpm_now:.0} -> {:.0} rpm", s.rpm)));
            prop_row_hint(ui, "Suggested feed", "The feed that this operation runs now, and the one that is suggested. Nothing changes until you click a button.", |ui| list_row_wrapped(ui, format!("{} -> {}", units::feed(feed_now, u), units::feed(s.feed, u))));
            for n in &s.notes {
                hint(ui, n);
            }
            // In the warning the buttons stand beside the words.
            if missing(state, name, op).is_none() {
                suggestion_buttons(ui, state, name, op, dirty);
            }
        }
    }
}

fn missing(state: &State, name: &str, op: &camcraft_app::schema::Operation) -> Option<recipe::Missing> {
    let tool = model::find_by_name(&state.world, &op.tool).and_then(|t| model::tool_of(&state.world, &t))?;
    recipe::warning(&state.world, name, op, state.op_ui.to_store().1, &tool)
}

/// Which values run for the material of the stock (a click shows the stock, the one place that
/// states it), and the warning where the tool has none, with its buttons.
fn recipe_rows(ui: &mut Ui, state: &mut State, name: &str, op: &camcraft_app::schema::Operation) {
    let Some(tool) = model::find_by_name(&state.world, &op.tool).and_then(|t| model::tool_of(&state.world, &t)) else { return };
    let line = recipe::line(&state.world, op, state.op_ui.to_store().1, &tool);
    let source = camcraft_app::stock_material::in_force_line(&state.world, op.setup.as_deref());
    if super::layout::quiet_link(ui, line).on_hover_text(format!("{source}: show the stock of this setup, which states it")).clicked() {
        let of = camcraft_app::setup::effective(&state.world, op.setup.as_deref()).unwrap_or_default();
        state.show_in(&of, crate::state::UiTarget::Stock);
    }
    // The table speaks for the operation as the document has it: with edits on the page the warning and
    // its numbers would be those of the tool of before.
    let Some(missing) = missing(state, name, op).filter(|_| !state.has_page_edits()) else { return };
    // The warning ink for text: it reads on a light ground too (#655).
    let ink = super::colorvision::text_inks(ui, &state.session_prefs).warn;
    list_row_wrapped(ui, egui::RichText::new(format!("\u{26a0} {}", missing.text())).color(ink));
    if missing.remedy == recipe::Remedy::OpenTool {
        if super::layout::button(ui, "Open the tool").clicked() {
            super::tool_library_dialog::leave::open_tool(state, &op.tool);
        }
    } else {
        suggestion_buttons(ui, state, name, op, false);
    }
}

/// The feed and the speed that `op` runs, and are they those of the suggestion `s`?
fn runs_now(state: &State, op: &camcraft_app::schema::Operation, s: &cutting::Suggestion) -> (f64, f64, bool) {
    // #897: a Drill op's feed is read by reference first, so no frame clones its hole list.
    let feed_now = camcraft_app::cutting_hole::hole_feed(&op.params)
        .or_else(|| cutting::feed_of(&op.params))
        .or_else(|| {
            let mut q = op.params.clone();
            camcraft_app::cutting_turn::turn_feeds_mut(&mut q).map(|(f, _)| *f)
        })
        .unwrap_or(0.0);
    let tool_now = model::find_by_name(&state.world, &op.tool).and_then(|t| model::tool_of(&state.world, &t));
    let rpm_now = op.spindle_rpm.unwrap_or_else(|| tool_now.as_ref().map_or(0.0, |t| camcraft_app::cutting_rows::rpm_in(&state.world, op.setup.as_deref(), t)));
    // #5172: an operation that states its own spindle speed does not
    // write the shared tool, so a tool whose Vc still differs is not
    // a reason to offer the suggestion again. The feed and the rpm still
    // have to match.
    let data_same = op.spindle_rpm.is_some() || s.turning.is_none() || tool_now.and_then(|t| t.turning).is_some_and(|d| d.vc == s.vc && d.feed_per_rev == s.fz);
    (feed_now, rpm_now, data_same && (feed_now - s.feed).abs() < 1e-9 && (rpm_now - s.rpm).abs() < 1e-9)
}

/// "Use suggestion" and "Save in the tool", or the one button of a kind that takes its numbers from its tool.
fn suggestion_buttons(ui: &mut Ui, state: &mut State, name: &str, op: &camcraft_app::schema::Operation, dirty: bool) {
    // Side by side where both fit.
    ui.horizontal_wrapped(|ui| buttons(ui, state, name, op, dirty));
}

fn buttons(ui: &mut Ui, state: &mut State, name: &str, op: &camcraft_app::schema::Operation, dirty: bool) {
    let Ok(s) = cutting::suggest(&state.world, name) else { return };
    let same = runs_now(state, op, &s).2;
    // #9636: a feed that nobody gave can be the suggested one now; to take it gives it.
    let same = same && !state.op_ui.to_store().1.feed;
    let typing = "apply or revert the page's own edits first - a suggestion never overwrites typing";
    let runs = "the operation already runs the suggestion";
    if !camcraft_app::open_feeds::takes(&op.params) {
        if button_enabled(ui, !dirty && !same, "Apply suggestion")
            .on_hover_text("write the suggested spindle and feed (one undoable command)")
            .on_disabled_hover_text(if dirty { typing } else { runs })
            .clicked()
        {
            state.pending.push_back(CommandKind::ApplyCuttingData(name.to_owned()));
        }
        return;
    }
    // The library reads its tool again after an edit of it, and what is typed there would be gone.
    let library = state.tool_library.as_ref().and_then(|v| v.open_tool()) == Some(op.tool.as_str()) && !state.unapplied_drafts().is_empty();
    let typed = format!("the tool library has edits of {} that are not applied: apply or revert them first", op.tool);
    let wait = dirty.then_some(typing).or_else(|| library.then_some(typed.as_str()));
    if button_enabled(ui, wait.is_none() && !same, "Use suggestion")
        .on_hover_text("the suggested speed and feed for this operation only, one undo step: the tool and its other operations keep theirs")
        .on_disabled_hover_text(wait.unwrap_or(runs))
        .clicked()
    {
        state.pending.push_back(CommandKind::UseSuggestion(name.to_owned(), false));
    }
    if op.spindle_rpm.is_some() {
        return;
    }
    let of = s.material.label();
    let has = model::find_by_name(&state.world, &op.tool)
        .and_then(|e| model::tool_of(&state.world, &e))
        .is_some_and(|t| t.cutting.iter().any(|r| r.material == Some(s.material) && !r.is_recipe() && (r.rpm, r.feed) == (s.rpm, s.feed)));
    if button_enabled(ui, wait.is_none() && !has, "Save in the tool")
        .on_hover_text(format!("the row of {} for {of}, as in the tool library: each operation on it in {of} that has no speed of its own runs the speed, and a feed that you gave stays", op.tool))
        .on_disabled_hover_text(wait.map_or_else(|| format!("{} has these values for {of}", op.tool), str::to_owned))
        .clicked()
    {
        state.pending.push_back(CommandKind::UseSuggestion(name.to_owned(), true));
    }
}

fn op_chip_load_rows(ui: &mut Ui, state: &mut State, tool: &camcraft_app::tools::Tool, u: units::Unit) {
    use super::tool_library_dialog::{recipes_derived, recipes_fill, recipes_speeds};
    let vc_line = recipes_fill::surface_speed(tool.diameter, tool.rpm).map_or_else(
        || "not stated (needs tool diameter and spindle rpm)".to_owned(),
        |vc| recipes_derived::vc_text(vc, u),
    );
    let help = "How fast the cutting edge moves over the material (Vc): the spindle speed of this operation at the diameter of the tool. It is read only, and changes with the speed.";
    prop_row_hint(ui, "Surface speed", help, |ui| list_row(ui, vc_line));
    let refusal = recipes_speeds::fz_refusal(tool.rpm, tool.flutes);
    let (prec, speed) = match u {
        units::Unit::Millimeters => (3, 0.001),
        units::Unit::Inches => (4, 0.0001),
    };
    if let Some(feed_mut) = cutting::feed_mut(&mut state.op_ui.params) {
        let fz = recipes_fill::feed_per_tooth(*feed_mut, tool.rpm, tool.flutes).unwrap_or_default();
        let line = if let Some(why) = refusal {
            why.to_owned()
        } else {
            format!("{} per tooth (edits cutting feed)", recipes_derived::fz_text(fz, u))
        };
        let help = "How much material one cutting edge takes in one turn (fz): the feed divided by the speed and the flutes. A change here changes the cutting feed of this operation.";
        let again = super::fields::text_number(ui, |ui| prop_row_hint(ui, "Feed per tooth", help, |ui| {
            if let Some(v) = recipes_speeds::field(
                ui,
                recipes_speeds::fz_display(fz, u),
                recipes_speeds::fz_suffix(u),
                prec,
                speed,
                refusal,
                "Feed per tooth (fz)",
                &line,
            ) && let Ok(f) = recipes_speeds::feed_for(recipes_speeds::fz_metric(v, u), tool.rpm, tool.flutes)
            {
                *feed_mut = f;
            }
        }));
        if let Some(Ok(f)) = again.map(|n| recipes_speeds::feed_for(recipes_speeds::fz_metric(n, u), tool.rpm, tool.flutes)) {
            typed_feed(ui, feed_mut, f);
        }
    }
    // A tap feeds at its pitch: a feed per tooth would write a feed that does
    // not post.
    let taps = super::holes_page::says::tap_feed(state).is_some();
    let mut typed = None;
    if let Some(plunge_mut) = plunge_feed_mut(&mut state.op_ui.params).filter(|_| !taps) {
        let pfz = recipes_fill::feed_per_tooth(*plunge_mut, tool.rpm, tool.flutes).unwrap_or_default();
        let line = if let Some(why) = refusal {
            why.to_owned()
        } else {
            format!("{} per tooth (edits plunge feed)", recipes_derived::fz_text(pfz, u))
        };
        let was = *plunge_mut;
        let help = "The feed per tooth of a move down into the material. A change here changes the plunge feed of this operation; a Drill has one feed, and it changes that one.";
        let again = super::fields::text_number(ui, |ui| prop_row_hint(ui, "Plunge fz", help, |ui| {
            if let Some(v) = recipes_speeds::field(
                ui,
                recipes_speeds::fz_display(pfz, u),
                recipes_speeds::fz_suffix(u),
                prec,
                speed,
                refusal,
                "Plunge fz",
                &line,
            ) && let Ok(f) = recipes_speeds::feed_for(recipes_speeds::fz_metric(v, u), tool.rpm, tool.flutes)
            {
                *plunge_mut = f;
            }
        }));
        if let Some(Ok(f)) = again.map(|n| recipes_speeds::feed_for(recipes_speeds::fz_metric(n, u), tool.rpm, tool.flutes)) {
            typed_feed(ui, plunge_mut, f);
        }
        typed = (again.is_some() || was.to_bits() != plunge_mut.to_bits()).then_some(*plunge_mut);
    }
    // A drill has one feed (`holes_page::says::feed_row`).
    if let (Some(f), camcraft_app::operation::OpParams::Drill { feed, .. }) = (typed, &mut state.op_ui.params) {
        *feed = f;
    }
}

fn typed_feed_key() -> egui::Id {
    egui::Id::unique("op_page_typed_feed")
}

/// #9636: a field took the number `typed` for the feed `v`, also where it is the one that stood
/// there. The page of an operation takes it with [`take_typed_feed`].
pub(super) fn typed_feed(ui: &Ui, v: &f64, typed: f64) {
    ui.data_mut(|d| d.insert_temp(typed_feed_key(), (std::ptr::from_ref(v).addr(), typed)));
}

/// The feed that the user typed on the page in this frame is given.
pub(super) fn take_typed_feed(ui: &Ui, state: &mut State) {
    let typed = ui.data_mut(|d| d.remove_temp::<(usize, f64)>(typed_feed_key()));
    if let Some((at, number)) = typed {
        state.op_ui.give_feed_at(at, number);
    }
    state.show_running_feeds();
}

fn plunge_feed_mut(p: &mut camcraft_app::operation::OpParams) -> Option<&mut f64> {
    use camcraft_app::operation::OpParams;
    match p {
        OpParams::Face { plunge_feed, .. }
        | OpParams::Contour { plunge_feed, .. }
        | OpParams::Pocket { plunge_feed, .. }
        | OpParams::Adaptive2D { plunge_feed, .. }
        | OpParams::Offset2D { plunge_feed, .. }
        | OpParams::VCarve { plunge_feed, .. }
        | OpParams::Engrave { plunge_feed, .. }
        | OpParams::Chamfer2D { plunge_feed, .. }
        | OpParams::Circular { plunge_feed, .. }
        | OpParams::Slot { plunge_feed, .. }
        | OpParams::TrochoidalSlot { plunge_feed, .. }
        | OpParams::Trace { plunge_feed, .. }
        | OpParams::Pocket3D { plunge_feed, .. }
        | OpParams::Finish3D { plunge_feed, .. }
        | OpParams::Deburr { plunge_feed, .. }
        | OpParams::MultiAxisDeburr { plunge_feed, .. }
        | OpParams::Contour5D { plunge_feed, .. }
        | OpParams::Parallel5D { plunge_feed, .. }
        | OpParams::Swarf { plunge_feed, .. }
        | OpParams::AdvancedSwarf { plunge_feed, .. }
        | OpParams::RotaryContour { plunge_feed, .. }
        | OpParams::RotaryParallel { plunge_feed, .. }
        | OpParams::RotaryOffset { plunge_feed, .. }
        | OpParams::MultiAxisRough { plunge_feed, .. }
        | OpParams::Flow5D { plunge_feed, .. }
        | OpParams::MultiAxisContour { plunge_feed, .. }
        | OpParams::RotaryFlow { plunge_feed, .. }
        | OpParams::Bore { plunge_feed, .. }
        | OpParams::Drill { plunge_feed, .. } => Some(plunge_feed),
        _ => None,
    }
}

#[cfg(test)]
#[path = "feeds_page_tests.rs"]
mod tests;
