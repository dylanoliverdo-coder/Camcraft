//! #7189: the note that a spot cycle stopped above the hole's floor - the
//! spot law (`SPOT_DEPTH` below the mouth, or the floor if it is
//! shallower) replaced the hole's depth, so the operation says which
//! depth it used and how to state one.
//! #9467: `CycleChoice::SpotTo` cuts to the depth that its stated mouth
//! diameter requires (not `SPOT_DEPTH`), and refuses a stated `bottom_z`;
//! its note reports that mouth diameter and computed depth without
//! advising `bottom_z`.
//!
//! Provenance: general spot-drilling shop practice (a shallow dimple to
//! start the drill, not a full-depth hole) and RS-274 / ISO 6983 canned
//! cycle semantics; clean-room implementation, no vendor material.

use super::hole::{CycleChoice, Hole, SPOT_DEPTH};
use crate::cl::{Cycle, CycleKind};
use crate::units::{self, Unit};

/// Prefix of the path note that a spot cycle stopped above a hole floor.
pub const SPOT_DEPTH_NOTE: &str = "Spot depth:";

/// How far (mm) above a hole's floor a spot bottom must stop before the
/// note counts it: one micron, the posted resolution.
const SPOT_NOTE_TOL: f64 = 1e-3;

/// Returns the note when a spot cycle bottoms above its hole's floor -
/// that is, when the spot law shortened the hole. `holes` is aligned with
/// `cycles` (the order [`super::drill`] takes them in); a cycle with no
/// hole at its index, or one of a different kind, is skipped. `None` when
/// each spot reached its floor: the stated depth was cut.
#[must_use]
pub fn spot_depth_note(cycles: &[Cycle], holes: &[Hole], choice: CycleChoice, unit: Unit) -> Option<String> {
    let mut hits: usize = 0;
    let mut first: Option<(&Cycle, f64)> = None;
    for (c, h) in cycles.iter().zip(holes) {
        if c.kind != CycleKind::Spot || !(c.bottom_z.is_finite() && c.entry_z.is_finite() && h.floor_z.is_finite()) {
            continue;
        }
        if c.bottom_z > h.floor_z + SPOT_NOTE_TOL {
            hits += 1;
            first.get_or_insert((c, h.floor_z));
        }
    }
    let (c, floor) = first?;
    let u = unit.suffix();
    let l = |v: f64| units::len(v, unit, 3);
    let which = if hits == 1 { "the hole".to_string() } else { format!("{hits} holes, the first") };
    if let Some(mouth) = choice.spot_mouth() {
        let depth = (c.entry_z - c.bottom_z).max(0.0);
        return Some(format!(
            "{SPOT_DEPTH_NOTE} the spot_to cycle cuts to a mouth of {} {u} ({} {u} below each hole mouth), not to the \
             hole floor - {which} at ({}, {}) spots to Z {} {u}, its floor is Z {} {u}",
            l(mouth),
            l(depth),
            l(c.xy.x),
            l(c.xy.y),
            l(c.bottom_z),
            l(floor)
        ));
    }
    Some(format!(
        "{SPOT_DEPTH_NOTE} the spot cycle cuts {} {u} below each hole mouth (or to a shallower floor), not to the hole \
         floor - {which} at ({}, {}) spots to Z {} {u}, its floor is Z {} {u}; set bottom_z to state the spot depth",
        l(SPOT_DEPTH),
        l(c.xy.x),
        l(c.xy.y),
        l(c.bottom_z),
        l(floor)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::Point2;

    fn hole(floor_z: f64) -> Hole {
        Hole { xy: Point2::new(1.0, 2.0), radius: 3.0, entry_z: 10.0, floor_z, through: false, stepped: false }
    }

    fn cycle(kind: CycleKind, bottom_z: f64) -> Cycle {
        Cycle { kind, xy: Point2::new(1.0, 2.0), r_z: 12.0, bottom_z, entry_z: 10.0, peck: 0.0, dwell: 0.0, first_move: 0, deep: None }
    }

    #[test]
    fn a_spot_above_its_floor_names_the_depth_used_and_the_floor() {
        let n = spot_depth_note(&[cycle(CycleKind::Spot, 8.0)], &[hole(7.25)], CycleChoice::Spot, Unit::Millimeters);
        let n = n.unwrap_or_default();
        assert!(n.starts_with(SPOT_DEPTH_NOTE), "{n}");
        for w in ["2.000 mm below each hole mouth", "(1.000, 2.000)", "Z 8.000 mm", "floor is Z 7.250 mm", "bottom_z"] {
            assert!(n.contains(w), "'{w}' in: {n}");
        }
        let two = spot_depth_note(&[cycle(CycleKind::Spot, 8.0); 2], &[hole(7.25); 2], CycleChoice::Spot, Unit::Millimeters)
            .unwrap_or_default();
        assert!(two.contains("2 holes, the first"), "{two}");
    }

    #[test]
    fn a_spot_to_names_its_mouth_and_computed_depth_without_bottom_z_advice() {
        let choice = CycleChoice::SpotTo { mouth_um: 3000 };
        let n = spot_depth_note(&[cycle(CycleKind::Spot, 8.5)], &[hole(4.0)], choice, Unit::Millimeters).unwrap_or_default();
        assert!(n.starts_with(SPOT_DEPTH_NOTE), "{n}");
        for w in ["mouth of 3.000 mm", "1.500 mm below each hole mouth", "(1.000, 2.000)", "Z 8.500 mm", "floor is Z 4.000 mm"] {
            assert!(n.contains(w), "'{w}' in: {n}");
        }
        assert!(!n.contains("2.000 mm"), "must not print SPOT_DEPTH: {n}");
        assert!(!n.contains("bottom_z"), "must not advise bottom_z: {n}");
        let two = spot_depth_note(&[cycle(CycleKind::Spot, 8.5); 2], &[hole(4.0); 2], choice, Unit::Millimeters).unwrap_or_default();
        assert!(two.contains("2 holes, the first"), "{two}");
    }

    #[test]
    fn a_spot_to_in_inches_formats_mouth_and_depth_in_inches() {
        // 0.125 in = 3.175 mm mouth -> 90-degree point depth = 0.0625 in = 1.5875 mm.
        let choice = CycleChoice::SpotTo { mouth_um: 3175 };
        let c = cycle(CycleKind::Spot, 10.0 - 1.5875);
        let n = spot_depth_note(&[c], &[hole(4.0)], choice, Unit::Inches).unwrap_or_default();
        for w in ["mouth of 0.12500 in", "0.06250 in below each hole mouth"] {
            assert!(n.contains(w), "'{w}' in: {n}");
        }
        assert!(!n.contains("bottom_z"), "{n}");
    }

    #[test]
    fn a_spot_at_its_floor_or_another_cycle_says_nothing() {
        assert_eq!(spot_depth_note(&[cycle(CycleKind::Spot, 9.0)], &[hole(9.0)], CycleChoice::Spot, Unit::Millimeters), None);
        assert_eq!(
            spot_depth_note(&[cycle(CycleKind::Spot, 8.5)], &[hole(8.5)], CycleChoice::SpotTo { mouth_um: 3000 }, Unit::Millimeters),
            None
        );
        assert_eq!(spot_depth_note(&[cycle(CycleKind::Drill, 8.0)], &[hole(7.25)], CycleChoice::Drill, Unit::Millimeters), None);
        assert_eq!(spot_depth_note(&[], &[], CycleChoice::Spot, Unit::Millimeters), None);
    }
}
