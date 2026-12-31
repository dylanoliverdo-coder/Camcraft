//! #9590: a low rapid passes the sharp corner of a leaning, turned block in
//! metal, between the stations and rim samples of law (d).
//! Provenance: our own synthetic 60 mm cube fixture; the job of the issue.

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Region};
use crate::geometry::cube;
use crate::verify::probe::Cutter;
use crate::verify::{Mode, ToolGeom, Warning, verify};

/// A 60 mm cube turned 45 degrees about X and then 45 degrees about Z.
fn leaning_turned_cube() -> Vec<Triangle> {
    let raw = cube(Point3::new(-30.0, -30.0, -30.0), Point3::new(30.0, 30.0, 30.0));
    let (sx, cx) = 45.0_f64.to_radians().sin_cos();
    let (sz, cz) = 45.0_f64.to_radians().sin_cos();
    let rot = |p: Point3| {
        let (x1, y1, z1) = (p.x, p.y * cx - p.z * sx, p.y * sx + p.z * cx);
        Point3::new(x1 * cz - y1 * sz, x1 * sz + y1 * cz, z1)
    };
    raw.facets.iter().map(|t| Triangle::new(rot(t.a), rot(t.b), rot(t.c))).collect()
}

/// The corner farthest in +Y and the top Z of `facets`.
fn corner_and_top(facets: &[Triangle]) -> (Point3, f64) {
    let pts = || facets.iter().flat_map(|t| [t.a, t.b, t.c]);
    let corner = pts().max_by(|a, b| a.y.total_cmp(&b.y)).expect("a corner");
    let top = pts().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
    (corner, top)
}

/// A small sliced outline inside the block, missing the sharp corner past it.
fn inner_outline(corner: Point3) -> Region {
    let y = corner.y - 3.0;
    Region::new(vec![
        Loop::new(vec![Point2::new(-10.0, -10.0), Point2::new(10.0, -10.0), Point2::new(10.0, y), Point2::new(-10.0, y)])
            .expect("loop"),
    ])
    .expect("region")
}

fn tool_geom(dia: f64) -> ToolGeom {
    let r = dia * 0.5;
    ToolGeom { radius: r, nose_radius: 0.0, flute_len: 40.0, shank_radius: r, shank_len: 30.0, holder_radius: r, holder_len: 30.0 }
}

fn judged(moves: Vec<Move>, facets: &[Triangle], outline: &Region, top: f64, dia: f64, cutter: Option<Cutter>) -> Vec<Warning> {
    let tool = tool_geom(dia);
    let cx = VerifyContext {
        region: outline,
        stock: Some(outline),
        stock_facets: Some(facets),
        tool: &tool,
        cutter,
        mode: Mode::Area,
        stock_top_z: top,
        clearance_z: 100.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..VerifyContext::default()
    };
    verify(&Toolpath { moves, ..Toolpath::default() }, &cx)
        .into_iter()
        .filter(|w| matches!(w, Warning::RapidInStock { .. }))
        .collect()
}

fn drill_cutter(dia: f64) -> Cutter {
    Cutter { tip_angle: 118.0, ..Cutter::flat(&tool_geom(dia)) }
}

#[test]
fn low_rapid_past_sharp_corner_is_held_across_tools_depths_and_stations() {
    let block = leaning_turned_cube();
    let (corner, top) = corner_and_top(&block);
    let outline = inner_outline(corner);
    let z = corner.z - 20.0;
    for dia in [6.0, 20.0, 50.0] {
        let r = dia * 0.5;
        let cutter = Some(drill_cutter(dia));
        for deep in [0.05, 0.15, 0.3, 0.5, 1.5] {
            let y = corner.y + r - deep;
            for shift in [0.0, 0.37, 1.13, 2.41, 4.19, 6.73] {
                let m = Move::new(MoveKind::Rapid, Point3::new(-80.0 + shift, y, z), Point3::new(80.0 + shift, y, z), None);
                assert_eq!(
                    judged(vec![m], &block, &outline, top, dia, cutter),
                    vec![Warning::RapidInStock { at: 0 }],
                    "dia {dia}, deep {deep}, shift {shift}"
                );
            }
        }
        // 0.1 mm clear of the corner must post.
        let y_clear = corner.y + r + 0.1;
        let m_clear = Move::new(MoveKind::Rapid, Point3::new(-80.0, y_clear, z), Point3::new(80.0, y_clear, z), None);
        assert_eq!(judged(vec![m_clear], &block, &outline, top, dia, cutter), vec![], "dia {dia}, 0.1 mm clear");
    }
}

