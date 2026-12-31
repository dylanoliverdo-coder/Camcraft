//! #9909: the tap-drill credit on synthetic M8 x 1.25 holes (ISO 724:
//! D1 6.647). Our own fixtures.

use super::*;
use crate::geometry::Point3;
use crate::stock_sim::deviate;

const TOP: f64 = 15.0;
/// The foot of a blind wall; the part goes on down to 0.
const FOOT: f64 = 5.0;
const D1: f64 = 3.3235;
const DRILL: f64 = 3.4;
/// Half of TD1 (6H at 1.25 mm pitch: 0.265).
const HALF_BAND: f64 = 0.1325;
const TOL: f64 = 0.01;
const WALL: ThreadWall = ThreadWall { r: D1, fit: 0.02, pitch: 1.25, thread: [FOOT, f64::INFINITY], major: 4.0 };

/// A round part of radius 6 with a hole that follows `profile`, (r, z)
/// pairs from the mouth down; `through` leaves it open at its last pair.
fn part(profile: &[(f64, f64)], through: bool) -> Vec<Triangle> {
    let n = 96;
    let at = |r: f64, k: usize, z: f64| {
        let t = std::f64::consts::TAU * (k % n) as f64 / n as f64;
        Point3::new(r * t.cos(), r * t.sin(), z)
    };
    let (r_low, z_low) = profile[profile.len() - 1];
    let mut f = Vec::new();
    for k in 0..n {
        let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| f.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
        let r_top = profile[0].0;
        quad(at(6.0, k, TOP), at(6.0, k + 1, TOP), at(r_top, k + 1, TOP), at(r_top, k, TOP));
        for w in profile.windows(2) {
            let ((r0, z0), (r1, z1)) = (w[0], w[1]);
            quad(at(r1, k + 1, z1), at(r1, k, z1), at(r0, k, z0), at(r0, k + 1, z0));
        }
        if through {
            quad(at(r_low, k, z_low), at(r_low, k + 1, z_low), at(6.0, k + 1, z_low), at(6.0, k, z_low));
        } else {
            f.push(Triangle::new(Point3::new(0.0, 0.0, z_low), at(r_low, k, z_low), at(r_low, k + 1, z_low)));
            f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), at(6.0, k + 1, 0.0), at(6.0, k, 0.0)));
        }
    }
    f
}

fn bore(drill: f64, tip: f64) -> TapBore {
    TapBore { x: 0.0, y: 0.0, wall: WALL, drill, reach: drill - HALF_BAND, cot: 0.0, tip }
}

/// The verdict on a flat drill of radius `drill` down to `tip`: the gouge
/// cells before the credit, and the verdict after it.
fn judged(facets: &[Triangle], drill: f64, tip: f64, bores: &[TapBore]) -> (usize, Deviation) {
    let mut dex = Dexel::block(-5.0, -5.0, 5.0, 5.0, TOP, 0.02).expect("lattice");
    dex.cut_chord(Point3::new(0.0, 0.0, tip), Point3::new(0.0, 0.0, tip), drill);
    let mut dev = deviate(&dex, facets, TOL).expect("verdict");
    let before = dev.gouge_cells;
    credit_tap_bores(&mut dev, &dex, facets, bores);
    (before, dev)
}

#[test]
fn a_tap_drill_in_a_wall_at_d1_is_the_hole_the_thread_needs() {
    for (through, tip) in [(false, FOOT), (true, FOOT - 3.0)] {
        let facets = part(&[(D1, TOP), (D1, FOOT)], through);
        let (before, dev) = judged(&facets, DRILL, tip, &[bore(DRILL, tip)]);
        assert!(before > 0, "through {through}: convicted without the credit");
        assert_eq!(dev.gouge_cells, 0, "through {through}: {:?}", dev.max_gouge_at);
    }
}

