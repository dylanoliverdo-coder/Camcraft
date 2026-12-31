//! #8072: the place where a stock to leave keeps the ball off ground that
//! the tool fits. Self-made parts: slots of stated width, a round groove, a
//! V groove and square steps, all along Y. Provenance: our own tests.

use super::super::{parallel, GapLink};
use super::pass::nearest_on;
use super::pins::{leave, lines};
use super::*;
use crate::cl::{Move, MoveKind};

pub(super) const R: f64 = 3.0;

pub(super) fn fp() -> Finish3DParams {
    Finish3DParams {
        pattern: FinishPattern::Parallel,
        stepover: Some(0.4),
        tool_diameter: 2.0 * R,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 20.0,
        retract_z: None,
        top_z: 10.0,
        bottom_z: 0.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        gap_link: GapLink::Jump,
        waterlines: true,
    }
}

/// The section `(x, z)` drawn along Y, from -12 to 12: the part's top side.
pub(super) fn along_y(section: &[(f64, f64)]) -> Vec<Triangle> {
    section
        .windows(2)
        .flat_map(|w| {
            let p = |(x, z): (f64, f64), y: f64| Point3::new(x, y, z);
            let (a, b, c, d) = (p(w[0], -12.0), p(w[1], -12.0), p(w[1], 12.0), p(w[0], 12.0));
            [Triangle::new(a, b, c), Triangle::new(a, c, d)]
        })
        .collect()
}

/// A plate at z 10 with a slot `w` wide and 6 deep about x 0.
pub(super) fn slot(w: f64) -> Vec<Triangle> {
    let h = w * 0.5;
    along_y(&[(-14.0, 10.0), (-h, 10.0), (-h, 4.0), (h, 4.0), (h, 10.0), (14.0, 10.0)])
}

/// The plate with a round groove of radius `rho`, its axis in the top plane.
fn groove(rho: f64) -> Vec<Triangle> {
    let mut s = vec![(-14.0, 10.0)];
    s.extend((0..=48).map(|k| (f64::from(k) / 48.0 - 1.0) * std::f64::consts::PI).map(|a| (rho * a.cos(), 10.0 + rho * a.sin())));
    s.push((14.0, 10.0));
    along_y(&s)
}

/// The plate with a V groove 6 deep, its sides `half` degrees off vertical.
fn vee(half: f64) -> Vec<Triangle> {
    let w = 6.0 * half.to_radians().tan();
    along_y(&[(-14.0, 10.0), (-w, 10.0), (0.0, 4.0), (w, 10.0), (14.0, 10.0)])
}

/// The pass of `fp` that leaves `s`, and what is read there.
pub(super) fn run(part: &[Triangle], fp: &Finish3DParams, s: f64, area: Option<&Region>) -> (Toolpath, Option<TightSpot>) {
    let leave = Leave::of(s).expect("an allowance");
    let path = leave.lift(parallel(part, &leave.plan(fp).expect("plan")).expect("path"));
    let spot = tight_spot(part, None, &path, fp, leave, area).expect("read");
    (path, spot)
}

fn spot(part: &[Triangle], s: f64) -> Option<TightSpot> {
    run(part, &fp(), s, None).1
}

