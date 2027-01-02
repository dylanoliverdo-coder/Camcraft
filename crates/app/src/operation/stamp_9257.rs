//! The scoped salt of #9257: a ring that the tab fit holds whole now stands
//! whole under the tab top, and a ring of the band above that lies near its
//! line, but not on it, lines its keeps up away from the wall. A cache made
//! before this change reads Stale once; a contour without tabs keeps its
//! stamp. The bands come from the whole plan, so the parameters cannot say
//! which contour has two.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #9257 salt into `h` for a 2D Contour with tabs.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && matches!(params, OpParams::Contour { tab_count, .. } if *tab_count > 0) {
        h.write(b"contour-tab-rings-9257");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_TAB_RING_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_TAB_RING_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::operation::{OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;
    use crate::tools::catalog;

    const TOOL: &str = "EM-1000-4FL";

    #[test]
    fn only_a_contour_with_tabs_takes_the_9257_salt() {
        let salted = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish() != std::hash::DefaultHasher::new().finish()
        };
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { tab_count, .. } = &mut p {
            *tab_count = 0;
        }
        assert!(!salted(&p), "no tabs keep its stamp");
        if let OpParams::Contour { tab_count, .. } = &mut p {
            *tab_count = 2;
        }
        assert!(salted(&p), "an old path with tabs reads stale");
        assert!(!salted(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }

    /// A world with the tool, a part and the Contour `A1` with `tabs` tabs.
    fn world(tabs: usize) -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 }, Default::default()).expect("stock"));
        let def = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, def).expect("tool"));
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { tab_count, .. } = &mut p {
            *tab_count = tabs as u32;
        }
        h.execute(&world, CreateOperation::new(&world, "A1", TOOL, SrcRef::Entity("part".into()), p).expect("create"));
        (world, h)
    }

    /// The stamp of `A1` now, and as a build before the salt wrote it.
    fn stamps(world: &flecs_ecs::prelude::World) -> (u64, u64) {
        let e = crate::model::find_by_name(world, "A1").expect("A1");
        let op = crate::model::operation_of(world, &e).expect("operation");
        let read = || current_stamp(world, &op.tool, &op.src, &op.params, "A1", op.setup.as_deref()).expect("stamp").0;
        let now = read();
        let before = {
            let _skip = SkipSalt::on();
            read()
        };
        (now, before)
    }

    /// Reads the stamp as a build before the salt while it lives; its drop
    /// turns the salt back on, also when a read panics.
    struct SkipSalt;

    impl SkipSalt {
        fn on() -> Self {
            SKIP_TAB_RING_SALT.with(|c| c.set(true));
            Self
        }
    }

    impl Drop for SkipSalt {
        fn drop(&mut self) {
            SKIP_TAB_RING_SALT.with(|c| c.set(false));
        }
    }

    /// `A1` of `world` saved, its stamp `now` written as `as_stamp`, and loaded
    /// back: its status and the loaded world.
    fn reload(world: &flecs_ecs::prelude::World, now: u64, as_stamp: u64, tag: &str) -> (OpStatus, flecs_ecs::prelude::World) {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join(format!("camcraft-10140-{tag}.camproj"));
        crate::project::save(world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read");
        let stamp = format!("\"stamp\": {now}");
        assert_eq!(text.matches(&stamp).count(), 1, "the file holds the stamp one time");
        std::fs::write(&path, text.replace(&stamp, &format!("\"stamp\": {as_stamp}"))).expect("write");
        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load");
        let e = crate::model::find_by_name(&back, "A1").expect("A1");
        (status_of(&back, &e), back)
    }

    #[test]
    fn a_tabbed_contour_saved_before_the_salt_reads_stale_and_does_not_post() {
        let (world, mut h) = world(4);
        h.execute(&world, GenerateOperation::new(&world, "A1").expect("generate"));
        let (now, before) = stamps(&world);
        assert_ne!(now, before, "the running stamp of a tabbed contour carries the salt");
        assert_ne!(reload(&world, now, now, "now").0, OpStatus::Stale, "control: a cache of this build is current");
        let (old, back) = reload(&world, now, before, "before");
        assert_eq!(old, OpStatus::Stale);
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale path does not post");
        assert!(err.contains("A1: inputs moved since generation"), "{err}");
    }

    /// The issue: a contour without tabs saved before the salt loads Ok, not Stale.
    #[test]
    fn a_contour_without_tabs_saved_before_the_salt_stays_ok_after_a_load() {
        let (world, mut h) = world(0);
        h.execute(&world, GenerateOperation::new(&world, "A1").expect("generate"));
        let (now, before) = stamps(&world);
        assert_eq!(now, before, "no tabs: the salt is not written");
        assert_eq!(reload(&world, now, before, "notabs").0, OpStatus::Ok);
    }
}
