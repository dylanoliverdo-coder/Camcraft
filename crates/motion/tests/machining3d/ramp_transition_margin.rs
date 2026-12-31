//! #9382: a Ramp level transition of the 3D ladder starts its zig-zag on the
//! floor of the level above. The rapid to it stops at the plunge height over
//! that floor (or at the travel plane, if that is lower), and a feed takes the
//! rest, as every other descent of the ladder does since #3671.
//!
//! Provenance: clean-room regression test over `machining3d::pocket3d` and
//! `verify`; no vendor material consulted.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::PocketStrategy;
use camcraft_motion::machining3d::{Entry3D, Pocket3DParams, pocket3d};
use camcraft_motion::plunge_law::{Solid, first_solid_plunge};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, crossed_pairs, verify};

const PLUNGE_HEIGHT: f64 = 2.0;

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| Point3::new([min[0], max[0]][i & 1], [min[1], max[1]][(i >> 1) & 1], [min[2], max[2]][(i >> 2) & 1]);
    let quad = |a: usize, b: usize, c: usize, d: usize| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)].concat()
}

fn rect(hx: f64, hy: f64) -> Region {
    let pts = [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)].map(|(x, y)| Point2::new(x, y)).to_vec();
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

fn tool(radius: f64) -> ToolGeom {
    ToolGeom { radius, nose_radius: 0.0, flute_len: 30.0, shank_radius: radius, shank_len: 40.0, holder_radius: 20.0, holder_len: 60.0 }
}

/// Each rapid that goes down below `travel`: where it stops, and the lowest
/// floor that a feed reached before it.
fn low_rapids(t: &Toolpath, travel: f64) -> Vec<(f64, f64)> {
    let mut floor = f64::INFINITY;
    let mut out = Vec::new();
    for m in &t.moves {
        match m.kind {
            MoveKind::Rapid if m.to.z < m.from.z && floor.is_finite() => out.push((m.to.z, floor)),
            MoveKind::Rapid => {}
            _ => floor = floor.min(m.to.z),
        }
    }
    out.retain(|(z, _)| *z < travel - 1e-9);
    out
}

fn job(level: Link) -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 8.0,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        top_z: 0.0,
        bottom_z: -10.0,
        stepdown: 2.5,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        retract_z: Some(2.0),
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        links: Links { transition: Some(Entry3D::Ramp), ramp_angle: 5.0, level, ..Links::ROUGH3D },
    }
}

/// The job of `level_links::the_3d_ladder_takes_the_same_choices`.
#[test]
fn a_ramp_transition_does_not_rapid_to_the_floor_of_the_level_above() {
    let part = box_facets([-20.0, -20.0, -20.0], [20.0, 20.0, -10.0]);
    let region = rect(20.0, 20.0);
    for level in [Link::Clearance, Link::Retract, Link::KeepDown] {
        let p = job(level);
        assert_eq!(p.links.approach.plunge_height, PLUNGE_HEIGHT);
        let t = pocket3d(&part, &region, &p).expect("3D pocket");
        let low = low_rapids(&t, 2.0);
        if level != Link::KeepDown {
            assert_eq!(low.len(), 3, "{level:?}: one rapid down to each lower level: {low:?}");
        }
        for (z, floor) in &low {
            assert!(*z >= floor + PLUNGE_HEIGHT - 1e-6, "{level:?}: a rapid stops at Z {z:.3} over the floor {floor:.3}");
        }
        let tan = 5.0_f64.to_radians().tan();
        let ramps: Vec<_> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z < m.from.z - 1e-9).collect();
        assert!(ramps.len() >= 3, "{level:?}: each lower level is ramped to");
        for m in ramps {
            assert!(m.from.z - m.to.z <= (m.to.x - m.from.x).hypot(m.to.y - m.from.y) * tan + 1e-9, "{level:?}: {m:?}");
        }
        assert!(crossed_pairs(&t, 0.01).is_empty(), "{level:?}: crossings");
        let g = tool(4.0);
        let cx = VerifyContext { region: &region, model: Some(&part), tool: &g, stock_top_z: 0.0, clearance_z: 5.0, gouge_tol: 0.01, z_tol: 1e-6, mode: Mode::Area, ..VerifyContext::default() };
        assert_eq!(verify(&t, &cx), Vec::new(), "{level:?}: {:?}", t.notes);
    }
}

/// The stepped pocket of `interlevel_descent`: the entry moves from level to
/// level, and the stepdown (0.7 mm) is under the plunge height.
#[test]
fn a_ramp_transition_onto_a_moved_start_keeps_the_margin_and_dives_into_no_stock() {
    let mut part = box_facets([-7.2, -5.2, 0.0], [7.2, 5.2, 4.0]);
    part.extend(box_facets([5.6, -5.2, 4.0], [7.2, 5.2, 8.0]));
    part.extend(box_facets([-7.2, -5.2, 4.0], [-5.8, 5.2, 6.6]));
    let region = rect(7.2, 5.2);
    let mut read = 0;
    for center_cutting in [true, false] {
        for strategy in [PocketStrategy::Waterline, PocketStrategy::OffsetRings, PocketStrategy::Adaptive] {
            for level in [Link::Clearance, Link::Retract, Link::KeepDown] {
                let approach = Approach { helix_angle: 3.0, helix_pitch: 0.4, ramp_angle: 3.0, center_cutting, ..Approach::DEFAULT };
                let p = Pocket3DParams {
                    tool_diameter: 6.35,
                    stepover: 0.6,
                    stock_to_leave: 0.15,
                    clearance_z: 22.0,
                    top_z: 12.0,
                    bottom_z: 4.0,
                    stepdown: 0.7,
                    strategy,
                    retract_z: Some(17.0),
                    entry: Entry3D::Helix,
                    helix_radius: 1.27,
                    optimal_load: 0.15,
                    links: Links { transition: Some(Entry3D::Ramp), ramp_angle: 5.0, level, approach, ..Links::ROUGH3D },
                    ..job(level)
                };
                let who = format!("center cutting {center_cutting}, {strategy:?}, {level:?}");
                let t = pocket3d(&part, &region, &p).unwrap_or_else(|e| panic!("{who}: {e}"));
                let low = low_rapids(&t, 17.0);
                read += low.len();
                for (z, floor) in &low {
                    assert!(*z >= floor + PLUNGE_HEIGHT - 1e-6, "{who}: a rapid stops at Z {z:.3} over the floor {floor:.3}");
                }
                assert!(crossed_pairs(&t, 0.01).is_empty(), "{who}: crossings");
                let g = tool(3.175);
                let cx = VerifyContext { region: &region, stock: Some(&region), model: Some(&part), tool: &g, stock_top_z: 12.0, clearance_z: 22.0, plunge_stepdown: Some(0.7), gouge_tol: 0.01, z_tol: 1e-6, mode: Mode::Area, ..VerifyContext::default() };
                let blocking: Vec<_> = verify(&t, &cx).into_iter().filter(|w| w.blocks_post()).collect();
                assert!(blocking.is_empty(), "{who}: {blocking:?}");
                if !center_cutting {
                    assert_eq!(first_solid_plunge(&t, 3.175, &Solid { top: 12.0, footprint: Some(&region) }), None, "{who}");
                }
            }
        }
    }
    assert!(read > 0, "no rapid down was read");
}
