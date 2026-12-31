//! The revision-keyed cache of the live first-traverse verdicts, for display
//! reads (#5886). The post does not read it: it judges fresh.
//!
//! Provenance: our own design notes; no vendor material consulted.

use flecs_ecs::prelude::{Entity, World};

use super::entity_warnings;
use crate::verify::Warning;

fn observe_rev<T: flecs_ecs::prelude::ComponentId + flecs_ecs::core::DataComponent>(
    world: &World,
    rev: &std::sync::Arc<std::sync::atomic::AtomicU64>,
) {
    use flecs_ecs::prelude::SystemAPI;
    let rev = rev.clone();
    world
        .observer::<flecs_ecs::prelude::flecs::OnSet, &T>()
        .add_event(flecs_ecs::prelude::flecs::OnRemove)
        .each(move |_| {
            rev.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        });
}

pub(in super::super) fn cache_of(world: &World) -> crate::schema::FirstTraverseCache {
    use flecs_ecs::core::WorldGet;
    if let Some(cache) = world.try_get::<&crate::schema::FirstTraverseCache>(Clone::clone) {
        return cache;
    }
    let cache = crate::schema::FirstTraverseCache::default();
    world.set(cache.clone());
    let rev = &cache.rev;
    observe_rev::<crate::schema::SetupDef>(world, rev);
    observe_rev::<crate::schema::ActiveSetup>(world, rev);
    observe_rev::<crate::schema::MachineDef>(world, rev);
    observe_rev::<crate::schema::FixtureDef>(world, rev);
    observe_rev::<crate::schema::Location>(world, rev);
    observe_rev::<crate::schema::Facets>(world, rev);
    observe_rev::<crate::schema::StockDef>(world, rev);
    observe_rev::<crate::schema::WcsFlip>(world, rev);
    // The document's post decides the live recheck (rotary order, axis-top
    // traverse), so a switch of post moves the revision.
    observe_rev::<crate::schema::PostRef>(world, rev);
    observe_rev::<crate::schema::ToolDef>(world, rev);
    observe_rev::<crate::schema::Operation>(world, rev);
    observe_rev::<crate::schema::Toolpath>(world, rev);
    display_revision_inputs::observe(world, rev);
    cache
}

/// World-input revision for derived display reads. The post still judges fresh.
#[must_use]
pub fn cache_revision(world: &World) -> u64 {
    use flecs_ecs::core::WorldGet;
    use std::sync::atomic::Ordering;

    world
        .try_get::<&crate::schema::FirstTraverseCache>(|cache| cache.rev.load(Ordering::Relaxed))
        .unwrap_or_else(|| cache_of(world).rev.load(Ordering::Relaxed))
}

/// Revision-keyed cached [`entity_warnings`] for UI state and banners (#5886).
/// Unchanged frames hit the cache without cloning meshes or re-evaluating `OpFrame::material_of`.
/// The key also carries the digest of the mounted post script (#8490): the
/// axis-top trust reads that text, and an edit outside the app moves no
/// observed component, revision included.
#[must_use]
pub fn entity_warnings_cached(world: &World, entity: &Entity) -> std::sync::Arc<Vec<Warning>> {
    use flecs_ecs::core::EntityViewGet;
    let cache = cache_of(world);
    let rev = cache.rev.load(std::sync::atomic::Ordering::Relaxed);
    let sig = entity
        .entity_view(world)
        .try_get::<&crate::schema::Toolpath>(|tp| tp.path_sig())
        .unwrap_or(0);
    let setup = entity.entity_view(world).try_get::<&crate::schema::Operation>(|o| o.setup.clone()).flatten();
    let key = (entity.0, sig, super::super::first_traverse_entry::mounted_script_digest(world, setup.as_deref()));
    {
        let slots = match cache.slots.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if slots.0 == rev
            && let Some(hit) = slots.1.get(&key)
        {
            return std::sync::Arc::clone(hit);
        }
    }
    let computed = std::sync::Arc::new(entity_warnings(world, entity));
    let mut slots = match cache.slots.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    if slots.0 != rev {
        slots.0 = rev;
        slots.1.clear();
    }
    slots.1.insert(key, std::sync::Arc::clone(&computed));
    computed
}

#[path = "display_revision_inputs.rs"]
mod display_revision_inputs;
