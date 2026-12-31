//! #4895 step a2, law `seed_pick`: the seed of the entry stage
//! (`docs/design/path-kernel-k0-rev3.md` 3.3). A pick of the entry point S
//! is allowed (the refusal of #3327 changes) and checked; a pick that fails
//! is refused by name and never moved; with no pick, S is the centre of the
//! largest inscribed circle of the clearing region and the status line names
//! it (`docs/decisions/4895-controls-pick-the-seed.md`).
//!
//! The controls: tool D8, leave 0.2, so the clearing region is the pocket
//! less 4.2; the helix D6 (r0 = 3).

use super::common::{square_region, tool};
use camcraft_pathkernel::entry::{
    BAD_PICK, EntryChoice, EntryKind, MAX_SEED_EDGES, MaterialChoice, SEED_KEEP_OUT, SEED_NO_ROOM, SEED_OUTSIDE, SEED_REL_TOL, SEED_TOL, SEED_TOO_LARGE,
    Seed, SeedRefusal, seed,
};
use camcraft_pathkernel::{Bounds, KernelRegion, Loop, MaterialSide, Point2, Region, Selection, ToolShape, WorkPlane, region};
use std::f64::consts::PI;

/// The polygon tolerance of the clearing region (the round joins of the
/// offset and the 720-gon of a circle).
const TOL: f64 = 0.01;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn circle(c: Point2, r: f64) -> Vec<Point2> {
    (0..720).map(|i| f64::from(i) * PI / 360.0).map(|a| p(c.x + r * a.cos(), c.y + r * a.sin())).collect()
}

fn pocket(outer: Vec<Point2>, holes: Vec<Vec<Point2>>, keep: Region, t: ToolShape) -> KernelRegion {
    let bounds = Bounds::new(Some(square_region(-60.0, -60.0, 120.0)), keep, 0.0, -10.0).unwrap();
    let sel = Selection::face(outer, holes).unwrap();
    region(&sel, MaterialSide::Inside, &bounds, WorkPlane::setup_xy(-4.0).unwrap(), t, 0.2).unwrap()
}

fn control1() -> KernelRegion {
    pocket(circle(p(0.0, 0.0), 25.0), vec![], Region::empty(), tool(4.0, false))
}

fn control2() -> KernelRegion {
    let t = [(-15.0, -50.0), (15.0, -50.0), (15.0, 20.0), (50.0, 20.0), (50.0, 50.0), (-50.0, 50.0), (-50.0, 20.0), (-15.0, 20.0)];
    pocket(t.iter().map(|&(x, y)| p(x, y)).collect(), vec![], Region::empty(), tool(4.0, false))
}

fn control4() -> KernelRegion {
    pocket(circle(p(0.0, 0.0), 50.0), vec![circle(p(0.0, 5.0), 15.0)], Region::empty(), tool(4.0, false))
}

/// The helix D6 at 3 degrees, with the pick `at` if any.
fn helix(at: Option<Point2>) -> EntryChoice {
    let e = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_material(MaterialChoice::new(3.0, Some(3.0)).unwrap());
    match at {
        Some(at) => e.with_pick(at).unwrap(),
        None => e,
    }
}

fn picked(r: &KernelRegion, at: Point2) -> Result<Seed, SeedRefusal> {
    seed(r, &helix(Some(at)))
}

fn near(a: Point2, b: Point2, tol: f64) -> bool {
    (a.x - b.x).hypot(a.y - b.y) <= tol
}

#[test]
fn seed_pick_the_picks_of_the_controls_pass_and_are_never_moved() {
    // Control 1: S at the centre, the clearing circle R20.8.
    // Control 2: S at X0 Y28; the nearest wall is the round (R4.2) of the
    // inner corner X15 Y20: 17 - 4.2 = 12.8.
    // Control 4: S of 6.4; the shortest distance to the outer clearing
    // circle (R45.8) is 14.35 (design 3.1), to the pin (R19.2) 14.45.
    let cases = [(control1(), p(0.0, 0.0), 20.8), (control2(), p(0.0, 28.0), 12.8), (control4(), p(29.1395, -11.8237), 14.3530)];
    for (i, (r, at, room)) in cases.iter().enumerate() {
        let s = picked(r, *at).unwrap_or_else(|e| panic!("control {i}: {}", e.text()));
        assert_eq!(s.at(), *at, "control {i}: the pick is S, never moved");
        assert!(s.picked() && s.helix_radius() == 3.0);
        assert!((s.clearance() - room).abs() < TOL, "control {i}: room {} for {room}", s.clearance());
        assert!(s.note().text().starts_with("entry point picked at"), "{}", s.note().text());
    }
}

