//! The scoped salt of #5821: the 2D Pocket, 2D Offset and 2D Adaptive
//! with any "Pass starts at" (Auto too: it resolves to Inside or Outside
//! from the same footprint) on a model stock read the
//! stock's whole silhouette now (a flange between two footprint slices
//! counts), so the entry they emit can move on unchanged inputs. A cache
//! a project saved before that holds the old plunge and its verdicts: it
//! reads Stale once and regenerates; no other stamp moves.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no
//! vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::model;
use crate::stock::StockShape;

/// Written into the digest where [`applies`] holds.
pub(super) const SALT: &[u8] = b"air-room-real-stock-5821";

/// Whether the op's air entry reads a model stock's silhouette: a 2D area
/// kind, whatever its pass start, on a stock made from a model (a box or a bar has no
/// flange, so its output is unchanged).
pub(super) fn applies(world: &World, setup: Option<&str>, params: &OpParams) -> bool {
    matches!(params, OpParams::Pocket { .. } | OpParams::Offset2D { .. } | OpParams::Adaptive2D { .. })
        && crate::setup::stock_entity(world, setup)
            .is_some_and(|e| matches!(model::stock_def_of(world, &e), Some(StockShape::FromModel { .. })))
}

/// The salt, when it applies.
pub(super) fn write(world: &World, setup: Option<&str>, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(world, setup, params) {
        h.write(SALT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::machining2d::PassStart;
    use crate::operation::{OpType, seed_params};
    use crate::schema::Location;

    fn world(stock: StockShape) -> World {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("blank", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0))));
        h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
        world
    }

    fn with_start(kind: OpType, start: PassStart) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        if let OpParams::Pocket { pass_start, .. } | OpParams::Offset2D { pass_start, .. } | OpParams::Adaptive2D { pass_start, .. } = &mut p {
            *pass_start = start;
        }
        p
    }

    fn salted(world: &World, p: &OpParams) -> bool {
        let (mut a, mut b) = (std::hash::DefaultHasher::new(), std::hash::DefaultHasher::new());
        write(world, None, p, &mut a);
        b.write(b"");
        a.finish() != b.finish()
    }

    /// Only a 2D area kind on a model stock moves (Auto too).
    #[test]
    fn only_a_start_side_2d_kind_on_a_model_stock_moves() {
        let model = world(StockShape::FromModel { source: "blank".into() });
        let boxed = world(StockShape::Box { dx: 10.0, dy: 10.0, dz: 10.0 });
        for kind in [OpType::Pocket, OpType::Offset2D, OpType::Adaptive2D] {
            assert!(salted(&model, &with_start(kind, PassStart::Outside)), "{kind:?} Outside, model stock");
            assert!(salted(&model, &with_start(kind, PassStart::Inside)), "{kind:?} Inside, model stock");
            assert!(salted(&model, &with_start(kind, PassStart::Auto)), "{kind:?} Auto, model stock: it resolves from the same footprint");
            assert!(!salted(&boxed, &with_start(kind, PassStart::Auto)), "{kind:?} Auto on a box keeps its stamp");
            assert!(!salted(&boxed, &with_start(kind, PassStart::Outside)), "{kind:?} on a box keeps its stamp");
        }
        assert!(!salted(&model, &seed_params(OpType::Contour.ordinal())), "another kind keeps its stamp");
    }

    /// The salt is written into the real stamp (a source check: the stamp
    /// has no seam for a digest before a salt).
    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_air_stock::write(world, setup, params, &mut h)"), "stamp_at must call the scoped salt");
    }
}