/// The stock on `q`: the nearest ball centre of any cutting move, less `R`.
pub(super) fn stock_on(path: &Toolpath, q: Point3) -> f64 {
    let up = |p: Point3| Point3::new(p.x, p.y, p.z + R);
    path.moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .flat_map(|m| m.segments3(1.0e-3))
        .map(|(a, b)| dist(q, nearest_on(q, up(a), up(b))) - R)
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_slot_that_takes_the_tool_and_not_its_allowance_is_named() {
    // 6.4 wide: the 6 mm ball fits, with 0.3 around it (6.6) it does not.
    let part = slot(6.4);
    let (path, found) = run(&part, &fp(), 0.3, None);
    let found = found.expect("the slot is named");
    assert!(found.at.x.abs() < 3.2 && (found.at.z - 4.0).abs() < 1e-9, "on the slot's floor: {found:?}");
    assert!((found.kept - stock_on(&path, found.at)).abs() < 1e-9, "{found:?} {}", stock_on(&path, found.at));
    assert!(found.kept > 4.0, "the pass stays over the slot: {found:?}");
    // The same operation with no allowance cleans that very point.
    let clean = stock_on(&run(&part, &Finish3DParams { stepover: Some(0.1), ..fp() }, 0.0, None).0, found.at);
    assert!(clean < 0.05, "{clean}");
}

#[test]
fn a_slot_that_takes_both_balls_or_neither_is_not_named() {
    // 0.1 around the ball needs 6.2: it goes in.
    assert_eq!(spot(&slot(6.4), 0.1), None);
    // 5.8 is too narrow for the tool itself: another tool's work.
    assert_eq!(spot(&slot(5.8), 0.3), None);
    assert_eq!(spot(&slot(12.0), 0.3), None);
}

#[test]
fn corners_that_no_ball_cleans_are_not_named() {
    let pit = {
        // A square pit, 14 wide and 6 deep: corners of three faces.
        let mut t = slot(14.0);
        for (y, back) in [(-7.0, 1.0), (7.0, -1.0)] {
            let p = |x: f64, z: f64| Point3::new(x, y, z);
            t.extend([Triangle::new(p(-7.0, 4.0), p(7.0 * back, 4.0 + 3.0 - 3.0 * back), p(7.0, 10.0)), Triangle::new(p(-7.0, 4.0), p(7.0, 10.0), p(-7.0, 10.0)), Triangle::new(p(-7.0, 4.0), p(7.0, 4.0), p(7.0, 10.0))]);
        }
        t
    };
    for s in [0.1, 0.3, 1.0] {
        let step = along_y(&[(-14.0, 4.0), (0.0, 4.0), (0.0, 10.0), (14.0, 10.0)]);
        assert_eq!(spot(&step, s), None, "{s}: the foot of a wall");
        assert_eq!(spot(&pit, s), None, "{s}: a square pit");
        assert_eq!(spot(&vee(45.0), s), None, "{s}: a square V");
    }
    // The bottom of a sharp V keeps stock under each ball: nothing to name.
    assert_eq!(spot(&vee(25.0), 0.3), None);
}

/// Shallow pits tighter than the ball itself: the pass leaves deep stock in
/// them, and it leaves the same with no allowance at all.
#[test]
fn pits_that_the_tool_itself_bridges_are_not_named() {
    let z = |x: f64, y: f64| 7.0 + 1.5 * (1.4 * x).sin() * (1.2 * y).cos();
    let p = |i: i32, j: i32| Point3::new(f64::from(i) * 0.5, f64::from(j) * 0.5, z(f64::from(i) * 0.5, f64::from(j) * 0.5));
    let part: Vec<Triangle> = (-20..20)
        .flat_map(|i| (-20..20).map(move |j| (i, j)))
        .flat_map(|(i, j)| [Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)), Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1))])
        .collect();
    let (path, found) = run(&part, &fp(), 0.1, None);
    let deepest = (-20..20).flat_map(|i| (-20..20).map(move |j| (i, j))).map(|(i, j)| stock_on(&path, p(i, j))).fold(0.0, f64::max);
    assert!(deepest > 0.5, "the pass bridges the pits: {deepest}");
    assert_eq!(found, None);
}

/// The Waterline pattern cuts walls: a floor beside a wall that it leaves
/// uncut is its own doing, a slot that it cannot enter is the allowance's.
#[test]
fn a_pattern_answers_for_the_ground_it_cuts() {
    let fp = Finish3DParams { pattern: FinishPattern::Waterline, stepover: None, ..fp() };
    let read = |part: &[Triangle]| {
        let leave = Leave::of(0.3).expect("an allowance");
        let path = leave.lift(super::super::waterline(part, &leave.plan(&fp).expect("plan")).expect("path"));
        tight_spot(part, None, &path, &fp, leave, None).expect("read")
    };
    assert_eq!(read(&slot(14.0)), None, "the floor of a wide slot");
    let found = read(&slot(6.4)).expect("the walls of the narrow slot");
    assert!((found.at.x.abs() - 3.2).abs() < 1e-3, "on a wall: {found:?}");
}

#[test]
fn a_round_groove_between_the_two_balls_is_named() {
    let found = spot(&groove(3.1), 0.3).expect("3.1 lies between 3 and 3.3");
    assert!(found.at.x.abs() < 3.1 && found.kept > 0.6, "{found:?}");
    assert_eq!(spot(&groove(4.0), 0.3), None, "the grown ball fits");
}

