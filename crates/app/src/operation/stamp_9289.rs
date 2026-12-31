//! The scoped salt of #9289. The rapid law of the cutter now reads the true
//! circle of an upright round stock, and not only its mesh. A cache made before
//! can hold a rapid between the two with a clean verdict, so it reads Stale once
//! and cannot post. The salt is for an op on a declared cylinder whose lowest
//! tip height is under the top (`stamp_9001::lowest_and_top` reads the two, and
//! for a drill the plane that it rapids down to counts too); an
//! op whose heights or stock can not be read is salted too. A box, a stock from
//! a model, and the modes that the column law does not read keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8825
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::stock::StockShape;
use crate::verify::Mode;

/// Whether this op can hold a rapid that #9289 judges in a different way.
fn applies(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    if matches!(params.kind().info().mode, Mode::Radial | Mode::Rotary | Mode::Revolve) {
        return false;
    }
    let shape = crate::setup_stock::effective_stock_entity(world, setup).and_then(|e| crate::model::stock_def_of(world, &e));
    matches!(shape, Some(StockShape::Cylinder { .. }))
        && lowest_and_top(world, setup, src, params).is_none_or(|(low, top)| low < top)
}

/// `stamp_9001::lowest_and_top` with the plane that a drill rapids DOWN to.
/// That law reads a rapid across, so it reads a drill at its hop alone. #9289
/// judges the rapid down too, and it goes to the Top height under each hop.
pub(super) fn lowest_and_top(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> Option<(f64, f64)> {
    let (low, top) = super::stamp_9001::lowest_and_top(world, setup, src, params)?;
    if !matches!(params, OpParams::Drill { .. }) {
        return Some((low, top));
    }
    let frame = match params.tilt() {
        Some(t) => Some(t.frame()?),
        None => None,
    };
    let plane = super::resolve_params_folded(world, setup, Some(src), params, frame.as_ref()).ok()?.top?;
    plane.is_finite().then_some((low.min(plane), top))
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, setup, src, params) {
        h.write(b"rapid-round-circle-9289");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_ROUND_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_ROUND_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::{Height, OpType, current_stamp, seed_params};
    use crate::schema::Location;

    /// Whether the salt moves the stamp of a Face at `cut` on a stock of 30 mm.
    fn salted(shape: StockShape, cut: f64) -> bool {
        let mut p = seed_params(OpType::Face.ordinal());
        let OpParams::Face { cut_z, clearance_z, .. } = &mut p else { panic!("a face") };
        (*cut_z, *clearance_z) = (Height::fixed(cut), Height::fixed(60.0));
        salts(shape, &p)
    }

    /// The same for a drill that rapids down to `plane` from over the stock.
    fn drill_salted(shape: StockShape, hop: Option<f64>, plane: f64) -> bool {
        let mut p = seed_params(OpType::Drill.ordinal());
        let OpParams::Drill { clearance_z, retract_z, top_z, .. } = &mut p else { panic!("a drill") };
        (*clearance_z, *retract_z, *top_z) = (Height::fixed(55.0), hop.map(Height::fixed), Height::fixed(plane));
        salts(shape, &p)
    }

    fn salts(shape: StockShape, p: &OpParams) -> bool {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
        h.execute(&world, AddTool::new(&world, "EM8", mill).expect("tool"));
        h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
        let stamp = |before: bool| {
            SKIP_ROUND_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, "EM8", &SrcRef::Stock, p, "Op", None).expect("digest");
            SKIP_ROUND_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    #[test]
    fn a_stored_path_reads_stale_on_a_round_only() {
        let round = StockShape::Cylinder { diameter: 100.0, height: 30.0 };
        assert!(salted(round.clone(), 10.0), "a cut under the top of a round");
        assert!(!salted(round, 30.0), "no tip under the top");
        assert!(!salted(StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, 10.0), "a box is exact");
    }

    /// A hop over the stock, or no Retract, says nothing about the rapid down.
    #[test]
    fn a_drill_reads_stale_by_the_plane_it_rapids_down_to() {
        let round = || StockShape::Cylinder { diameter: 100.0, height: 30.0 };
        for hop in [None, Some(30.0), Some(40.0)] {
            assert!(drill_salted(round(), hop, 12.0), "Retract {hop:?}, down to Z12");
            assert!(!drill_salted(round(), hop, 30.0), "Retract {hop:?}, down to the top");
        }
        assert!(drill_salted(round(), Some(20.0), 12.0), "a hop under the top");
        assert!(!drill_salted(StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, None, 12.0), "a box is exact");
    }
}
