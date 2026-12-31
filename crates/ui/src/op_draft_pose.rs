//! The places that a page has and that are not applied follow the part: hole
//! lists, start points, the ends of a slot. The page and the operation that it
//! was read from move together, before they are compared, applied or shown.
//! Provenance: our own page law and turn law (#8412); no vendor material.

use camcraft_app::commands::turn_places::{Lost, PagePlaces};
use camcraft_app::commands::{EditOperationPage, PageEdit};
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::schema::Operation;

use super::{Fields, op_of};
use crate::state::{ErrorScope, OpUi, State, World};

impl OpUi {
    /// The places of the page are those of `op`.
    pub(super) fn read_places(&mut self, world: &World, op: &Operation) {
        self.places = Some(PagePlaces::of(world, &Operation { src: self.src(), ..op.clone() }));
        self.stood = Some((self.src(), self.params.clone()));
    }

    fn moved(&self, world: &World, op: &Operation) -> bool {
        let (Some(base), Some(places)) = (&self.base, &self.places) else { return false };
        places.moved(world, &Operation { src: places.src().clone(), ..op.clone() }, &base.params)
    }

    /// Take the page to where the source of its places lies now. True when a
    /// pending place does not lie there any more.
    fn follow(&mut self, world: &World, op: &Operation) -> bool {
        let moved = self.moved(world, op);
        let src = self.src();
        let (Some(base), Some(places)) = (self.base.as_deref_mut(), &self.places) else { return false };
        // A place that the user made after the new Source was on the page is
        // of the new Source.
        let looked = self.stood.as_ref().is_some_and(|(stood, _)| *stood == src);
        let made = self.stood.as_ref().is_some_and(|(_, params)| *params != self.params);
        let again = looked && self.stood.as_ref().is_some_and(|(_, params)| PagePlaces::pending(params, &self.params));
        if !moved && looked && !made && *places.src() == base.src && base.src == op.src {
            return false;
        }
        if base.src != op.src {
            PagePlaces::untouched(&op.params, &mut base.params, &mut self.params);
        }
        let of = Operation { src: places.src().clone(), ..op.clone() };
        let lost = if moved || of.src != base.src { places.follow(world, &of, &mut base.params, &mut self.params) } else { Lost::default() };
        // A new place under another Source takes no other place over: those have to
        // lie there too.
        let mut late = Lost::default();
        if again && src != of.src && let Some((_, before)) = &self.stood {
            let mut before = before.clone();
            if moved || of.src != base.src {
                let _ = places.follow(world, &of, &mut base.params.clone(), &mut before);
            }
            late = PagePlaces::adopt(world, &Operation { src: src.clone(), ..op.clone() }, &before, &base.params, &mut self.params);
        }
        let lost = lost.and(late);
        self.lost = self.lost.and(lost);
        // A place belongs to the source on which it was made, until it is applied
        // or made again.
        let page = Operation { src: src.clone(), params: self.params.clone(), ..op.clone() };
        let own = src == of.src || again || !PagePlaces::pending(&base.params, &self.params)
            || places.owns(world, &page);
        self.places = Some(PagePlaces::of(world, if own { &page } else { &of }));
        self.stood = Some((src, self.params.clone()));
        lost.any()
    }
}

impl State {
    /// THE RULE: the page stands on the source of its places when the window takes a click or
    /// a key. The document changes while commands run (`run`, and the drain of
    /// a frame), and this is their last step. So each place is made where the
    /// source lies at that moment, and each move takes it along once, in any
    /// order of the two within a frame.
    ///
    /// It is also their first step: a source that was chosen since then is read
    /// before it moves, and a door outside the commands (an import that lands
    /// in a hidden window) is caught up.
    pub(crate) fn page_to_the_part(&mut self) {
        let Some(op) = self.entity_of_draft(&self.op_ui).and_then(|e| model::operation_of(&self.world, &e)) else { return };
        self.follow_open_page(&op);
    }

