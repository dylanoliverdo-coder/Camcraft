//! Mirroring the document into the pane drafts, and the operation param edits (#6203 split).
//! Provenance: our own app state, moved out of state.rs along its domain seams (#6203).

use super::*;

impl State {
    /// Refetch the Setup pane's drafts from the world after any document
    /// change (Apply, Undo, Open...). Between bumps the user's in-progress
    /// typing is left alone; a refused command changes nothing, so the
    /// offending values stay visible for correction (Prime Directive).
    pub fn sync_setup_ui(&mut self) {
        // An edit in progress is the user's: it lands first (`setup_commit`).
        if self.ui_synced_doc == self.doc_version || self.stock_ui.edit.is_some() || self.wcs_ui.edited {
            return;
        }
        self.ui_synced_doc = self.doc_version;
        // The drafts mirror the ACTIVE setup's furniture (M3.2 A): with
        // no setups declared this is the legacy `Stock`/`G54` entities,
        // byte for byte; with them, the pane edits where the user works.
        let active = camcraft_app::setup::active(&self.world);
        let stock_name = camcraft_app::setup::stock_entity_name(&self.world, active.as_deref());
        if let Some(entity) = model::find_by_name(&self.world, &stock_name)
            && model::is_stock(&self.world, &entity)
        {
            self.stock_ui.mirrored = true;
            if let Some(loc) = model::transform_of(&self.world, &entity) {
                self.stock_ui.x = loc.pos.x;
                self.stock_ui.y = loc.pos.y;
                self.stock_ui.z = loc.pos.z;
                // #2576: the whole turn reads back, not only its Z twist.
                // A Custom the user opened on this very turn stays Custom: the
                // angle fields do not close under the hand.
                let kept = self.stock_ui.axis == StockAxis::Custom
                    && stock_axis_rot(StockAxis::Custom, self.stock_ui.angles_deg).is_some_and(|q| 1.0 - q.iter().zip(loc.rot).map(|(a, b)| a * b).sum::<f64>().abs() <= 1e-9);
                if !kept {
                    (self.stock_ui.axis, self.stock_ui.angles_deg) = stock_axis_of(loc.rot);
                }
            }
            match model::stock_def_of(&self.world, &entity) {
                Some(StockShape::Box { dx, dy, dz }) => {
                    self.stock_ui.shape = 0;
                    self.stock_ui.dx = dx;
                    self.stock_ui.dy = dy;
                    self.stock_ui.dz = dz;
                }
                Some(StockShape::Cylinder { diameter, height }) => {
                    self.stock_ui.shape = 1;
                    self.stock_ui.diameter = diameter;
                    self.stock_ui.height = height;
                }
                Some(StockShape::FromModel { source }) => {
                    self.stock_ui.shape = 2;
                    self.stock_ui.source = source;
                }
                None => {}
            }
        } else if self.stock_ui.mirrored {
            self.stock_ui.reset_stock();
        }
        self.sync_stock_room(active.as_deref(), &stock_name);
        let placed =
            camcraft_app::setup::wcs_entity(&self.world, active.as_deref())
                .and_then(|entity| model::transform_of(&self.world, &entity));
        match placed {
            Some(loc) => {
                self.wcs_ui.x = loc.pos.x;
                self.wcs_ui.y = loc.pos.y;
                self.wcs_ui.z = loc.pos.z;
                let (roll, pitch, yaw) = quat_to_euler(loc.rot);
                self.wcs_ui.roll_deg = roll.to_degrees();
                self.wcs_ui.pitch_deg = pitch.to_degrees();
                self.wcs_ui.yaw_deg = yaw.to_degrees();
                self.wcs_ui.placed = true;
            }
            None => {
                // Show zero only when an origin this slot *had* disappeared
                // (undo): stale numbers for a deleted entity are a lie.
                // Typing into a never-placed slot survives other edits.
                if self.wcs_ui.placed {
                    self.wcs_ui.x = 0.0;
                    self.wcs_ui.y = 0.0;
                    self.wcs_ui.z = 0.0;
                    self.wcs_ui.roll_deg = 0.0;
                    self.wcs_ui.pitch_deg = 0.0;
                    self.wcs_ui.yaw_deg = 0.0;
                    self.wcs_ui.placed = false;
                }
            }
        }
        // The Model page's placement draft (M5.2 G) follows the same
        // law as the WCS one: whenever the document moves under the
        // pane - an undo, a sibling command - the world's numbers
        // re-enter the draft for the model actually on screen.
        if let UiTarget::Model(name) = self.pane_target()
            && let Some(entity) = model::find_by_name(&self.world, &name)
            && let Some(loc) = model::transform_of(&self.world, &entity)
        {
            self.model_ui.name = name;
            self.model_ui.x = loc.pos.x;
            self.model_ui.y = loc.pos.y;
            self.model_ui.z = loc.pos.z;
            let (roll, pitch, yaw) = quat_to_euler(loc.rot);
            self.model_ui.roll_deg = roll.to_degrees();
            self.model_ui.pitch_deg = pitch.to_degrees();
            self.model_ui.yaw_deg = yaw.to_degrees();
        }
    }

    /// What the context panes actually edit this frame: the explicit
    /// target while it resolves, else the world selection, else nothing
    /// (the creation forms). Panes and drafts route through this instead
    /// of reading the raw target - a vanished one never leaves them
    /// pointing at a ghost.
    #[must_use]
    pub fn pane_target(&self) -> UiTarget {
        if self.ui_target.resolves_in(&self.world) {
            return self.ui_target.clone();
        }
        match self.selected_operation() {
            Some(name) => UiTarget::Operation(name),
            None => UiTarget::None,
        }
    }

