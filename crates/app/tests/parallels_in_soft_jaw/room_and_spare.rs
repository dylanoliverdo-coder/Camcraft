//! #9470, second review: the room that a nest gives with its clearance, and a
//! spare pair beyond the vise that carries nothing.
//! Provenance: our own fixtures over plain vise practice.
//! Gate map: covers app::seat_check, app::accessory, app::posting.

use super::*;

const THROUGH: f64 = UNDER + 10.0;

/// A nest that is cut through, `half` to each side along the jaw and `deep`
/// into it, grown by `clearance`.
fn nest(half: f64, deep: f64, clearance: f64) -> Setup {
    let loops = vec![vec![[-half, -1.0], [half, -1.0], [half, deep], [-half, deep]]];
    Setup { nest: Some(Nest { shape: NestShape::Outline { loops }, depth: THROUGH, clearance }), pocket: deep, ..Default::default() }
}

fn clear(j: &mut Job, case: &str) {
    assert!(j.found().is_empty(), "{case}: {:?}", j.found());
    assert!(j.hole(0.0).expect("clear of the pair").contains("M30"), "{case}");
}

fn names(j: &Job, pair: &str, says: &str) -> bool {
    j.found().iter().any(|f| f.0 == Level::Hold && f.1.contains(pair) && f.1.contains(says))
}

/// The pocket is cut with its clearance, so a bar has room up to the real wall.
#[test]
fn a_pair_has_the_room_of_the_clearance_of_a_nest() {
    for size in [FIXED, CENTRED] {
        for deep in [5.0, 10.0] {
            for (wide, length, y) in [(44.05, 60.0, 0.0), (45.0, 60.0, 0.0), (44.0, 60.0, 0.5), (44.0, 60.0, -0.5), (44.0, 62.5, 0.0)] {
                let mut j = job_of(size, 100.0, nest(31.0, deep, 0.5));
                j.pair_at(wide, length, j.spot(0.0, y, 0.0, 0.0));
                clear(&mut j, &format!("{size}, {deep} deep, {wide} x {length} at {y}"));
            }
            let whole = format!("{deep:.3} mm in the soft jaw");
            for (wide, length, y, says) in [
                (45.1, 60.0, 0.0, "0.050 mm in the soft jaw"),
                (44.0, 60.0, 0.6, "0.100 mm in the soft jaw"),
                (44.0, 60.0, -0.6, "0.100 mm in the soft jaw"),
                (44.0, 63.2, 0.0, &*whole),
            ] {
                let mut j = job_of(size, 100.0, nest(31.0, deep, 0.5));
                let pair = j.pair_at(wide, length, j.spot(0.0, y, 0.0, 0.0));
                let case = format!("{size}, {deep} deep, {wide} x {length} at {y}");
                assert!(names(&j, &pair, says), "{case}: {:?}", j.found());
                assert!(j.hole(0.0).is_err(), "{case}: the post went through");
            }
        }
    }
}

/// A second pair of `height` beyond the vise, in soft jaws that are 250 mm wide.
fn with_a_spare(size: &str, longer: f64, height: f64, at: (f64, f64, f64)) -> (Job, String) {
    let mut j = job_of(size, 250.0, Setup { longer, ..Default::default() });
    j.pair(44.0, 0.0);
    let to = j.spot(at.0, at.1, at.2, 0.0);
    let spare = j.insert(&Accessory::Parallels { height, thickness: 5.0, length: 60.0, spacing: 34.0 }, to);
    (j, spare)
}