#[test]
fn hop_over_corner_in_channel_or_under_drill_point_stays_clear() {
    let block = leaning_turned_cube();
    let (corner, top) = corner_and_top(&block);
    let outline = inner_outline(corner);

    // Over the corner: at 0.5 mm past the corner in Y, the metal ends well under corner.z + 2.0.
    let y_over = corner.y + 10.0 - 0.5;
    let m_over = Move::new(MoveKind::Rapid, Point3::new(-80.0, y_over, corner.z + 2.0), Point3::new(80.0, y_over, corner.z + 2.0), None);
    assert_eq!(judged(vec![m_over], &block, &outline, top, 20.0, None), vec![], "over the corner");

    // In a channel that an earlier cut of the same operation opened.
    let z = corner.z - 20.0;
    let y_cut = corner.y + 10.0 - 1.0;
    let cut = Move::new(MoveKind::Feed, Point3::new(-80.0, y_cut, z), Point3::new(80.0, y_cut, z), Some(500.0));
    let hop = Move::new(MoveKind::Rapid, Point3::new(-80.0, y_cut, z), Point3::new(80.0, y_cut, z), None);
    assert_eq!(judged(vec![cut, hop], &block, &outline, top, 20.0, None), vec![], "in its own channel");

    // 20 mm drill with tip only 2 mm under the corner: its 118-degree point lifts ~6 mm at the rim, clear of the corner.
    let y_drill = corner.y + 10.0 - 0.5;
    let m_drill = Move::new(MoveKind::Rapid, Point3::new(-80.0, y_drill, corner.z - 2.0), Point3::new(80.0, y_drill, corner.z - 2.0), None);
    assert_eq!(judged(vec![m_drill], &block, &outline, top, 20.0, Some(drill_cutter(20.0))), vec![], "20 mm drill point clears corner");
}

/// Inside the 2D sliced outline, a hair-thin chordal seam (~0.005 mm gap between
/// two parallel cuts) is acquitted by `rapids_capsule`'s slack and must not be
/// re-convicted by `SlicedStock::uncut_in_capsule`.
#[test]
fn chordal_seam_inside_outline_stays_clear_while_corner_outside_is_held() {
    let block = leaning_turned_cube();
    let (corner, top) = corner_and_top(&block);
    let outline = inner_outline(corner);
    let z = -10.0;
    // Two 6 mm (r = 3.0) cuts along X at Y = -2.8125 and Y = +3.1925 leave a
    // 0.005 mm seam at Y = 0.19 (halfway between the center and ring 1 at d/8)
    // inside `outline`, acquitted by `rapids_capsule`'s `gouge_tol = 0.01` slack.
    let cut_a = Move::new(MoveKind::Feed, Point3::new(-9.0, -2.8125, z), Point3::new(9.0, -2.8125, z), Some(500.0));
    let cut_b = Move::new(MoveKind::Feed, Point3::new(-9.0, 3.1925, z), Point3::new(9.0, 3.1925, z), Some(500.0));
    // A rapid along Y = 0 inside the cleared pocket stays wholly inside `outline`.
    let rapid = Move::new(MoveKind::Rapid, Point3::new(-6.0, 0.0, z), Point3::new(6.0, 0.0, z), None);
    assert_eq!(judged(vec![cut_a, cut_b, rapid], &block, &outline, top, 6.0, None), vec![], "seam inside outline stays clear");

    // The same fixture still holds a sharp corner outside `outline`.
    let y_corner = corner.y + 3.0 - 0.05;
    let m_hit = Move::new(MoveKind::Rapid, Point3::new(-80.0 + 2.41, y_corner, corner.z - 20.0), Point3::new(80.0 + 2.41, y_corner, corner.z - 20.0), None);
    assert_eq!(
        judged(vec![m_hit], &block, &outline, top, 6.0, None),
        vec![Warning::RapidInStock { at: 0 }],
        "corner outside outline still held"
    );
}