    pub(crate) fn page_before_commands(&mut self) {
        #[cfg(test)]
        if op_of(self, &self.op_ui.name).is_some_and(|op| self.op_ui.moved(&self.world, &op)) {
            self.op_page.late += 1;
        }
        self.page_to_the_part();
    }

    pub(super) fn follow_open_page(&mut self, op: &Operation) {
        if self.op_ui.follow(&self.world, op) {
            let name = self.op_ui.name.clone();
            self.places_dropped(&name);
        }
    }

    /// The same for a page that waits to be applied.
    pub(super) fn follow_draft(&mut self, draft: &mut OpUi, op: &Operation) {
        if draft.follow(&self.world, op) {
            self.places_dropped(&draft.name);
        }
    }

    /// A later line of the same frame does not hide it (`say_applied_edits`).
    fn places_dropped(&mut self, name: &str) {
        let line = format!("{}: the part moved or changed, and places that were not applied could not follow it. They are dropped: pick them again", self.op_label(name));
        *self.status = line.clone();
        self.op_page.dropped_places = Some(line);
    }

    /// A pick that waits in the queue keeps the page that it was made on.
    pub(crate) fn picked_on(&self, name: &str, op: &Operation, picked: &OpParams) -> Box<OpUi> {
        let mut page = OpUi::from_op(name, op);
        page.read_places(&self.world, op);
        page.params = picked.clone();
        Box::new(page)
    }

    /// Whether the part moved since that page: a command stood before the pick.
    pub(crate) fn picked_elsewhere(&self, page: &OpUi) -> bool {
        op_of(self, &page.name).is_some_and(|op| page.moved(&self.world, &op))
    }

    /// Whether the operation got another Source since that page.
    pub(crate) fn other_source(&self, page: &OpUi) -> bool {
        op_of(self, &page.name).zip(page.base.as_deref()).is_some_and(|(op, base)| op.src != base.src)
    }

    /// The parameters of that pick where the part lies now, when a command
    /// before it moved the part. An error: the pick has nothing left to store.
    pub(crate) fn picked_here(&mut self, mut page: OpUi) -> Result<Option<OpParams>, ()> {
        if !self.picked_elsewhere(&page) && !self.other_source(&page) {
            return Ok(None);
        }
        let Some((edit, n)) = self.edit_of_draft(&mut page) else { return Err(()) };
        if edit.lost.any() || self.other_source(&page) {
            if let Ok(command) = EditOperationPage::new(&self.world, &page.name, &edit) {
                self.land_page_edit(&page.name, command, &edit, n);
            }
            return Err(());
        }
        edit.params.map(Some).ok_or(())
    }

    /// The open page's draft as an operation, for the rows that read one;
    /// `op` itself on another page.
    pub(crate) fn drafted_operation(&self, name: &str, op: Operation) -> Operation {
        if self.op_ui.name != name {
            return op;
        }
        let Fields { tool, src, area, coolant, spindle_rpm, .. } = Fields::of_draft(&self.op_ui);
        // As the page shows it: with the feeds that run.
        Operation { tool, src, params: self.op_ui.params.clone(), area, coolant, spindle_rpm, ..op }
    }

    /// The `EditOperationPage` command. A command before it in the queue (an
    /// Undo, then Apply) can have moved the part: the edits are then read again
    /// from their page.
    pub(crate) fn run_page_edit(&mut self, draft: OpUi, edit: &PageEdit, n: usize) {
        if self.picked_elsewhere(&draft) || self.other_source(&draft) {
            self.land_draft("parameters not updated", draft);
            return;
        }
        match EditOperationPage::new(&self.world, &draft.name, edit) {
            Ok(command) => self.land_page_edit(&draft.name, command, edit, n),
            Err(why) => self.refuse(ErrorScope::Operation, format!("parameters not updated: {why}")),
        }
    }
}
