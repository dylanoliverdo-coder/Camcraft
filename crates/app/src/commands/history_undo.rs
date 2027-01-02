//! Undo/redo execution and refusal checks for [`History`].

use flecs_ecs::prelude::World;

use super::History;

impl History {
    pub fn undo(&mut self, world: &World) -> bool {
        self.try_undo(world).unwrap_or(false)
    }

    /// Check a contiguous undo before any step changes the document.
    #[must_use]
    pub fn undo_refusal(&self, steps: usize) -> Option<&'static str> {
        self.done.iter().rev().take(steps).find_map(|entry| entry.command.undo_refusal())
    }

    /// Attempt one inverse, leaving both stacks intact on refusal.
    pub fn try_undo(&mut self, world: &World) -> Result<bool, &'static str> {
        let _fresh = crate::looked_up::fresh();
        if let Some(why) = self.undo_refusal(1) {
            return Err(why);
        }
        match self.done.pop() {
            Some(command) => {
                tracing::debug!("undo");
                command.command.invert(world);
                self.redo.push(command);
                for frame in &mut self.groups {
                    frame.start_len = frame.start_len.min(self.done.len());
                }
                self.bump_revision();
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn redo(&mut self, world: &World) -> bool {
        let _fresh = crate::looked_up::fresh();
        match self.redo.pop() {
            Some(command) => {
                command.command.apply(world);
                self.done.push(command);
                self.bump_revision();
                true
            }
            None => false,
        }
    }

    /// Refuse a group (#6879): undo the commands it executed and put the
    /// stacks back. Inverts the group's commands in reverse order, drops
    /// them from `done`, clamps the open frames, and restores the redo stack
    /// and the saved point as they were before the group's first executed
    /// command. A refused write leaves the document and both stacks as they
    /// were. A group that executed no command keeps the live redo stack.
    ///
    /// Returns `false` when no group is open. When a command of the group
    /// refuses its inverse (`undo_refusal`), the group closes as
    /// [`History::cancel_group`] does: the commands stay on `done` as
    /// separate steps, and the refusal is logged. A wrong inverse is never
    /// forced.
    pub fn rollback_group(&mut self, world: &World) -> bool {
        let Some(mut frame) = self.groups.pop() else {
            return false;
        };
        let start = frame.start_len.min(self.done.len());
        if let Some(why) = self.done[start..].iter().rev().find_map(|entry| entry.command.undo_refusal()) {
            tracing::warn!(
                why,
                label = %frame.label,
                "rollback_group: a command refuses its inverse; its group stays on the undo stack"
            );
            self.hand_before_up(frame.before.take());
            return true;
        }
        tracing::debug!(label = %frame.label, count = self.done.len() - start, "rollback_group");
        let rolled: Vec<_> = self.done.drain(start..).rev().collect();
        for entry in &rolled {
            entry.command.invert(world);
        }
        for f in &mut self.groups {
            f.start_len = f.start_len.min(self.done.len());
        }
        match frame.before {
            Some(before) => {
                self.redo = before.redo;
                self.saved = before.saved;
            }
            // No command ran in the group, only redos: undo them as steps,
            // so they stay redoable.
            None => self.redo.extend(rolled),
        }
        self.bump_revision();
        true
    }
}
