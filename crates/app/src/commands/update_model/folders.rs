//! #8636, #8811: a new version of a part can hold its shape turned. The
//! direction of a pattern folder stays, as after a turn of the part (#8412),
//! and so do the places that an operation stores. A turn cannot be read safely
//! from a new mesh. So each new shape of a model asks for a review, in the same
//! undo step, and the post waits: each folder for the direction of its copies,
//! as a turn of that model does (`Changes::model`), and each operation that
//! stores a place on the model for its places.
//! Provenance: our own pattern folder and review note laws.

use flecs_ecs::prelude::{Entity, World};

use crate::commands::turn_places::{Folders, Placed, each_folder, placed_on, replaced_on, turned_exempt, write_folders, write_placed};
use crate::geometry::{Mesh, revision};
use crate::model;

/// What a new version asks to review.
#[derive(Default)]
pub(super) struct Asked {
    folders: Folders,
    places: Placed,
    /// What only an import over a vise or a plate asks (#9842, [`Asked::own_edit`]).
    replaced: Placed,
}

impl Asked {
    /// What the new `mesh` of `entity` (named `name`) asks to review.
    /// The same shape again, in the model and in each of its `FromModel` stock
    /// `copies`, asks nothing. A copy can hold another shape than the model of its
    /// name (#7475), and the update writes the new mesh into it, so its own shape
    /// counts too. A vise or a plate that no operation cuts asks nothing for its old
    /// shape, by the one rule of the load (`turned_exempt`); each other fixture can be
    /// the part. So can the jaw that an import puts in its place: its new shape in a stock
    /// asks for the places. No folder was made for it, so none asks.
    pub(super) fn of(world: &World, name: &str, entity: &Entity, copies: &[Entity], mesh: &Mesh) -> Self {
        let replaced = replaced_on(world, name, entity, &mesh.facets);
        let asked = if turned_exempt(world, name, entity) {
            Self { replaced, ..Self::default() }
        } else {
            Self { folders: each_folder(world), places: placed_on(world, name, entity, &mesh.facets), replaced }
        };
        if asked.folders.is_empty() && asked.places.is_empty() && asked.replaced.is_empty() {
            return asked;
        }
        let new = revision::signature(&model::features_of_local(&mesh.facets));
        let same = |e: &Entity| model::geometry_signature(world, e) == Some(new);
        // A copy with no facets has no shape to turn.
        let copy_same = |e: &Entity| model::geometry_signature(world, e).is_none() || same(e);
        if same(entity) && copies.iter().all(copy_same) { Self::default() } else { asked }
    }

    /// The same for an edit that CamCraft makes itself: the vise or the plate stays one.
    pub(super) fn own_edit(self) -> Self {
        Self { replaced: Placed::new(), ..self }
    }

    /// An operation can be in the two lists: the note is written one time, and each row
    /// has the notes from before the update.
    pub(super) fn write(&self, world: &World, forward: bool) {
        write_folders(world, &self.folders, forward);
        write_placed(world, &self.places, forward);
        write_placed(world, &self.replaced, forward);
    }
}
