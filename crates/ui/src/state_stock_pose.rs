//! The Stock page's pose (#2576): the draft's turn from its axis choice,
//! the one `SetStock` that Apply lands through, and the plain-English note
//! the page shows before a simulation when the simulation cannot cut the
//! drafted stock. The note asks the simulation's own law
//! (`stock_follow::sim_frame`), so the page and the refusal never differ.
//! Provenance: our own page state over our own stock command.

use camcraft_app::commands::{SetStock, from_euler_degrees};
use camcraft_app::geometry::Point3;
use camcraft_app::geometry::stock_axis::stock_axis_rot;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_follow::sim_frame;
use camcraft_app::wcs_origin_watch::OriginWatch;

use super::{ErrorScope, State, StockUi};

/// The note for a stock the simulation refuses as tilted.
pub const SIM_NOTE_TILTED: &str = "The simulation cannot cut a stock that is tilted off the X, Y and Z axes yet. \
     The viewport shows it, but the simulation stops with a message.";

impl StockUi {
    /// Back to the first numbers for a setup without a stock (#8276). The
    /// fit margins are no part of the stock, so they stay.
    pub(crate) fn reset_stock(&mut self) {
        *self = Self {
            fit_margin: self.fit_margin,
            fit_per_side: self.fit_per_side,
            fit_sides: self.fit_sides,
            ..Self::default()
        };
    }

    /// The draft's shape, as Apply sends it.
    #[must_use]
    pub fn draft_shape(&self) -> StockShape {
        match self.shape {
            1 => StockShape::Cylinder { diameter: self.diameter, height: self.height },
            2 => StockShape::FromModel { source: self.source.clone() },
            _ => StockShape::Box { dx: self.dx, dy: self.dy, dz: self.dz },
        }
    }

    /// The draft's turn; `None` when a Custom angle is not a number.
    #[must_use]
    pub fn draft_rot(&self) -> Option<[f64; 4]> {
        stock_axis_rot(self.axis, self.angles_deg)
    }

    /// The note the page shows when the simulation cannot cut the
    /// drafted stock as it is turned; `None` when it can. Since #2758 the
    /// simulation cuts a box or a cylinder laid along X or Y, so only a
    /// stock tilted off the axes (`OBLIQUE_STOCK`) gets the note.
    #[must_use]
    pub fn sim_note(&self) -> Option<&'static str> {
        let rot = self.draft_rot()?;
        let loc = Location { pos: Point3::new(self.x, self.y, self.z), rot };
        sim_frame(&self.draft_shape(), loc).err().map(|_| SIM_NOTE_TILTED)
    }
}

impl State {
    /// The next `sync_setup_ui` reads the document again: the drafts of a
    /// refused edit go.
    pub(crate) fn drop_setup_drafts(&mut self) {
        self.ui_synced_doc = self.doc_version.wrapping_sub(1);
    }

    /// The room between the stock and the parts, for the fields "Add sides",
    /// "Add top" and "Add bottom". The first read of a stock also picks the
    /// size mode: a box around the parts reads "Around the model", each other
    /// stock "Fixed size". After that the mode is the user's, and so is one
    /// field for four different sides (the page says them) until they change.
    pub(super) fn sync_stock_room(&mut self, setup: Option<&str>, stock_name: &str) {
        let sides = camcraft_app::stock_fit::sides(&self.world, setup);
        if let Some(sides) = sides {
            let first = self.stock_ui.fit_read.as_ref().is_none_or(|(id, name)| *id != self.history.identity() || name != stock_name);
            let moved = self.stock_ui.fit_sides[..4] != sides[..4];
            self.stock_ui.fit_sides = sides;
            if (first || moved) && !sides[..4].iter().all(|s| s == &sides[0]) {
                self.stock_ui.fit_per_side = true;
            }
        } else if !self.stock_ui.fit_per_side {
            // This stock has no sides of its own, and the page shows one field
            // for the four: the sides that another setup left in the draft
            // are not used.
            let side = self.stock_ui.fit_sides[0];
            self.stock_ui.fit_sides[..4].fill(side);
        }
        // A lathe's bar about the parts reads its own room, so an edit of one
        // field never changes another one.
        let lathe = camcraft_app::part_in_spindle::work_kind(&self.world, setup) == camcraft_app::machine::Kind::Lathe;
        let bar = if lathe { camcraft_app::stock_fit::bar(&self.world, setup) } else { None };
        // A bar that is laid along X or Y reads no room back; its clamp stays
        // what the draft had, or turning it back would give 0 mm to clamp.
        if let Some((margin, clamp)) = bar {
            self.stock_ui.fit_clamp = clamp;
            self.stock_ui.fit_margin = margin;
        }
        if camcraft_app::setup::stock_entity(&self.world, setup).is_none() {
            self.stock_ui.fit_read = None;
            return;
        }
        let read = (self.history.identity(), stock_name.to_owned());
        if self.stock_ui.fit_read.as_ref() != Some(&read) {
            self.stock_ui.fixed = sides.is_none() && bar.is_none();
            self.stock_ui.fit_read = Some(read);
        }
    }

