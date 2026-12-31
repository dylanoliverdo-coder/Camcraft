//! The scoped salt of #9123: a V-Carve of a picked face that goes round a
//! lower shape says so now. A cache made before has no such finding and
//! would post in silence, so each V-Carve on picks reads Stale once. Which
//! picks have a lower shape needs the region and the mesh, so all picks are
//! salted. A V-Carve of a whole model or profile, and every other kind,
//! keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8134
//! pattern); no vendor material.

use std::hash::{DefaultHasher, Hasher};

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};

/// Whether the findings of this op can have changed.
fn applies(src: &SrcRef, params: &OpParams) -> bool {
    matches!(params, OpParams::VCarve { .. }) && matches!(src, SrcRef::Selection(_))
}

/// Write the V-Carve salts into `h`: the one of #8134 first, as before,
/// then the one of #9123 where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, tool_name: &str, src: &SrcRef, params: &OpParams, h: &mut DefaultHasher) {
    super::stamp_8134::write(world, tool_name, params, h);
    if applies(src, params) && !skip_salt() {
        h.write(b"v-carve-picked-face-recess-9123");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_RECESS_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_RECESS_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::operation::{FeatureSel, GeoSel, OpType, current_stamp, seed_params};

    #[test]
    fn only_a_v_carve_on_picks_takes_the_9123_salt() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        for name in ["CM-0600-90", "EM-0600-4FL"] {
            let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
            h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
        }
        let e = crate::model::find_by_name(&world, "part").expect("part");
        let id = crate::model::features_of(&world, &e).expect("features").faces[0].id;
        let picks = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(id) }]);
        let whole = SrcRef::Entity("part".into());
        let moves = |tool: &str, src: &SrcRef, kind: OpType| {
            let stamp = |before: bool| {
                SKIP_RECESS_SALT.set(before);
                let s = current_stamp(&world, tool, src, &seed_params(kind.ordinal()), "Op", None).expect("digest");
                SKIP_RECESS_SALT.set(false);
                s
            };
            stamp(true) != stamp(false)
        };
        assert!(moves("CM-0600-90", &picks, OpType::VCarve), "picks: stale once");
        assert!(!moves("CM-0600-90", &whole, OpType::VCarve), "a whole model keeps its stamp");
        assert!(!moves("EM-0600-4FL", &picks, OpType::Pocket), "another kind keeps its stamp");
    }
}
