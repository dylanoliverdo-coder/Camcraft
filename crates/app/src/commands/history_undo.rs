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
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn redo(&mut self, world: &World) -> bool {
        match self.redo.pop() {
            Some(command) => {
                command.command.apply(world);
                self.done.push(command);
                true
            }
            None => false,
        }
    }
}
