//! #9636: the feeds that nobody gave on the open page. The page shows the feeds that run,
//! and the draft goes back to the document with the stored numbers (`open_feeds`): each
//! rule of a tool or a merge works on those. A feed that the user changes is given.
//!
//! Provenance: our own page law.

use camcraft_app::model;
use camcraft_app::open_feeds::{self, OpenFeeds, pair, put};
use camcraft_app::operation::OpParams;
use camcraft_app::world::Entity;

use super::{Fields, op_of};
use crate::state::{OpUi, State};

/// The two feeds as they are stored, and as the page shows them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    stored: (f64, f64),
    runs: (f64, f64),
}

impl OpUi {
    /// The parameters to store for `params` on this page, and the feeds that nobody gave.
    pub(crate) fn stored_form(&self, mut params: OpParams) -> (OpParams, OpenFeeds) {
        let (Some(shown), Some(now)) = (self.shown, pair(&params)) else { return (params, self.open) };
        let left = |open: bool, now: f64, runs: f64| open && now.to_bits() == runs.to_bits();
        let open = OpenFeeds { feed: left(self.open.feed, now.0, shown.runs.0), plunge_feed: left(self.open.plunge_feed, now.1, shown.runs.1) };
        put(&mut params, (if open.feed { shown.stored.0 } else { now.0 }, if open.plunge_feed { shown.stored.1 } else { now.1 }));
        (params, open)
    }

    /// The same of the draft itself.
    pub(crate) fn to_store(&self) -> (OpParams, OpenFeeds) {
        self.stored_form(self.params.clone())
    }

    /// The draft has the stored numbers again.
    pub(crate) fn hide_running_feeds(&mut self) {
        (self.params, self.open) = self.to_store();
        self.shown = None;
    }

    /// A field of the page took the number `typed` for the feed at the address `at`. An open
    /// feed is given then, also where the text is the one that was shown: the number of the
    /// text, as a field over the stored one takes it.
    pub(crate) fn give_feed_at(&mut self, at: usize, typed: f64) {
        let which = open_feeds::feed_at(&mut self.params, at);
        let (Some(now), Some(shown), open) = (pair(&self.params), self.shown, self.to_store().1) else { return };
        let given = |which: bool, open: bool, now: f64| if which && open { typed } else { now };
        put(&mut self.params, (given(which.feed, open.feed, now.0), given(which.plunge_feed, open.plunge_feed, now.1)));
        // What is given is no more the number that runs for a mark.
        let left = open.without(which);
        self.shown = Some(Shown {
            stored: (given(which.feed, open.feed, shown.stored.0), given(which.plunge_feed, open.plunge_feed, shown.stored.1)),
            ..shown
        });
        self.open = left;
    }
}

impl State {
    /// The fields of the operation `entity` as the document stores them.
    pub(crate) fn fields_of(&self, entity: &Entity) -> Option<Fields> {
        Some(Fields::of(&model::stored_operation_of(&self.world, entity)?, open_feeds::of(&self.world, entity)))
    }

    pub(crate) fn stored_fields(&self, name: &str) -> Option<Fields> {
        model::find_by_name(&self.world, name).filter(|_| !name.is_empty()).and_then(|e| self.fields_of(&e))
    }

    /// The page shows the feeds that its draft runs, with its tool.
    pub(crate) fn show_running_feeds(&mut self) {
        self.op_ui.hide_running_feeds();
        let (open, Some(stored)) = (self.op_ui.open, pair(&self.op_ui.params)) else { return };
        if !open.any() {
            return;
        }
        let setup = op_of(self, &self.op_ui.name).and_then(|op| op.setup);
        open_feeds::lower(&self.world, &mut self.op_ui.params, open, &self.op_ui.tool, setup.as_deref());
        self.op_ui.shown = pair(&self.op_ui.params).map(|runs| Shown { stored, runs });
    }

    /// Another tool on the open page: what the document will have then.
    pub(crate) fn put_tool_in_draft(&mut self, tool: &str) {
        self.op_ui.hide_running_feeds();
        self.seed_tool_in_draft(tool);
        self.show_running_feeds();
    }
}
