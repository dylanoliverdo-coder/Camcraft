//! Labelled command batching (#1942): fold multiple commands into one
//! `History` undo/redo step (`BatchCommand`), so a multi-call AI chat
//! turn reverts in a single `Ctrl+Z`.
//!
//! Provenance: standard Command-pattern composite batching over our own
//! `Command` trait; clean-room, no external code.

use flecs_ecs::prelude::World;

use super::{Command, History, HistoryEntry, next_history_id};

pub(super) struct GroupFrame {
    pub(super) label: String,
    pub(super) start_len: usize,
    /// The redo stack and the saved point just before the group's first
    /// executed command cleared them (#6879). `None` until a command runs in
    /// the group: opening, committing or cancelling a group never moves the
    /// live redo stack, so undo and redo inside an open group (an AI turn)
    /// behave as outside one. Only [`History::rollback_group`] puts it back.
    pub(super) before: Option<Before>,
}

pub(super) struct Before {
    pub(super) redo: Vec<HistoryEntry>,
    pub(super) saved: Option<usize>,
}

impl History {
    /// Begin a labelled undo group (`BatchCommand`) so commands executed
    /// before [`Self::commit_group`] fold into one undo/redo step (#1942).
    pub fn begin_group(&mut self, label: impl Into<String>) {
        self.groups.push(GroupFrame {
            label: label.into(),
            start_len: self.done.len(),
            before: None,
        });
    }

    /// Fold commands executed since the matching [`Self::begin_group`] into
    /// one [`BatchCommand`] undo step. Empty groups add nothing and return `false`.
    pub fn commit_group(&mut self) -> bool {
        let Some(mut frame) = self.groups.pop() else {
            return false;
        };
        self.hand_before_up(frame.before.take());
        let folded = commit_frame(frame, &mut self.done, &mut self.saved);
        if folded {
            self.bump_revision();
        }
        folded
    }

    /// Close the innermost open group without collapsing its commands into one batch.
    pub fn cancel_group(&mut self) -> bool {
        match self.groups.pop() {
            Some(mut frame) => {
                self.hand_before_up(frame.before.take());
                true
            }
            None => false,
        }
    }

    /// True while an undo group opened by [`Self::begin_group`] is active.
    #[must_use]
    pub fn in_group(&self) -> bool {
        !self.groups.is_empty()
    }

    /// Called by [`History::execute`] before a command clears the redo
    /// stack: the innermost group keeps the stack and the saved point at its
    /// first command, so a rollback can restore them (#6879).
    pub(super) fn keep_state_before_group_change(&mut self) {
        if let Some(frame) = self.groups.last_mut()
            && frame.before.is_none()
        {
            frame.before = Some(Before {
                redo: std::mem::take(&mut self.redo),
                saved: self.saved,
            });
        }
    }

    /// A closed group's commands stay applied, so the state before them is
    /// the state before the enclosing group too, unless that group already
    /// ran a command of its own.
    pub(super) fn hand_before_up(&mut self, before: Option<Before>) {
        if let (Some(before), Some(parent)) = (before, self.groups.last_mut())
            && parent.before.is_none()
        {
            parent.before = Some(before);
        }
    }
}

fn commit_frame(frame: GroupFrame, done: &mut Vec<HistoryEntry>, saved: &mut Option<usize>) -> bool {
    if done.len() <= frame.start_len {
        return false;
    }
    if let Some(s) = *saved {
        if s == done.len() {
            *saved = Some(frame.start_len + 1);
        } else if s > frame.start_len {
            *saved = None;
        }
    }
    let commands: Vec<Box<dyn Command>> = done
        .drain(frame.start_len..)
        .map(|entry| entry.command)
        .collect();
    let batch = BatchCommand::new(frame.label.clone(), commands);
    tracing::debug!(label = %frame.label, count = batch.len(), "commit_group");
    done.push(HistoryEntry {
        id: next_history_id(),
        label: Some(frame.label),
        command: Box::new(batch),
    });
    true
}

/// One undoable/redoable unit made of commands executed in order.
pub struct BatchCommand {
    label: String,
    commands: Vec<Box<dyn Command>>,
}

impl BatchCommand {
    /// Wrap `commands` (in execution order) under a human-readable `label`.
    #[must_use]
    pub fn new(label: impl Into<String>, commands: Vec<Box<dyn Command>>) -> Self {
        Self {
            label: label.into(),
            commands,
        }
    }

    /// The label given when the batch was opened.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Number of inner commands grouped into this batch.
    #[must_use]
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// True when the batch contains no commands.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }
}

impl Command for BatchCommand {
    fn undo_refusal(&self) -> Option<&'static str> {
        self.commands.iter().rev().find_map(|cmd| cmd.undo_refusal())
    }

    fn apply(&self, world: &World) {
        for cmd in &self.commands {
            cmd.apply(world);
        }
    }

    fn invert(&self, world: &World) {
        for cmd in self.commands.iter().rev() {
            cmd.invert(world);
        }
    }
}
