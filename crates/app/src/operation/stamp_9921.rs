//! The scoped salt of #9921. The laws of the shank and the holder on a feed now
//! read the true round of a declared bar that lies on its side. A cache made
//! before can hold a feed with a shank or a neck in that metal and a clean
//! verdict, so it reads Stale once and cannot post. Only an op on a declared
//! cylinder that does not stand along the tool of the op is salted. There is no
//! height test (the order on #9921): a path on such a bar reads Stale once also
//! where its shank stays over the bar, which is the safe side. The kinds are those
//! of [`super::stamp_9000`], and a Trace or an Engrave that the laws read against
//! the stock ([`super::stamp_9814`]). A box, an upright round and a stock from a model keep
//! their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9335
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::stock::StockShape;
use crate::verify::RoundBar;

/// Whether this op can hold a feed that #9921 judges in a different way.
fn applies(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    let shape = crate::setup_stock::effective_stock_entity(world, setup).and_then(|e| crate::model::stock_def_of(world, &e));
    if !matches!(shape, Some(StockShape::Cylinder { .. })) {
        return false;
    }
    let Some(facets) = crate::setup_stock::effective_stock_facets(world, setup) else { return false };
    let bar = match params.tilt() {
        None => RoundBar::of(&facets),
        Some(t) => match t.frame() {
            Some(f) => RoundBar::of(&f.local_facets(&facets)),
            None => return true,
        },
    };
    let mark = matches!(params, OpParams::Trace { .. } | OpParams::Engrave { .. }) && super::stamp_9814::judged_on_stock(world, setup, src);
    let judged = mark || super::stamp_9000::judged(params);
    judged && bar.is_some_and(|bar| !bar.is_upright()) && super::stamp_9000::has_band(world, tool_name, params)
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, tool_name, setup, src, params) {
        h.write(b"feed-round-bar-9921");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_FEED_BAR_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_FEED_BAR_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::geometry::stock_axis::{StockAxis, stock_axis_rot};
    use crate::operation::{Height, OpType, Tilt, current_stamp, seed_params};
    use crate::schema::Location;

    /// Whether the salt moves the stamp of a Face at `cut`, with a mill whose
    /// shank starts 8 mm over the tip, on a stock that is turned to `axis`.
    fn salted(shape: StockShape, axis: StockAxis, cut: f64, tilt: Option<Tilt>) -> bool {
        let mut p = seed_params(OpType::Face.ordinal());
        let OpParams::Face { cut_z, clearance_z, tilt: lean, .. } = &mut p else { panic!("a face") };
        (*cut_z, *clearance_z, *lean) = (Height::fixed(cut), Height::fixed(90.0), tilt);
        salted_op(shape, axis, &p)
    }

    /// The same for any operation on the stock.
    fn salted_op(shape: StockShape, axis: StockAxis, p: &OpParams) -> bool {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
        let mill = crate::tools::Tool { flute_len: 8.0, shank_d: 6.0, shank_len: 30.0, holder_d: 20.0, holder_len: 25.0, ..mill };
        h.execute(&world, AddTool::new(&world, "EM8", mill).expect("tool"));
        let at = Location { rot: stock_axis_rot(axis, [0.0; 3]).expect("a preset"), ..Location::default() };
        h.execute(&world, SetStock::new(&world, shape, at).expect("stock"));
        let stamp = |before: bool| {
            SKIP_FEED_BAR_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, "EM8", &SrcRef::Stock, p, "Op", None).expect("digest");
            SKIP_FEED_BAR_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    fn round() -> StockShape {
        StockShape::Cylinder { diameter: 100.0, height: 30.0 }
    }

    /// The axis of the bar is at Z0, so its top is at Z50. At 60 the shank is over it.
    #[test]
    fn a_stored_path_reads_stale_on_a_round_that_lies() {
        for axis in [StockAxis::X, StockAxis::Y] {
            for cut in [41.9, 60.0] {
                assert!(salted(round(), axis, cut, None), "{axis:?}, cut at {cut}");
            }
        }
        assert!(!salted(round(), StockAxis::Z, 10.0, None), "an upright round");
        assert!(!salted(StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, StockAxis::Y, 10.0, None), "a box is exact");
    }

    /// Since #9814 the laws read a Trace and an Engrave of the stock too.
    #[test]
    fn a_stored_mark_reads_stale_on_a_round_that_lies() {
        for kind in [OpType::Trace, OpType::Engrave] {
            let p = seed_params(kind.ordinal());
            assert!(salted_op(round(), StockAxis::Y, &p), "{kind:?}");
            assert!(!salted_op(round(), StockAxis::Z, &p), "{kind:?}, an upright round");
        }
        assert!(!salted_op(round(), StockAxis::Y, &seed_params(OpType::Drill.ordinal())), "a Drill has its own law");
    }

    /// An upright round lies on its side for the tool of a side plane.
    #[test]
    fn an_upright_round_reads_stale_for_a_tool_from_the_side() {
        let side = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0, 0.0, 0.0] };
        assert!(salted(round(), StockAxis::Z, 10.0, Some(side)));
    }
}