#[test]
fn a_wall_that_is_drawn_wider_gets_no_credit() {
    // A Ø6.8 pilot hole and a Ø6.9 drill, in the 6H band of the thread.
    let facets = part(&[(3.4, TOP), (3.4, FOOT)], false);
    let (before, dev) = judged(&facets, 3.45, FOOT, &[bore(3.45, FOOT)]);
    assert!(before > 0);
    assert_eq!(dev.gouge_cells, before);
    // The same where only the lower half of the hole is drawn wider.
    let facets = part(&[(D1, TOP), (D1, 10.0), (3.4, 10.0), (3.4, FOOT)], false);
    let (before, dev) = judged(&facets, 3.45, FOOT, &[bore(3.45, FOOT)]);
    assert!(before > 0);
    assert_eq!(dev.gouge_cells, before);
}

#[test]
fn a_cut_under_the_foot_of_a_blind_wall_is_charged_from_the_foot() {
    let facets = part(&[(D1, TOP), (D1, FOOT)], false);
    let (_, dev) = judged(&facets, DRILL, FOOT - 1.0, &[bore(DRILL, FOOT - 1.0)]);
    assert!(dev.gouge_cells > 0 && (dev.max_gouge - 1.0).abs() < 1e-6, "{}", dev.max_gouge);
}

#[test]
fn a_chamfer_at_the_mouth_is_part_of_the_hole() {
    let facets = part(&[(D1 + 0.7, TOP), (D1, TOP - 0.7), (D1, FOOT)], false);
    let (before, dev) = judged(&facets, DRILL, FOOT, &[bore(DRILL, FOOT)]);
    assert!(before > 0);
    assert_eq!(dev.gouge_cells, 0, "{:?}", dev.max_gouge_at);
}

#[test]
fn a_bore_off_the_axis_or_insane_credits_nothing() {
    let facets = part(&[(D1, TOP), (D1, FOOT)], false);
    let good = bore(DRILL, FOOT);
    for b in [TapBore { x: 1.0, ..good }, TapBore { drill: good.reach, ..good }, TapBore { tip: f64::NAN, ..good }, TapBore { cot: -1.0, ..good }, TapBore { wall: ThreadWall { fit: f64::NAN, ..WALL }, ..good }, TapBore { wall: WALL.raised(f64::NAN), ..good }] {
        let (before, dev) = judged(&facets, DRILL, FOOT, &[b]);
        assert!(before > 0);
        assert_eq!(dev.gouge_cells, before, "{b:?}");
    }
}

#[test]
fn a_cut_past_the_drill_keeps_its_verdict() {
    let facets = part(&[(D1, TOP), (D1, FOOT)], false);
    let (_, dev) = judged(&facets, 3.6, FOOT, &[bore(DRILL, FOOT)]);
    let at = dev.max_gouge_at.expect("located");
    assert!(dev.gouge_cells > 0 && at.x.hypot(at.y) > DRILL, "{at:?}");
}

#[test]
fn a_wall_that_opens_into_a_room_is_charged_from_the_floor_of_the_room() {
    // The hole ends at 10 in a wide room, or in a relief under the thread;
    // the part goes on at 5.
    for wide in [5.0, D1 + 0.4] {
        let facets = part(&[(D1, TOP), (D1, 10.0), (wide, 10.0), (wide, FOOT)], false);
        let (before, dev) = judged(&facets, DRILL, 7.0, &[bore(DRILL, 7.0)]);
        assert!(before > 0, "wide {wide}");
        assert_eq!(dev.gouge_cells, 0, "wide {wide}: {:?}", dev.max_gouge_at);
        // A drill that goes on into the floor of the room cuts the part, and
        // the ring says so by its own depth under that floor.
        let (_, dev) = judged(&facets, DRILL, FOOT - 1.0, &[bore(DRILL, FOOT - 1.0)]);
        assert!(dev.gouge_cells > 0 && (dev.max_gouge - 1.0).abs() < 1e-6, "wide {wide}: {}", dev.max_gouge);
        let at = |r: f64| (5.0 + r) / 0.02;
        let ring = dev.dev[at(3.36) as usize + at(0.0) as usize * dev.cells_x];
        assert!((ring + 1.0).abs() < 1e-6, "wide {wide}: the ring reads {ring}");
    }
}

