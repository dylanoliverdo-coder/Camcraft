//! The scoped salt of #8831: the V2 planner holds the fit of a blended 2D
//! Contour lap to one floor for each wall edge, not to the least distance of
//! the whole lap. The moves change on unchanged inputs, so a V2 path of a
//! contour with turning-point blends that was made before reads Stale once.
//! `stamp` calls it under the V2 choice only: no v1 stamp changes, and the
//! other kinds and a contour without blends keep their V2 stamps.
//! Provenance: our own staleness design (`stamp`, the #8181 term, the
//! #8191 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether the V2 path of `params` has a blended contour lap.
fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Contour { blend_turns: true, .. })
}

/// Write the #8831 salt into `h` where [`applies`] holds. The caller has
/// read that the V2 planner plans `params`.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"v2-contour-blend-wall-floors-8831");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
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
    use crate::commands::{AddTool, History, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::operation::planner_choice::{planner_env_override, set_planner_choice};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};

    #[test]
    fn a_v2_path_of_a_blended_contour_saved_before_8831_reads_stale_and_no_other_does() {
        assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let (name, tool) = crate::tools::catalog().into_iter().next().expect("a tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let moved = |p: &OpParams| {
            let stamp = |before: bool| {
                SKIP_SALT.with(|c| c.set(before));
                let s = current_stamp(&world, name, &part, p, "Op", None).expect("digest");
                SKIP_SALT.with(|c| c.set(false));
                s
            };
            stamp(true) != stamp(false)
        };
        let op = |kind: OpType, blend: bool| {
            let mut p = seed_params(kind.ordinal());
            if let OpParams::Contour { blend_turns, .. } | OpParams::Pocket { blend_turns, .. } | OpParams::Face { blend_turns, .. } = &mut p {
                *blend_turns = blend;
            }
            p
        };
        for v2 in [false, true] {
            set_planner_choice(&world, v2);
            assert_eq!(moved(&op(OpType::Contour, true)), v2, "a blended contour, v2 = {v2}");
            assert!(!moved(&op(OpType::Contour, false)), "no blends, no change (v2 = {v2})");
            for kind in [OpType::Pocket, OpType::Face] {
                assert!(!moved(&op(kind, true)), "{kind:?} keeps its stamp (v2 = {v2})");
            }
        }
    }
}