    /// `CommandKind::SetStock`: the Stock page's shape at `pos` turned by
    /// `yaw_deg` about Z, through the app's finite-angle law (#6884).
    /// `quat_from_yaw` substitutes the identity for a non-finite angle, so
    /// before this a NaN yaw set the stock unrotated and still said "stock
    /// set" - the silent wrong answer, refused here by name instead.
    pub(super) fn dispatch_set_stock_yaw(&mut self, shape: StockShape, pos: [f64; 3], yaw_deg: f64) {
        match from_euler_degrees([0.0, 0.0, yaw_deg]) {
            Ok(rot) => self.dispatch_set_stock(shape, pos, rot),
            Err(err) => self.refuse(ErrorScope::Setup, format!("stock not set: {err}")),
        }
    }

    /// One undoable `SetStock` for the active setup's stock at `pos`
    /// turned `rot`; a refusal is shown on the Setup scope.
    pub(super) fn dispatch_set_stock(&mut self, shape: StockShape, pos: [f64; 3], rot: [f64; 4]) {
        let location = Location { pos: Point3::new(pos[0], pos[1], pos[2]), rot };
        match SetStock::new(&self.world, shape, location) {
            Ok(command) => self.land_stock(command, "stock set"),
            Err(err) => self.refuse(ErrorScope::Setup, format!("stock not set: {err}")),
        }
    }
}

impl State {
    /// #8281: append to the status line "; G57 moved with the stock from
    /// X.. to X.." for each anchored origin the command since `watch`
    /// carried with a changed stock, and "; G57 stayed: moved off its
    /// point" for each such change left behind; the posted word names the
    /// WCS. The drain calls this after each frame's batch of commands,
    /// every landed import, every agent call and the AI chat's Undo Turn,
    /// so no path moves an anchored origin without a word. The same words
    /// go to the origin notice, a toast that stays until it is closed.
    pub(crate) fn tell_moved_origins(&mut self, watch: &OriginWatch) {
        // A stock that is only proposed goes to the parts after the command,
        // and its origins with it: one word for both, from before to after.
        self.follow_with_proposed_stock();
        let notes = watch.notes(&self.world);
        if notes.is_empty() {
            return;
        }
        let text: String = notes.iter().map(|n| format!("; {n}")).collect();
        *self.status = format!("{}{text}", self.status);
        // The status is written over at the next click or agent call; the
        // notice keeps the words, whole, until it is closed.
        self.origin_notice.tell(&notes);
    }

    /// The AI chat's Undo Turn (it takes back the turn's history steps
    /// directly, not through the queue), naming the origins it carried.
    pub(crate) fn undo_ai_turn(&mut self, turn_id: u64) {
        let watch = OriginWatch::take(&self.world);
        self.ai_chat.undo_turn(turn_id, &self.world, &mut self.history, &mut self.doc_version, &mut self.status);
        self.tell_moved_origins(&watch);
    }

    /// #8281: "; G54 kept where it is (program Z holds); click a cell to
    /// place it on the new stock" for each origin a face to size held
    /// (its anchor dropped). Empty when none.
    pub(super) fn fixed_origins_text(fixed: &[String]) -> String {
        fixed.iter().map(|w| format!("; {w} kept where it is (program Z holds); click a cell to place it on the new stock")).collect()
    }
}

#[cfg(test)]
#[path = "state_stock_pose_tests.rs"]
mod tests;
