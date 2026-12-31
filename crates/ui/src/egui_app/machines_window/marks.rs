//! #6570: the favourite marks of the machine library. The star cell and the
//! detail card's star button are the shared scaffold's (flow v2 slice 31);
//! this file ties the machine rows to it. A mark is a line of the user's
//! preferences (`LibraryPrefs`): clicking one writes the file and queues no
//! command, and the row stays where it is selected.
//! Provenance: our own glue; no
//! HSMWorks material involved.

use super::rows::Row;
use crate::egui_app::library_view::list::ListRow;
use crate::state::State;

/// The words of the star button of the detail card (the shared scaffold's).
#[cfg(test)]
pub(crate) use crate::egui_app::library_view::list::{ADD, REMOVE};

impl ListRow for Row {
    fn index(&self) -> usize {
        self.index
    }
    fn key(&self) -> &str {
        &self.key
    }
    fn cell(&self, column: usize) -> &str {
        self.cells.get(column).map_or("", String::as_str)
    }
    fn id(&self) -> &str {
        &self.id
    }
    fn favorite(&self) -> bool {
        self.favorite
    }
    fn refused(&self) -> bool {
        self.refused
    }
    fn hover(&self) -> &str {
        &self.from
    }
}

/// Star or unstar machine `id` and write the preferences.
pub(super) fn toggle(state: &mut State, id: &str) {
    state.session_prefs.library.toggle_machine(id);
    state.persist_prefs();
}