/// A vertical rapid down (`a == b`, finite `below`) catches a sharp corner
/// sitting halfway between two rim samples of a 50 mm tool, and stays clear
/// when its Z span stops above the corner or stays below the overhang.
#[test]
fn vertical_rapid_down_catches_corner_between_rim_samples_and_clears_above_or_below() {
    let block = leaning_turned_cube();
    let (corner, top) = corner_and_top(&block);
    let outline = inner_outline(corner);
    // Halfway between rim sample 12 (270 deg) and 13 (292.5 deg) of a 50 mm tool:
    // chord bulge is 0.48 mm > 0.2 mm incursion, so `samples(a)` alone misses it.
    let (s, c) = 11.25_f64.to_radians().sin_cos();
    let reach = 25.0 - 0.2;
    let (x, y) = (corner.x - reach * s, corner.y + reach * c);

    let hit = Move::new(MoveKind::Rapid, Point3::new(x, y, 100.0), Point3::new(x, y, corner.z - 20.0), None);
    assert_eq!(
        judged(vec![hit], &block, &outline, top, 50.0, None),
        vec![Warning::RapidInStock { at: 0 }],
        "vertical rapid down through corner between rim samples"
    );

    let above = Move::new(MoveKind::Rapid, Point3::new(x, y, 100.0), Point3::new(x, y, corner.z + 2.0), None);
    assert_eq!(judged(vec![above], &block, &outline, top, 50.0, None), vec![], "stops above corner");

    let under = Move::new(MoveKind::Rapid, Point3::new(x, y, corner.z - 5.0), Point3::new(x, y, corner.z - 20.0), None);
    assert_eq!(judged(vec![under], &block, &outline, top, 50.0, None), vec![], "starts below overhang");

    // Point 3: a peck going back down its own hole past the outline stays clear.
    let plunge = Move::new(MoveKind::Feed, Point3::new(x, y, 100.0), Point3::new(x, y, corner.z - 20.0), Some(200.0));
    let retract = Move::new(MoveKind::Rapid, Point3::new(x, y, corner.z - 20.0), Point3::new(x, y, 100.0), None);
    let peck_down = Move::new(MoveKind::Rapid, Point3::new(x, y, 100.0), Point3::new(x, y, corner.z - 19.5), None);
    assert_eq!(judged(vec![plunge, retract, peck_down], &block, &outline, top, 50.0, None), vec![], "peck down own hole");
}

/// Point 1: a block leaning 20 degrees with a gentle 20-degree face rising away
/// from its widest +Y edge, and a 20 mm 118-degree drill hopping along that edge
/// with its tip 0.5 mm under the edge and axis 2 mm outside it (0.70 mm clear).
#[test]
fn gentle_20deg_face_under_118deg_drill_point_clears_quickly() {
    let raw = cube(Point3::new(-30.0, -30.0, -30.0), Point3::new(30.0, 30.0, 30.0));
    let (sx, cx_rot) = (-20.0_f64).to_radians().sin_cos();
    let rot = |p: Point3| Point3::new(p.x, p.y * cx_rot - p.z * sx, p.y * sx + p.z * cx_rot);
    let block: Vec<Triangle> = raw.facets.iter().map(|t| Triangle::new(rot(t.a), rot(t.b), rot(t.c))).collect();
    let (edge, top) = corner_and_top(&block);
    let y_out = edge.y - 1.5;
    let outline = Region::new(vec![
        Loop::new(vec![
            Point2::new(-30.0, -30.0),
            Point2::new(30.0, -30.0),
            Point2::new(30.0, y_out),
            Point2::new(-30.0, y_out),
        ])
        .expect("loop"),
    ])
    .expect("region");
    let tool = tool_geom(20.0);
    let drill = drill_cutter(20.0);
    let cx = VerifyContext {
        region: &outline,
        stock: Some(&outline),
        stock_facets: Some(&block),
        tool: &tool,
        cutter: Some(drill),
        mode: Mode::Area,
        stock_top_z: top,
        clearance_z: 100.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..VerifyContext::default()
    };
    let rest = crate::verify::rest::Rest::new(&Toolpath::default(), &cx, 0.01, &[]);
    let stock = SlicedStock::of(&cx).expect("leaning block is not exact");
    let a = Point2::new(-40.0, edge.y + 2.0);
    let b = Point2::new(40.0, edge.y + 2.0);
    assert!(
        !stock.uncut_in_capsule(&rest, &drill, a, b, (edge.z - 0.5, f64::INFINITY, 9.99), 0),
        "0.70 mm clear under 118-deg drill must not hit budget"
    );
    assert!(
        stock.uncut_in_capsule(&rest, &drill, a, b, (edge.z - 2.0, f64::INFINITY, 9.99), 0),
        "2.0 mm under edge hits metal"
    );

    // Full verify() with the 20 mm drill's reach wholly in the missed strip (1.2 mm past edge).
    let y_strip = edge.y + 10.0 - 1.2;
    let clear = Move::new(MoveKind::Rapid, Point3::new(-40.0, y_strip, edge.z - 0.5), Point3::new(40.0, y_strip, edge.z - 0.5), None);
    assert_eq!(judged(vec![clear], &block, &outline, top, 20.0, Some(drill)), vec![], "clear in missed strip via verify()");
    let hit = Move::new(MoveKind::Rapid, Point3::new(-40.0, y_strip, edge.z - 6.0), Point3::new(40.0, y_strip, edge.z - 6.0), None);
    assert_eq!(judged(vec![hit], &block, &outline, top, 20.0, Some(drill)), vec![Warning::RapidInStock { at: 0 }], "deep hit in missed strip");
}