#[test]
fn seed_pick_with_no_pick_is_the_centre_of_the_largest_inscribed_circle() {
    let s = seed(&control1(), &helix(None)).unwrap();
    assert!(!s.picked());
    assert!(near(s.at(), p(0.0, 0.0), 0.05), "computed S {:?}", s.at());
    assert!((s.clearance() - 20.8).abs() < 0.05, "room {}", s.clearance());
    assert!(s.note().text().starts_with("entry point computed at"), "the status line names the computed entry: {}", s.note().text());
    // Control 4: the ring between the outer clearing circle (R45.8 about
    // X0 Y0) and the pin (R19.2 about X0 Y5) is widest on -Y: from Y-14.2
    // to Y-45.8, so the largest circle is R15.8 about X0 Y-30.
    let s = seed(&control4(), &helix(None)).unwrap();
    assert!((s.clearance() - 15.8).abs() < 0.05, "room {}", s.clearance());
    assert!(near(s.at(), p(0.0, -30.0), 0.1), "computed S {:?}", s.at());
    // Pure: the same inputs give the same S.
    assert_eq!(seed(&control4(), &helix(None)).unwrap(), s);
}

#[test]
fn seed_pick_outside_the_clearing_region_is_refused_by_name() {
    // Beyond the pocket, in the leave band (R20.8 to R21), and on the pin.
    // The place of the refusal is the nearest wall point, not the pick
    // (#7464 review, BLOCKER 2); the pick is kept as the checked point.
    let cases = [(control1(), p(100.0, 100.0), p(0.0, 0.0), 20.8), (control1(), p(20.9, 0.0), p(0.0, 0.0), 20.8), (control4(), p(0.0, 5.0), p(0.0, 5.0), 19.2)];
    for (r, at, centre, radius) in cases {
        let e = picked(&r, at).unwrap_err();
        assert_eq!(e.reason(), SEED_OUTSIDE, "{at:?}: {}", e.text());
        assert_eq!(e.point(), Some(at), "the checked point is the pick");
        let place = e.refusal().place().unwrap();
        let (d, m) = (e.smallest_distance().unwrap(), e.move_by().unwrap());
        assert!(((place.x - centre.x).hypot(place.y - centre.y) - radius).abs() < TOL, "{at:?}: the place {place:?} is on the clearing wall");
        assert!(((place.x - at.x).hypot(place.y - at.y) - d).abs() < 1e-9, "{at:?}: the place is at the smallest distance");
        assert!(d > 0.0 && (m - (d + 3.0)).abs() < 1e-12, "{at:?}: distance {d}, move {m}");
    }
}

#[test]
fn seed_pick_without_room_for_the_helix_disc_is_refused_by_name_with_the_distance() {
    // Control 1: a pick 19 from the centre is 1.8 from the clearing circle.
    let e = picked(&control1(), p(19.0, 0.0)).unwrap_err();
    assert_eq!(e.reason(), SEED_NO_ROOM, "{}", e.text());
    let d = e.smallest_distance().unwrap();
    assert!((d - 1.8).abs() < TOL && (e.move_by().unwrap() - (3.0 - d)).abs() < 1e-12, "distance {d}");
    assert!(near(e.refusal().place().unwrap(), p(20.8, 0.0), TOL), "the place is the nearest wall point");
    assert!(e.text().contains("move the entry point at least"), "{}", e.text());
    // The edge of the rule: room 3.1 passes, room 2.9 is refused.
    assert!(picked(&control1(), p(17.7, 0.0)).is_ok());
    assert_eq!(picked(&control1(), p(17.9, 0.0)).unwrap_err().reason(), SEED_NO_ROOM);
    // A region with no room anywhere: refused by name with no pick too.
    let bounds = Bounds::new(Some(square_region(-10.0, -10.0, 80.0)), Region::empty(), 0.0, -5.0).unwrap();
    let sel = Selection::face(vec![p(0.0, 0.0), p(40.0, 0.0), p(40.0, 6.4), p(0.0, 6.4)], vec![]).unwrap();
    let slot = region(&sel, MaterialSide::Inside, &bounds, WorkPlane::setup_xy(0.0).unwrap(), tool(3.0, false), 0.0).unwrap();
    assert_eq!(seed(&slot, &helix(None)).unwrap_err().reason(), SEED_NO_ROOM);
}

#[test]
fn seed_pick_near_a_keep_out_is_refused_by_name() {
    // A fixture block X10..13 Y-2..2 in control 1: the helix (r0 3) with the
    // tool (r 4) on it needs 7 from the block.
    let block = vec![p(10.0, -2.0), p(13.0, -2.0), p(13.0, 2.0), p(10.0, 2.0)];
    let keep = Region::new(vec![Loop::new(block).unwrap()]).unwrap();
    let r = pocket(circle(p(0.0, 0.0), 25.0), vec![], keep, tool(4.0, false));
    assert!(picked(&r, p(2.5, 0.0)).is_ok(), "7.5 from the block");
    for (at, gap) in [(p(3.5, 0.0), 6.5), (p(11.0, 0.0), 0.0)] {
        let e = picked(&r, at).unwrap_err();
        assert_eq!(e.reason(), SEED_KEEP_OUT, "{at:?}: {}", e.text());
        let d = e.smallest_distance().unwrap();
        assert!((d - gap).abs() < 1e-9 && (e.move_by().unwrap() - (7.0 - gap)).abs() < 1e-9, "{at:?}: gap {d}");
    }
    // With no pick, the computed S keeps the room from the block.
    let s = seed(&r, &helix(None)).unwrap();
    assert!(s.clearance() >= 3.0 && (s.at().x - 10.0).hypot(s.at().y) >= 7.0, "computed S {:?}", s.at());
}

