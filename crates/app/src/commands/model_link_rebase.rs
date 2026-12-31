//! RebaseModelLinks (#3691): a save into another folder keeps each
//! relative model link on the same file. A relative link is read against
//! the folder of the project file (#3686), so after a save into a new
//! folder the same text names a file that is not there. Before such a
//! save, each relative link is written again relative to the new folder,
//! and the link records that folder (`ModelSource::base`): an undo, a redo
//! and a save from another door (the live MCP bridge) then read the same
//! file, whatever folder the window holds. When the file or the folder
//! cannot be read, or no relative path joins the two (another drive), the
//! link becomes the absolute path. Absolute links and the recorded digests
//! do not change. One undo step, recorded only when the save succeeds.
//! Provenance: our own command over the app's model links; plain component
//! work on `std::path` over `std::fs::canonicalize` folders, so a symlink
//! keeps the meaning that the file system gives it.

use std::path::{Component, Path, PathBuf};

use flecs_ecs::prelude::World;

use crate::commands::{Command, History};
use crate::model;
use crate::schema::ModelSource;

/// One link rewrite: the model, the source before and after.
type Rewrite = (String, ModelSource, ModelSource);

pub struct RebaseModelLinks {
    links: Vec<Rewrite>,
}

/// `path` made absolute against the working folder. No `..` is folded:
/// across a symlink that would change the file it names.
fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The folder of the file `path` (the working folder for a bare name).
fn folder_of(path: &Path) -> Option<PathBuf> {
    let dir = path.parent()?;
    Some(absolute(if dir.as_os_str().is_empty() { Path::new(".") } else { dir }))
}

/// True when `a` and `b` are one folder on disk (the same text when either
/// cannot be read).
fn same_folder(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => absolute(a) == absolute(b),
    }
}

/// The link text that names `target` from folder `dir`: a relative path
/// with `/` between parts (read the same on each system). The two are read
/// through the file system first (each symlink resolved), so each `..` of
/// the text is the folder above on disk. When either cannot be read (a
/// missing file or folder) or the two have no common root (another
/// drive), the text is `target` as an absolute path, with its `..` kept.
#[must_use]
pub fn link_from(dir: &Path, target: &Path) -> String {
    let as_is = || absolute(target).to_string_lossy().into_owned();
    let (Ok(dir), Ok(target)) = (std::fs::canonicalize(dir), std::fs::canonicalize(target)) else {
        return as_is();
    };
    let (d, t): (Vec<Component>, Vec<Component>) = (dir.components().collect(), target.components().collect());
    let roots = |c: &[Component]| c.iter().take_while(|c| matches!(c, Component::Prefix(_) | Component::RootDir)).count();
    let (rd, rt) = (roots(&d), roots(&t));
    if rd != rt || d.get(..rd) != t.get(..rt) {
        return as_is();
    }
    let common = d.iter().zip(&t).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = vec!["..".to_owned(); d.len().saturating_sub(common)];
    parts.extend(t.iter().skip(common).map(|c| c.as_os_str().to_string_lossy().into_owned()));
    parts.join("/")
}

impl RebaseModelLinks {
    /// The rewrites a save of the project from `from` (the file it was
    /// opened or last saved as) to `to` needs. A link is read against its
    /// own folder (`base`), else against the folder of `from`. `None` when
    /// nothing changes: no relative link, or each one already in the
    /// folder of `to`, or a relative link with no folder to read it from
    /// (a project not saved before).
    #[must_use]
    pub fn new(world: &World, from: Option<&Path>, to: &Path) -> Option<Self> {
        let new_dir = folder_of(to)?;
        let new_base = std::fs::canonicalize(&new_dir).unwrap_or_else(|_| new_dir.clone());
        let from_dir = from.and_then(folder_of);
        let links: Vec<Rewrite> = model::model_entities(world)
            .into_iter()
            .filter(|(_, e)| !model::is_stock(world, e))
            .filter_map(|(name, e)| {
                let prev = crate::model_source::of(world, &e)?;
                if prev.path.is_empty() || !Path::new(&prev.path).is_relative() {
                    return None;
                }
                let base = prev.base.clone().or_else(|| from_dir.clone())?;
                if same_folder(&base, &new_dir) {
                    return None;
                }
                let path = link_from(&new_dir, &base.join(&prev.path));
                let before = ModelSource { base: Some(base), ..prev.clone() };
                let next = ModelSource { path, sha256: prev.sha256, base: Some(new_base.clone()) };
                Some((name, before, next))
            })
            .collect();
        (!links.is_empty()).then_some(RebaseModelLinks { links })
    }

    /// How many links the command rewrites.
    #[must_use]
    pub fn count(&self) -> usize {
        self.links.len()
    }

    fn write(&self, world: &World, after: bool) {
        for (name, before, next) in &self.links {
            if let Some(e) = model::find_by_name(world, name) {
                crate::model_source::set(world, &e, Some(if after { next } else { before }));
            }
        }
    }
}

impl Command for RebaseModelLinks {
    fn apply(&self, world: &World) {
        self.write(world, true);
    }

    fn invert(&self, world: &World) {
        self.write(world, false);
    }
}

/// The save law of #3691, for each save door (the window, the script and
/// MCP): write the rewrites `from` -> `to` needs, then `save`. Only a save
/// that succeeds records them, as one history step. A failed save puts
/// the links back and leaves the history as it was: no redo step is added
/// and none is lost. Returns the save's result and the number of links
/// rewritten (0 when the save failed).
pub fn save_rebased<E>(
    world: &World,
    history: &mut History,
    from: Option<&Path>,
    to: &Path,
    save: impl FnOnce(&World) -> Result<(), E>,
) -> (Result<(), E>, usize) {
    let Some(rebase) = RebaseModelLinks::new(world, from, to) else {
        return (save(world), 0);
    };
    rebase.apply(world);
    let result = save(world);
    rebase.invert(world);
    if result.is_err() {
        return (result, 0);
    }
    let count = rebase.count();
    history.execute(world, rebase);
    (result, count)
}