#[test]
fn a_slot_outside_the_area_or_the_depths_is_not_named() {
    let part = slot(6.4);
    let rect = |x0: f64, x1: f64| {
        let corners = [(x0, -10.0), (x1, -10.0), (x1, 10.0), (x0, 10.0)].map(|(x, y)| Point2::new(x, y));
        Region::new(vec![crate::geo2d::Loop::new(corners.to_vec()).expect("loop")]).expect("rect")
    };
    assert!(run(&part, &fp(), 0.3, Some(&rect(-10.0, 10.0))).1.is_some());
    assert_eq!(run(&part, &fp(), 0.3, Some(&rect(6.0, 10.0))).1, None, "the tool centre may not stand over the slot");
    let shallow = Finish3DParams { bottom_z: 9.5, ..fp() };
    let named = run(&part, &shallow, 0.3, None).1;
    assert!(named.is_none_or(|t| t.at.z >= 9.0), "the bottom holds the tool itself up: {named:?}");
}

#[test]
fn no_allowance_and_a_pattern_of_chosen_ground_read_nothing() {
    let part = slot(6.4);
    assert_eq!(spot(&part, 0.0), None);
    let leave = Leave::of(0.3).expect("an allowance");
    let path = run(&part, &fp(), 0.3, None).0;
    for (pattern, reads) in [
        (FinishPattern::Flat, false),
        (FinishPattern::Pencil, false),
        (FinishPattern::Corner, false),
        (FinishPattern::Project, false),
        (FinishPattern::Waterline, true),
        (FinishPattern::Scallop, true),
    ] {
        let found = tight_spot(&part, None, &path, &Finish3DParams { pattern, ..fp() }, leave, None).expect("read");
        assert_eq!(found.is_some(), reads, "{pattern:?}");
    }
}

#[test]
fn a_path_with_no_cut_reads_nothing() {
    let leave = Leave::of(0.3).expect("an allowance");
    assert_eq!(tight_spot(&slot(6.4), None, &Toolpath::new(Vec::new()), &fp(), leave, None).expect("read"), None);
}

/// One cut along the middle of a slot that the grown ball does not enter.
/// What counts is the stock on the points that the tool touches, not the
/// stock of the columns beside them.
#[test]
fn the_path_answers_at_the_points_that_the_tool_touches() {
    let part = slot(6.9);
    let leave = Leave::of(0.5).expect("an allowance");
    let read = |z: f64| {
        let at = |y: f64| Point3::new(0.0, y, z);
        let path = Toolpath::new(vec![Move::new(MoveKind::Feed, at(-12.0), at(12.0), Some(1000.0))]);
        tight_spot(&part, None, &path, &fp(), leave, None).expect("read")
    };
    let high = read(6.0).expect("a cut 2 mm over the floor");
    assert!((high.at.z - 4.0).abs() < 1e-9 && high.kept > 1.9, "{high:?}");
    // On the floor: the edges of the floor keep more than 1 mm, and the
    // points that the tool touches keep less than the allowance.
    assert_eq!(read(4.0), None);
}

/// The sides of a steep V are cut by the wall rings only.
#[test]
fn steep_ground_with_no_wall_rings_is_not_named() {
    let read = |waterlines: bool| run(&vee(30.0), &Finish3DParams { waterlines, ..fp() }, 1.0, None).1;
    assert!(read(true).is_some());
    assert_eq!(read(false), None);
}

/// Ground over the top of the operation is not cut, so it is not named. A
/// rapid is no cut: the slot stays named when a rapid runs along its floor.
#[test]
fn ground_over_the_top_is_not_named_and_a_rapid_is_no_cut() {
    let (part, beside) = (slot(6.4), lines(&[-8.0, 8.0], 10.0 + R + 0.3));
    assert!(tight_spot(&part, None, &beside, &fp(), leave(0.3), None).expect("read").is_some());
    let low = Finish3DParams { top_z: 3.0, ..fp() };
    assert_eq!(tight_spot(&part, None, &beside, &low, leave(0.3), None).expect("read"), None, "the slot's floor is over the top");
    let mut rapid = beside.clone();
    let at = |y: f64| Point3::new(0.0, y, 4.0);
    rapid.moves.push(Move::new(MoveKind::Rapid, at(-12.0), at(12.0), None));
    assert_eq!(tight_spot(&part, None, &rapid, &fp(), leave(0.3), None).expect("read"), tight_spot(&part, None, &beside, &fp(), leave(0.3), None).expect("read"));
    rapid.moves.push(Move::new(MoveKind::Feed, at(-12.0), at(12.0), Some(1000.0)));
    assert_eq!(tight_spot(&part, None, &rapid, &fp(), leave(0.3), None).expect("read"), None, "a cut along the floor cleans it");
}

