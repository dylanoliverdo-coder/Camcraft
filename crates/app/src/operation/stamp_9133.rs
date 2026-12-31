//! The scoped salt of #9133: under stock over Top Z that is not higher than
//! the plunge height, a 2D Contour read the top of that stock as Top Z and
//! cut it together with one stepdown. A cache made before reads Stale once.
//!
//! Scope, read from the motion code: on the bore side a Helix transition into
//! a new column (`contour_new_column`, the scope of #8835), an Arc descent
//! and a Ramp entry (`contour_bore`; the straight chord stands only under
//! that entry); and each contour with a "Do not touch" item
//! (`contour_avoid_*`), which `stamp_salts` marks. The carried stock is not a
//! parameter, thus a contour without it takes the salt too.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8835
//! pattern); no vendor material.

use std::hash::Hasher;

use super::{ChainSide, OpParams};
use crate::machining2d::Side;
use crate::machining3d::Entry3D;
use crate::schema::Operation;

/// Whether #9133 can change the path of this operation with no item.
fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { side, entry, links, chain_overrides, .. } = params else {
        return false;
    };
    let bore = *side != Side::Outside || chain_overrides.iter().any(|o| o.side == Some(ChainSide::Inside));
    let arc = *entry == Entry3D::Arc || links.arm(*entry) == Entry3D::Arc;
    bore && (arc || *entry == Entry3D::Ramp || super::stamp_8835::applies(params))
}

/// Write the #9133 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-bore-carried-stock-top-9133");
    }
}

/// Write the salt of each contour with a "Do not touch" item: which ring an
/// item moves or trims needs the whole plan.
pub(in crate::operation) fn write_items(op: &Operation, h: &mut std::hash::DefaultHasher) {
    if matches!(op.params, OpParams::Contour { .. }) && !op.area.do_not_touch.is_empty() && !skip_salt() {
        h.write(b"camcraft-contour-do-not-touch-carried-stock-9133");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9133): digest as a document saved before the salt did.
    pub(in crate::operation) static SKIP_9133: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9133.with(std::cell::Cell::get)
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
    use crate::operation::{ChainOverride, FeatureSel, GeoSel, OpType, SrcRef, current_stamp, seed_params};

    const TOOL: &str = "EM-1000-4FL";

    fn contour(s: Side, e: Entry3D, transition: Option<Entry3D>, inside_row: bool) -> OpParams {
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { side, entry, links, chain_overrides, .. } = &mut p {
            (*side, *entry, links.transition) = (s, e, transition);
            if inside_row {
                let chain = crate::geometry::sketch_chains::ChainId(1);
                chain_overrides.push(ChainOverride { entity: "sketch".into(), chain, side: Some(ChainSide::Inside), reverse: false });
            }
        }
        p
    }

    /// The operation's own stamp moves with the salt, and only in its scope.
    #[test]
    fn only_a_bore_side_contour_that_could_cut_too_deep_reads_stale() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let stale = |p: &OpParams| {
            let digest = |before: bool| {
                SKIP_9133.set(before);
                let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest").0;
                SKIP_9133.set(false);
                s
            };
            digest(true) != digest(false)
        };
        let (arc, helix, plunge, ramp) = (Entry3D::Arc, Entry3D::Helix, Entry3D::Plunge, Entry3D::Ramp);
        for (e, t) in [(plunge, Some(helix)), (plunge, Some(arc)), (helix, Some(arc)), (arc, None), (ramp, None), (ramp, Some(plunge))] {
            assert!(stale(&contour(Side::Inside, e, t, false)), "{e:?}, {t:?}: Inside");
            assert!(stale(&contour(Side::Auto, e, t, false)), "{e:?}, {t:?}: Auto can resolve to Inside");
            assert!(stale(&contour(Side::Outside, e, t, true)), "{e:?}, {t:?}: a chain row set to Inside");
            assert!(!stale(&contour(Side::Outside, e, t, false)), "{e:?}, {t:?}: the wall side does not change");
        }
        for (e, t) in [(plunge, None), (plunge, Some(ramp)), (helix, None), (helix, Some(plunge))] {
            assert!(!stale(&contour(Side::Inside, e, t, false)), "{e:?}, {t:?}: no such descent");
        }
        assert!(!stale(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }

    #[test]
    fn only_a_contour_beside_an_item_takes_the_item_salt() {
        let salted = |kind: OpType, item: bool| {
            let mut op = Operation {
                tool: "EM".into(),
                src: SrcRef::Entity("part".into()),
                params: seed_params(kind.ordinal()),
                stamp: None,
                setup: None,
                area: Default::default(),
                coolant: Default::default(),
                after: Default::default(),
                suppressed: false,
                spindle_rpm: None,
            };
            if item {
                op.area.do_not_touch.picks.push(GeoSel { entity: "clamp".into(), feature: FeatureSel::Face(0) });
            }
            let mut h = std::hash::DefaultHasher::new();
            write_items(&op, &mut h);
            h.finish() != std::hash::DefaultHasher::new().finish()
        };
        assert!(salted(OpType::Contour, true), "the cache with the deep start reads stale");
        assert!(!salted(OpType::Contour, false), "no item keeps the stamp");
        assert!(!salted(OpType::Pocket, true), "another kind keeps its stamp");
        let salts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp_salts.rs");
        assert!(std::fs::read_to_string(salts).expect("stamp_salts.rs").contains("stamp_9133::write_items(op, h)"), "the area stamp calls it");
    }
}
