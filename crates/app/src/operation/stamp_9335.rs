//! The scoped salt of #9335. The rapid law of the cutter now reads the true round
//! of a declared bar that lies on its side. A cache made before can hold a rapid
//! in that metal with a clean verdict, so it reads Stale once and cannot post.
//! The salt is for an op on a declared cylinder that does not stand along the
//! tool of the op, with its lowest tip height under the true top of the bar
//! (`stamp_9289::lowest_and_top` reads the tip); an op whose heights can not be
//! read is salted too. A box, an upright round, a stock from a model, and the
//! modes that the column law does not read keep their stamp.
//! #9421: the law now also finds a thin core in the metal that only the round has. The
//! same operations can hold such a rapid, so the word of the salt is a new one, and a
//! cache made with the word of #9335 reads Stale once too.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8825
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::stock::StockShape;
use crate::verify::{Mode, RoundBar};

/// Whether this op can hold a rapid that #9335 judges in a different way.
fn applies(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    if matches!(params.kind().info().mode, Mode::Radial | Mode::Rotary | Mode::Revolve) {
        return false;
    }
    let shape = crate::setup_stock::effective_stock_entity(world, setup).and_then(|e| crate::model::stock_def_of(world, &e));
    if !matches!(shape, Some(StockShape::Cylinder { .. })) {
        return false;
    }
    let Some(facets) = crate::setup_stock::effective_stock_facets(world, setup) else { return false };
    // The bar along the tool of the op, with the heights that `lowest_and_top` reads.
    let (bar, up) = match params.tilt() {
        None => (RoundBar::of(&facets), 0.0),
        Some(t) => match t.frame() {
            Some(f) => (RoundBar::of(&f.local_facets(&facets)), f.origin.z),
            None => return true,
        },
    };
    bar.is_some_and(|bar| {
        !bar.is_upright()
            // The law reads the bar with the same tolerance.
            && super::stamp_9289::lowest_and_top(world, setup, src, params)
                .is_none_or(|(low, top)| low < top.max(bar.top() + up) - super::material::Z_TOL)
    })
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(world, setup, src, params) {
        h.write(word());
    }
}

/// The word of the salt.
const WORD: &[u8] = b"rapid-round-bar-9421";

#[cfg(test)]
thread_local! {
    /// Test seam: the word that a document saved before had.
    static BAR_WORD: std::cell::Cell<&'static [u8]> = const { std::cell::Cell::new(WORD) };
}

#[cfg(test)]
fn word() -> &'static [u8] {
    BAR_WORD.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn word() -> &'static [u8] {
    WORD
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::geometry::stock_axis::{StockAxis, stock_axis_rot};
    use crate::operation::{Height, OpType, Tilt, current_stamp, seed_params};
    use crate::schema::Location;

    /// Whether the salt moves the stamp of a Face at `cut` on a stock that is
    /// turned to `axis`.
    fn salted(shape: StockShape, axis: StockAxis, cut: f64, tilt: Option<Tilt>) -> bool {
        let mut p = seed_params(OpType::Face.ordinal());
        let OpParams::Face { cut_z, clearance_z, tilt: lean, .. } = &mut p else { panic!("a face") };
        (*cut_z, *clearance_z, *lean) = (Height::fixed(cut), Height::fixed(90.0), tilt);
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
        h.execute(&world, AddTool::new(&world, "EM8", mill).expect("tool"));
        let at = Location { rot: stock_axis_rot(axis, [0.0; 3]).expect("a preset"), ..Location::default() };
        h.execute(&world, SetStock::new(&world, shape, at).expect("stock"));
        let stamp = |word: &'static [u8]| {
            BAR_WORD.with(|c| c.set(word));
            let s = current_stamp(&world, "EM8", &SrcRef::Stock, &p, "Op", None).expect("digest");
            BAR_WORD.with(|c| c.set(WORD));
            s
        };
        // A document from before #9335, and one from before #9421.
        let moved = [&b""[..], &b"rapid-round-bar-9335"[..]].map(|old| stamp(old) != stamp(WORD));
        assert_eq!(moved[0], moved[1], "the two are stale for the same operations");
        moved[0]
    }

    /// The axis of the bar is at Z0, so its top is at Z50.
    #[test]
    fn a_stored_path_reads_stale_on_a_round_that_lies() {
        let round = || StockShape::Cylinder { diameter: 100.0, height: 30.0 };
        for axis in [StockAxis::X, StockAxis::Y] {
            assert!(salted(round(), axis, 10.0, None), "{axis:?}: a cut under the top");
            assert!(!salted(round(), axis, 50.0, None), "{axis:?}: no tip under the top");
        }
        assert!(!salted(round(), StockAxis::Z, 10.0, None), "an upright round");
        assert!(!salted(StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, StockAxis::Y, 10.0, None), "a box is exact");
    }

    /// An upright round lies on its side for the tool of a side plane.
    #[test]
    fn an_upright_round_reads_stale_for_a_tool_from_the_side() {
        let round = || StockShape::Cylinder { diameter: 100.0, height: 30.0 };
        let side = || Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0, 0.0, 0.0] };
        assert!(salted(round(), StockAxis::Z, 10.0, Some(side())), "under the side of the round");
        assert!(!salted(round(), StockAxis::Z, 50.0, Some(side())), "over it");
    }
}