/// A spare pair with no stock over it does not change the seat of the part. In
/// a soft jaw it is held, and nothing else is said.
#[test]
fn a_spare_pair_beyond_the_vise_does_not_seat_the_part() {
    for size in [FIXED, CENTRED] {
        for x in [140.0, -140.0] {
            for (height, up) in [(18.0, 0.0), (12.0, 0.0), (UNDER, 1.0), (UNDER, -1.0)] {
                let case = format!("{size}, {height} high at {x}, {up} over the floor");
                clear(&mut with_a_spare(size, 0.0, height, (x, 0.0, up)).0, &case);
                let (mut j, spare) = with_a_spare(size, 0.0, height, (x, 10.0, up));
                let said = j.hold();
                assert!(said.contains(&spare) && said.contains("10.000 mm in the soft jaw"), "{case}: {said}");
                assert!(!said.contains("under where it lies") && !said.contains("off its floor"), "{case}: {said}");
                assert!(j.hole(0.0).is_err(), "{case}: the post went through");
            }
        }
    }
}

/// With stock over it, a pair beyond the vise carries the part as each other one.
#[test]
fn a_pair_beyond_the_vise_that_is_under_the_stock_counts() {
    for size in [FIXED, CENTRED] {
        for x in [140.0, -140.0] {
            for (height, up, says) in [(18.0, 0.0, "3.000 mm under where it lies"), (UNDER, 1.0, "1.000 mm off its floor")] {
                let (mut j, _) = with_a_spare(size, 190.0, height, (x, 0.0, up));
                assert!(names(&j, "", says), "{size}, {height} high at {x}: {:?}", j.found());
                assert!(j.hole(0.0).is_err(), "{size}, {height} high at {x}: the post went through");
            }
            let (mut j, _) = with_a_spare(size, 190.0, UNDER, (x, 0.0, 0.0));
            clear(&mut j, &format!("{size}, the same height at {x}"));
        }
    }
}

/// Soft jaws that reach out at one end only: a pair beyond the other end, on
/// something else, is not in the vise.
#[test]
fn a_pair_beyond_the_other_end_of_the_soft_jaws_is_not_in_the_vise() {
    for (x, held) in [(120.0, true), (-120.0, false)] {
        let mut j = job_of(CENTRED, 100.0, Setup { x: 60.0, ..Default::default() });
        // Wide of the vise's own jaws too: only its place along them clears it.
        let far = j.pair_at(34.0, 60.0, j.spot(x, 30.0, 0.0, 0.0));
        assert_eq!(names(&j, &far, "in the soft jaw"), held, "a pair at {x}: {:?}", j.found());
        assert!(!names(&j, &far, "in a jaw"), "a pair at {x}: {:?}", j.found());
    }
}

/// A jaw that is turned out of line counts as a full block, also with a nest.
#[test]
fn the_nest_of_a_turned_jaw_gives_no_room() {
    for size in [FIXED, CENTRED] {
        for (turn, held) in [(0.0, false), (1.0, true), (-1.0, true)] {
            let mut j = job_of(size, 100.0, Setup { turn, ..nest(31.0, 5.0, 0.0) });
            let pair = j.pair(42.0, 0.0);
            assert_eq!(names(&j, &pair, "in the soft jaw"), held, "{size}, turned {turn}: {:?}", j.found());
        }
    }
}

/// Bars that are longer than the jaw meet it over its own width only.
#[test]
fn a_nest_over_the_whole_jaw_has_room_for_longer_bars() {
    for size in [FIXED, CENTRED] {
        let mut j = job_of(size, 100.0, nest(60.0, 5.0, 0.0));
        j.pair_at(44.0, 130.0, j.spot(0.0, 0.0, 0.0, 0.0));
        clear(&mut j, size);
    }
}

/// Soft jaws that are drawn off the jaws of the vise, into the part: the pair is
/// read against the steel as it is drawn, on each side.
#[test]
fn a_soft_jaw_that_is_drawn_into_the_part_is_read_where_it_stands() {
    for size in [FIXED, CENTRED] {
        for (y, held) in [(0.0, false), (1.0, true), (-1.0, true)] {
            let mut j = job_of(size, 100.0, Setup { sunk: -5.0, ..Default::default() });
            let pair = j.pair(34.0, y);
            assert_eq!(names(&j, &pair, "1.000 mm in the soft jaw"), held, "{size}, a pair at {y}: {:?}", j.found());
        }
    }
}
