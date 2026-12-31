//! The helix of a Circular vault ring over a floor that is not flat (#9269):
//! where stock stands more than one step over the level above, how many turns
//! the helix takes there, and the crossing law it is read by.
//!
//! Provenance: our own plane geometry - the drop of one turn against the drop
//! of the turn above it (`contour_bore_helix.rs`, #9163) - and the crossing law
//! of `verify::crossing`. No vendor material consulted.

use crate::approach::HELIX_TURNS_REFUSAL;
use crate::cl::{Move, PathBuilder};
use crate::links::{MAX_HELIX_TURNS, helix_turns};

use super::super::super::circular_helix::{TOUCH, descents, first_crossing};
use super::super::super::contour_bore_helix::floor_drop;
use super::super::super::descent::{Descent, Hel, Lvl, helix_parts, push};
use super::super::super::levels::Motion;

/// #9269: does the descent `d` of a vault ring, posted from `plane`, cross no
/// earlier descent? The law of `circular_helix::Descents::add`, which reads the depth where
/// the orbits meet. The band test of `descent_dive::moves_clear` refuses each
/// helix beside the helix of a neighbor ring, also where the two pass that
/// place at different depths.
pub(super) fn ring_descent_clear(b: &PathBuilder, d: &Descent, l: &Lvl, z: f64, plane: f64, m: &Motion) -> bool {
    let mut trial = b.clone();
    push(&mut trial, d, l, z, plane, m);
    trial
        .moves()
        .get(b.moves_len()..)
        .is_some_and(|new| first_crossing(&descents(b.moves()), &descents(new)).is_none())
}

/// The drop of the last turn that landed over `z` on the orbit of the helix
/// `d`; the inner `None` is an orbit no level above flew. `None`: no helix.
fn turn_above(done: &[Move], d: &Descent, z: f64) -> Option<Option<f64>> {
    let d = if let Descent::Named(inner, _) = d { inner } else { d };
    helix_parts(d).map(|(start, center, ..)| floor_drop(done, &[], start, center, z))
}

/// #9269: is `d` the first helix on its orbit? The levels above entered on a
/// ramp, an arc or a plunge, so the core of the ring stands up to the stock.
pub(super) fn first_on_orbit(done: &[Move], d: &Descent, z: f64) -> bool {
    turn_above(done, d, z) == Some(None)
}

/// #9269: would the helix `d` from the floor `prev_z` go over stock that stands
/// more than this level's step over that floor? That is the high side of a last
/// turn which dropped more, or the core on an orbit no level above flew.
pub(in super::super) fn over_a_high_floor(done: &[Move], d: &Descent, prev_z: f64, z: f64) -> bool {
    turn_above(done, d, z).is_some_and(|up| up.is_none_or(|up| up > prev_z - z + TOUCH))
}

/// #9269: the lifted helix `d` onto `z`, at one `stepdown` a turn where it would
/// cut deeper over the last turn above it. That is the rule of #9163: over a
/// turn that dropped `up`, a turn that drops `own` cuts more than one stepdown
/// only where `up > own > stepdown`. Turns are a whole number, and a retract
/// plane or a stated pitch changes them from level to level. An orbit that no
/// level flew holds the standing core: an endless `up`, except on the `first`
/// level, where the stock over the level is one step. A helix that needs more
/// turns than [`MAX_HELIX_TURNS`] is refused by name.
pub(super) fn over_a_steeper_turn(done: &[Move], d: Descent, z: f64, stepdown: f64, first: bool) -> Descent {
    let up = match turn_above(done, &d, z) {
        Some(Some(up)) => up,
        Some(None) if !first => f64::INFINITY,
        _ => return d,
    };
    let slow = |mut h: Hel| {
        let own = (h.from - z) / h.turns;
        if own > stepdown + TOUCH && up > own + TOUCH {
            // Past the limit of turns the steep helix must not stand: it cuts deep.
            let Some(turns) = helix_turns(h.from - z, h.r, stepdown) else {
                return Descent::Refused(format!(
                    "{HELIX_TURNS_REFUSAL} - onto Z {z:.3} from Z {:.3} at one stepdown ({stepdown} mm) a turn",
                    h.from
                ));
            };
            h.turns = turns;
        }
        Descent::Helix(h)
    };
    match d {
        Descent::Helix(h) => slow(h),
        Descent::Named(inner, note) => match *inner {
            Descent::Helix(h) => match slow(h) {
                refused @ Descent::Refused(_) => refused,
                slow => Descent::Named(Box::new(slow), note),
            },
            other => Descent::Named(Box::new(other), note),
        },
        other => other,
    }
}

/// #9269: the helix `d` onto `z`, which crosses an earlier ring, with one turn
/// more, where that plan is `clear`. Another count of turns moves the depth at
/// which two orbits meet. The turn must drop at most one `stepdown`: that is
/// safe over each floor. Else, or past [`MAX_HELIX_TURNS`], `d` comes back as it was.
pub(super) fn one_turn_more(mut d: Descent, z: f64, stepdown: f64, clear: impl Fn(&Descent) -> bool) -> Descent {
    fn helix(d: &mut Descent) -> Option<&mut Hel> {
        match d {
            Descent::Helix(h) => Some(h),
            Descent::Named(inner, _) => helix(inner),
            _ => None,
        }
    }
    let Some(turns) = helix(&mut d).map(|h| h.turns).filter(|t| t + 1.0 <= MAX_HELIX_TURNS) else { return d };
    let set = |d: &mut Descent, n: f64| helix(d).map(|h| {
        h.turns = n;
        (h.from - z) / n
    });
    let drop = set(&mut d, turns + 1.0);
    if !(drop.is_some_and(|drop| drop <= stepdown + TOUCH) && clear(&d)) {
        set(&mut d, turns);
    }
    d
}
