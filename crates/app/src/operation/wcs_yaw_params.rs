//! The typed points an operation carries (centres, slot ends, holes,
//! corner reliefs, an edge follow's kept run, start and exit picks),
//! turned from Setup `S` into the generation frame `W_gen` by the WCS
//! yaw, and the exact quarter-turn sine/cosine the rotation reads.
//! Split out of `wcs_yaw.rs` (#6509 review, the 400-line law).
//!
//! Provenance: our own design notes (#3326, #6509); no vendor material
//! consulted.

use super::super::OpParams;
use super::Rot2;
use crate::geo2d::Point2;

/// A turn this close to a quarter turn (radians) is that quarter turn.
pub(super) const QUARTER_SNAP: f64 = 1e-9;

/// `sin_cos` of a turn, exact at the quarter turns (#5603). f64 cannot hold
/// pi/2, so the cosine of a quarter turn reads 6e-17: carried through it, a
/// path vertex that touches another move exactly (a ring starting on the
/// keep-down link back to the centre) lands a rounding off that move's
/// line, and the crossing law reads the touch as a crossing. Moved here with
/// the typed points (#9850 review 6567953595, the 400-line law): `Rot2::new`
/// is its only reader.
pub(super) fn sin_cos_exact(angle_rad: f64) -> (f64, f64) {
    let quarters = (angle_rad / std::f64::consts::FRAC_PI_2).round();
    // A non-finite turn never compares near, so it keeps `sin_cos`.
    if (angle_rad - quarters * std::f64::consts::FRAC_PI_2).abs() <= QUARTER_SNAP {
        return match quarters.rem_euclid(4.0) as u8 {
            0 => (0.0, 1.0),
            1 => (1.0, 0.0),
            2 => (0.0, -1.0),
            _ => (-1.0, 0.0),
        };
    }
    angle_rad.sin_cos()
}

pub(super) fn rotate_params(r: &Rot2, params: &mut OpParams) {
    match params {
        OpParams::Circular { center, .. } => *center = r.p2(*center),
        OpParams::Pocket { corner_relief, .. }
        | OpParams::Adaptive2D { corner_relief, .. }
        | OpParams::Offset2D { corner_relief, .. } => {
            for ov in &mut corner_relief.overrides {
                ov.at = r.p2(ov.at);
            }
        }
        OpParams::Slot { a, b, .. } | OpParams::TrochoidalSlot { a, b, .. } => {
            *a = r.p2(*a);
            *b = r.p2(*b);
        }
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => {
            for h in holes {
                h.xy = r.p2(h.xy);
            }
        }
        // #6509: the kept run's two points enter `W_gen` with the chain.
        OpParams::Trace { edge: Some(e), .. } => {
            if let Some(k) = &mut e.keep {
                for q in k.iter_mut() {
                    let p = r.p2(Point2 { x: q[0], y: q[1] });
                    *q = [p.x, p.y];
                }
            }
        }
        _ => {}
    }
    // #3326 review: each start and exit pick (#7882: and tab position) is stated in Setup `S` and
    // enters `W_gen` with the geometry that it names, for every kind. This is
    // the one place that turns a pick (the Slot of #3325 included): a second
    // loop in a kind's arm turns its picks two times. The stored picks stay in
    // model coordinates; these are the temporary generation-frame points.
    // #5781: the typed pre-drilled entry point is not turned here: it stays
    // in `S` and enters `W_gen` at its one reader, `predrilled_typed::with_typed`.
    if let Some(picks) = params.path_picks_mut() {
        for k in picks.start.iter_mut().chain(&mut picks.exit).chain(&mut picks.tabs) {
            k.xy = r.p2(k.xy);
        }
    }
}
