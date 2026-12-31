//! The scoped salt of #9374: on the bore side of a 2D Contour, a Ramp
//! transition with ramp to depth after an entry of another kind took its
//! second level by rapid down to the floor of the level above, with no plunge
//! height. A cache made before reads Stale once.
//! A plain ramp, a Ramp entry, another transition and the wall side keep
//! their stamps: their start planes did not change.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8398 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining3d::Entry3D;

/// Whether #9374 can change this operation's path: a ramp to depth in the
/// scope of #8398 that another entry goes before.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Contour { entry, links, .. } if *entry != Entry3D::Ramp && links.approach.ramp_to_depth)
        && super::stamp_8398::applies(params)
}

/// Write the #9374 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-bore-ramp-to-depth-start-9374");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9374): digest as a document saved before the salt did.
    static SKIP_9374: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9374.with(std::cell::Cell::get)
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
    use crate::machining2d::Side;
    use crate::operation::{OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::stock::StockShape;

    const TOOL: &str = "EM-1000-4FL";

    fn world() -> (flecs_ecs::prelude::World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let stock = StockShape::Box { dx: 90.0, dy: 90.0, dz: 20.0 };
        h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        (world, h)
    }

    fn contour(s: Side, e: Entry3D, transition: Option<Entry3D>, to_depth: bool) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { side, entry, links, stepdown, .. } = &mut p {
            (*side, *entry, *stepdown) = (s, e, 4.0);
            (links.transition, links.approach.ramp_to_depth) = (transition, to_depth);
        }
        p
    }

    /// The digest that a cache from before #9374 holds.
    fn before<T>(f: impl FnOnce() -> T) -> T {
        SKIP_9374.set(true);
        let r = f();
        SKIP_9374.set(false);
        r
    }

    #[test]
    fn only_a_ramp_to_depth_after_another_entry_reads_stale() {
        let (world, _) = world();
        let part = SrcRef::Entity("part".into());
        let stale = |p: &OpParams| {
            let digest = || current_stamp(&world, TOOL, &part, p, "C", None).expect("digest").0;
            before(digest) != digest()
        };
        let ramp = Some(Entry3D::Ramp);
        for e in [Entry3D::Plunge, Entry3D::Helix, Entry3D::Arc] {
            for s in [Side::Inside, Side::Auto] {
                assert!(stale(&contour(s, e, ramp, true)), "{s:?} {e:?}: the second level could start on the floor above");
                assert!(!stale(&contour(s, e, ramp, false)), "{s:?} {e:?}: a plain ramp keeps its stamp");
                assert!(!stale(&contour(s, e, None, true)), "{s:?} {e:?}: no Ramp transition");
            }
            assert!(!stale(&contour(Side::Outside, e, ramp, true)), "{e:?}: the wall side keeps its stamp");
        }
        assert!(!stale(&contour(Side::Inside, Entry3D::Ramp, ramp, true)), "a Ramp entry opened the column");
        assert!(!stale(&contour(Side::Inside, Entry3D::Ramp, None, true)), "a Ramp entry opened the column");
        assert!(!stale(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }

    #[test]
    fn a_cache_saved_before_9374_loads_stale_and_refuses_to_post() {
        let (world, mut h) = world();
        // Side Auto is in scope (it can resolve to Inside), and it generates on the cube.
        let params = contour(Side::Auto, Entry3D::Helix, Some(Entry3D::Ramp), true);
        h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
        let e = crate::model::find_by_name(&world, "C1").expect("op entity");
        let op = crate::model::operation_of(&world, &e).expect("op");
        let current = op.stamp.expect("generated stamp").0;
        let old = before(|| current_stamp(&world, &op.tool, &op.src, &op.params, "C1", op.setup.as_deref()).expect("old digest").0);

        let path = std::env::temp_dir().join(format!("camcraft-9374-pre-salt-{}.camproj", std::process::id()));
        let _ = std::fs::remove_file(&path);
        crate::project::save(&world, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read saved project");
        let from = format!("\"stamp\": {current}");
        assert_eq!(text.matches(&from).count(), 1, "one stamp on C1");
        std::fs::write(&path, text.replace(&from, &format!("\"stamp\": {old}"))).expect("rewrite stamp");
        let back = crate::world::new_world();
        crate::project::load(&back, &path).expect("load the older project");
        let _ = std::fs::remove_file(&path);

        let e = crate::model::find_by_name(&back, "C1").expect("reloaded op");
        assert_eq!(status_of(&back, &e), OpStatus::Stale);
        let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale cache must refuse to post");
        assert!(err.contains("C1: inputs moved since generation"), "{err}");
        History::default().execute(&back, GenerateOperation::new(&back, "C1").expect("regenerate"));
        assert_eq!(status_of(&back, &e), OpStatus::Ok);
        crate::posting::post_setup_unwritten(&back).expect("the regenerated Contour posts");
    }
}
