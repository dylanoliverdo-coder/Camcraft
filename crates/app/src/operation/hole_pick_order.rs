//! A hole pick never moves the cut order's start or exit point to another
//! hole (#6098, review of #6134): the hole under each point before the
//! pick (#3328's rule, `drilling::hole_under`) must be the same hole after
//! it. A removal of that hole, the removal of the last hole, or an added
//! hole that is nearer the point than its own hole is refused by name, so
//! the user clears or moves the point first. Nothing is cleared silently.
//!
//! Provenance: our own rule over this crate's hole order (#3328); no
//! vendor material.

use crate::drilling::{Hole, hole_under};
use crate::path_picks::PickRole;

use super::OpParams;

fn holes_of(params: &OpParams) -> Option<&[Hole]> {
    match params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => Some(holes),
        _ => None,
    }
}

fn circles(holes: &[Hole]) -> Vec<(crate::geo2d::Point2, f64)> {
    holes.iter().map(|h| (h.xy, h.radius)).collect()
}

/// `next` is `old` with the hole at `removed` taken out (`Some`) or one
/// hole added at the end (`None`). Refused, by name, when a start or exit
/// point of the cut order would no longer be on the hole it is on now. A
/// point that is on no hole already keeps the refusal it has.
pub(super) fn picks_follow(old: &OpParams, next: &OpParams, removed: Option<usize>, label: &str) -> Result<(), String> {
    let (Some(before), Some(after)) = (holes_of(old), holes_of(next)) else {
        return Ok(());
    };
    let (before, after) = (circles(before), circles(after));
    let picks = old.path_picks();
    for (role, place) in [(PickRole::Start, "first"), (PickRole::Exit, "last")] {
        let Some(pick) = picks.first(role) else {
            continue;
        };
        let Some(was) = hole_under(&before, pick) else {
            continue;
        };
        let what = role.word();
        let want = match removed {
            Some(i) if i == was => {
                return Err(format!(
                    "{label}: hole {} is the {place} hole of the cut order (the {what} point is on it) - clear or move the {what} point first",
                    was + 1
                ));
            }
            Some(i) if i < was => was - 1,
            _ => was,
        };
        if hole_under(&after, pick) != Some(want) {
            return Err(format!(
                "{label}: this pick would move the {what} point from hole {} to another hole - clear or move the {what} point first",
                was + 1
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::Point2;
    use crate::path_picks::PathPick;

    fn hole(x: f64, r: f64) -> Hole {
        Hole { xy: Point2::new(x, 0.0), radius: r, entry_z: 0.0, floor_z: -5.0, through: false, stepped: false }
    }

    fn drill(holes: Vec<Hole>, start: Option<f64>, exit: Option<f64>) -> OpParams {
        let mut p = super::super::seed_params(super::super::OpType::Drill.ordinal());
        if let OpParams::Drill { holes: h, picks, .. } = &mut p {
            *h = holes;
            picks.start = start.map(|x| PathPick::xy(Point2::new(x, 0.0))).into_iter().collect();
            picks.exit = exit.map(|x| PathPick::xy(Point2::new(x, 0.0))).into_iter().collect();
        }
        p
    }

    fn without(p: &OpParams, i: usize) -> OpParams {
        let mut n = p.clone();
        if let OpParams::Drill { holes, .. } = &mut n {
            holes.remove(i);
        }
        n
    }

    fn with(p: &OpParams, h: Hole) -> OpParams {
        let mut n = p.clone();
        if let OpParams::Drill { holes, .. } = &mut n {
            holes.push(h);
        }
        n
    }

    #[test]
    fn removing_the_start_or_the_exit_hole_is_refused_by_name() {
        let p = drill(vec![hole(0.0, 2.0), hole(10.0, 2.0), hole(20.0, 2.0)], Some(10.0), Some(20.0));
        let why = picks_follow(&p, &without(&p, 1), Some(1), "Drill").expect_err("the start hole");
        assert!(why.contains("hole 2 is the first hole") && why.contains("start point"), "{why}");
        let why = picks_follow(&p, &without(&p, 2), Some(2), "Drill").expect_err("the exit hole");
        assert!(why.contains("hole 3 is the last hole") && why.contains("exit point"), "{why}");
        assert_eq!(picks_follow(&p, &without(&p, 0), Some(0), "Drill"), Ok(()), "another hole goes; the points follow theirs");
    }

    #[test]
    fn removing_the_last_hole_under_a_point_is_refused() {
        let p = drill(vec![hole(0.0, 2.0)], Some(0.5), None);
        let why = picks_follow(&p, &without(&p, 0), Some(0), "Drill").expect_err("the only hole");
        assert!(why.contains("hole 1 is the first hole"), "{why}");
    }

    #[test]
    fn a_hole_that_would_take_a_point_over_is_refused() {
        // The start point sits in both circles, nearer the added centre.
        let p = drill(vec![hole(0.0, 5.0)], Some(2.0), None);
        let why = picks_follow(&p, &with(&p, hole(3.0, 5.0)), None, "Drill").expect_err("re-snap");
        assert!(why.contains("move the start point from hole 1"), "{why}");
        assert_eq!(picks_follow(&p, &with(&p, hole(30.0, 5.0)), None, "Drill"), Ok(()), "a far hole leaves the point");
    }

    #[test]
    fn a_point_in_two_overlapping_circles_never_moves_to_the_other_hole() {
        // The exit point is in the circles of holes 1 and 3, on hole 3 (the
        // nearer centre). With hole 2 gone it stays on the same hole (now
        // number 2); with hole 3 gone it is refused, never moved to hole 1.
        let p = drill(vec![hole(0.0, 5.0), hole(20.0, 2.0), hole(3.0, 5.0)], None, Some(2.0));
        assert_eq!(picks_follow(&p, &without(&p, 1), Some(1), "Drill"), Ok(()));
        let why = picks_follow(&p, &without(&p, 2), Some(2), "Drill").expect_err("its own hole");
        assert!(why.contains("hole 3 is the last hole"), "{why}");
    }
}
