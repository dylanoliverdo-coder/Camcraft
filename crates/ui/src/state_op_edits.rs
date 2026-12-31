//! Per-operation flag edits: the op menu's Suppress row (#110) and the
//! Feeds tab's spindle speed override (#5172), one undo unit each.
//! Provenance: our own UI adapter for CamCraft's EditOperationParams command.

use camcraft_app::commands::{ApplyCuttingData, EditOperationParams};
use camcraft_app::{cutting, cutting_rows, model, open_feeds::OpenFeeds, operation::OpParams, units};

use super::{CommandKind, ErrorScope, State};

impl State {
    /// Suppress or unsuppress `name`: left out of the posted program,
    /// toolpath kept (#110).
    pub(super) fn suppress_operation(&mut self, name: String, suppressed: bool) {
        match EditOperationParams::with_suppressed(&self.world, &name, suppressed) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = if suppressed {
                    format!("{name} suppressed: left out of the posted program")
                } else {
                    format!("{name} back in the posted program")
                };
            }
            Err(err) => self.refuse(ErrorScope::Operation, format!("suppression not changed: {err}")),
        }
    }

    /// The op page's "Apply suggestion" (M13.2).
    pub(super) fn apply_cutting_data(&mut self, name: &str) {
        match ApplyCuttingData::new(&self.world, name) {
            Ok(command) => {
                let s = command.suggestion();
                let u = self.units();
                *self.status = format!("{name}: suggestion applied - {:.0} rpm, {} {}", s.rpm, units::feed(s.feed, u), u.feed_suffix());
                self.execute_edit(command);
            }
            Err(err) => self.refuse(ErrorScope::Operation, format!("suggestion not applied: {err}")),
        }
    }

    /// "Use suggestion": the suggested speed and feed in the operation `name` alone.
    pub(super) fn use_suggestion(&mut self, name: &str) {
        match ApplyCuttingData::own(&self.world, name) {
            Ok(command) => {
                let s = command.suggestion();
                let pair = format!("S{:.0} F{}", s.rpm, units::feed(s.feed, self.units()));
                let tool = model::find_by_name(&self.world, name).and_then(|e| model::operation_of(&self.world, &e)).map(|op| op.tool);
                self.execute_edit(command);
                *self.status = format!("{name} runs the suggestion {pair}. {} keeps its values", tool.unwrap_or_default());
            }
            Err(err) => self.refuse(ErrorScope::Operation, format!("suggestion not used: {err}")),
        }
    }

    /// "Save in the tool": what the tool library does when the user types the suggested speed and feed in the
    /// row of the material and applies it. The same limits judge the numbers, and the same command lands them.
    pub(super) fn save_suggestion(&mut self, name: &str) {
        use crate::egui_app::tool_library_dialog::recipes_held::{entered_feed, limits_of};
        let op = model::find_by_name(&self.world, name).and_then(|e| model::operation_of(&self.world, &e));
        let tool = op.as_ref().and_then(|op| model::find_by_name(&self.world, &op.tool)).and_then(|e| model::tool_of(&self.world, &e));
        let (Some(op), Some(tool)) = (op, tool) else { return };
        let s = match cutting::suggest(&self.world, name) {
            Ok(s) => s,
            Err(why) => return self.refuse(ErrorScope::Operation, format!("suggestion not saved: {why}")),
        };
        let limits = limits_of(&self.world, &crate::state::ToolUi::from_tool(&op.tool, &tool, true));
        if let Some(why) = entered_feed(s.rpm, s.feed, tool.flutes, limits) {
            return self.refuse(ErrorScope::Operation, format!("suggestion not saved in {}: {why}", op.tool));
        }
        let at = self.doc_version;
        self.run(CommandKind::ChangeTool { name: op.tool.clone(), tool: cutting_rows::with_row(&tool, s.material, s.rpm, s.feed) });
        // The row as it landed: a machine can hold its speed, and then the command says so.
        let row = model::find_by_name(&self.world, &op.tool).and_then(|e| model::tool_of(&self.world, &e)).and_then(|t| cutting_rows::row_in(&t, Some(s.material)));
        if let Some(row) = row.filter(|_| self.doc_version != at) {
            let said = std::mem::take(&mut *self.status);
            let held = if said.ends_with(" updated") { String::new() } else { format!(". {said}") };
            *self.status = format!("S{:.0} F{} saved in {} for {}{held}", row.rpm, units::feed(row.feed, self.units()), op.tool, s.material.label());
        }
    }

    /// The edit of one port of the operation graph: only the feeds `given` were given with it.
    pub(super) fn edit_operation_port(&mut self, name: &str, params: OpParams, given: OpenFeeds) {
        match EditOperationParams::new(&self.world, name, params) {
            Ok(command) => {
                self.execute_edit(command.giving(given));
                *self.status = format!("parameters updated for {name}");
            }
            Err(err) => self.refuse(ErrorScope::Operation, format!("parameters not updated: {err}")),
        }
    }

    /// Set or clear the spindle speed override of `name` (#5172); `None`
    /// posts the tool's speed again. `note` replaces the status line.
    pub(super) fn edit_operation_spindle_rpm(&mut self, name: String, spindle_rpm: Option<f64>, note: Option<String>) {
        match EditOperationParams::with_spindle_rpm(&self.world, &name, spindle_rpm) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = note.unwrap_or_else(|| match spindle_rpm {
                    Some(rpm) => format!("spindle speed for {name} set to {rpm:.0} rpm"),
                    None => format!("spindle speed override cleared for {name}"),
                });
            }
            Err(err) => self.refuse(ErrorScope::Operation, format!("spindle speed not changed: {err}")),
        }
    }
}
