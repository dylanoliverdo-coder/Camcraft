//! What a closed or replaced document leaves behind on `State` (#6629,
//! split from `crates/ui/src/state.rs`): no kept answer that names its
//! meshes, in the UI's own caches or in the app's.
//! Provenance: our own code; no HSMWorks material.

use crate::state::State;

impl State {
    /// Call once the old document's world and history let go of their
    /// meshes (New, Open): no kept answer holds a dead mesh allocation.
    pub(crate) fn forget_closed_document(&self) {
        self.checks_cache.stale_reasons.clear();
        camcraft_app::world::forget_closed_document();
    }
}
