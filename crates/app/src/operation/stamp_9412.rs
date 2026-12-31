//! The scoped salt of #9412. An operation on the stock now reads the true round of
//! an uncut bar that its setup takes from the setup before. A cache made before
//! can hold a rapid in that metal with a clean verdict, so it reads Stale once and
//! cannot post. The salt is for that source and that stock only, and only where the
//! box of the mesh is smaller than the round. A stock that the setups before did
//! cut has its own reading and salt (#9336).
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8825
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::SrcRef;

/// Write the salt into `h` where the box of the job moved.
pub(in crate::operation) fn write(world: &World, op_name: &str, setup: Option<&str>, src: &SrcRef, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && super::round_top::carried_box(world, setup, src).is_some() && !crate::rest::crosses_setup(world, op_name, setup) {
        h.write(b"carried-round-source-9412");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_SOURCE_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SOURCE_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{ActivateSetup, AddTool, CreateSetup, History, SetSetupStockSource, SetStock};
    use crate::geometry::{Point3, quat_from_axis_angle, quat_mul};
    use crate::operation::{OpType, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::setup_stock::StockSource;
    use crate::stock::StockShape;

    /// Whether the salt moves the stamp of a Face on the stock of Setup2. The stock
    /// lies along Y, turned by `turn` degrees about its own axis.
    fn salted(shape: StockShape, turn: f64, source: StockSource) -> bool {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
        h.execute(&world, AddTool::new(&world, "EM8", mill).expect("tool"));
        let lay = quat_from_axis_angle(0, -std::f64::consts::FRAC_PI_2);
        let at = Location { pos: Point3::ZERO, rot: quat_mul(lay, quat_from_axis_angle(2, turn.to_radians())) };
        h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
        h.execute(&world, SetStock::new(&world, shape.clone(), at).expect("stock"));
        h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        h.execute(&world, SetStock::new(&world, shape, at).expect("stock"));
        // Its own stock is the default here, and the command refuses no change.
        if source == StockSource::FromPrevious {
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", source).expect("source"));
        }
        let p = seed_params(OpType::Face.ordinal());
        let stamp = |before: bool| {
            SKIP_SOURCE_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, "EM8", &SrcRef::Stock, &p, "Op", Some("Setup2")).expect("digest");
            SKIP_SOURCE_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    #[test]
    fn a_stored_path_reads_stale_where_the_box_of_the_mesh_is_too_small() {
        let round = || StockShape::Cylinder { diameter: 100.0, height: 30.0 };
        assert!(salted(round(), 5.625, StockSource::FromPrevious), "a side of the mesh on top");
        assert!(!salted(round(), 0.0, StockSource::FromPrevious), "a corner on each side: the box is exact");
        assert!(!salted(round(), 5.625, StockSource::Own), "its own stock");
        assert!(!salted(StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, 5.625, StockSource::FromPrevious), "a box is exact");
    }
}
