//! The edits of an operation page as one command (flow slice 19): the tool,
//! the source, the parameters, the boundary, the coolant and the speed that
//! the user changed on the page land together, in one undo step, or not at
//! all.
//!
//! Each part goes through the door that it has on its own (`EditOperationLinks`,
//! `EditOperationParams`), so the page and an agent get the same refusals.
//! Provenance: our own command pattern; no vendor material.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::open_feeds::{self, OpenFeeds};
use crate::operation::{AreaControls, CoolantMode, OpParams, SrcRef};
use crate::schema::Operation;

use super::edit::EditOperationParams;
use super::edit_links::EditOperationLinks;

/// What a page changes of its operation; `None` leaves a field alone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageEdit {
    pub tool: Option<String>,
    pub src: Option<SrcRef>,
    pub params: Option<OpParams>,
    pub area: Option<AreaControls>,
    pub coolant: Option<CoolantMode>,
    /// `Some(None)` takes the operation's own speed away.
    pub spindle_rpm: Option<Option<f64>>,
    /// The feeds of `params` that nobody gave: `params` are the numbers to store then
    /// (`open_feeds`). `None`: both were given.
    pub open: Option<OpenFeeds>,
    /// Places of the page that did not lie on the part any more. The stored ones
    /// are back, and the operation waits for a look at them.
    pub lost: crate::commands::turn_places::Lost,
    /// The source on which the places in `params` were made.
    pub made_on: Option<SrcRef>,
}

impl PageEdit {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The link part: a door of its own, which seeds feeds for a new tool.
    fn links(&self) -> bool {
        self.tool.is_some() || self.src.is_some()
    }

    fn cut(&self) -> bool {
        self.params.is_some() || self.area.is_some()
    }
}

pub struct EditOperationPage {
    name: String,
    prev: Operation,
    next: Operation,
    /// The feeds that nobody gave, before and after.
    open: (OpenFeeds, OpenFeeds),
    /// The turn-review note of the hole places, as the edit door of the
    /// parameters keeps it (#8412): re-picked places clear it, undo brings it
    /// back.
    review: crate::commands::turn_places::Review,
}

/// One door of the edit.
#[derive(Clone, Copy)]
enum Part {
    Links,
    Cut,
    Rest,
}

impl EditOperationPage {
    /// Validates the whole edit against the world now. The parts are tried one
    /// after the other on the operation, which is put back before this returns.
    pub fn new(world: &World, name: &str, edit: &PageEdit) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, name).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
        let prev = model::stored_operation_of(world, &entity).ok_or_else(|| CommandError::Invalid(format!("'{name}' is not an operation")))?;
        // The doors write the review note beside the operation (#8412): both
        // go back, so that a check that is refused or only previewed changes
        // nothing of the document.
        let meta = model::operation_meta_of(world, &entity);
        let was = open_feeds::of(world, &entity);
        let put_back = || {
            open_feeds::set(world, &entity, was);
            entity.entity_view(world).set(prev.clone());
            entity.entity_view(world).set(meta.clone());
        };
        let first = Self::run(world, name, edit, &[Part::Links, Part::Cut, Part::Rest]);
        put_back();
        let (mut next, now) = match first {
            // A new tool can need the new numbers first (a narrower slot, then
            // its cutter), and they land once more over the tool's own feeds.
            // Both orders refused: neither reason is right alone (#9203). The
            // retry puts the drafted numbers in first, so a refusal after its
            // first part is judged against the drafted numbers and wins; one
            // at its first part is judged against the stored cutter and the
            // first order's reason stays.
            Err(why) if edit.links() && edit.cut() => {
                let second = Self::run_counted(world, name, edit, &[Part::Cut, Part::Links, Part::Cut, Part::Rest]);
                put_back();
                match second {
                    Ok(next) => next,
                    Err((again, done)) if done > 0 => return Err(again),
                    Err(_) => return Err(why),
                }
            }
            other => other?,
        };
        let lost = edit.lost.and(crate::commands::turn_places::landed(world, edit.made_on.as_ref(), &prev, &mut next));
        let review = crate::commands::turn_places::Review::edit(world, name, &prev, &next, lost);
        Ok(Self { name: name.to_owned(), prev, next, open: (was, now), review })
    }

    /// The review note that this edit adds: the post waits.
    #[must_use]
    pub fn asks(&self) -> Option<&str> {
        self.review.asks()
    }

    fn run(world: &World, name: &str, edit: &PageEdit, order: &[Part]) -> Result<(Operation, OpenFeeds), CommandError> {
        Self::run_counted(world, name, edit, order).map_err(|(why, _)| why)
    }

    /// [`Self::run`] that also says how many parts had landed when one was refused.
    fn run_counted(world: &World, name: &str, edit: &PageEdit, order: &[Part]) -> Result<(Operation, OpenFeeds), (CommandError, usize)> {
        for (done, part) in order.iter().enumerate() {
            Self::part(world, name, edit, *part).map_err(|why| (why, done))?;
        }
        model::find_by_name(world, name)
            .and_then(|e| Some((model::stored_operation_of(world, &e)?, open_feeds::of(world, &e))))
            .ok_or_else(|| (CommandError::NotFound(name.to_owned()), order.len()))
    }

    fn part(world: &World, name: &str, edit: &PageEdit, part: Part) -> Result<(), CommandError> {
        match part {
            Part::Links if edit.links() => EditOperationLinks::new(world, name, edit.tool.as_deref(), edit.src.clone())?.apply(world),
            Part::Cut if edit.cut() => {
                let now = model::find_by_name(world, name).and_then(|e| model::stored_operation_of(world, &e));
                let params = edit.params.clone().or(now.map(|op| op.params)).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
                let cmd = EditOperationParams::edit(world, name, params.clone(), edit.area.clone(), edit.spindle_rpm, false)?;
                match (edit.open, edit.params.is_some()) {
                    (Some(open), true) => cmd.stored(&params, open),
                    (None, true) => cmd,
                    (_, false) => cmd.beside_the_feeds(),
                }
                .apply(world);
            }
            Part::Rest => {
                if let Some(rpm) = edit.spindle_rpm.filter(|_| !edit.cut()) {
                    EditOperationParams::with_spindle_rpm(world, name, rpm)?.apply(world);
                }
                if let Some(coolant) = edit.coolant {
                    EditOperationParams::with_coolant(world, name, coolant)?.apply(world);
                }
            }
            Part::Links | Part::Cut => {}
        }
        Ok(())
    }
}

impl Command for EditOperationPage {
    fn undo_refusal(&self) -> Option<&'static str> {
        if self.next.params.face_floor_stock_refusal().is_none() {
            return self.prev.params.face_floor_stock_refusal();
        }
        None
    }

    fn apply(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            entity.entity_view(world).set(self.next.clone());
            self.review.write(world, &entity, true);
            open_feeds::set(world, &entity, self.open.1);
        }
    }

    fn invert(&self, world: &World) {
        if let Some(entity) = model::find_by_name(world, &self.name) {
            entity.entity_view(world).set(self.prev.clone());
            self.review.write(world, &entity, false);
            open_feeds::set(world, &entity, self.open.0);
        }
    }
}

#[cfg(test)]
#[path = "edit_page_tests.rs"]
mod tests;
