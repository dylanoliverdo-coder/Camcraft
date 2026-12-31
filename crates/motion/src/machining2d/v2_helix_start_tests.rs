//! #8896: the helix of a V2 2D Pocket and a V2 2D Offset level starts at or
//! under the clearance plane, and a helix that starts there already does not
//! change.

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Loop, Point2, Region};
use crate::links::{Link, Links};
use crate::machining2d::corner_relief::CornerRelief;
use crate::machining2d::face::GenError;
use crate::machining2d::offset_v2::offset_v2;
use crate::machining2d::pocket::PocketParams;
use crate::machining2d::pocket_strategy::PocketStrategy;
use crate::machining2d::pocket_v2::pocket_v2;
use camcraft_pathkernel::entry::EntryKind;
use std::f64::consts::TAU;

/// Two levels in a round wall of R25 with a tool of `dia` and the plane
/// `clearance` over the top at Z0.
fn params(dia: f64, clearance: f64, ramp: f64, link: Link) -> PocketParams {
    PocketParams {
        tool_diameter: dia,
        stepover: dia / 3.0,
        stock_to_leave: 0.0,
        clearance_z: clearance,
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        retract_z: Some(clearance.min(0.2)),
        entry: Entry3D::Helix,
        helix_radius: dia / 4.0,
        optimal_load: 0.1,
        blend_turns: false,
        blend_radius: None,
        links: Links { ramp_angle: ramp, level: link, pass: link, ..Links::PLANAR },
    }
}

