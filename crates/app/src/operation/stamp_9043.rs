//! The scoped salt of #9043: with stock carried over Top Z, a 2D Contour that
//! stays down between its levels by an arc took its second level for the
//! first. It fed back to the start of the arc through the carried stock plus
//! one stepdown. A cache made before reads Stale once. Provenance: our own
//! staleness design (`stamp`, the #3704 law); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #9043 salt into `h` for each contour that can go down by a
/// stay-down arc, the scope of #8795. The carried stock is not a parameter:
/// the generator reads it from the setup and the operations before this one.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if super::stamp_8795::applies(params) && !skip_salt() {
        h.write(b"contour-arc-chord-first-level-9043");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: the digest of a document saved before the salt.
    static SKIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SALT.with(std::cell::Cell::get)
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
    use crate::links::Link;
    use crate::operation::{OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;
    use crate::tools::catalog;
    use camcraft_motion::entry::Entry3D;

    const TOOL: &str = "EM-1000-4FL";

    fn contour(level: Link, arm: Entry3D) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { links, .. } = &mut p {
            (links.level, links.transition) = (level, Some(arm));
        }
        p
    }

    /// A part with the operation `C1` of `params`, not generated.
    fn world(params: &OpParams) -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let stock = StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let src = SrcRef::Entity("part".into());
        h.execute(&world, CreateOperation::new(&world, "C1", TOOL, src, params.clone()).expect("create"));
        (world, h)
    }

    /// The stamp of `C1` now, and as a build before the salt wrote it.
    fn stamps(world: &flecs_ecs::prelude::World) -> (u64, u64) {
        let e = crate::model::find_by_name(world, "C1").expect("C1");
        let op = crate::model::operation_of(world, &e).expect("operation");
        let read = || current_stamp(world, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref()).expect("stamp").0;
        let now = read();
        SKIP_SALT.with(|c| c.set(true));
        let before = read();
        SKIP_SALT.with(|c| c.set(false));
        (now, before)
    }

    #[test]
    fn only_a_contour_with_a_stay_down_arc_moves_its_stamp() {
        for (level, arm, moves) in [
            (Link::KeepDown, Entry3D::Arc, true),
            (Link::Auto, Entry3D::Arc, true),
            (Link::Clearance, Entry3D::Arc, false),
            (Link::KeepDown, Entry3D::Ramp, false),
            (Link::KeepDown, Entry3D::Helix, false),
        ] {
            let (now, before) = stamps(&world(&contour(level, arm)).0);
            assert_eq!(now != before, moves, "{level:?}, {arm:?}");
        }
    }

    #[test]
    fn a_cache_saved_before_the_fix_reads_stale_and_does_not_post() {
        let (world, mut h) = world(&contour(Link::KeepDown, Entry3D::Arc));
        h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
        let (now, before) = stamps(&world);
        let path = std::env::temp_dir().join(format!("camcraft-9043-{}.camproj", std::process::id()));
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read");
        let stamp = format!("\"stamp\": {now}");
        assert_eq!(text.matches(&stamp).count(), 1, "the file holds the stamp one time");
        let status = |text: &str| {
            std::fs::write(&path, text).expect("write");
            let back = crate::world::new_world();
            crate::project::load(&back, &path).expect("load");
            let e = crate::model::find_by_name(&back, "C1").expect("C1");
            (status_of(&back, &e), back)
        };
        assert_ne!(status(&text).0, OpStatus::Stale, "control: a cache of this build is current");
        let (old, back) = status(&text.replace(&stamp, &format!("\"stamp\": {before}")));
        let _ = std::fs::remove_file(&path);
        assert_eq!(old, OpStatus::Stale);
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale path does not post");
        assert!(err.contains("C1: inputs moved since generation"), "{err}");
    }
}