#[test]
fn seed_pick_with_a_coordinate_that_is_not_finite_is_refused_by_name() {
    let e = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap();
    // #7464 review, BLOCKER 3: a finite pick beyond the range of the region
    // geometry is refused when it is set, never clamped.
    for at in [p(f64::NAN, 0.0), p(0.0, f64::INFINITY), p(1.7e308, 1.7e308), p(1.0e12, 0.0), p(0.0, -1.0e12)] {
        assert_eq!(e.clone().with_pick(at).unwrap_err().reason(), BAD_PICK, "{at:?}");
    }
    // A far pick in range: refused as outside, with finite numbers only.
    let far = p(9.0e11, -9.0e11);
    let r = picked(&control1(), far).unwrap_err();
    assert_eq!(r.reason(), SEED_OUTSIDE);
    let (d, m) = (r.smallest_distance().unwrap(), r.move_by().unwrap());
    assert!(d.is_finite() && m.is_finite() && m > d, "distance {d}, move {m}");
    assert!(!r.text().contains("inf") && !r.text().contains("NaN"), "{}", r.text());
}

/// The clearing region of the face `outer` for a tool of radius 4, no leave.
fn face(outer: &[(f64, f64)]) -> KernelRegion {
    let (lo, hi) = outer.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &(x, y)| (lo.min(x).min(y), hi.max(x).max(y)));
    let bounds = Bounds::new(Some(square_region(lo - 10.0, lo - 10.0, hi - lo + 20.0)), Region::empty(), 0.0, -10.0).unwrap();
    let sel = Selection::face(outer.iter().map(|&(x, y)| p(x, y)).collect(), vec![]).unwrap();
    region(&sel, MaterialSide::Inside, &bounds, WorkPlane::setup_xy(-4.0).unwrap(), tool(4.0, false), 0.0).unwrap()
}

#[test]
fn seed_pick_with_no_pick_finds_the_room_of_a_long_slot_and_of_a_far_piece() {
    // #7464 review, BLOCKER 1: a 20000 by 18 face with a tool of radius 4
    // gives a 19992 by 10 clearing slot; the helix (r0 3) fits on its
    // centre line (room 5). The search proves the largest room within its
    // tolerance.
    let slot = face(&[(0.0, 0.0), (20000.0, 0.0), (20000.0, 18.0), (0.0, 18.0)]);
    let s = seed(&slot, &helix(None)).unwrap_or_else(|e| panic!("{}", e.text()));
    let tol = SEED_TOL.max(SEED_REL_TOL * 19992.0);
    assert!((s.clearance() - 5.0).abs() <= tol && s.tolerance() <= tol + 1e-12, "room {} within {}", s.clearance(), s.tolerance());
    assert!((s.at().y - 9.0).abs() <= tol, "on the centre line: {:?}", s.at());
    // A small room, a 3000 long corridor too narrow for the tool, and a
    // large room at its far end: three pieces of the clearing region. The
    // largest circle is in the far room (R96 about X3100 Y10).
    let rooms = [
        (0.0, -10.0), (20.0, -10.0), (20.0, 8.0), (3000.0, 8.0), (3000.0, -90.0), (3200.0, -90.0), (3200.0, 110.0), (3000.0, 110.0),
        (3000.0, 12.0), (20.0, 12.0), (20.0, 30.0), (0.0, 30.0),
    ];
    let s = seed(&face(&rooms), &helix(None)).unwrap_or_else(|e| panic!("{}", e.text()));
    assert!((s.clearance() - 96.0).abs() <= 0.05, "room {}", s.clearance());
    assert!((s.at().x - 3100.0).hypot(s.at().y - 10.0) <= 0.1, "the far room: {:?}", s.at());
    assert!(s.note().text().contains("within"), "the note states the tolerance: {}", s.note().text());
}

#[test]
fn seed_pick_above_the_edge_limit_asks_for_a_pick_and_a_pick_still_passes() {
    // #7464 review, SHOULD-FIX: the edge limit of the search.
    let ring: Vec<(f64, f64)> = (0..25_000).map(|i| f64::from(i) * 2.0 * PI / 25_000.0).map(|a| (1000.0 * a.cos(), 1000.0 * a.sin())).collect();
    let r = face(&ring);
    let edges: usize = r.planar().unwrap().center().loops().iter().map(|l| l.points().len()).sum();
    assert!(edges > MAX_SEED_EDGES, "the fixture is above the limit: {edges}");
    let e = seed(&r, &helix(None)).unwrap_err();
    assert_eq!(e.reason(), SEED_TOO_LARGE);
    assert_eq!(e.refusal().fix_text(), Some("pick the entry point"));
    assert!(picked(&r, p(0.0, 0.0)).is_ok(), "a pick is checked above the limit");
}
