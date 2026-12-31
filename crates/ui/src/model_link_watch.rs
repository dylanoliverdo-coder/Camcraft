//! The link check (#2463): while the project is open, the file of each
//! linked model is checked about once a second. When its SHA-256 is not the
//! one the model records, the file is imported again through
//! `CommandKind::ImportFile`, and `finish_import` lands it on the linked
//! model by name (`linked_to`): one `UpdateModel`, one undo step, the
//! operations only go Stale. Nothing here regenerates or posts. A file
//! that is missing or cannot be read leaves the model as it is and is said
//! on the status line one time, by name.
//! #6721: with the per-user preference "Regenerate toolpaths when a linked
//! model changes" on, a changed file is imported only once it is unchanged
//! for one check, no import starts while a generation runs, and the
//! landed update regenerates the operations it left Stale (`regen`).
//! With the preference off, all of this is as before.
//! Provenance: our own code over our own commands; std file metadata.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

// The clock seam (#31): std's Instant panics in the browser build.
use camcraft_app::clock::Instant;
use camcraft_app::model;
use camcraft_app::schema::ModelSource;
use flecs_ecs::prelude::World;

use crate::state::{CommandKind, State};

#[path = "model_link_regen.rs"]
mod regen;

/// A file's size and modified time.
type Stamp = (u64, Option<SystemTime>);

/// How often the linked files are checked.
pub const INTERVAL: Duration = Duration::from_secs(1);

/// What the check remembers between frames. View state, not document.
#[derive(Default)]
pub struct LinkWatch {
    next: Option<Instant>,
    /// The size and time of each file when its digest was last read, so an
    /// unchanged file is not read again every second.
    seen: HashMap<String, Stamp>,
    /// #6721: the stamp a changed file showed at the last check. It is
    /// read only when the next check finds the same stamp (settled).
    moving: HashMap<String, Stamp>,
    /// #6721: the file this check queued for import, and the model it
    /// changed, until that import lands (or is dropped).
    queued: Option<(PathBuf, String)>,
    /// #6721: a landed link update whose regeneration has not started.
    due: Option<regen::Due>,
    /// The models whose file problem the status line already said.
    said: HashSet<String>,
    /// The digest each model was last imported again for. An undo of that
    /// import leaves the file as it is; it is not imported again until the
    /// file changes once more, so the undo stays.
    acted: HashMap<String, String>,
}

/// The linked models: name and source record.
fn linked(world: &World) -> Vec<(String, ModelSource)> {
    model::model_entities(world)
        .into_iter()
        .filter(|(_, e)| !model::is_stock(world, e))
        .filter_map(|(n, e)| camcraft_app::model_source::of(world, &e).map(|s| (n, s)))
        .collect()
}

/// The file a link names: [`camcraft_app::model_source::resolve`] (the
/// link's own folder, else the project folder; #3686, #3691).
pub(crate) fn resolve(src: &ModelSource, project: Option<&Path>) -> PathBuf {
    camcraft_app::model_source::resolve(src, project)
}

/// True when the frame timer must come back for the next check.
pub(crate) fn wants_ticks(state: &State) -> bool {
    !linked(&state.world).is_empty()
}

/// Check the linked files if `now` is due. Queues at most one import.
pub(crate) fn check(state: &mut State, now: Instant) {
    // #6721: a landed update that waited for a running generation.
    regen::start_due(state);
    if state.link_watch.next.is_some_and(|t| now < t) {
        return;
    }
    state.link_watch.next = now.checked_add(INTERVAL);
    if state.import_in_progress() || !state.pending.is_empty() {
        return;
    }
    // #6721: a regeneration is one undo unit; an update under it would
    // discard it. The change is imported after it ends.
    let settle = state.regenerate_linked;
    if settle && (state.gen_jobs.busy() || state.link_watch.due.is_some()) {
        return;
    }
    let project = state.project_path.clone();
    for (name, link) in linked(&state.world) {
        let path = resolve(&link, project.as_deref());
        match now_digest(&mut state.link_watch, &name, &path, settle) {
            Ok(digest) => {
                state.link_watch.said.remove(&name);
                let Some(digest) = digest else { continue };
                if digest == link.sha256 || state.link_watch.acted.get(&name) == Some(&digest) {
                    continue;
                }
                let linked = match camcraft_app::model_source::linked_models_at(
                    &state.world,
                    &path,
                    project.as_deref(),
                ) {
                    Ok(linked) => linked,
                    Err(error) => {
                        if state.link_watch.said.insert(name.clone()) {
                            state.refuse_drop(format!(
                                "{name} kept as it is: cannot resolve its linked path {} ({error})",
                                path.display()
                            ));
                        }
                        continue;
                    }
                };
                for (linked_name, _) in linked {
                    state
                        .link_watch
                        .acted
                        .insert(linked_name, digest.clone());
                }
                *state.status = format!("{name}: its file changed - importing it again");
                state.link_watch.queued = Some((path.clone(), name));
                state.pending.push_back(CommandKind::ImportFile(path));
                return;
            }
            Err(why) => {
                if state.link_watch.said.insert(name.clone()) {
                    state.refuse_drop(format!("{name} kept as it is: its linked file {why}"));
                }
            }
        }
    }
}

/// The digest of the file at `path` when its size or time moved since it
/// was last read (`None`: unchanged, not read again). With `settle`
/// (#6721) a moved stamp is read only when this check finds the stamp of
/// the last one: a CAD program that writes a save in several steps gives
/// one import.
fn now_digest(watch: &mut LinkWatch, name: &str, path: &Path, settle: bool) -> Result<Option<String>, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{} cannot be read ({e})", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{} is not a file", path.display()));
    }
    let stamp = (meta.len(), meta.modified().ok());
    if watch.seen.get(name) == Some(&stamp) {
        watch.moving.remove(name);
        return Ok(None);
    }
    if settle && watch.moving.insert(name.to_string(), stamp) != Some(stamp) {
        return Ok(None);
    }
    watch.moving.remove(name);
    let now = camcraft_app::model_source::read(path)?;
    watch.seen.insert(name.to_string(), stamp);
    Ok(Some(now.sha256))
}