fn wall() -> Region {
    let pts = (0..256).map(|i| f64::from(i) * TAU / 256.0).map(|a| Point2::new(25.0 * a.cos(), 25.0 * a.sin())).collect();
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

/// The moves down of each helix.
fn helical(path: &Toolpath) -> Vec<&Move> {
    path.moves.iter().filter(|m| m.arc.is_some() && m.to.z < m.from.z - 1e-9).collect()
}

fn highest(path: &Toolpath) -> f64 {
    path.moves.iter().flat_map(|m| [m.from.z, m.to.z]).fold(f64::NEG_INFINITY, f64::max)
}

type Plan = fn(&PocketParams, &Region, &CornerRelief) -> Result<Toolpath, GenError>;

const CLEARANCES: [f64; 3] = [0.0, 0.3, 1.0];
const RAMPS: [f64; 4] = [2.0, 3.0, 10.0, 30.0];

/// Each of `clearances` and `ramps` with the tool `dia`, the links `link`
/// and the planner `plan`.
fn sweep(dia: f64, link: Link, plan: Plan, clearances: &[f64], ramps: &[f64]) {
    for &clearance in clearances {
        for &ramp in ramps {
            let row = format!("D{dia} clearance {clearance} ramp {ramp} {link:?}");
            let path = plan(&params(dia, clearance, ramp, link), &wall(), &CornerRelief::default()).unwrap_or_else(|e| panic!("{row}: {e}"));
            assert!(highest(&path) <= clearance + 1e-9, "{row}: a move at Z{}", highest(&path));
            let down = helical(&path);
            assert!(!down.is_empty(), "{row}: a helix enters");
            let mut flattest = ramp;
            for m in down {
                let deg = descent(m);
                assert!(deg <= ramp + 0.01, "{row}: {deg} deg");
                flattest = flattest.min(deg);
            }
            // A helix that is flatter than the typed angle is said, with its angle.
            let said: Vec<f64> = path.notes.iter().filter_map(|n| said_angle(n)).collect();
            if flattest < ramp - 0.01 {
                assert!(said.len() == 1 && (said[0] - flattest).abs() < 0.01, "{row}: {flattest} deg, {:?}", path.notes);
            }
            // Each level is cut, as before.
            for z in [-2.0, -4.0] {
                let on = |v: f64| (v - z).abs() < 1e-9;
                assert!(path.moves.iter().any(|m| m.kind == MoveKind::Feed && on(m.from.z) && on(m.to.z)), "{row}: no cut at Z{z}");
            }
        }
    }
}

/// The angle that the note of a lowered helix gives; none for another note.
fn said_angle(note: &str) -> Option<f64> {
    note.split_once("the entry helix goes down at less than")?.1.split_once("down to ")?.1.split_once(" degrees")?.0.parse().ok()
}

/// The descent angle (degrees) of the helical arc `m`.
fn descent(m: &Move) -> f64 {
    let arc = m.arc.as_ref().expect("an arc");
    let at = |p: crate::geometry::Point3| (p.y - arc.center.y).atan2(p.x - arc.center.x);
    let turn = if arc.ccw { at(m.to) - at(m.from) } else { at(m.from) - at(m.to) }.rem_euclid(TAU);
    // An arc that ends over its start is a whole turn.
    let sweep = if !(1e-6..=TAU - 1e-6).contains(&turn) { TAU } else { turn };
    let r = (m.from.x - arc.center.x).hypot(m.from.y - arc.center.y);
    ((m.from.z - m.to.z) / (r * sweep)).atan().to_degrees()
}

#[test]
fn a_small_tool_with_clearance_links_stays_under_the_plane() {
    sweep(3.0, Link::Clearance, pocket_v2, &CLEARANCES, &RAMPS);
}

#[test]
fn a_small_tool_with_retract_links_stays_under_the_plane() {
    sweep(3.0, Link::Retract, pocket_v2, &CLEARANCES, &RAMPS);
}

#[test]
fn a_path_says_the_typed_angle_and_the_flattest_one() {
    let plan = |f: Plan, clearance: f64| f(&params(6.0, clearance, 10.0, Link::Clearance), &wall(), &CornerRelief::default()).expect("path").notes;
    let of = |notes: Vec<String>| notes.into_iter().filter(|n| said_angle(n).is_some()).collect::<Vec<_>>();
    let text = "the entry helix goes down at less than the ramp angle of 10.00 degrees, down to 7.55 degrees: so it starts at or under the clearance plane";
    assert_eq!(of(plan(pocket_v2, 1.0)), [format!("V2 pocket: {text}")]);
    assert_eq!(of(plan(offset_v2, 1.0)), [format!("V2 2D Offset: {text}")]);
    assert!(of(plan(pocket_v2, 5.0)).is_empty(), "a helix at the typed angle has no such note");
}

/// One row for each test: the proof of a keep-down link takes seconds here.
/// At this clearance the way down to the next level has a rapid of a rounding
/// step in it, so the link between two levels is a hop at the clearance plane
/// ("Open" in `docs/decisions/7796-v2-pocket-links.md`). The rows at a
/// clearance of 1.0 have the link at depth.
#[test]
fn a_small_tool_with_keep_down_links_stays_under_a_plane_at_0_3() {
    sweep(3.0, Link::KeepDown, pocket_v2, &[0.3], &[3.0]);
}

#[test]
fn a_small_tool_with_keep_down_links_stays_under_a_plane_at_1() {
    sweep(3.0, Link::KeepDown, pocket_v2, &[1.0], &[30.0]);
}

#[test]
fn a_large_tool_with_clearance_links_stays_under_the_plane() {
    sweep(6.0, Link::Clearance, pocket_v2, &CLEARANCES, &RAMPS);
}

#[test]
fn a_large_tool_with_retract_links_stays_under_the_plane() {
    sweep(6.0, Link::Retract, pocket_v2, &CLEARANCES, &RAMPS);
}

/// One row for each test: the proof of a keep-down link takes seconds here.
#[test]
fn a_large_tool_with_keep_down_links_stays_under_a_plane_at_0_3() {
    sweep(6.0, Link::KeepDown, pocket_v2, &[0.3], &[3.0]);
}

#[test]
fn a_large_tool_with_keep_down_links_stays_under_a_plane_at_1() {
    sweep(6.0, Link::KeepDown, pocket_v2, &[1.0], &[10.0]);
}

#[test]
fn an_offset_stays_under_the_plane() {
    sweep(6.0, Link::Clearance, offset_v2, &CLEARANCES, &RAMPS);
}

fn choice(angle: f64, r: f64) -> EntryChoice {
    EntryChoice::new(EntryKind::Helix, 0.0, vec![]).expect("choice").with_material(MaterialChoice::new(angle, Some(r)).expect("material"))
}

/// The start of the kernel's helix of `c` over its floor.
fn start_of(c: &EntryChoice, over: f64) -> (f64, u32) {
    use camcraft_pathkernel::entry::ExactHelix;
    let m = c.material();
    let h = ExactHelix::new(Point2::new(0.0, 0.0), m.helix_radius().expect("radius"), m.angle(), 0.0, over, 0.0, true).expect("helix");
    (h.start_depth(), h.half_turns())
}

#[test]
fn a_helix_that_starts_under_the_plane_keeps_its_choice_to_the_bit() {
    let mut kept = 0;
    for angle in [0.5, 2.0, 3.0, 10.0] {
        for r in [0.75, 1.5, 3.0] {
            for depth in [0.5, 2.0, 10.0, 37.3] {
                let c = choice(angle, r);
                let heights = Heights::new(depth, 0.5, depth + 5.0).expect("heights");
                assert!(start_of(&c, heights.start()).0 <= heights.retract(), "the row is under the plane");
                assert_eq!(under_clearance(&c, heights).expect("choice"), c, "{angle} {r} {depth}");
                kept += 1;
            }
        }
    }
    assert_eq!(kept, 48);
}

/// A height of a whole number of half turns, and the numbers next to it: the
/// count of the kernel stays, and the start is on the plane.
#[test]
fn a_fit_at_a_half_turn_boundary_keeps_the_count() {
    let mut fits = 0;
    for angle in [0.5, 3.0, 10.0, 45.0] {
        for r in [0.75, 1.5, 3.0] {
            let half = PI * r * f64::to_radians(angle).tan();
            for k in [1.0, 2.0, 3.0, 17.0, 400.0] {
                let whole: f64 = k * half;
                for depth in [whole.next_down(), whole, whole.next_up()] {
                    let row = format!("{angle} {r} {k} {depth}");
                    let c = choice(angle, r);
                    let heights = Heights::new(depth, 0.0, depth).expect("heights");
                    let (was, n) = start_of(&c, heights.start());
                    let fit = under_clearance(&c, heights).expect("choice");
                    let (now, m) = start_of(&fit, heights.start());
                    assert_eq!(n, m, "{row}");
                    // `FIT` raises the start by a part of the depth: 2e-9 mm at 1.9 m.
                    assert!(now >= depth - 1e-9 && now <= depth + ON_PLANE + 2.0 * FIT * depth, "{row}: {now}");
                    assert!(fit.material().angle() <= angle, "{row}: never steeper");
                    if was <= depth + ON_PLANE {
                        assert_eq!(fit, c, "{row}: no fit is needed");
                    } else {
                        fits += 1;
                    }
                }
            }
        }
    }
    assert!(fits >= 50, "{fits} of 180 rows need one more half turn");
}

/// The plane at the start of the typed helix, and a little over and under it.
#[test]
fn the_clearance_threshold_preserves_or_fits_the_choice() {
    for (angle, r) in [(3.0, 1.5), (10.0, 0.75), (30.0, 3.0)] {
        let c = choice(angle, r);
        let (start, _) = start_of(&c, 10.3);
        assert!(start > 10.3 + 1e-3, "the row starts over the height asked: {start}");
        for (plane, kept) in [(start + 1e-6, true), (start, true), (start - 0.5 * ON_PLANE, true), (start - 2.0 * ON_PLANE, false), (start - 1e-6, false)] {
            let fit = under_clearance(&c, Heights::new(10.0, 0.3, plane).expect("heights")).expect("choice");
            assert_eq!(fit == c, kept, "{angle} {r}: the plane {:e} from the start", plane - start);
            assert!(start_of(&fit, 10.3).0 <= plane + ON_PLANE, "{angle} {r} {plane}");
        }
    }
}

#[test]
fn a_fitted_helix_keeps_its_count_of_half_turns_and_starts_on_the_height_asked() {
    let mut fits = 0;
    for angle in [0.5, 2.0, 3.0, 10.0, 45.0, 80.0] {
        for r in [0.75, 1.5, 3.0] {
            for depth in [0.5, 2.0, 10.0, 37.3] {
                for air in [0.0, 0.3, 0.5] {
                    let c = choice(angle, r);
                    let heights = Heights::new(depth, air, depth + air).expect("heights");
                    let (was, n) = start_of(&c, heights.start());
                    let fit = under_clearance(&c, heights).expect("choice");
                    let (now, m) = start_of(&fit, heights.start());
                    assert_eq!(n, m, "{angle} {r} {depth} {air}");
                    assert!((now - heights.start()).abs() < 1e-9, "{now} for {}", heights.start());
                    assert!(fit.material().angle() <= angle, "never steeper");
                    fits += usize::from(was > heights.retract() + ON_PLANE);
                }
            }
        }
    }
    assert!(fits > 200, "{fits} of 216 rows start above the plane at the typed angle");
}
