//! The limit between one plate and two parts (#9871). Provenance: our own tests, from the table of the issue and the two grids of its
//! review.

use std::cell::Cell;

use super::*;

fn part(x0: f64, x1: f64) -> Bounds {
    Bounds([x0, -20.0, 0.0], [x1, 20.0, 20.0])
}

fn folder(kind: PatternKind, off: Vec<u32>) -> PatternDef {
    PatternDef { setup: None, suppressed: false, order_mode: Default::default(), kind, members: Vec::new(), disabled_instances: off, turn: None }
}

fn row(count: u32, spacing: f64) -> PatternKind {
    PatternKind::Linear { dir: [1.0, 0.0, 0.0], count, spacing }
}

#[test]
fn two_parts_that_share_only_the_rounding_are_two() {
    let own = [part(-20.0, 20.0)];
    for (pitch, one) in [(1.5748 * 25.4, false), (40.0 - 0.0127, false), (40.0 - 0.0128, true), (39.9, true), (40.0, false)] {
        let def = folder(row(2, pitch), Vec::new());
        for by in [pitch, -pitch] {
            assert_eq!(on_one_plate(&own, own[0], [by, 0.0, 0.0], Rows::of(&def).lost([1, 0])), one, "{by}");
        }
    }
}

/// The longer shift brings a part to a different one that it does not touch: the two stay apart, for the check then reads more.
#[test]
fn the_longer_shift_makes_no_plate_of_two_parts_that_are_apart() {
    let own = [part(-20.0, 20.0), part(70.005, 90.0)];
    let def = folder(row(2, 50.0), Vec::new());
    let lost = Rows::of(&def).lost([1, 0]);
    assert!(20.0 + 50.0 + lost[0] > 70.01, "it reaches the second part");
    assert!(!on_one_plate(&own, own[0], [50.0, 0.0, 0.0], lost));
}

/// The two directions cancel each other along X, and their roundings add up. Each grid has a distance of 40 mm along X between two of
/// its copies, and the pitches in inches with three decimals make it less than that.
#[test]
fn the_steps_of_a_grid_that_leans_are_counted_one_by_one() {
    let c = std::f64::consts::FRAC_1_SQRT_2;
    let at_45 = |s1, s2| PatternKind::Grid { dir1: [c, c, 0.0], count1: 4, spacing1: s1, dir2: [-c, c, 0.0], count2: 3, spacing2: s2 };
    let at_60 = |s1, s2| PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 2, spacing1: s1, dir2: [0.5, 0.75_f64.sqrt(), 0.0], count2: 2, spacing2: s2 };
    let long = |y: f64| [Bounds([-20.0, -y, 0.0], [20.0, y, 20.0])];
    for (kind, steps, y, one) in [
        (at_45(6.114_274 * 25.4, 5.000_720 * 25.4), [2, 2], 220.0, false),
        (at_45(6.114 * 25.4, 5.001 * 25.4), [2, 2], 220.0, false),
        (at_45(6.112 * 25.4, 5.001 * 25.4), [2, 2], 220.0, true),
        (at_60(200.001, 320.002), [1, -1], 150.0, false),
        (at_60(7.874 * 25.4, 12.599 * 25.4), [1, -1], 150.0, false),
        (at_60(199.98, 320.002), [1, -1], 150.0, true),
    ] {
        let (def, own) = (folder(kind, Vec::new()), long(y));
        let rows = Rows::of(&def);
        let (by, lost) = (rows.by(steps), rows.lost(steps));
        assert!(by[0] < 40.0 + 1e-3 && by[0] > 39.9, "{by:?}");
        assert_eq!(on_one_plate(&own, own[0], by, lost), one, "{by:?}, {lost:?}");
        assert_eq!(on_one_plate(&own, own[0], by.map(|v| -v), lost), one, "back, {by:?}");
    }
}

/// The copies and their distances are the ones that the post writes.
#[test]
fn the_copies_are_the_ones_of_the_folder() {
    let kind = PatternKind::Grid { dir1: [0.6, 0.8, 0.0], count1: 4, spacing1: 31.7, dir2: [-0.8, 0.6, 0.0], count2: 3, spacing2: 47.3 };
    for off in [vec![], vec![1], vec![2, 7, 12]] {
        let def = folder(kind.clone(), off);
        let rows = Rows::of(&def);
        let near = |a: V, b: V| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-9);
        let all = crate::pattern_folder::enabled_offsets(&def);
        let read: Vec<(u32, V)> = rows.copies().collect();
        assert!(read.len() == all.len() && read.iter().zip(&all).all(|(a, b)| a.0 == b.0 && near(a.1, b.1)), "{read:?}");
        assert!(all.iter().all(|(n, by)| near(rows.by(rows.steps_of(*n)), *by)));
        let place = |n: u32| all.iter().find(|(m, _)| *m == n).expect("a copy that is on").1;
        let pairs: Vec<Pair> = rows.pairs(|_, _| true).collect();
        // Each distance between two copies that are on, but for a hit at copy 1, one time.
        let mut want: Vec<V> = Vec::new();
        for (a, b) in all.iter().flat_map(|a| all.iter().map(move |b| (a, b))).filter(|(a, b)| a.0 != b.0 && b.0 != 1) {
            let by = [0, 1, 2].map(|k| b.1[k] - a.1[k]);
            if !want.iter().any(|w| near(*w, by)) {
                want.push(by);
            }
        }
        assert_eq!(pairs.len(), want.len());
        assert!(pairs.iter().all(|p| near([0, 1, 2].map(|k| place(p.hit)[k] - place(p.cuts)[k]), p.by) && want.iter().any(|w| near(*w, p.by))));
    }
}

/// The stamp asks this at each status, and a folder can have 10000 copies: nothing is read after the first distance that decides.
#[test]
fn the_question_of_the_stamp_stops_at_the_first_distance_that_decides() {
    let kind = PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 40, spacing1: 40.0, dir2: [0.0, 1.0, 0.0], count2: 40, spacing2: 50.0 };
    for off in [vec![], vec![1], (1..=800).collect()] {
        let def = folder(kind.clone(), off);
        let rows = Rows::of(&def);
        let asked = |yes_at: usize| {
            let n = Cell::new(0);
            let said = rows.any_distance(|_, _| {
                n.set(n.get() + 1);
                n.get() >= yes_at
            });
            (said, n.get())
        };
        let (none, all) = asked(usize::MAX);
        assert!(!none && all >= 79 * 79 - 1, "each distance is read when none decides: {all}");
        let (said, n) = asked(5);
        // The first distances are the ones between the far corners. With their copies off, no path is read there, and the next one is asked.
        assert!(said && n < all / 2, "{n} of {all}");
        if def.disabled_instances.len() < 2 {
            assert_eq!(n, 5);
        }
    }
}
