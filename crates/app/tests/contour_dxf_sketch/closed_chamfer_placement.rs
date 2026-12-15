//! Placed and selected closed sketch chamfer controls (#4649).
//! Gate map: covers app::commands (move_sketch, set_wcs, operation::geometry),
//! app::operation (chamfer_sketch, contour_sketch_pick, wcs_yaw), app::posting.
//! Provenance: synthetic DXF rectangles and circles with rigid XY transforms.

use super::*;
use super::cases::{fixture, generate, post};
use camcraft_app::commands::{MoveSketch, SetOperationGeometry, SetWcsOrigin};
use camcraft_app::geometry::{Point3, quat_from_euler};

fn offset_params(side: Side, climb: bool) -> OpParams {
    let mut params = chamfer_params();
    if let OpParams::Chamfer2D { side: s, climb: c, minimum_cone_radius, .. } = &mut params {
        *s = side;
        *c = climb;
        *minimum_cone_radius = 0.6;
    }
    params
}

fn nested_dxf() -> String {
    rectangle_dxf().replace("0\nENDSEC\n0\nEOF\n",
        "0\nCIRCLE\n8\nhole\n10\n0\n20\n0\n40\n5\n0\nENDSEC\n0\nEOF\n")
}

fn chain_pick(world: &World, profile: &str, layer: &str) -> GeoSel {
    let (_, sk) = sketch::find(world, profile).expect("profile");
    let chain = sk.data.chains().by_layer(layer)[0].id();
    GeoSel { entity: profile.into(), feature: FeatureSel::SketchChain(chain) }
}

fn select(world: &World, history: &mut History, picks: Vec<GeoSel>) {
    run(world, history, SetOperationGeometry::new(world, "Break", picks), "pick chains");
}

fn assert_placed_rectangle(path: &camcraft_app::cl::Toolpath, x: f64, y: f64, angle: f64) {
    // Region booleans quantize XY to 1e-6 mm. Allow both rigid-frame
    // round trips; this is still 1000 times below the path tolerance.
    const EPS: f64 = 1e-5;
    let (s, c) = angle.to_radians().sin_cos();
    let mut corners = [false; 4];
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    assert!(!feeds.is_empty());
    for motion in feeds {
        assert!(motion.arc.is_none(), "placed straight edges stay straight");
        for point in [motion.from, motion.to] {
            let dx = point.x - x;
            let dy = point.y - y;
            let (px, py) = (c * dx + s * dy, -s * dx + c * dy);
            assert!((point.z - 9.5).abs() < 1e-8, "ride Z: {point:?}");
            assert!((px.abs() - 20.0).abs() < EPS || (py.abs() - 15.0).abs() < EPS,
                "feed left the placed rectangle: {point:?} -> ({px}, {py})");
            assert!(px.abs() <= 20.0 + EPS && py.abs() <= 15.0 + EPS);
            for (index, (cx, cy)) in [(-20.0, -15.0), (20.0, -15.0), (20.0, 15.0), (-20.0, 15.0)].into_iter().enumerate() {
                corners[index] |= (px - cx).abs() < EPS && (py - cy).abs() < EPS;
            }
        }
    }
    assert!(corners.into_iter().all(|seen| seen), "every transformed corner is cut");
}