/// Point 2: seams of 0.005, 0.01, and 0.02 mm between two parallel cuts past
/// the sliced outline (matching `rapids_capsule`'s `gouge_tol = 0.01` slack).
#[test]
fn chordal_seams_past_outline_clear_up_to_gouge_tol_and_hold_wider_ridge() {
    let block = leaning_turned_cube();
    let (_, top) = corner_and_top(&block);
    // Outline well below the rapid at Y = 0 so the entire rapid is past the outline.
    let outline = Region::new(vec![
        Loop::new(vec![
            Point2::new(-10.0, -25.0),
            Point2::new(10.0, -25.0),
            Point2::new(10.0, -15.0),
            Point2::new(-10.0, -15.0),
        ])
        .expect("loop"),
    ])
    .expect("region");
    let z = -10.0;
    for (seam, held) in [(0.005, false), (0.01, false), (0.02, true)] {
        let cut_a = Move::new(MoveKind::Feed, Point3::new(-9.0, -2.8125, z), Point3::new(9.0, -2.8125, z), Some(500.0));
        let cut_b = Move::new(MoveKind::Feed, Point3::new(-9.0, 3.1875 + seam, z), Point3::new(9.0, 3.1875 + seam, z), Some(500.0));
        let rapid = Move::new(MoveKind::Rapid, Point3::new(-6.0, 0.0, z), Point3::new(6.0, 0.0, z), None);
        let expected = if held { vec![Warning::RapidInStock { at: 2 }] } else { vec![] };
        assert_eq!(judged(vec![cut_a, cut_b, rapid], &block, &outline, top, 6.0, None), expected, "seam {seam} mm past outline");
    }
}

/// Point 5: closed tetrahedron whose vertex A enters a stationary flat capsule
/// (`r = 0.999 < 1.0`) while all retained face centroids and terminal `min_half`
/// cell centers lie outside the capsule (`r > 1.0`).
#[test]
fn unresolved_min_half_leaf_with_tetrahedron_tip_inside_capsule_is_caught() {
    let a = Point3::new(0.8306381426902427, 0.5550146627865826, 100.0);
    let b = Point3::new(a.x + 0.15, a.y + 0.10, 0.0);
    let c = Point3::new(a.x + 0.10, a.y + 0.15, 0.0);
    let d = Point3::new(a.x + 0.12, a.y + 0.12, 0.0);
    let mid = Point3::new((a.x + b.x + c.x + d.x) * 0.25, (a.y + b.y + c.y + d.y) * 0.25, (a.z + b.z + c.z + d.z) * 0.25);
    let face = |u: Point3, v: Point3, w: Point3| {
        let e1 = v - u;
        let e2 = w - u;
        let n = Point3::new(e1.y * e2.z - e1.z * e2.y, e1.z * e2.x - e1.x * e2.z, e1.x * e2.y - e1.y * e2.x);
        let out = u - mid;
        if n.x * out.x + n.y * out.y + n.z * out.z >= 0.0 { Triangle::new(u, v, w) } else { Triangle::new(u, w, v) }
    };
    let tet = vec![face(d, c, b), face(a, b, c), face(a, c, d), face(a, d, b)];
    let outline = Region::new(vec![
        Loop::new(vec![Point2::new(d.x, d.y), Point2::new(b.x, b.y), Point2::new(c.x, c.y)]).expect("loop"),
    ])
    .expect("region");
    let tool = tool_geom(2.02); // r = 1.01, d = r - gouge_tol = 1.0
    let cx = VerifyContext {
        region: &outline,
        stock: Some(&outline),
        stock_facets: Some(&tet),
        tool: &tool,
        cutter: Some(Cutter::flat(&tool)),
        mode: Mode::Area,
        stock_top_z: 100.0,
        clearance_z: 200.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..VerifyContext::default()
    };
    let path = Toolpath {
        moves: vec![Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 100.0), Point3::new(0.0, 0.0, 0.0), None)],
        ..Toolpath::default()
    };
    let rest = crate::verify::rest::Rest::new(&path, &cx, 0.01, &[]);
    let stock = SlicedStock::of(&cx).expect("tetrahedron is not exact");
    assert!(
        stock.uncut_in_capsule(&rest, &Cutter::flat(&tool), Point2::new(0.0, 0.0), Point2::new(0.0, 0.0), (0.0, 100.0, 1.0), 0),
        "direct helper catches tetrahedron tip inside r=1 capsule"
    );
    assert_eq!(
        judged(path.moves, &tet, &outline, 100.0, 2.02, Some(Cutter::flat(&tool))),
        vec![Warning::RapidInStock { at: 0 }],
        "verify catches tetrahedron tip on vertical rapid down"
    );
}
