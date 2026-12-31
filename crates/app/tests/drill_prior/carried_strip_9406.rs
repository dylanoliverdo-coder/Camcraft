//! #9406 and #9415: a small post on a stock from a model, and a low rapid in the next
//! setup. Setup1 leaves a strip of the post in one grid cell (#9406), or the post has a
//! sloped top (#9415). The read of #9373 asked some points of the cell only: each of
//! them was air, the hop at Z29 went 1 mm deep through the metal, and the job posted.
//!
//! Provenance: the jobs of the two issues, our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9406): covers app::rest (across, round_rim, unseen), app::operation
//! (carried_stock), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, Triangle};

use super::carried_rib_9373::{HELD, Job, LAND, On, POSTS, pin_to};

/// The cutter of Setup1, and so the width of its slots.
const CUTTER: f64 = 12.0;

/// The post of #9406: 0.6 x 0.6 mm to Z30.
fn post(x: f64) -> On {
    [x, x + 0.6, -30.3, -29.7, 30.0]
}

/// A slot down to the block that ends at `x` on its high side.
fn up_to(x: f64) -> (f64, f64, f64) {
    (x - CUTTER / 2.0, CUTTER, LAND)
}

/// A slot down to the block that starts at `x`.
fn from(x: f64) -> (f64, f64, f64) {
    (x + CUTTER / 2.0, CUTTER, LAND)
}

fn job(on: &[On], cuts: &[(f64, f64, f64)]) -> Job {
    Job { cuts: cuts.to_vec(), ..Job::new(CUTTER, on) }
}

/// The seven jobs of #9406 that posted, a hop over each strip, and no strip.
#[test]
fn a_strip_that_a_slot_leaves_of_a_post_is_held() {
    for (x, strip) in [(0.225, 0.05), (0.225, 0.1), (-0.15, 0.05), (-0.15, 0.1), (0.05, 0.05), (0.4, 0.05), (0.4, 0.1)] {
        let left = job(&[post(x)], &[up_to(x + 0.6 - strip)]);
        assert_eq!(left.across(29.0), HELD, "{strip} mm of the post at {x}");
        assert_eq!(left.across(30.05), POSTS, "over {strip} mm of the post at {x}");
    }
    assert_eq!(job(&[post(0.225)], &[up_to(0.825)]).across(29.0), POSTS, "the slot ends at the side of the post");
}

/// A pin whose top is one triangle: no second facet asks its cell.
#[test]
fn a_strip_of_a_pin_with_one_facet_is_held() {
    for step in 0..6 {
        let x = 0.13 * f64::from(step);
        // The pin is 0.6 mm wide, and its corner on the high side is sharp.
        let left = Job { pin: Some((x, -29.9)), ..job(&[], &[up_to(x + 0.2)]) };
        assert_eq!(left.across(29.0), HELD, "0.1 mm of the pin at {x}");
        let gone = Job { pin: Some((x, -29.9)), ..job(&[], &[up_to(x + 0.3)]) };
        assert_eq!(gone.across(29.0), POSTS, "no metal of the pin at {x}");
    }
}

/// A slot on each side: the wall that is left has no corner of the boss in it.
#[test]
fn a_thin_wall_between_two_slots_is_held() {
    // Not in the middle: a facet is halved there, and that would ask the wall by chance.
    let boss = |x: f64| [x - 4.3, x + 5.0, -30.25, -29.75, 30.0];
    for step in 0..4 {
        let x = 0.19 * f64::from(step);
        for wall in [0.05, 0.1, 0.2] {
            let left = job(&[boss(x)], &[up_to(x), from(x + wall)]);
            assert_eq!(left.across(29.0), HELD, "a wall of {wall} mm at {x}");
        }
        assert_eq!(job(&[boss(x)], &[up_to(x), from(x + 0.2)]).across(30.05), POSTS, "over the wall at {x}");
        assert_eq!(job(&[boss(x)], &[up_to(x), from(x)]).across(29.0), POSTS, "two slots that meet at {x}");
        assert_eq!(job(&[boss(x)], &[up_to(x + 0.3), from(x - 0.3)]).across(29.0), POSTS, "two slots that overlap at {x}");
    }
}

