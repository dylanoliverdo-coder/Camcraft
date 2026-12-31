//! Press-time disk inputs for the post job.
//! Provenance: CamCraft's post-job review and its existing post and path rules.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::PostRequest;
use super::destination::Destination;
use crate::posting;
use crate::schema::PostRef;

type Scripts = BTreeMap<String, Result<String, String>>;
type SharedDestination = Arc<Result<Destination, String>>;

thread_local! {
    static SNAPSHOT: RefCell<Option<Arc<Scripts>>> = const { RefCell::new(None) };
    static WINDOW_DESTINATION: RefCell<Option<SharedDestination>> = const { RefCell::new(None) };
}

/// The exact file-backed scripts and output identities of one Post press.
#[derive(Clone)]
pub struct Inputs {
    scripts: Arc<Scripts>,
    destination: SharedDestination,
}

impl std::fmt::Debug for Inputs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inputs").field("script_count", &self.scripts.len()).finish_non_exhaustive()
    }
}

impl Inputs {
    /// Capture external inputs once, on the caller's thread.
    pub fn capture(world: &World, request: &PostRequest) -> Self {
        let mounts = crate::setup_mount::program_mounts(world, true);
        let mut scripts = Scripts::new();
        for post in mounts.iter().map(|mount| mount.post.clone()).chain(mounts.is_empty().then(|| posting::post_of(world))) {
            if let PostRef::File(path) = post {
                scripts.entry(path).or_insert_with_key(|path| read_script(path));
            }
        }
        let split = crate::posting::setup_change::split(world, mounts).len() > 1;
        Self { scripts: Arc::new(scripts), destination: Arc::new(Destination::capture(request, split)) }
    }

    /// Check the disk before a queued or failed-copy job falls back to the window.
    pub fn verify(&self) -> Result<(), String> {
        self.verify_scripts()?;
        self.destination()?.verify()
    }

    pub(super) fn verify_outputs(&self, outputs: &[&Path]) -> Result<Vec<PathBuf>, String> {
        self.verify_scripts()?;
        let destination = self.destination()?;
        destination.verify_folder()?;
        outputs.iter().map(|path| destination.checked_target(path)).collect()
    }

    /// The window fallback uses the actual output names at its write step.
    pub fn with_window_destinations<T>(&self, post: impl FnOnce() -> T) -> T {
        struct Restore(Option<SharedDestination>);
        impl Drop for Restore {
            fn drop(&mut self) {
                WINDOW_DESTINATION.with(|slot| slot.replace(self.0.take()));
            }
        }
        let _restore = Restore(WINDOW_DESTINATION.with(|slot| slot.replace(Some(Arc::clone(&self.destination)))));
        post()
    }

    fn destination(&self) -> Result<&Destination, String> {
        self.destination.as_ref().as_ref().map_err(Clone::clone)
    }

    /// Compare the file-backed sources before reporting the worker’s verdict.
    pub fn verify_scripts(&self) -> Result<(), String> {
        for (path, staged) in self.scripts.iter() {
            if &read_script(path) != staged {
                return Err(format!("post script {path} changed while the post was checking it; press Post again"));
            }
        }
        Ok(())
    }

    pub(super) fn with_scripts<T>(&self, check: impl FnOnce() -> T) -> T {
        struct Restore(Option<Arc<Scripts>>);
        impl Drop for Restore {
            fn drop(&mut self) {
                SNAPSHOT.with(|slot| slot.replace(self.0.take()));
            }
        }
        let _restore = Restore(SNAPSHOT.with(|slot| slot.replace(Some(Arc::clone(&self.scripts)))));
        check()
    }
}

fn read_script(path: &str) -> Result<String, String> {
    crate::session_files::read_post(path).map_err(|err| format!("post script {path}: {err}"))
}

pub(in crate::posting) fn snapshot_script(path: &str) -> Option<Result<String, String>> {
    SNAPSHOT.with(|slot| {
        let slot = slot.borrow();
        slot.as_ref().map(|scripts| {
            scripts.get(path).cloned().unwrap_or_else(|| Err(format!("post script {path} was not captured for this post")))
        })
    })
}

/// The worker's script readers must bypass caches keyed by a disk path.
pub(crate) fn using_script_snapshot() -> bool {
    SNAPSHOT.with(|slot| slot.borrow().is_some())
}

pub(in crate::posting) fn window_target(path: &Path) -> Option<Result<PathBuf, String>> {
    WINDOW_DESTINATION.with(|slot| {
        let slot = slot.borrow();
        slot.as_ref().map(|destination| {
            let destination = destination.as_ref().as_ref().map_err(Clone::clone)?;
            destination.verify_folder()?;
            destination.checked_target(path)
        })
    })
}
