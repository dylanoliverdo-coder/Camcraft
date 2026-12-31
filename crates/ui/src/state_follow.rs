//! What follows the document after the commands of a frame: things that no
//! command knows of, because they come from what the document says now.
//! Each one keeps what it saw last and does nothing while that stands.
//! Provenance: our own document law; no vendor material.

use crate::state::{CommandKind, State, UiTarget};

#[path = "state_heights_follow.rs"]
mod heights;
#[path = "state_stock_follow.rs"]
mod stock;

/// What each follower saw at its last look.
#[derive(Default)]
pub(crate) struct Follow {
    /// The work zeros: a fixed height keeps its place in the part.
    zeros: heights::ZeroSeen,
    /// The proposed stocks: each is a block around the parts.
    proposals: stock::ProposalsSeen,
    /// A number field with the focus holds a value that is not in the
    /// document yet; Quit, Close and Activate wait for it (`hold_for_caret`).
    caret: Caret,
}

/// The state of a value that is still under the caret.
#[derive(Default)]
struct Caret {
    /// A number field has the focus, as the shell saw at the last frame.
    focus: bool,
    /// The shell is to take the focus from the field, so that it commits.
    blur: bool,
    /// What waits, and the passes that it still waits.
    held: Vec<(CommandKind, u8)>,
}

impl State {
    pub(crate) fn follow_the_document(&mut self) {
        // First (#8281): it can move a block with its work zero, and then it
        // counts the document on. The lines below read both.
        self.follow_with_proposed_stock_and_tell();
        // In any order: the subject is the target and the picks, and the places are
        // in the draft of the page. Neither step reads what the other one writes.
        self.follow_subject();
        self.page_to_the_part();
        // No operation page draws now that would bring its draft up to date.
        if !matches!(self.pane_target(), UiTarget::Operation(_)) {
            self.sync_ops_ui();
        }
        self.note_moved_zero();
        self.say_applied_edits();
        self.start_waiting_mode();
    }
}

impl State {
    /// Run the queued commands. True when one of them waits for a number that
    /// is still typed on the operation page: it stays first in the queue.
    pub(crate) fn run_queue(&mut self) -> bool {
        while let Some(action) = self.pending.pop_front() {
            // A number that is still being typed is on the screen and not in
            // the draft: let its field end first (a drawn frame), then run the
            // command. Two drains without a draw hold both times. For a
            // field of the page every command waits, so a new one needs no entry.
            let waits = crate::op_draft::needs_the_page(&action, &self.op_ui.name).is_some()
                || (self.op_page.typing_here && !crate::op_draft::leaves_the_caret(&action));
            if self.op_page.typing && waits {
                self.pending.push_front(action);
                self.op_page.end_typing = true;
                return true;
            }
            let Some(action) = self.hold_for_caret(action) else { continue };
            let _span = crate::frame_cost::span("commands/run");
            self.run_queued(action);
        }
        false
    }

    /// A Quit, Close or Activate that comes while a number field has the focus
    /// waits for the field to give its value up: the document is dirty, or not,
    /// only after the value landed. Gives the action back when it may run now.
    pub(crate) fn hold_for_caret(&mut self, action: CommandKind) -> Option<CommandKind> {
        let caret = &mut self.follow.caret;
        if caret.focus && matches!(action, CommandKind::ActivateDocument(_) | CommandKind::CloseDocument(_) | CommandKind::Quit) {
            (caret.focus, caret.blur) = (false, true);
            caret.held.push((action, 2));
            return None;
        }
        Some(action)
    }

    /// What waited for a field is queued again after its passes.
    pub(crate) fn release_held_for_caret(&mut self) {
        for (action, passes) in std::mem::take(&mut self.follow.caret.held) {
            if passes <= 1 {
                self.pending.push_back(action);
            } else {
                self.follow.caret.held.push((action, passes - 1));
            }
        }
    }

    /// Each frame: whether a number field has the focus now. True when the
    /// shell is to take the focus from it.
    pub(crate) fn caret_frame(&mut self, focus: bool) -> bool {
        self.follow.caret.focus = focus;
        std::mem::take(&mut self.follow.caret.blur)
    }
}
