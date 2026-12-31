//! The scoped salt of #9360. The rapid law of the cutter now reads the metal of
//! the raw stock that the outline of its slices misses. A cache made before can
//! hold a rapid there with a clean verdict, so it reads Stale once and cannot
//! post. The salt is for an op whose lowest tip height is under the top of a
//! stock that has not one section at each height along the tool
//! (`verify::outline_is_exact`): a block that leans, a round that lies, a
//! stepped model. A plane that is not square to the setup is salted for each
//! stock, because a carried stock can be judged there as its box. An op whose
//! heights or plane can not be read is salted too. An upright box or round, a
//! setup with no stock, and the modes that the law does not read keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8825
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::geometry::{Point3, Triangle};
use crate::verify::Mode;

/// The largest part of an axis of the setup that can be along a tool that is square to it.
const SQUARE: f64 = 1e-9;

/// Whether this op can hold a rapid that #9360 judges in a different way.
fn applies(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    if matches!(params.kind().info().mode, Mode::Radial | Mode::Rotary | Mode::Revolve) {
        return false;
    }
    let Some(stock) = crate::setup_stock::effective_stock_facets(world, setup) else { return false };
    !outline_was_exact(&stock, params) && super::stamp_9289::lowest_and_top(world, setup, src, params).is_none_or(|(low, top)| low < top)
}

/// Whether the slices across the tool of `params` showed all of `stock`.
fn outline_was_exact(stock: &[Triangle], params: &OpParams) -> bool {
    let Some(tilt) = params.tilt() else { return crate::verify::outline_is_exact(stock) };
    let Some(frame) = tilt.frame() else { return false };
    let zero = frame.z_local(Point3::ZERO);
    let axes = [Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0), Point3::new(0.0, 0.0, 1.0)];
    let square = axes.into_iter().filter(|p| (frame.z_local(*p) - zero).abs() > SQUARE).count() == 1;
    square && crate::verify::outline_is_exact(&frame.local_facets(stock))
}

/// Write the salt into `h` where [`applies`] holds.
/// #9590 moved the salt from `9360` to `9590` so paths cached before the
/// continuous facet-capsule check read Stale once.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, setup, src, params) {
        h.write(b"rapid-metal-past-outline-9590");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_OUTLINE_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_OUTLINE_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::{Height, OpType, Tilt, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    /// Whether the salt moves the stamp of a Face at `cut` on `shape`, turned by `about_x` degrees about X.
    fn salted(shape: &StockShape, about_x: f64, cut: f64, tilt: Option<f64>) -> bool {
        let mut p = seed_params(OpType::Face.ordinal());
        let OpParams::Face { cut_z, clearance_z, tilt: plane, .. } = &mut p else { panic!("a face") };
        (*cut_z, *clearance_z) = (Height::fixed(cut), Height::fixed(90.0));
        *plane = tilt.map(|a_deg| Tilt { basis_version: 1, a_deg, b_deg: 0.0, origin: [0.0; 3] });
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
        h.execute(&world, AddTool::new(&world, "EM8", mill).expect("tool"));
        let (s, c) = (about_x.to_radians() * 0.5).sin_cos();
        h.execute(&world, SetStock::new(&world, shape.clone(), Location { rot: [s, 0.0, 0.0, c], ..Location::default() }).expect("stock"));
        let stamp = |before: bool| {
            SKIP_OUTLINE_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, "EM8", &SrcRef::Stock, &p, "Op", None).expect("digest");
            SKIP_OUTLINE_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    #[test]
    fn a_stored_path_reads_stale_where_slices_can_miss_the_stock() {
        let cube = StockShape::Box { dx: 80.0, dy: 60.0, dz: 60.0 };
        let round = StockShape::Cylinder { diameter: 60.0, height: 60.0 };
        assert!(salted(&cube, 45.0, -10.0, None), "a block on its edge");
        assert!(salted(&cube, 10.0, -10.0, None), "a block that leans");
        assert!(salted(&round, 90.0, -10.0, None), "a round that lies");
        assert!(salted(&cube, 0.0, -10.0, Some(45.0)), "an upright block in a leaning plane");
        assert!(!salted(&cube, 0.0, -10.0, None), "an upright block");
        assert!(!salted(&cube, 90.0, -10.0, None), "a block on its side");
        assert!(!salted(&cube, 0.0, -10.0, Some(90.0)), "an upright block seen square from its side");
        assert!(!salted(&round, 0.0, -10.0, None), "an upright round");
        assert!(!salted(&cube, 45.0, 85.0, None), "over the top");
    }
}
