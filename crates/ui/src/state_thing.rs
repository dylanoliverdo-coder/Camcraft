//! A thing of a document, by itself and not by its name: the document, the entity with
//! its generation, and its kind. A name can come back on another thing, and another
//! project can have the same names. An action that waits in the queue holds the thing
//! that it was for ([`CommandKind::For`]): when the thing is gone, or another project is
//! open, the action is dropped with a line in the status, and never goes to another one.
//! Provenance: our own rule; no vendor material.

use camcraft_app::world::{Entity, World};
use camcraft_app::{model, model_group, pattern_folder, program_entry, sketch};

use super::{CommandKind, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Operation,
    Entry,
    Folder,
    Profile,
    Group,
    Stock,
    Zero,
    Tool,
    Body,
    Other,
}

impl Kind {
    pub(crate) fn of(w: &World, e: &Entity) -> Self {
        type Is = fn(&World, &Entity) -> bool;
        let kinds: [(Is, Kind); 9] = [
            (model::is_operation, Kind::Operation),
            (program_entry::is_entry, Kind::Entry),
            (pattern_folder::is_pattern, Kind::Folder),
            (sketch::is_sketch, Kind::Profile),
            (model_group::is_group, Kind::Group),
            (model::is_stock, Kind::Stock),
            (model::is_wcs, Kind::Zero),
            (model::is_tool, Kind::Tool),
            (model::is_model, Kind::Body),
        ];
        kinds.iter().find(|(is, _)| is(w, e)).map_or(Kind::Other, |(_, k)| *k)
    }
}

/// The entity with its generation, and its kind. [`Aim`] has the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thing {
    entity: Entity,
    pub(crate) kind: Kind,
    /// Its name when it was taken.
    pub(crate) name: String,
}

/// What a waiting action is for: a project, and mostly a thing in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aim {
    document: String,
    thing: Option<Thing>,
}

impl CommandKind {
    /// The name of the thing that the action takes away or writes a pick to.
    fn aims_at(&mut self) -> Option<&mut String> {
        use CommandKind as C;
        match self {
            C::DeleteByName(n) | C::DeleteOperation(n) | C::DeleteTool(n) | C::DeleteFixture(n) | C::Select(Some(n)) => Some(n),
            C::SetOperationGeometry { name, .. } | C::ReplaceOperationGeometry { name, .. } | C::EditOperationLinks { name, .. } => Some(name),
            C::PickedHole(picked) => Some(&mut picked.name),
            _ => None,
        }
    }

    /// The action itself, without the thing that it holds.
    pub(crate) fn act(&self) -> &Self {
        if let CommandKind::For { act, .. } = self { act } else { self }
    }
}

impl Thing {
    pub(crate) fn name_and_id(&self) -> (&str, Entity) {
        (&self.name, self.entity)
    }
}

impl State {
    pub(crate) fn thing(&self, name: &str) -> Option<Thing> {
        let entity = model::find_by_name(&self.world, name)?;
        Some(Thing { entity, kind: Kind::of(&self.world, &entity), name: name.to_owned() })
    }

    /// The name that the thing has now; `None` when it is gone.
    pub(crate) fn name_of_thing(&self, thing: &Thing) -> Option<String> {
        let name = self.world.is_alive(thing.entity).then(|| model::name_of(&self.world, &thing.entity)).flatten()?;
        (Kind::of(&self.world, &thing.entity) == thing.kind).then_some(name)
    }

    /// `act` with the thing that it is for now.
    pub(crate) fn held(&self, mut act: CommandKind) -> CommandKind {
        let thing = act.aims_at().and_then(|n| self.thing(n));
        CommandKind::For { aim: Aim { document: self.document_key(), thing }, act: Box::new(act) }
    }

    /// Queue `act` for the thing that it names now.
    pub(crate) fn queue(&mut self, act: CommandKind) {
        let act = self.held(act);
        self.pending.push_back(act);
    }

    /// Queue the delete of each picked thing.
    pub(crate) fn queue_delete_of_picks(&mut self) {
        let held: Vec<CommandKind> = self.deletes_of_picks();
        self.pending.extend(held);
    }

    pub(super) fn deletes_of_picks(&self) -> Vec<CommandKind> {
        let one = |thing: Thing| CommandKind::For { aim: Aim { document: self.document_key(), thing: Some(thing) }, act: Box::new(CommandKind::DeleteSelected) };
        self.selected_names().iter().filter_map(|n| self.thing(n)).map(one).collect()
    }

    /// What a click in the view queued from the place `from` on holds its thing.
    pub(crate) fn hold_picks_from(&mut self, from: usize) {
        let from = from.min(self.pending.len());
        let tail: Vec<CommandKind> = self.pending.drain(from..).collect();
        for mut act in tail {
            let act = if act.aims_at().is_some() { self.held(act) } else { act };
            self.pending.push_back(act);
        }
    }

    /// Run an action that waited, if its thing is there still.
    pub(crate) fn run_for(&mut self, aim: &Aim, mut act: CommandKind) {
        if aim.document != self.document_key() {
            *self.status = "Another project is open now: an action for the one before was dropped.".into();
            return;
        }
        let Some(thing) = &aim.thing else { return self.run_queued(act) };
        let Some(now) = self.name_of_thing(thing) else {
            *self.status = format!("{} is not there any more: nothing else was changed.", thing.name);
            return;
        };
        if matches!(act, CommandKind::DeleteSelected) {
            return self.delete_things(&[now]);
        }
        if let Some(name) = act.aims_at() {
            *name = now;
        }
        self.run_queued(act);
    }
}
