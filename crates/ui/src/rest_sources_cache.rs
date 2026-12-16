//! The earlier operations that supply a rest reading's stock (#6386), as the
//! one line the Rest group shows, cached on `State`. Provenance: our own UI
//! over `camcraft_app::rest::rest_sources`, the generator's chain filtered on
//! `cut`; no vendor material consulted.
//!
//! The key is cheap to read: the document revision that the writer bumps on
//! each edit and each landed path (`doc_version`), with the operation name
//! and its setup, so a still frame compares three values and walks no chain.
//! The line is an `Arc<str>`: a hit is a reference count, not a string build.
//! A refusal shows its state word only; its reason is the Issues card's.

use std::sync::Arc;

use camcraft_app::rest;
use flecs_ecs::prelude::World;

const HEAD: &str = "Rest from previous operations";

#[derive(Default)]
pub(crate) struct RestSourcesCache {
    entry: Option<(u64, String, Option<String>, Arc<str>)>,
    #[cfg(test)]
    builds: usize,
}

impl RestSourcesCache {
    /// The summary line for operation `name` in `setup`, at edit revision `doc`.
    pub(crate) fn read(&mut self, world: &World, doc: u64, name: &str, setup: Option<&str>) -> Arc<str> {
        let _span = crate::frame_cost::span("ui/properties.op.fields.rest_sources");
        if let Some((d, n, s, line)) = &self.entry
            && *d == doc
            && n == name
            && s.as_deref() == setup
        {
            return Arc::clone(line);
        }
        let line: Arc<str> = match rest::rest_sources(world, name, setup) {
            Err(_) => format!("{HEAD}: refused").into(),
            Ok(names) if names.is_empty() => format!("{HEAD}: no earlier operation has cut a path").into(),
            Ok(names) => format!("{HEAD}: {}", names.join(", ")).into(),
        };
        self.entry = Some((doc, name.to_owned(), setup.map(str::to_owned), Arc::clone(&line)));
        #[cfg(test)]
        {
            self.builds += 1;
        }
        line
    }

    #[cfg(test)]
    pub(crate) fn builds(&self) -> usize {
        self.builds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each part of the key moves the read; a repeat of all three does not.
    #[test]
    fn the_name_the_setup_and_the_revision_are_each_part_of_the_key() {
        let world = camcraft_app::world::new_world();
        let mut cache = RestSourcesCache::default();
        let mut read = |doc, name, setup| {
            cache.read(&world, doc, name, setup);
            cache.builds()
        };
        assert_eq!(read(1, "a", None), 1);
        assert_eq!(read(1, "a", None), 1, "the same key reads nothing");
        assert_eq!(read(1, "b", None), 2, "the name is part of the key");
        assert_eq!(read(1, "b", Some("S")), 3, "the setup is part of the key");
        assert_eq!(read(2, "b", Some("S")), 4, "the revision is part of the key");
    }
}