#[test]
fn closed_chamfer_moved_and_turned_profiles_follow_their_placement() {
    for angle in [0.0, 90.0] {
        let (dir, world, mut history) = fixture(&format!("closed-chamfer-place-{angle}"), rectangle_dxf(), chamfer_params());
        run(&world, &mut history, MoveSketch::new(&world, "rim", 8.0, 4.0, angle), "place profile");
        let path = generate(&world, &mut history);
        assert_placed_rectangle(&path, 8.0, 4.0, angle);
        assert!(!post(&world).is_empty());
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn closed_chamfer_yawed_work_offset_preserves_setup_coordinates() {
    let (dir, world, mut history) = fixture("closed-chamfer-wcs-yaw", rectangle_dxf(), chamfer_params());
    run(&world, &mut history, MoveSketch::new(&world, "rim", 2.0, 1.0, 23.0), "place profile");
    let location = Location {
        pos: Point3::new(3.0, -2.0, 0.0),
        rot: quat_from_euler(0.0, 0.0, 37f64.to_radians()),
    };
    run(&world, &mut history, SetWcsOrigin::new(&world, location), "yaw work offset");
    let path = generate(&world, &mut history);
    assert_placed_rectangle(&path, 2.0, 1.0, 23.0);
    assert!(!post(&world).is_empty());
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn closed_chamfer_picked_hole_without_parent_keeps_inside_side_and_direction() {
    for climb in [false, true] {
        let (dir, world, mut history) = fixture(&format!("closed-chamfer-hole-only-{climb}"), &nested_dxf(), offset_params(Side::Auto, climb));
        select(&world, &mut history, vec![chain_pick(&world, "rim", "hole")]);
        let path = generate(&world, &mut history);
        assert_eq!(path.breaks.len(), 1, "unpicked outer rim is absent");
        assert!(path.notes.iter().any(|note| note.contains("0 outside, 1 inside")), "{:?}", path.notes);
        let arcs: Vec<_> = path.moves.iter().filter_map(|m| m.arc.map(|arc| (m, arc))).collect();
        assert!(!arcs.is_empty());
        for (motion, arc) in arcs {
            assert!(arc.center.x.hypot(arc.center.y) < 0.01);
            assert!((arc.radius_sweep(motion.from, motion.to).0 - 4.4).abs() < 0.01, "inside tip ride R5 - 0.6");
            assert_eq!(arc.ccw, climb, "inside climb is CCW, conventional is CW");
        }
        assert!(!post(&world).is_empty());
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

fn circle_dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nCIRCLE\n8\nrim\n10\n0\n20\n0\n40\n4\n0\nENDSEC\n0\nEOF\n"
}

fn separated_profiles(side: Side) {
    let (dir, world, mut history) = fixture(&format!("closed-chamfer-profiles-{side:?}"), circle_dxf(), offset_params(side, true));
    let other = write_dxf(&dir, "other.dxf", circle_dxf());
    run(&world, &mut history, ImportDxf::new(&world, None, &other, &DxfOptions::default()), "second profile");
    for (name, x) in [("rim", -8.0), ("other", 8.0)] {
        run(&world, &mut history, MoveSketch::new(&world, name, x, 0.0, 0.0), "separate profiles");
    }
    select(&world, &mut history, vec![chain_pick(&world, "rim", "rim"), chain_pick(&world, "other", "rim")]);
    let path = generate(&world, &mut history);
    assert_eq!(path.breaks.len(), 2);
    let inside = side == Side::Inside;
    let count = if inside { "0 outside, 2 inside" } else { "2 outside, 0 inside" };
    assert!(path.notes.iter().any(|note| note.contains(count)), "{:?}", path.notes);
    for center in [-8.0, 8.0] {
        let arcs: Vec<_> = path.moves.iter().filter_map(|m| m.arc.map(|arc| (m, arc)))
            .filter(|(_, arc)| (arc.center.x - center).abs() < 0.01).collect();
        assert!(!arcs.is_empty(), "profile at {center} is cut");
        for (motion, arc) in arcs {
            assert!(arc.center.y.abs() < 0.01);
            let expected = if inside { 3.4 } else { 4.6 };
            assert!((arc.radius_sweep(motion.from, motion.to).0 - expected).abs() < 0.01);
            assert_eq!(arc.ccw, inside);
        }
    }
    assert!(!post(&world).is_empty());
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn closed_chamfer_auto_multiple_profiles_keeps_each_outer_side() {
    separated_profiles(Side::Auto);
}

#[test]
fn closed_chamfer_inside_neighbors_keep_separate_inward_rides() {
    separated_profiles(Side::Inside);
}

#[test]
fn closed_chamfer_partial_profile_pick_with_tip_offset_omits_unpicked_hole() {
    let (dir, world, mut history) = fixture("closed-chamfer-partial-offset", &nested_dxf(), offset_params(Side::Auto, true));
    select(&world, &mut history, vec![chain_pick(&world, "rim", "rim")]);
    let path = generate(&world, &mut history);
    assert_eq!(path.breaks.len(), 1);
    assert!(path.notes.iter().any(|note| note.contains("1 outside, 0 inside")), "{:?}", path.notes);
    let points: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed)
        .flat_map(|m| [m.from, m.to]).collect();
    assert!(!points.is_empty());
    assert!(points.iter().all(|p| p.x.abs() >= 20.0 - 0.01 || p.y.abs() >= 15.0 - 0.01), "no unpicked hole feed");
    for (axis, expected) in [(0, 20.6), (1, 15.6)] {
        let extreme = points.iter().map(|p| if axis == 0 { p.x.abs() } else { p.y.abs() }).fold(0.0, f64::max);
        assert!((extreme - expected).abs() < 0.01, "outside tip offset: {extreme} != {expected}");
    }
    assert!(!post(&world).is_empty());
    std::fs::remove_dir_all(dir).expect("remove fixture");
}