/// #9415: the column of a sloped facet has the height at the centre of the cell, and the
/// post stands higher beside it. A boss of the same height is cut away.
#[test]
fn a_post_with_a_sloped_top_is_held() {
    let boss: On = [15.0, 25.0, 0.0, 5.0, 30.0];
    for (i, j) in [(1, 3), (5, 3), (0, 0), (2, 1), (3, 4), (4, 2)] {
        let at = (f64::from(i) / 6.0, -30.0 + f64::from(j - 3) / 6.0);
        // Each corner in turn is the low one.
        for low in 0..3 {
            let mut tops = [30.0; 3];
            tops[low] = 28.2;
            let sloped = Job { shell: pin_to(at, tops), ..Job::new(CUTTER, &[boss]) };
            assert_eq!(sloped.across(29.0), HELD, "a post at {at:?}, corner {low} low");
        }
        let sloped = Job { shell: pin_to(at, [30.0, 30.0, 28.2]), ..Job::new(CUTTER, &[boss]) };
        assert_eq!(sloped.across(30.05), POSTS, "over a post at {at:?}");
    }
}

/// A higher top that a drill took away has no proof of air. Its parts are asked with those
/// of the wall, not before them: they do not use up the small parts of the read.
#[test]
fn a_thin_wall_is_held_beside_a_top_that_a_drill_took_away() {
    for step in 0..4 {
        let x = 0.19 * f64::from(step);
        let left = |wall: f64| Job { hole: Some((20.0, 9.0)), ..job(&[[x - 4.3 + 0.7 * x, x + 5.0, -30.25, -29.75, 30.0], [16.0, 24.0, 5.0, 13.0, 32.0]], &[up_to(x), from(x + wall)]) };
        assert_eq!(left(0.05).across(29.0), HELD, "the wall at {x}");
        assert_eq!(left(0.0).across(29.0), POSTS, "no wall at {x}");
    }
}

/// The same beside a top that a bull mill took away.
#[test]
fn a_thin_wall_is_held_beside_a_top_that_a_bull_mill_took_away() {
    let gone: On = [16.0, 24.0, 5.0, 13.0, 32.0];
    for step in 0..4 {
        let x = 0.19 * f64::from(step);
        // The wall is at a new place of its boss each time: the whole cells miss some of them.
        let left = |wall: f64| Job { bull: 1, ..job(&[[x - 4.3 + 0.7 * x, x + 5.0, -30.25, -29.75, 30.0], gone], &[(20.0, CUTTER, LAND), up_to(x), from(x + wall)]) };
        for wall in [0.05, 0.1] {
            assert_eq!(left(wall).across(29.0), HELD, "a wall of {wall} mm at {x}");
        }
        assert_eq!(left(0.2).across(30.05), POSTS, "over the wall at {x}");
        assert_eq!(left(0.0).across(29.0), POSTS, "no wall at {x}");
    }
}

