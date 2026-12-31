//! #9871: a grid whose two directions cancel each other along one axis. The rounding of its pitches does not cancel: each step can be
//! short by itself. One factor for the whole shift was too short there, and a slot into the next part posted.
//! Provenance: our own synthetic jobs, from the two grids that the review of the change found.

use super::*;

/// 60 degrees between the directions: copy 3 has copy 2 beside it, 40 mm along X.
fn at_60(spacing1: f64, spacing2: f64) -> PatternKind {
    PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 2, spacing1, dir2: [0.5, 0.75_f64.sqrt(), 0.0], count2: 2, spacing2 }
}

/// A right angle between the directions, turned by 45 degrees: copy 1 has copy 11 beside it, 40 mm along X.
fn at_45(spacing1: f64, spacing2: f64) -> PatternKind {
    let c = std::f64::consts::FRAC_1_SQRT_2;
    PatternKind::Grid { dir1: [c, c, 0.0], count1: 4, spacing1, dir2: [-c, c, 0.0], count2: 3, spacing2 }
}

/// A part 40 mm wide from -`half` to `half` along Y, with a room at `y` that is open on its right side, and a slot that runs 4 mm out of
/// it there. One stock is under all the copies.
fn long_part(half: f64, y: f64, kind: &PatternKind) -> World {
    let part = height_field(&[-20.0, 0.0, 20.0], &[-half, y - 6.0, y + 6.0, half], |i, j| if (i, j) == (1, 1) { 16.0 } else { TOP });
    let (w, mut h) = (new_world(), History::default());
    h.execute(&w, ImportModel::from_mesh("part", part));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 1400.0, dy: 2000.0, dz: TOP }, Location::default()).expect("stock"));
    let mut o = mill(OpType::Slot, TOP, 16.0, false);
    if let OpParams::Slot { a, b, .. } = &mut o.p {
        (*a, *b) = (Point2::new(8.0, y), Point2::new(24.0, y));
    }
    add(&w, &mut h, OP, &o).expect("the path");
    folder(&w, &mut h, kind, &[OP]);
    generate(&w, &mut h, OP).expect("the path in the folder");
    w
}

#[test]
fn a_slot_into_the_next_part_of_a_grid_at_60_degrees_is_held() {
    let job = |s1, s2| long_part(150.0, -140.0, &at_60(s1, s2));
    // 40 mm, and the same pitches in inches with three decimals: 39.9923 mm.
    let exact = job(200.001, 320.002);
    held(&exact, 3, 2, 2.0);
    let rounded = job(7.874 * 25.4, 12.599 * 25.4);
    held(&rounded, 3, 2, 2.0);
    assert_eq!(post(&rounded).expect_err("held"), post(&exact).expect_err("held"), "the words of 40 mm");
    post(&job(199.9, 320.002)).expect("39.9 mm is one plate");
}

#[test]
fn a_slot_into_the_next_part_of_a_grid_at_45_degrees_is_held() {
    let job = |s1, s2| long_part(220.0, 210.0, &at_45(s1, s2));
    // 40 mm, and 39.9801 mm: two steps along each direction, and each one can be short.
    for (s1, s2) in [(6.114_274, 5.000_720), (6.114, 5.001)] {
        held(&job(s1 * 25.4, s2 * 25.4), 1, 11, 2.0);
    }
    post(&job(6.111 * 25.4, 5.001 * 25.4)).expect("39.87 mm is one plate");
}

/// The stock has the same limit (`rest::plate`): one step along each direction is 277 mm along X and 40 mm along Y, on a block of 300 x 40.
/// Only the first place has the hole for the tap. On one plate copy 4 is past the edge, in air. At the rounded pitches it can have a block
/// of its own with no hole in it. The second hole, in the corner of the block, reaches the part of it that copy 4 is asked about.
#[test]
fn a_tap_on_the_next_block_of_a_grid_is_held() {
    let block = Block { long: 300.0, at: 0.0, top: TOP };
    let mut holes = drill(5.0, &[0.0, 140.0], (TOP, TOP, 4.0));
    if let OpParams::Drill { holes, .. } = &mut holes.p {
        holes[1].xy.y = 18.0;
    }
    for (s1, s2, two) in [(200.001, 320.002, true), (7.874 * 25.4, 12.599 * 25.4, true), (199.9, 320.002, false)] {
        let (w, mut h, ..) = job_of(part(), block, "a tap after its drill", &holes, &tap());
        let kind = PatternKind::Grid { dir1: [0.0, 1.0, 0.0], count1: 2, spacing1: s1, dir2: [0.75_f64.sqrt(), -0.5, 0.0], count2: 2, spacing2: s2 };
        folder(&w, &mut h, &kind, &[OP]);
        change(&w, OP, |d| d.disabled_instances = vec![2, 3]);
        generate(&w, &mut h, AHEAD).expect("the drill again");
        let made = generate(&w, &mut h, OP);
        if two {
            let why = made.expect_err("no hole in the second block");
            assert!(why.contains("copy 4") && why.contains("not drilled yet"), "{s1}, {s2}: {why}");
        } else {
            made.unwrap_or_else(|e| panic!("{s1}, {s2}, one plate: {e}"));
            post(&w).unwrap_or_else(|e| panic!("{s1}, {s2}, one plate: {e}"));
        }
    }
}
