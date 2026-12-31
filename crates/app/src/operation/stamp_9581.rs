//! The scoped salt of #9581. A rapid down that the raw stock holds is cleared
//! now only where the cuts ahead are proved to have taken all the metal under
//! the tool. A cache made before can hold a rapid into a thin wall, or into an
//! uncut side, with a clean verdict, so it reads Stale once and cannot post. The
//! salt is for an upright op with a cut ahead and its lowest tip height under
//! the top of the stock. An op whose heights can not be read is salted too. A
//! first operation, a tilted one, and the modes that the law does not read keep
//! their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8825
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::verify::Mode;

/// Whether this op can hold a rapid down that #9581 judges in a different way.
fn applies(world: &World, op_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    params.tilt().is_none()
        && !matches!(params.kind().info().mode, Mode::Radial | Mode::Rotary | Mode::Revolve)
        && super::stamp_9289::lowest_and_top(world, setup, src, params).is_none_or(|(low, top)| low < top)
        && crate::rest::cuts_ahead(world, op_name, setup)
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, op_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, op_name, setup, src, params) {
        h.write(b"rapid-down-proved-clear-9581");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_DIVE_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_DIVE_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
    use crate::operation::{Height, OpType, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    /// Whether the salt moves the stamp of a Face at `cut`, with a Face ahead that has a path or has none.
    fn salted(cut: f64, ahead: bool) -> bool {
        let face = |cut: f64| {
            let mut p = seed_params(OpType::Face.ordinal());
            let OpParams::Face { cut_z, clearance_z, .. } = &mut p else { panic!("a face") };
            (*cut_z, *clearance_z) = (Height::fixed(cut), Height::fixed(90.0));
            p
        };
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
        h.execute(&world, AddTool::new(&world, "EM8", mill).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 60.0, dz: 60.0 }, Location::default()).expect("stock"));
        for name in ["Ahead", "Op"] {
            h.execute(&world, CreateOperation::new(&world, name, "EM8", SrcRef::Stock, face(55.0)).expect("operation"));
        }
        if ahead {
            h.execute(&world, GenerateOperation::new(&world, "Ahead").expect("path"));
        }
        let stamp = |before: bool| {
            SKIP_DIVE_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, "EM8", &SrcRef::Stock, &face(cut), "Op", None).expect("digest");
            SKIP_DIVE_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    #[test]
    fn a_stored_path_reads_stale_where_a_cut_ahead_could_clear_a_rapid() {
        assert!(salted(50.0, true), "under the top, with a cut ahead");
        assert!(!salted(50.0, false), "nothing ahead has cut");
        assert!(!salted(65.0, true), "over the top");
    }
}