/// Of places that keep the same, the first one read is named, and the spot
/// says that there are more. Facets wound the other way read the same.
#[test]
fn of_places_that_keep_alike_the_first_is_named() {
    let at = |x: f64| Point3::new(x, 0.0, 0.0);
    let mut found = Found::default();
    for (x, kept) in [(1.0, 2.0), (2.0, 2.0), (2.004, 2.0), (3.0, 1.5)] {
        assert_eq!(found.asks(at(x), kept), x < 2.001, "{x}: a third place that keeps as much changes nothing");
        found.take(at(x), kept);
    }
    assert_eq!(found.spot(), Some(TightSpot { at: at(1.0), kept: 2.0, alike: true }));
    found.take(at(4.0), 2.2);
    assert_eq!(found.spot(), Some(TightSpot { at: at(4.0), kept: 2.2, alike: false }));
    found.take(at(4.001), 2.2);
    assert_eq!(found.spot().map(|t| t.alike), Some(false), "the same place twice is one place");
    // One cut that comes nearer at one end of the slot: one place keeps the most.
    let part = slot(6.4);
    let up = |y: f64, z: f64| Point3::new(-8.0, y, z);
    let leaning = Toolpath::new(vec![Move::new(MoveKind::Feed, up(-12.0, 10.3), up(12.0, 14.3), Some(1000.0)), Move::new(MoveKind::Feed, Point3::new(8.0, -12.0, 20.0), Point3::new(8.0, 12.0, 20.0), Some(1000.0))]);
    let one = tight_spot(&part, None, &leaning, &fp(), leave(0.3), None).expect("read").expect("the slot");
    assert!(!one.alike && one.at.y > 11.0 && (one.kept - stock_on(&leaning, one.at)).abs() < 1e-9, "{one:?}");
    let turned: Vec<Triangle> = part.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect();
    assert_eq!(tight_spot(&turned, None, &leaning, &fp(), leave(0.3), None).expect("read"), Some(one));
}

/// The distance to the pass is the exact one, near and far, and the columns
/// stand a quarter of the ball radius apart.
#[test]
fn the_pass_is_read_exactly_and_the_lattice_is_a_quarter_radius() {
    let mut path = lines(&[-9.0, -1.0, 6.5], 12.0);
    let at = |x: f64, y: f64| Point3::new(x, y, 7.0);
    path.moves.extend([-11.0, 0.5, 9.0].map(|y| Move::new(MoveKind::Feed, at(-10.0, y), at(10.0, y), Some(1000.0))));
    let pass = Pass::of(&path, R, R + 0.4).expect("a pass");
    for i in -24..=24 {
        for j in -24..=24 {
            let q = Point3::new(f64::from(i) * 1.7 + 0.13, f64::from(j) * 1.3 - 0.21, f64::from((i * 7 + j * 3) % 11));
            let (binned, plain) = (pass.kept(q, R, f64::NEG_INFINITY, f64::INFINITY), stock_on(&path, q));
            assert!((binned - plain).abs() < 1e-9, "{q:?}: {binned} {plain}");
            for limit in [0.4, 2.0, f64::INFINITY] {
                let bounded = pass.kept(q, R, 0.4, limit);
                assert_eq!(bounded <= 0.4, plain <= 0.4, "{q:?}");
                assert!(if plain > 0.4 && plain <= limit { (bounded - plain).abs() < 1e-9 } else { plain <= 0.4 || bounded > limit }, "{q:?} {limit}: {bounded} {plain}");
            }
        }
    }
    // A piece is binned by its middle: its end comes half a piece nearer.
    // The piece two cells from `q` is the nearer one, by its end.
    let cut = |a: (f64, f64), b: (f64, f64)| Move::new(MoveKind::Feed, Point3::new(a.0, a.1, -R), Point3::new(b.0, b.1, -R), Some(1000.0));
    let two = Toolpath::new(vec![cut((0.0, 2.5), (3.0, 2.5)), cut((4.7, 0.1), (7.7, 0.1))]);
    let far = Pass::of(&two, R, R).expect("a pass").kept(Point3::new(2.9, 0.1, 0.0), R, f64::NEG_INFINITY, f64::INFINITY);
    assert!((far - (1.8 - R)).abs() < 1e-9, "{far}");
    let plate = along_y(&[(-9.0, 5.0), (9.0, 5.0)]);
    let cols = columns(&plate, &pass, R);
    assert_eq!(cols.len(), 24 * 32, "18 x 24 mm at 0.75 mm");
    assert!(cols.iter().all(|(q, n)| (q.z - 5.0).abs() < 1e-12 && n.z > 0.999));
}

