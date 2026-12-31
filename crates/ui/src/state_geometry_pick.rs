//! The geometry-list command of a viewport pick, and its double-click form
//! (#5890). Provenance: our own routing over `SetOperationGeometry`; no
//! outside source.

use camcraft_app::commands::SetOperationGeometry;
use camcraft_app::operation::GeoSel;

use crate::state::{ErrorScope, State};

impl State {
    /// Drop the viewport's pick highlight (#6366, #6907): a cancelled picker
    /// or an undone or redone step must not leave the old pick lit until the
    /// pointer moves. The next hover pass draws what is under the cursor.
    pub(crate) fn clear_pick_highlight(&mut self) {
        self.hover = None;
        self.hover_mesh = None;
    }

    /// Run `SetOperationGeometry`. With `replace`, first undo the step the
    /// previous pick made - only if it is still the newest - so a
    /// double-click is one undo step, never two.
    pub(crate) fn set_geometry(&mut self, name: &str, items: Vec<GeoSel>, replace: bool) {
        // Only the step the first click of this very double-click made, on
        // this very operation (#5890): `last_pick_entry` is cleared when a
        // click makes no step, and carries the operation it was made on.
        let prior = self.last_pick_entry.take();
        if replace
            && let Some((op, id)) = prior
            && op == name
            && self.history.undo_if_top(&self.world, id)
        {
            self.doc_version += 1;
        }
        match SetOperationGeometry::new(&self.world, name, items) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.last_pick_entry = self.history.top_id().map(|id| (name.to_owned(), id));
                self.doc_version += 1;
                *self.status = format!("geometry selection updated for {name}");
            }
            Err(err) => {
                self.refuse(ErrorScope::Operation, format!("geometry selection not updated: {err}"));
            }
        }
    }
}