/// A long slope to Z34 at X30. Setup1 takes its last 0.5 mm away, so Z33.95 is left: the
/// raw corner, 0.5 mm behind the cut, does not come back into the box.
#[test]
fn a_peak_that_was_cut_off_is_not_in_the_box() {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let side = [(-30.0, 27.0), (30.0, 27.0), (30.0, 34.0), (-30.0, 28.0)];
    let mut slope = Vec::new();
    for i in 1..3 {
        let [a, b, c] = [side[0], side[i], side[i + 1]];
        slope.push(Triangle::new(p(a.0, -35.0, a.1), p(b.0, -35.0, b.1), p(c.0, -35.0, c.1)));
        slope.push(Triangle::new(p(a.0, -25.0, a.1), p(c.0, -25.0, c.1), p(b.0, -25.0, b.1)));
    }
    for i in 0..4 {
        let (a, b) = (side[i], side[(i + 1) % 4]);
        slope.push(Triangle::new(p(a.0, -35.0, a.1), p(a.0, -25.0, a.1), p(b.0, -25.0, b.1)));
        slope.push(Triangle::new(p(a.0, -35.0, a.1), p(b.0, -25.0, b.1), p(b.0, -35.0, b.1)));
    }
    // The boss gives the slot its top, and the slot takes all of it.
    let cut = Job { shell: slope, ..job(&[[32.0, 36.0, -35.0, -25.0, 34.0]], &[from(29.5)]) };
    let hop = |z: f64| cut.hop(z, Point2::new(-38.0, -30.0), Point2::new(38.0, -30.0));
    assert_eq!(hop(33.93), HELD, "through what is left");
    assert_eq!(hop(33.97), POSTS, "over what is left");
}

/// In a pattern folder, and after a turn that is no quarter turn.
#[test]
fn a_strip_is_held_in_a_folder_and_after_a_turn() {
    let folder = |cut: f64| Job { copies: 2, ..job(&[post(0.225)], &[up_to(cut)]) };
    assert_eq!(folder(0.725).across(29.0), HELD, "the strip in a folder");
    assert_eq!(folder(0.9).across(29.0), POSTS, "no strip in a folder");
    let (s, c) = f64::to_radians(30.0).sin_cos();
    let at = |x: f64, y: f64| Point2::new(c * x - s * y, s * x + c * y);
    let post: On = [0.225, 0.825, -20.3, -19.7, 30.0];
    let turned = |cut: f64, z: f64| Job { turn: [0.0, 0.0, 30.0], ..job(&[post], &[up_to(cut)]) }.hop(z, at(-25.0, -20.0), at(25.0, -20.0));
    assert_eq!(turned(0.725, 29.0), HELD, "the strip, turned");
    assert_eq!(turned(0.725, 30.05), POSTS, "over the strip, turned");
    assert_eq!(turned(0.9, 29.0), POSTS, "no strip, turned");
}

/// A wide top that a flat mill took away is proved to be air. Without that proof its
/// parts use up the small parts of the read, and the wall beside it is missed.
#[test]
fn a_thin_wall_is_held_beside_a_wide_top_that_a_flat_mill_took_away() {
    for x in [0.0, 0.19] {
        let left = |wall: f64| job(&[[x - 4.3 + 0.7 * x, x + 5.0, -30.25, -29.75, 30.0], [14.0, 36.0, -10.0, 30.0, 32.0]], &[(25.0, 24.0, LAND), up_to(x), from(x + wall)]);
        assert_eq!(left(0.05).across(29.0), HELD, "the wall at {x}");
        assert_eq!(left(0.0).across(29.0), POSTS, "no wall at {x}");
    }
}

/// #9460: the two rows of the issue. A large top that a bull mill took away is proved to be
/// air too: in the flat of the cutter, and beside it over the rise of the corner.
#[test]
fn a_thin_wall_is_held_beside_a_wide_top_that_a_bull_mill_took_away() {
    for (gone, width) in [([16.0, 24.0, -28.0, 30.0, 32.0], CUTTER), ([11.0, 29.0, -28.0, 30.0, 32.0], 24.0)] {
        for step in 0..10 {
            let x = 0.19 * f64::from(step);
            let left = |wall: f64| Job { bull: 1, ..job(&[[x - 4.3 + 0.7 * x, x + 5.0, -30.25, -29.75, 30.0], gone], &[(20.0, width, LAND), up_to(x), from(x + wall)]) };
            assert_eq!(left(0.05).across(29.0), HELD, "the wall at {x} beside {gone:?}");
            assert_eq!(left(0.0).across(29.0), POSTS, "no wall at {x} beside {gone:?}");
        }
    }
}