#[test]
fn a_second_wall_that_the_drill_cuts_refuses_the_credit() {
    // Open at 5, and the last 0.2 mm drawn as a pilot hole: only the test of
    // the walls sees it, because the foot of the hole is within the mouth.
    let facets = part(&[(D1, TOP), (D1, FOOT + 0.2), (3.4, FOOT + 0.2), (3.4, FOOT)], true);
    let (before, dev) = judged(&facets, 3.45, FOOT - 1.0, &[bore(3.45, FOOT - 1.0)]);
    assert!(before > 0);
    assert_eq!(dev.gouge_cells, before);
    // A waist between the reach of the drill and D1 is no wall at D1 either.
    let waist = 3.29;
    let facets = part(&[(D1, TOP), (D1, FOOT + 0.2), (waist, FOOT + 0.2), (waist, FOOT)], true);
    let (before, dev) = judged(&facets, DRILL, FOOT - 1.0, &[bore(DRILL, FOOT - 1.0)]);
    assert!(before > 0);
    assert_eq!(dev.gouge_cells, before);
}

#[test]
fn a_pilot_hole_inside_the_fit_of_a_large_thread_needs_the_fit_of_its_own() {
    // M2 x 0.4: D1/2 0.7835, a Ø1.6 pilot hole, a Ø1.65 drill.
    let facets = part(&[(0.8, TOP), (0.8, FOOT)], false);
    let at = |fit: f64| TapBore {
        wall: ThreadWall { r: 0.7835, fit, pitch: 0.4, ..WALL },
        ..TapBore { reach: 0.825 - 0.056, ..bore(0.825, FOOT) }
    };
    let (before, dev) = judged(&facets, 0.825, FOOT, &[at(0.00825)]);
    assert!(before > 0);
    assert_eq!(dev.gouge_cells, before, "the pilot hole is not D1");
    let (_, dev) = judged(&facets, 0.825, FOOT, &[at(WALL_FIT)]);
    assert_eq!(dev.gouge_cells, 0, "the limit of a large thread hides it");
}

/// A ring round the axis from `lo` to `hi` with a hole at D1: one ear.
fn ear(lo: f64, hi: f64) -> Vec<Triangle> {
    part(&[(D1, hi), (D1, lo)], true).into_iter().map(|t| {
        let at = |p: Point3| Point3::new(p.x, p.y, if p.z == TOP { hi } else { p.z });
        Triangle::new(at(t.a), at(t.b), at(t.c))
    }).collect()
}

#[test]
fn a_second_ear_that_the_thread_does_not_reach_refuses_the_credit() {
    let facets = [ear(9.0, TOP), ear(2.0, 6.0)].concat();
    let to = |low: f64, tip: f64| TapBore { wall: ThreadWall { thread: [low, f64::INFINITY], ..WALL }, ..bore(DRILL, tip) };
    // (the thread's lowest Z, the drill's tip, refused)
    for (low, tip, held) in [(9.0, 1.0, true), (5.5, 1.0, true), (4.0, 1.0, false), (2.0, 1.0, false), (9.0, 6.5, false)] {
        let (before, dev) = judged(&facets, DRILL, tip, &[to(low, tip)]);
        assert!(before > 0);
        assert_eq!(dev.gouge_cells, if held { before } else { 0 }, "the thread to {low}, the drill to {tip}: {:?}", dev.max_gouge_at);
    }
    // Each ear has its own thread: the two together answer for the drill.
    let low = TapBore { wall: ThreadWall { thread: [2.0, 6.0], ..WALL }, ..bore(DRILL, 1.0) };
    assert_eq!(judged(&facets, DRILL, 1.0, &[to(9.0, 1.0), low]).1.gouge_cells, 0);
    let (before, dev) = judged(&facets, DRILL, 1.0, &[low]);
    assert_eq!(dev.gouge_cells, before, "the thread of the lower ear does not answer for the upper one");
}

