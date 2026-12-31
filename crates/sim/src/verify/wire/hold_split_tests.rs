//! The hold law where the main cut splits the clamped plate (#8347): the
//! punch must hang on clearly the greater part of the plate, and never
//! only on steel that is nowhere one kerf width deep.
//! Provenance: our own fixtures.

use super::hold_tests::{assert_held, punch_by_edge, rect, square, tabbed, tabbed_punch, walk, K, P};
use super::*;
use crate::geo2d::Loop;

fn assert_split(v: &WireVerdict, case: &str) {
    let f = v.findings.iter().find(|f| matches!(f, WireFinding::HeldByCutOffSteel { .. }));
    let Some(f) = f else { panic!("{case}: expected the split-stock refusal, got {:?} (held {})", v.findings, v.held) };
    assert!(!v.held, "{case}: {v:?}");
    let t = f.describe();
    assert!(t.starts_with("slug: ") && t.contains("splits the stock"), "{case}: {t}");
}

/// A round blank: the 360-gon of radius `r` about (0, `cy`).
fn disc(cy: f64, r: f64) -> Region {
    let pts = (0..360).map(|i| f64::from(i).to_radians()).map(|a| Point2::new(r * a.cos(), cy + r * a.sin())).collect();
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

/// The 10 x 10 punch with its one tab (Y-1..1) on its left side, and the
/// lead-in from the left.
fn tab_on_the_left(stock: &Region) -> WireVerdict {
    let main = [(-P, 3.0), (-P, 1.0), (-P, 3.0), (-P, P), (P, P), (P, -P), (-P, -P), (-P, -1.0)];
    tabbed_punch((-8.0, 3.0), &main, &[(-P, 1.0)], &square(5.0), stock)
}

/// The same punch with its tab on its right side, away from the lead-in.
fn tab_on_the_right(stock: &Region) -> WireVerdict {
    let main = [(-P, 0.0), (-P, P), (P, P), (P, 1.0), (P, P), (-P, P), (-P, -P), (P, -P), (P, -1.0)];
    tabbed_punch((-8.0, 0.0), &main, &[(P, 1.0)], &square(5.0), stock)
}

/// The same punch with its tab on its top side.
fn tab_on_the_top(stock: &Region) -> WireVerdict {
    let main = [(-P, 0.0), (-P, P), (-1.0, P), (-P, P), (-P, -P), (P, -P), (P, P), (1.0, P)];
    tabbed_punch((-8.0, 0.0), &main, &[(-1.0, P)], &square(5.0), stock)
}

/// A bar whose long sides run inside the kerf band: the kerf cuts the left
/// end off the rest. The width of that end does not decide: as long as it
/// is the smaller part, a punch that hangs on it can be loose.
#[test]
fn a_punch_on_the_smaller_end_of_a_bar_is_refused_at_each_width() {
    for left in [-5.6, -6.0, -6.2, -6.25, -6.5, -7.0, -8.0, -15.0] {
        for half in [5.2, 5.3] {
            assert_split(&tab_on_the_left(&rect(left, -half, 20.0, half)), &format!("left end at X{left}, half-height {half}"));
        }
    }
}

/// A round blank whose rim bulges past the punch's top side: the kerf cuts
/// the bulge off the body of the blank. With the rim outside the kerf at
/// the corners, the blank stays in one piece and the punch is held.
#[test]
fn a_punch_on_the_rim_bulge_of_a_round_blank_is_refused() {
    for (cy, r) in [(-24.3, 30.0), (-8.7, 15.0), (-7.6, 14.0)] {
        assert_split(&tab_on_the_top(&disc(cy, r)), &format!("R{r}, rim top at Y{}", cy + r));
    }
    assert_held(&tab_on_the_top(&disc(-24.0, 30.0)), "R30, rim top at Y6");
}

/// The bar job of #8347 (qsmits): the punch hangs on the long end of the
/// bar and the short end drops: held, and no finding.
#[test]
fn a_bar_hangs_on_its_long_end_and_posts() {
    assert_held(&tab_on_the_right(&rect(-15.0, -5.2, 60.0, 5.2)), "bar, tab on the long end");
}

/// Two halves of equal length: nothing states which one is clamped, and
/// the lead-in's kerf in one of them must not decide it. Refused on each
/// side; a part that is greater by more than the kerf takes holds.
#[test]
fn equal_halves_of_a_split_strip_hold_on_neither_side() {
    let strip = rect(-15.0, -5.1, 15.0, 5.1);
    assert_split(&tab_on_the_left(&strip), "tab on the left half");
    assert_split(&tab_on_the_right(&strip), "tab on the right half");
    // A near-net blank: 1.6 mm on the left, 0.85 mm on the right. Each end
    // is a sliver, and the greater one is greater by less than the kerf.
    assert_split(&tab_on_the_left(&rect(-7.0, -5.2, 6.25, 5.2)), "near-net blank, tab on the wider end");
    assert_held(&tab_on_the_left(&rect(-20.0, -5.1, 15.0, 5.1)), "the left part is the greater one");
}

/// A closed frame thinner than about two kerf widths: the cut splits
/// nothing, and the finding says what is wrong with it - thin steel. From
/// 1.1 mm past the punch the frame holds.
#[test]
fn a_thin_closed_frame_is_refused_as_thin() {
    for half in [5.5, 5.8, 6.0] {
        let v = tab_on_the_top(&square(half));
        let f = v.findings.iter().find(|f| matches!(f, WireFinding::HeldByThinSteel { .. }));
        let Some(f) = f else { panic!("frame at {half}: {v:?}") };
        let t = f.describe();
        assert!(!v.held && t.contains("thin steel") && !t.contains("splits"), "frame at {half}: {t}");
    }
    assert_held(&tab_on_the_top(&square(6.1)), "frame at 6.1");
}

/// #8356's width limit, kept: a strip half a micrometre wide past the
/// kerf's reach runs on to the plate's deep frame around the corners. The
/// punch is held; the least width of a strip stays unjudged.
#[test]
fn a_thin_strip_joined_to_deep_plate_steel_still_holds() {
    assert_held(&punch_by_edge(5.4005), "plate edge at Y5.4005");
}

/// The die job of hold_tests on a stock of two islands (#8968): the
/// opening stands in the first island, and the second island never
/// touches the kerf.
fn die_on_two_islands(stock: &Region) -> WireVerdict {
    let (pts, m) = tabbed();
    let start = Point2::new(0.0, 0.0);
    let tp = walk(start, &pts);
    let sections = [0.001, 6.0].iter().map(|&z| WireSection { z, part: square(5.0), stock: Some(stock.clone()), material: None, removed: None }).collect();
    judge(&WireJob {
        path: &tp,
        kerf_offset: K,
        skim_offsets: Vec::new(),
        side: CutSide::Die,
        start: Some(start),
        sections,
        cutoff_from: Some(m),
        capture: false,
        taper: false,
        burnout: false,
        verify_tol: 0.0,
        taper_chord: false,
    })
}

/// #8968 (tank-tmike's BLOCKER, rock-mk's BLOCKER): a separate island
/// beside the cut is steel the kerf never touches. It is not plate the
/// main cut can split from the piece: the good cut holds and posts, for
/// an island smaller and for an island greater than the steel around the
/// cut, on the punch side and on the die side. A separate strip that is
/// nowhere one kerf width wide is not judged either. A true split beside
/// the same island is still refused: the part the kerf cuts off stands
/// against the kerf.
#[test]
fn a_separate_island_beside_the_cut_is_not_plate_steel_of_the_cut() {
    for &(x1, name) in &[(24.0, "small"), (60.0, "large"), (20.5, "thin")] {
        let island = rect(20.0, -15.0, x1, 15.0);
        let two = square(15.0).union(&island).expect("two islands");
        assert_held(&tab_on_the_right(&two), &format!("a {name} island beside a tabbed punch cut"));
        let v = die_on_two_islands(&two);
        assert!(v.findings.is_empty() && v.held && v.slugs.len() == 1, "a {name} island beside a tabbed die cut: {v:?}");
    }
    let bar = rect(-6.25, -5.2, 20.0, 5.2).union(&rect(30.0, -15.0, 50.0, 15.0)).expect("bar and island");
    assert_split(&tab_on_the_left(&bar), "a true split beside an island");
}

/// rock-mk's BLOCKER on `580b9711` (review 6509197255): with a reach of
/// one grid unit of the polygon library, `stands_at_kerf` reads "no" for
/// the cut-off part of a turned bar - the rounding removes the kerf
/// overlap, `apart` stays 0 and the split goes unseen. The whole fixture
/// of `tab_on_the_left` turns by the same angle: start, path, tab, part
/// and stock, on the bar of #8347. Every angle is refused; with a reach
/// of one grid unit the turned angles are not. One turned island row
/// keeps the other side: a separate island is not steel of this cut,
/// turned or not, and it holds.
#[test]
fn a_turned_split_bar_is_refused_and_a_turned_island_holds() {
    fn turn(x: f64, y: f64, deg: f64) -> Point2 {
        let a = deg.to_radians();
        Point2::new(x * a.cos() - y * a.sin(), x * a.sin() + y * a.cos())
    }
    fn turn_pts(pts: &[(f64, f64)], deg: f64) -> Vec<(f64, f64)> {
        pts.iter().map(|&(x, y)| { let p = turn(x, y, deg); (p.x, p.y) }).collect()
    }
    fn turned(r: &Region, deg: f64) -> Region {
        let loops = r.loops().iter()
            .map(|l| Loop::new(l.points().iter().map(|p| turn(p.x, p.y, deg)).collect()).expect("loop"))
            .collect();
        Region::new(loops).expect("region")
    }
    let stock = rect(-15.0, -5.1, 20.0, 5.1);
    let main = [(-P, 3.0), (-P, 1.0), (-P, 3.0), (-P, P), (P, P), (P, -P), (-P, -P), (-P, -1.0)];
    for &deg in &[0.0, 7.0, 21.0, 159.0, 173.0] {
        let start = turn(-8.0, 3.0, deg);
        let v = tabbed_punch(
            (start.x, start.y),
            &turn_pts(&main, deg),
            &turn_pts(&[(-P, 1.0)], deg),
            &turned(&square(5.0), deg),
            &turned(&stock, deg),
        );
        assert_split(&v, &format!("the bar of #8347 turned by {deg} degrees"));
    }
    let island = rect(20.0, -15.0, 24.0, 15.0);
    let two = square(15.0).union(&island).expect("two islands");
    let main = [(-P, 0.0), (-P, P), (P, P), (P, 1.0), (P, P), (-P, P), (-P, -P), (P, -P), (P, -1.0)];
    let start = turn(-8.0, 0.0, 7.0);
    let v = tabbed_punch(
        (start.x, start.y),
        &turn_pts(&main, 7.0),
        &turn_pts(&[(P, 1.0)], 7.0),
        &turned(&square(5.0), 7.0),
        &turned(&two, 7.0),
    );
    assert_held(&v, "a small island beside a tabbed punch cut, turned by 7 degrees");
}
