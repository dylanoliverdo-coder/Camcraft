//! Issue #9318: a rapid at the floor back through a slot that the tool cut
//! before is clean at each length, direction and number of feeds. A rib across
//! the slot, or a rim of the rapid in its wall, is held. The other sideways
//! rapids are in `sideways_rapids`, which has the shared fixtures.
//!
//! Provenance: our own fixtures, specced from the Prime Directive; no vendor
//! material.
//!
//! Gate map (#9318): covers camcraft_sim::verify (rapids, rapids_capsule).

use super::sideways_rapids::{FLOOR, R, at, judge_in, judge_part, rect};
use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::verify::Warning;

/// A slot in the direction `deg` from `-half` to `half`, cut in `feeds` equal
/// feeds, and the rapid back through it at the floor, from 10 mm before one end to
/// 10 mm before the other. `side` moves the rapid out of the middle of the slot.
/// `rib` leaves that much stock across the slot.
fn back_through_the_slot(half: f64, deg: f64, feeds: usize, side: f64, rib: Option<f64>) -> (Vec<Move>, usize) {
    let (sin, cos) = deg.to_radians().sin_cos();
    let on = |s: f64, off: f64, z: f64| (s * cos - off * sin, s * sin + off * cos, z);
    let runs = match rib {
        None => vec![(-half, half)],
        Some(w) => vec![(-half, 0.7 - w / 2.0 - R), (0.7 + w / 2.0 + R, half)],
    };
    let mut moves = Vec::new();
    for (from, to) in runs {
        let step = (to - from) / feeds as f64;
        moves.push(at(MoveKind::Plunge, on(from, 0.0, 26.0), on(from, 0.0, FLOOR)));
        for k in 0..feeds {
            let s = from + step * k as f64;
            moves.push(at(MoveKind::Feed, on(s, 0.0, FLOOR), on(s + step, 0.0, FLOOR)));
        }
        moves.push(at(MoveKind::Rapid, on(to, 0.0, FLOOR), on(to, 0.0, 35.0)));
    }
    let link = moves.len();
    moves.push(at(MoveKind::Rapid, on(half - 10.0, side, FLOOR), on(10.0 - half, side, FLOOR)));
    (moves, link)
}

#[test]
fn a_long_rapid_back_through_its_own_slot_is_clean_and_a_rib_in_it_is_not() {
    // #9338 review: the rim of the rapid is as wide as the slot, so its squares
    // went down to the smallest one along the whole length. At 500 mm the read
    // had no squares left, and held the rapid.
    let held = |half: f64, (moves, link): (Vec<Move>, usize)| judge_in(half + 20.0, moves).contains(&Warning::RapidInStock { at: link });
    for half in [150.0, 250.0, 300.0, 1000.0, 5000.0] {
        for deg in [0.0, 5.0, 45.0] {
            for feeds in [1, 7, 200] {
                let clean = back_through_the_slot(half, deg, feeds, 0.0, None);
                assert!(!held(half, clean), "half {half}, {deg} degrees, {feeds} feeds");
            }
            let rib = back_through_the_slot(half, deg, 1, 0.0, Some(0.1));
            assert!(held(half, rib), "half {half}, {deg} degrees: a rib of 0.1 mm across the slot");
            let side = back_through_the_slot(half, deg, 1, 0.1, None);
            assert!(held(half, side), "half {half}, {deg} degrees: the rim is 0.1 mm in the wall of the slot");
        }
        // Here the wall is between two samples of the march: only the squares read it.
        for (side, stock) in [(0.01, false), (0.06, true)] {
            assert_eq!(held(half, back_through_the_slot(half, 11.25, 1, side, None)), stock, "half {half}: {side} mm beside the middle");
        }
    }
}

#[test]
fn a_slot_that_moves_off_the_rapid_half_way_is_held_in_both_directions() {
    // One cut runs along the first half of the rapid only. The second half of the
    // slot is `off` to the side, and the rim there is between two samples of the
    // march (11.25 degrees). A cut near one end of the rapid proves nothing.
    let (sin, cos) = 11.25_f64.to_radians().sin_cos();
    let on = |s: f64, off: f64, z: f64| (s * cos - off * sin, s * sin + off * cos, z);
    for (off, stock) in [(0.01, false), (0.06, true)] {
        for way in [1.0, -1.0] {
            let slot = [(-100.0, 0.0), (0.0, 0.0), (0.0, off), (100.0, off)];
            let mut moves = vec![at(MoveKind::Plunge, on(-100.0, 0.0, 26.0), on(-100.0, 0.0, FLOOR))];
            for w in slot.windows(2) {
                moves.push(at(MoveKind::Feed, on(w[0].0, w[0].1, FLOOR), on(w[1].0, w[1].1, FLOOR)));
            }
            let link = moves.len();
            moves.push(at(MoveKind::Rapid, on(-90.0 * way, 0.0, FLOOR), on(90.0 * way, 0.0, FLOOR)));
            let w = judge_in(120.0, moves);
            assert_eq!(w.contains(&Warning::RapidInStock { at: link }), stock, "{off} mm to the side, direction {way}: {w:?}");
        }
    }
}

#[test]
fn a_long_rapid_between_the_walls_of_a_modeled_slot_is_clean() {
    // The walls of the part stand at the rim for the whole length: the squares
    // stay small there, and the limit grows with the rapid.
    for half in [100.0, 300.0, 600.0] {
        let far = half + 20.0;
        let walls = [
            cube(Point3::new(-far, R, 0.0), Point3::new(far, far, 25.0)),
            cube(Point3::new(-far, -far, 0.0), Point3::new(far, -R, 25.0)),
        ];
        let part: Vec<Triangle> = walls.iter().flat_map(|w| w.facets.iter().copied()).collect();
        let (moves, link) = back_through_the_slot(half, 0.0, 1, 0.0, None);
        let w = judge_part(&rect(far), Some(&part), moves);
        assert!(!w.contains(&Warning::RapidInStock { at: link }), "half {half}: {w:?}");
    }
}