#[test]
fn a_blind_hole_that_is_deeper_than_its_thread_is_one_feature() {
    let facets = part(&[(D1, TOP), (D1, 9.0), (D1, FOOT)], false);
    let short = TapBore { wall: ThreadWall { thread: [9.0, f64::INFINITY], ..WALL }, ..bore(DRILL, FOOT) };
    let (before, dev) = judged(&facets, DRILL, FOOT, &[short]);
    assert!(before > 0);
    assert_eq!(dev.gouge_cells, 0, "{:?}", dev.max_gouge_at);
}

/// A closed box from `lo` to `hi`.
fn cuboid(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |i: usize| {
        let of = |axis: usize| if (i >> axis) & 1 == 0 { lo[axis] } else { hi[axis] };
        Point3::new(of(0), of(1), of(2))
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    quads.iter().flat_map(|q| [Triangle::new(p(q[0]), p(q[1]), p(q[2])), Triangle::new(p(q[0]), p(q[2]), p(q[3]))]).collect()
}

/// Whether a hole at D1 with a straight wall at `near` from the axis, from
/// `z0` to `z1`, has a wall that a 6.9 drill cuts and that is not its own.
fn refuses(near: f64, z0: f64, z1: f64) -> bool {
    let mut facets = part(&[(D1, TOP), (D1, FOOT)], false);
    facets.extend(cuboid([near, -3.0, z0], [5.5, 3.0, z1]));
    other_wall(&facets, [0.0, 0.0], &[WALL], [3.45 - HALF_BAND, 3.45 - TOL], FOOT)
}

#[test]
fn a_shoulder_beside_the_mouth_is_no_part_of_the_hole() {
    for (near, rise) in [(3.328, 0.5), (3.361, 0.5), (3.328, 1.125), (3.361, 1.125)] {
        let mut facets = part(&[(D1, TOP), (D1, FOOT)], false);
        facets.extend(cuboid([near, -3.0, TOP - 1.0], [5.5, 3.0, TOP + rise]));
        let mut dex = Dexel::block(-5.0, -5.0, 5.0, 5.0, TOP + rise, 0.02).expect("lattice");
        dex.cut_chord(Point3::new(0.0, 0.0, FOOT), Point3::new(0.0, 0.0, FOOT), 3.45);
        let mut dev = deviate(&dex, &facets, TOL).expect("verdict");
        let before = dev.gouge_cells;
        assert!(before > 0);
        credit_tap_bores(&mut dev, &dex, &facets, &[bore(3.45, FOOT)]);
        assert_eq!(dev.gouge_cells, before, "a shoulder at {near}, {rise} high");
    }
    // A shoulder that the drill does not cut, and a wall that the hole meets
    // lower down, refuse nothing.
    assert!(refuses(3.361, TOP - 1.0, TOP + 0.5));
    assert!(!refuses(3.46, TOP - 1.0, TOP + 0.5) && !refuses(3.361, FOOT, TOP - 3.0));
}

#[test]
fn a_steep_lead_in_and_a_fillet_at_the_mouth_are_part_of_the_hole() {
    // A lead-in of 20 degrees to the axis, and a fillet of 1 mm.
    let mut fillet: Vec<(f64, f64)> = (0..=24)
        .map(|k| (90.0 - 3.75 * f64::from(k)).to_radians())
        .map(|a| (D1 + 1.0 - a.cos(), TOP - 1.0 + a.sin()))
        .collect();
    fillet.push((D1, FOOT));
    for profile in [vec![(D1 + 0.5, TOP), (D1, TOP - 1.374), (D1, FOOT)], fillet] {
        let facets = part(&profile, false);
        let (before, dev) = judged(&facets, DRILL, FOOT, &[bore(DRILL, FOOT)]);
        assert!(before > 0);
        assert_eq!(dev.gouge_cells, 0, "{:?}", dev.max_gouge_at);
    }
}