/// The reading asks for a cancel before each column, before each row of
/// stands of the plain search and before it names a place, and stops there.
#[test]
fn a_cancel_stops_the_reading_at_the_next_column() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    let (part, beside) = (slot(6.4), lines(&[-8.0, 8.0], 10.0 + R + 0.3));
    let _serial = crate::parallel::BatchScope::install();
    let asked = AtomicUsize::new(0);
    let quiet = read(&part, None, &beside, &fp(), leave(0.0), None, &|| {
        asked.fetch_add(1, Ordering::Relaxed);
        Ok(())
    });
    assert!(matches!(quiet, Ok(None)) && asked.load(Ordering::Relaxed) == 0, "no allowance: no column is read");
    let all = read(&part, None, &beside, &fp(), leave(0.3), None, &|| {
        asked.fetch_add(1, Ordering::Relaxed);
        Ok(())
    });
    let (columns, asked_in_all) = (columns(&part, &Pass::of(&beside, R, R + 1.0).expect("a pass"), R).len(), asked.swap(0, Ordering::Relaxed));
    // After the columns: 81 rows of stands for each square, and once before the place is named.
    assert!(all.expect("read").is_some() && columns > 500 && asked_in_all > columns + 81 && (asked_in_all - columns) % 81 == 1, "{columns} columns, asked {asked_in_all} times");
    // A cancel in the plain search, in its first row and in its last, and
    // one before the place is named: each ends the reading with no place.
    for at in [columns, asked_in_all - 2, asked_in_all - 1] {
        asked.store(0, Ordering::Relaxed);
        let stopped = read(&part, None, &beside, &fp(), leave(0.3), None, &|| if asked.fetch_add(1, Ordering::Relaxed) == at { Err(GenError::Cancelled) } else { Ok(()) });
        assert!(matches!(stopped, Err(GenError::Cancelled)) && asked.load(Ordering::Relaxed) == at + 1, "cancel at {at} of {asked_in_all}: {stopped:?}");
    }
    asked.store(0, Ordering::Relaxed);
    let stopped = read(&part, None, &beside, &fp(), leave(0.3), None, &|| if asked.fetch_add(1, Ordering::Relaxed) == 40 { Err(GenError::Cancelled) } else { Ok(()) });
    assert!(matches!(stopped, Err(GenError::Cancelled)), "{stopped:?}");
    assert_eq!(asked.load(Ordering::Relaxed), 41, "no column is read after the cancel");
    // The door that the generator uses asks this thread's cancel flag.
    let _scope = crate::cancel::Scope::install(std::sync::Arc::new(AtomicBool::new(true)));
    let before = crate::cancel::inner_points_reached();
    assert!(matches!(tight_spot(&part, None, &beside, &fp(), leave(0.3), None), Err(GenError::Cancelled)));
    assert_eq!(crate::cancel::inner_points_reached() - before, 1);
}

/// Geodesic rings go down walls and do not read the wall-ring switch.
#[test]
fn geodesic_answers_for_steep_ground_with_the_switch_off() {
    for waterlines in [true, false] {
        let geodesic = Finish3DParams { pattern: FinishPattern::Geodesic, waterlines, ..fp() };
        assert!(cuts(&geodesic, true) && cuts(&geodesic, false), "{waterlines}");
        let found = tight_spot(&vee(30.0), None, &lines(&[-8.0, 8.0], 14.0), &geodesic, leave(1.0), None).expect("read");
        assert!(found.is_some(), "{waterlines}");
    }
}