    /// Bring the open operation page's draft up to the document, after any
    /// document or selection change. The edits of the page stay, and each
    /// field without one takes the new value (`op_draft`); when another page
    /// opens, the edits of the page that was left go to the command queue.
    pub fn sync_ops_ui(&mut self) {
        let ident = match self.pane_target() {
            UiTarget::Operation(name) => name,
            _ => String::new(),
        };
        if self.op_synced == (ident.clone(), self.doc_version) {
            return;
        }
        self.park_left_page();
        self.op_synced = (ident, self.doc_version);
        let name = self.op_synced.0.clone();
        if name.is_empty() {
            self.mirror_left_page();
            return;
        }
        match model::find_by_name(&self.world, &name).and_then(|e| model::operation_of(&self.world, &e)) {
            Some(op) => {
                // A newly created entity cannot inherit an old draft. Undo of a
                // delete has already restored its own draft and entity ID.
                let found = model::find_by_name(&self.world, &name);
                if self.op_ui.name == name && self.op_ui.entity.is_some_and(|e| Some(e) != found) {
                    self.op_ui.base = None;
                }
                self.mirror_operation(&name, &op);
                self.op_ui.entity = found;
            }
            // The operation is gone: the delete history step holds its draft.
            None if self.op_ui.name == name => self.op_ui.base = None,
            None => {}
        }
    }

    /// The page's Apply: the edits go to the queue as one undo step. A page
    /// without edits changes nothing, so nothing goes into the history - but
    /// the click still answers through the status strip. Silence on a click
    /// reads as a dead button.
    pub fn apply_operation_params(&mut self, name: &str) {
        if self.op_ui.name == name && self.has_page_edits() {
            self.apply_open_page("");
        } else {
            *self.status = String::from("parameters already applied - nothing changed");
        }
    }

    /// Arm the Generate click, from every place that has one: the edits of the
    /// operation's open page are applied first - one click, two honest
    /// commands - so the path is never generated from stale numbers while the
    /// page shows edited ones. The page of another operation keeps its edits:
    /// this one is generated from what the document has.
    pub fn generate_operation(&mut self, name: &str) {
        if self.op_ui.name == name && !self.apply_open_page("not generated") {
            return;
        }
        self.pending
            .push_back(CommandKind::GenerateOperation(name.to_string()));
    }

    /// The list that "Detect holes" read. When a command before it moved the
    /// part, the list is of the old place: it is thrown away and read again.
    pub(crate) fn land_detected_holes(&mut self, name: &str, params: OpParams, notes: &[String], page: &OpUi) {
        if self.picked_elsewhere(page) {
            self.page_to_the_part();
            self.detect_holes(name);
            return;
        }
        if self.other_source(page) {
            self.refuse(ErrorScope::Operation, format!("holes of {name} not stored: its Source changed - use \"Detect holes\" again"));
            return;
        }
        match EditOperationParams::new(&self.world, name, params) {
            Ok(command) => {
                self.execute_edit(command.beside_the_feeds());
                *self.status = if notes.is_empty() {
                    format!("parameters updated for {name}")
                } else {
                    format!("holes detected for {name}; {}", notes.join("; "))
                };
            }
            Err(err) => self.refuse(ErrorScope::Operation, format!("parameters not updated: {err}")),
        }
    }

    /// Arm the Drill page's "Detect holes" click: recognize against the
    /// operation's source geometry *now* - one pass per click, never per
    /// paint frame - and commit the result as an undoable parameter edit.
    /// The geometry comes from the draft when this pane targets the
    /// operation (what the user sees is what gets stored, so a dirty
    /// draft's other edits ride along and the panel never shows holes the
    /// world does not have); a click aimed at another operation refetches
    /// from the world instead of silently flushing some other pane's
    /// unsaved typing.
    pub fn detect_holes(&mut self, name: &str) {
        let Some(entity) = model::find_by_name(&self.world, name) else {
            self.refuse(
                ErrorScope::Operation,
                format!("no operation named '{name}'"),
            );
            return;
        };
        // The holes are found for the source that the page shows, and they
        // are stored beside the numbers that it shows: the edits of the page go
        // in as one step first, or a refusal of them stops the detection.
        if name == self.op_ui.name && !self.flush_open_page("holes not detected") {
            return;
        }
        let Some(op) = model::operation_of(&self.world, &entity) else {
            self.refuse(
                ErrorScope::Operation,
                format!("'{name}' is not an operation"),
            );
            return;
        };
        let draft = name == self.op_ui.name;
        let current = if draft { &self.op_ui.params } else { &op.params };
        // The rule (which list, the turret's radial half, the refusals)
        // lives in the app, shared with the MCP `detect_holes` tool
        // (#312), so a click and an agent store the same holes.
        let src = if draft { self.op_ui.src() } else { op.src.clone() };
        match operation::detect_holes_for_ui(&self.world, name, current, op.setup.as_deref(), &src) {
            Err(why) => self.refuse(ErrorScope::Operation, why),
            Ok(operation::DetectedHoles { params, skipped, undersize, counterbores }) => {
                let page = self.picked_on(name, &op, &params);
                if draft {
                    self.op_ui.queued_params(params.clone());
                }
                self.pending.push_back(CommandKind::DetectedHoles {
                    page,
                    name: name.to_string(),
                    params,
                    notes: skipped.into_iter().chain(undersize).chain(counterbores).collect(),
                });
            }
        }
    }
}
