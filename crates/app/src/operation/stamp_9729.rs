//! The scoped salt of #9729. A leaning rapid that turns 180 degrees or more in B
//! is now read each way round. A cache made before can hold such a turn with a
//! clean verdict, so it reads Stale once and cannot post. The tilt cap does not
//! tell which jobs hold one: a cap bounds the lean off the surface normal, not
//! off +Z. A wall has its normal at 90 degrees, so the poses on two opposite
//! walls are a half turn apart at a lean of 0, and more with a lead or a lag. So
//! each multi-axis kind that the law reads is salted at each cap. The rotary
//! kinds, whose rapids it does not read, and a 3D Finish, whose holder tilt is
//! held under 90 degrees from +Z, keep their stamp, as each upright operation.
//!
//! #9823 changed the bytes of the salt: a turn between two Y walls that are off by the
//! step of a 32-bit number is read each way round too. A cache with the salt of #9729 can
//! hold such a turn with a clean verdict, in the same kinds, so it reads Stale once.
//! The same bytes cover #10007 (that turn is read past each side in X), which came to `main`
//! together with #9823.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9056
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::verify::Mode;

/// Whether this op can hold a rapid that #9729 judges.
fn applies(params: &OpParams) -> bool {
    super::first_traverse_posed::multi_axis(params) && !matches!(params.kind().info().mode, Mode::Undercut | Mode::Radial | Mode::Rotary | Mode::Revolve)
}

/// The salt of today. The one of #9729 alone was `leaning-rapid-short-way-turn-9729`.
const SALT: &[u8] = b"leaning-rapid-half-turn-stl-walls-9823";

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(salt());
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as an older document did. Empty: from before #9729.
    static HALF_TURN_SALT: std::cell::Cell<&'static [u8]> = const { std::cell::Cell::new(SALT) };
}

#[cfg(test)]
fn salt() -> &'static [u8] {
    HALF_TURN_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn salt() -> &'static [u8] {
    SALT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    #[test]
    fn each_multi_axis_kind_reads_stale_at_each_tilt_cap() {
        let world = crate::world::new_world();
        let mut h = History::default();
        let ball = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
        h.execute(&world, AddTool::new(&world, "BN6", ball).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, Location::default()).expect("stock"));
        let salted_with = |params: &OpParams| {
            let stamp = |salt: &'static [u8]| {
                HALF_TURN_SALT.with(|c| c.set(salt));
                let s = current_stamp(&world, "BN6", &SrcRef::Stock, params, "Op", None).expect("digest");
                HALF_TURN_SALT.with(|c| c.set(SALT));
                s
            };
            let stale = [&b""[..], b"leaning-rapid-short-way-turn-9729"].map(|old| stamp(old) != stamp(SALT));
            assert_eq!(stale[0], stale[1], "the two older documents have one answer");
            stale[0]
        };
        let capped = |kind: OpType, cap: f64, lag: f64| {
            let mut p = seed_params(kind.ordinal());
            match &mut p {
                OpParams::Contour5D { max_tilt_deg, lag_deg, .. }
                | OpParams::Parallel5D { max_tilt_deg, lag_deg, .. }
                | OpParams::Flow5D { max_tilt_deg, lag_deg, .. }
                | OpParams::MultiAxisContour { max_tilt_deg, lag_deg, .. }
                | OpParams::MultiAxisRough { max_tilt_deg, lag_deg, .. }
                | OpParams::RotaryContour { max_tilt_deg, lag_deg, .. } => (*max_tilt_deg, *lag_deg) = (cap, lag),
                OpParams::Swarf { max_tilt_deg, .. } => *max_tilt_deg = cap,
                _ => panic!("unexpected op kind {kind:?}"),
            }
            p
        };
        let kinds = [OpType::MultiAxisContour, OpType::Contour5D, OpType::Parallel5D, OpType::Swarf, OpType::Flow5D, OpType::MultiAxisRough];
        for kind in kinds {
            for (cap, lag) in [(60.0, 15.0), (60.0, 0.0), (90.0, 0.0), (110.0, 0.0)] {
                assert!(salted_with(&capped(kind, cap, lag)), "{kind:?}, cap {cap}, lag {lag}: stale");
            }
        }
        for kind in [OpType::AdvancedSwarf, OpType::MultiAxisDeburr] {
            assert!(salted_with(&seed_params(kind.ordinal())), "{kind:?}: stale");
        }
        assert!(!salted_with(&capped(OpType::RotaryContour, 110.0, 0.0)), "the law does not read the rotary mode: kept");
        for kind in [OpType::RotaryParallel, OpType::RotaryFlow, OpType::Pocket, OpType::Drill] {
            assert!(!salted_with(&seed_params(kind.ordinal())), "{kind:?}: kept");
        }
        let mut finish = seed_params(OpType::Finish3D.ordinal());
        let OpParams::Finish3D { holder_tilt, .. } = &mut finish else { panic!("the 3D Finish seed") };
        *holder_tilt = Some(85.0);
        assert!(!salted_with(&finish), "a holder tilt stays under 90 degrees from +Z: kept");
    }
}
