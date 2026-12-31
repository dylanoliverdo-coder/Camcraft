//! The proposed stock follows the models of the window's document (flow slice
//! 6): after an import, a move, a replace, a delete or an undo the block is
//! around what is there now, with the room that it had. The user's "Use this
//! stock" then states what the page shows. A stated stock stays where it is;
//! the Issues card says when it no longer holds the model (`stock_reasons`).
//!
//! Provenance: our own document law; no vendor material.

use camcraft_app::stock_proposal::{self, Fitted};
use camcraft_app::setup;

use crate::state::State;

/// The proposals at the last look, by setup, for one document.
#[derive(Default)]
pub(crate) struct ProposalsSeen {
    document: u64,
    version: Option<u64>,
    fitted: Vec<(String, Fitted)>,
}

impl State {
    /// At the end of a frame: the same for a change that no command of the
    /// window brought, with the origins that went along named (#8281).
    pub(crate) fn follow_with_proposed_stock_and_tell(&mut self) {
        if self.follow.proposals.version != Some(self.doc_version) || self.follow.proposals.document != self.history.identity() {
            self.tell_moved_origins(&camcraft_app::wcs_origin_watch::OriginWatch::take(&self.world));
        }
    }

    /// After the commands of a frame: put each proposed stock around the
    /// parts again when they moved. Runs only when the document changed.
    pub(crate) fn follow_with_proposed_stock(&mut self) {
        let document = self.history.identity();
        if self.follow.proposals.version == Some(self.doc_version) && self.follow.proposals.document == document {
            return;
        }
        let last = std::mem::take(&mut self.follow.proposals);
        let known = if last.document == document { last.fitted } else { Vec::new() };
        let names = setup::names(&self.world);
        let names = if names.is_empty() { vec![String::new()] } else { names };
        let mut moved = false;
        let mut fitted = Vec::new();
        for name in names {
            let ctx = Some(name.as_str()).filter(|n| !n.is_empty());
            let before = known.iter().find(|(n, _)| *n == name).map(|(_, f)| *f);
            if let Some(before) = &before {
                moved |= stock_proposal::follow(&self.world, ctx, before);
            }
            // No part at the moment: the room is kept for the next one.
            let now = stock_proposal::fitted(&self.world, ctx).or(before.filter(|_| stock_proposal::of_setup(&self.world, ctx)));
            fitted.extend(now.map(|f| (name, f)));
        }
        if moved {
            // The page, the view and the caches read the new block.
            self.doc_version += 1;
        }
        self.follow.proposals = ProposalsSeen { document, version: Some(self.doc_version), fitted };
    }
}

#[cfg(test)]
#[path = "state_stock_follow_tests.rs"]
mod tests;
