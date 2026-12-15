//! Pins of the plain Slot along a curved centerline (#2912): every cut
//! stays in the cutter-centre band, the lap reaches the band's edge, and
//! a narrow, tight or blended slot is refused by name.

use std::f64::consts::PI;

use super::*;
use crate::machining2d::slot_path::CenterPiece;

/// (0, 0) -> (10, 0), a quarter arc R 8 about (10, 8) to (18, 8), on to (18, 20).
fn hook() -> CenterPath {
    let pieces = vec![
        CenterPiece::Line { a: Point2::new(0.0, 0.0), b: Point2::new(10.0, 0.0) },
        CenterPiece::Arc { c: Point2::new(10.0, 8.0), r: 8.0, start: -PI / 2.0, sweep: PI / 2.0 },
        CenterPiece::Line { a: Point2::new(18.0, 8.0), b: Point2::new(18.0, 20.0) },
    ];
    let Ok(path) = CenterPath::new(pieces) else { panic!("a tangent chain") };
    path
}

fn params(width: f64) -> SlotParams {
    SlotParams {
        tool_diameter: 4.0,
        width,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: None,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 1.0,
        stepover: 1.5,
        feed: 500.0,
        plunge_feed: 200.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

fn off(p: Point2, pts: &[Point2]) -> f64 {
    pts.windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let l2 = dx * dx + dy * dy;
            let t = if l2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
            (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
        })
        .fold(f64::INFINITY, f64::min)
}

/// The farthest a cutting move's ends stand off the walk.
fn reach(path: &Toolpath, walk: &[Point2]) -> f64 {
    path.moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && m.to.z < 0.0 - 1e-9)
        .flat_map(|m| m.chords(1e-4))
        .flat_map(|(p, q)| [p, q])
        .map(|p| off(p, walk))
        .fold(0.0, f64::max)
}

#[test]
fn a_wide_curved_slot_stays_in_its_band_and_laps_its_edge() {
    let walk = hook().sample(1e-6);
    let Ok(tp) = slot_along(&hook(), &params(10.0)) else { panic!("a 10 mm slot on R 8") };
    // h = 10 / 2 - 2 = 3: the cutter centre stays within 3 mm of the walk
    // and reaches it (the lap rides the band's edge).
    let r = reach(&tp, &walk);
    assert!((r - 3.0).abs() < 1e-3, "reach {r}");
    // Two levels; every level cuts at its own depth.
    let zs: Vec<f64> = tp.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).collect();
    assert!(zs.iter().any(|z| (z + 1.0).abs() < 1e-9) && zs.iter().any(|z| (z + 2.0).abs() < 1e-9));
}

#[test]
fn a_full_width_curved_slot_rides_its_centerline() {
    let walk = hook().sample(1e-6);
    let Ok(tp) = slot_along(&hook(), &params(4.0)) else { panic!("a full-width slot") };
    assert!(reach(&tp, &walk) < 1e-6, "on the walk: {}", reach(&tp, &walk));
}

#[test]
fn a_narrow_a_tight_and_a_blended_curved_slot_are_refused_by_name() {
    let e = slot_along(&hook(), &params(3.0)).expect_err("narrower than the tool").to_string();
    assert!(e.contains("narrower than the tool") && e.contains("curved slot is 3.000 mm wide"), "{e}");
    let e = slot_along(&hook(), &params(17.0)).expect_err("R 8 under a 17 mm slot").to_string();
    assert!(e.contains("bends at a radius of 8.000 mm"), "{e}");
    let mut p = params(10.0);
    p.blend_turns = true;
    let e = slot_along(&hook(), &p).expect_err("blend turns").to_string();
    assert!(e.contains("arc turns at the row ends are not offered on a curved centerline"), "{e}");
}

#[test]
fn a_ramped_entry_is_proved_against_the_band() {
    let mut p = params(10.0);
    p.entry = Entry3D::Ramp;
    let walk = hook().sample(1e-6);
    match slot_along(&hook(), &p) {
        Ok(tp) => assert!(reach(&tp, &walk) < 3.0 + 1e-3, "the ramp stays in the band: {}", reach(&tp, &walk)),
        Err(e) => panic!("a ramp in a 10 mm curved slot: {e}"),
    }
}