/// A wall so thin that no corner of a part is in it, but the middle of one is.
#[test]
fn a_wall_that_only_the_middle_of_a_part_meets_is_held() {
    for step in 0..4 {
        let x = 0.1875 * f64::from(step);
        let left = job(&[[x - 4.3, x + 5.0, -30.25, -29.75, 30.0]], &[up_to(x), from(x + 0.02)]);
        assert_eq!(left.across(29.0), HELD, "a wall of 0.02 mm at {x}");
    }
}

/// The highest point of a sloped top is its raw corner. The points that are asked are
/// beside it, and so a little lower.
#[test]
fn the_box_goes_up_to_the_raw_corner_of_a_sloped_top() {
    let boss: On = [15.0, 25.0, 0.0, 5.0, 30.0];
    for at in [(1.0 / 6.0, -30.0), (0.0, -30.5), (4.0 / 6.0, -30.0 - 1.0 / 6.0)] {
        let sloped = Job { shell: pin_to(at, [30.0, 28.2, 28.2]), ..Job::new(CUTTER, &[boss]) };
        assert_eq!(sloped.across(29.9995), HELD, "under the corner at {at:?}");
        assert_eq!(sloped.across(30.0005), POSTS, "over the corner at {at:?}");
    }
}

/// The job of the review of #9455, and #9539: the first place of a folder is off the
/// block, and the third copy passes 5.25 mm beside a wall to Z30. The cone of a 118
/// degree drill is 3.15 mm over its tip there, at Z32.65: it is over the wall. A higher
/// wall, or a drill with a flat end, meets it.
#[test]
fn a_copy_beside_a_wall_is_judged_with_the_cone_of_the_drill() {
    let gone: On = [16.0, 24.0, 5.0, 9.0, 32.0];
    // The mill that takes the other top away: ball, flat, and no other top.
    for (ball, other, width) in [(1, true, 0.5), (0, true, 0.5), (0, false, 0.5), (0, false, 2.0)] {
        let hop = |top: f64, point: f64| {
            let (mut on, mut cuts) = (vec![[-3.87, 5.25 + width, -31.06, -30.56, top]], vec![up_to(0.25), from(0.25 + width)]);
            if other {
                on.push(gone);
                cuts.insert(0, (20.0, CUTTER, LAND));
            }
            Job { copies: 3, ball, point, ..job(&on, &cuts) }.hop(29.5, Point2::new(-24.5, -44.31), Point2::new(25.5, -44.31))
        };
        assert_eq!(hop(30.0, 118.0), POSTS, "the cone is over the wall: ball {ball}, other top {other}, {width} mm");
        assert_eq!(hop(33.5, 118.0), HELD, "the cone meets the wall: ball {ball}, other top {other}, {width} mm");
        assert_eq!(hop(30.0, 180.0), HELD, "a flat end meets the wall: ball {ball}, other top {other}, {width} mm");
    }
}

/// The job of #9540: after a quarter turn the axis is 3.14 mm beside the end of a rib to
/// Z30, and the cone of the drill is at Z30.88 there.
#[test]
fn a_hop_beside_the_end_of_a_rib_is_judged_with_the_cone_of_the_drill() {
    let hop = |top: f64, point: f64, x: f64| {
        let on = [[-0.1383, 2.0972, -40.0, 40.0, top], [15.0, 25.0, 0.0, 20.0, 32.0]];
        let turned = Job { turn: [0.0, 0.0, 90.0], point, ..job(&on, &[(6.8617, CUTTER, LAND), (20.0, CUTTER, 10.0)]) };
        turned.hop(29.0, Point2::new(x, -24.6383), Point2::new(x, 25.3617))
    };
    assert_eq!(hop(30.0, 118.0, 43.1355), POSTS, "the cone is over the rib");
    assert_eq!(hop(31.0, 118.0, 43.1355), HELD, "the cone meets a higher rib");
    assert_eq!(hop(30.0, 180.0, 43.1355), HELD, "a flat end meets the rib");
    assert_eq!(hop(30.0, 118.0, 38.1355), HELD, "the axis is over the rib");
}
