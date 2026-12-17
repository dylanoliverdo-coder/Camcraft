//! #1580: continuous carried-stock boundary classification, axis-box mesh queries,
//! and sub-pitch boundary penetration helpers in `camcraft-sim`.
//! Provenance: our own geometry and rigid-turn fixtures.
//! Gate map (#1580): covers sim::fixture_mesh (column, prism), sim::stock_sim
//! (carry_boundary, carry_boundary_prune, carried_boundary_scan, carry, carry_history).

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::fixture::FixtureBox;
use camcraft_sim::fixture_mesh::{BoxSteel, FixtureMesh};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::stock::StockShape;
use camcraft_sim::stock_sim::{
    Body, CarriedStock, CarryTurn, Dexel, RegionStock, SimOp, boundary_box_penetration, boundary_mesh_penetration,
};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn closed_boxes(boxes: &[(Point3, Point3)]) -> (Vec<Triangle>, FixtureMesh, FixtureBox) {
    let tris: Vec<Triangle> = boxes.iter().flat_map(|&(a, b)| cube(a, b).facets.iter().copied().collect::<Vec<_>>()).collect();
    let mesh = FixtureMesh::build(&tris).expect("closed mesh");
    let (mut lo, mut hi) = (
        p(f64::INFINITY, f64::INFINITY, f64::INFINITY),
        p(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    for t in &tris {
        for q in [t.a, t.b, t.c] {
            lo = p(lo.x.min(q.x), lo.y.min(q.y), lo.z.min(q.z));
            hi = p(hi.x.max(q.x), hi.y.max(q.y), hi.z.max(q.z));
        }
    }
    (tris, mesh, FixtureBox { min: lo, max: hi })
}

fn near(got: Option<Vec<(f64, f64)>>, expected: &[(f64, f64)]) -> bool {
    got.is_some_and(|s| s.len() == expected.len() && s.iter().zip(expected).all(|(a, b)| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9))
}

#[test]
fn steel_on_axis_line_reads_all_signed_axes_and_rejects_bad_inputs() {
    let (_, mesh, _) = closed_boxes(&[(p(2.0, 3.0, 1.0), p(8.0, 9.0, 5.0))]);
    let mut budget = u64::MAX;
    assert!(near(mesh.steel_on_axis_line(p(0.0, 5.5, 3.2), [1.0, 0.0, 0.0], &mut budget), &[(2.0, 8.0)]));
    assert!(near(mesh.steel_on_axis_line(p(10.0, 5.5, 3.2), [-1.0, 0.0, 0.0], &mut budget), &[(2.0, 8.0)]));
    assert!(near(mesh.steel_on_axis_line(p(4.5, 1.0, 3.2), [0.0, 1.0, 0.0], &mut budget), &[(2.0, 8.0)]));
    assert!(near(mesh.steel_on_axis_line(p(4.5, 11.0, 3.2), [0.0, -1.0, 0.0], &mut budget), &[(2.0, 8.0)]));
    assert!(near(mesh.steel_on_axis_line(p(4.5, 5.5, 0.0), [0.0, 0.0, 1.0], &mut budget), &[(1.0, 5.0)]));
    assert!(near(mesh.steel_on_axis_line(p(4.5, 5.5, 7.0), [0.0, 0.0, -1.0], &mut budget), &[(2.0, 6.0)]));
    assert_eq!(mesh.steel_on_axis_line(p(0.0, 5.5, 3.2), [1.0, 1.0, 0.0], &mut budget), None);
    assert_eq!(mesh.steel_on_axis_line(p(f64::NAN, 5.5, 3.2), [1.0, 0.0, 0.0], &mut budget), None);
    let mut zero = 0;
    assert_eq!(mesh.steel_on_axis_line(p(0.0, 5.5, 3.2), [1.0, 0.0, 0.0], &mut zero), None);
}

#[test]
fn steel_in_axis_box_and_uv_cover_all_axes_and_guards() {
    let (_, mesh, _) = closed_boxes(&[(p(2.0, 3.0, 1.0), p(8.0, 9.0, 5.0))]);
    let mut budget = u64::MAX;
    assert_eq!(mesh.steel_in_axis_box(None, [(3.0, 6.0), (4.0, 7.0), (2.0, 4.0)], 2, 0.01, &mut budget), BoxSteel::WhollyInside(2.0));
    assert_eq!(mesh.steel_in_axis_box(None, [(3.0, 6.0), (4.0, 7.0), (5.0, 8.0)], 2, 0.01, &mut budget), BoxSteel::Clear);
    assert_eq!(mesh.steel_in_axis_box(None, [(3.0, 6.0), (4.0, 7.0), (0.0, 3.0)], 0, 0.01, &mut budget), BoxSteel::Boundary(3.0));
    assert_eq!(mesh.steel_in_axis_box(None, [(3.0, 6.0), (4.0, 7.0), (0.0, 3.0)], 1, 0.01, &mut budget), BoxSteel::Boundary(3.0));
    assert_eq!(mesh.steel_in_axis_box(None, [(3.0, 6.0), (4.0, 7.0), (0.0, 3.0)], 3, 0.01, &mut budget), BoxSteel::Unread);
    assert_eq!(mesh.steel_in_axis_box(None, [(6.0, 3.0), (4.0, 7.0), (0.0, 3.0)], 2, 0.01, &mut budget), BoxSteel::Unread);

    let (kind, uv) = mesh.steel_in_axis_box_uv(None, [(0.0, 10.0), (0.0, 12.0), (1.0, 5.0)], 2, 0.01, &mut budget);
    assert_eq!(kind, BoxSteel::Boundary(4.0));
    assert!((uv[0].0 - 2.0).abs() < 1e-9 && (uv[0].1 - 8.0).abs() < 1e-9 && (uv[1].0 - 3.0).abs() < 1e-9 && (uv[1].1 - 9.0).abs() < 1e-9, "{uv:?}");
}

#[test]
fn concave_l_model_stock_clears_empty_notch_and_catches_sub_pitch_step() {
    let (tris, _, _) = closed_boxes(&[(p(0.0, 0.0, 0.0), p(2.4, 5.0, 10.0)), (p(2.4, 0.0, 0.0), p(5.0, 2.4, 10.0))]);
    let body = Body::on_mesh(Dexel::block(0.0, 0.0, 5.0, 5.0, 10.0, 1.0).expect("grid"), &tris);
    assert!(body.has_continuous_history());
    let mut b = u64::MAX;
    assert_eq!(body.classify_region((2.5, 4.5), (2.5, 4.5), (1.0, 9.0), 0.01, 0.01, &mut b), RegionStock::Empty);
    assert_eq!(body.classify_region((0.2, 2.0), (0.2, 2.0), (1.0, 9.0), 0.01, 0.01, &mut b), RegionStock::Full(vec![(0.0, 10.0)]));

    let (_, clear_mesh, clear_box) = closed_boxes(&[(p(2.45, 2.45, 2.0), p(4.8, 4.8, 8.0))]);
    assert_eq!(boundary_box_penetration(&body, &clear_box, None), None);
    assert_eq!(boundary_mesh_penetration(&body, &clear_box, &clear_mesh, 0.01, &mut b, None), None);

    let (_, hit_mesh, hit_box) = closed_boxes(&[(p(2.35, 3.0, 2.0), p(4.5, 4.5, 8.0))]);
    assert_eq!(boundary_box_penetration(&body, &hit_box, None), Some(6.0));
    assert_eq!(boundary_mesh_penetration(&body, &hit_box, &hit_mesh, 0.01, &mut b, None), Some(6.0));

    let open = Body::on_mesh(Dexel::block(0.0, 0.0, 5.0, 5.0, 10.0, 1.0).expect("grid"), &tris[..tris.len() - 1]);
    assert!(!open.has_continuous_history());
    assert!(matches!(open.classify_region((0.2, 2.0), (0.2, 2.0), (1.0, 9.0), 0.01, 0.01, &mut b), RegionStock::Unread(_)));
}

#[test]
fn arc_cut_side_turn_and_cylinder_classify_and_detect_sub_pitch_overlap() {
    let dex = Dexel::from_shape(&StockShape::Cylinder { diameter: 8.6, height: 8.0 }, 1.0).expect("cyl grid");
    let cyl = Body::on_floor(dex, 0.0);
    let side = CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]], [0.0; 3]).expect("turn");
    let turned_cyl = CarriedStock::Column(cyl).carry_through(&side).expect("carry").into_body().expect("body");
    let zero_box = FixtureBox { min: p(-1.0, -4.0, 4.25), max: p(1.0, -4.0, 4.25) };
    assert!(boundary_box_penetration(&turned_cyl, &zero_box, None).is_none());
    let hit_cyl = FixtureBox { min: p(-1.0, -5.0, 4.25), max: p(1.0, -3.0, 5.0) };
    assert!(boundary_box_penetration(&turned_cyl, &hit_cyl, None).is_some());

    let mut stock = CarriedStock::Column(Body::on_floor(Dexel::block(0.0, 0.0, 10.0, 10.0, 10.0, 1.0).expect("grid"), 0.0));
    let arc = [Move::new(MoveKind::Feed, p(8.0, 5.0, 4.0), p(5.0, 8.0, 4.0), Some(300.0)).with_arc(Point2::new(5.0, 5.0), true)];
    stock.simulate(&[SimOp { moves: &arc, radius: 3.0, ball: false, cone: None, corner: None }]).expect("arc cut");
    let body = stock.into_body().expect("body");
    let mut budget = u64::MAX;
    assert_eq!(body.classify_region((5.5, 7.5), (5.5, 7.5), (5.0, 9.0), 0.01, 0.01, &mut budget), RegionStock::Empty);
    assert_eq!(body.classify_region((5.5, 7.5), (5.5, 7.5), (0.0, 10.0), 0.01, 0.01, &mut budget), RegionStock::Full(vec![(0.0, 4.0)]));

    let mut turned = CarriedStock::Column(Body::on_floor(Dexel::block(0.0, 0.0, 12.0, 10.0, 6.0, 1.0).expect("grid"), 0.0))
        .carry_through(&side)
        .expect("side turn");
    turned.clip_under(&Dexel::block(0.0, -6.0, 12.0, 0.0, 5.0, 1.0).expect("clip"));
    let clip_body = turned.into_body().expect("body");
    assert_eq!(clip_body.classify_region((2.0, 10.0), (-5.0, -1.0), (5.2, 9.0), 0.01, 0.01, &mut budget), RegionStock::Empty);
}

/// A 30 x 20 outline contoured from a 50 x 30 block (Z -40..0) by a
/// 10 mm flat end mill in levels at Z -5, -10, -15 and -20, round arc
/// corners, then turned on its side (X' = X, Y' = -Z, Z' = Y): the
/// contoured X walls stand at X' +-15, the part spans Z' -10..10, and each
/// level's floor is a plane Y' = 5, 10, 15, 20 that side-on rays run in.
fn side_turned_contour() -> Body {
    let mut stock = CarriedStock::Column(Body::on_floor(Dexel::block(-25.0, -15.0, 25.0, 15.0, 0.0, 1.0).expect("block"), -40.0));
    let line = |a: Point3, b: Point3| Move::new(MoveKind::Feed, a, b, Some(800.0));
    let arc = |a: Point3, b: Point3, cx: f64, cy: f64| line(a, b).with_arc(Point2::new(cx, cy), true);
    let mut moves = Vec::new();
    for z in [-5.0, -10.0, -15.0, -20.0] {
        moves.extend([
            line(p(20.0, -10.0, z), p(20.0, 10.0, z)),
            arc(p(20.0, 10.0, z), p(15.0, 15.0, z), 15.0, 10.0),
            line(p(15.0, 15.0, z), p(-15.0, 15.0, z)),
            arc(p(-15.0, 15.0, z), p(-20.0, 10.0, z), -15.0, 10.0),
            line(p(-20.0, 10.0, z), p(-20.0, -10.0, z)),
            arc(p(-20.0, -10.0, z), p(-15.0, -15.0, z), -15.0, -10.0),
            line(p(-15.0, -15.0, z), p(15.0, -15.0, z)),
            arc(p(15.0, -15.0, z), p(20.0, -10.0, z), 15.0, -10.0),
        ]);
    }
    stock.simulate(&[SimOp { moves: &moves, radius: 5.0, ball: false, cone: None, corner: None }]).expect("contour");
    let side = CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]], [0.0; 3]).expect("side turn");
    stock.carry_through(&side).expect("carry").into_body().expect("body")
}

#[test]
fn a_side_on_ray_in_an_arc_floor_plane_reads_exactly() {
    let body = side_turned_contour();
    assert!(body.has_continuous_history());
    // On a level's floor plane (Y' 5, 10), a hair above and under it, and
    // between levels: outside the part nothing is left, inside it the
    // part's whole height - never "exhausted its ray budget".
    for y in [5.0, 5.0 - 5e-5, 5.0 + 5e-5, 5.0002, 7.5, 10.0] {
        for x in [15.002, 17.0, 20.0] {
            assert_eq!(body.continuous_spans_at(x, y), Ok(Vec::new()), "beside the part at ({x}, {y})");
        }
        for x in [14.99, 0.0] {
            let got = body.continuous_spans_at(x, y).expect("an exact read");
            assert!(got.len() == 1 && (got[0].0 + 10.0).abs() < 1e-6 && (got[0].1 - 10.0).abs() < 1e-6, "in the part at ({x}, {y}): {got:?}");
        }
    }
}

#[test]
fn a_side_on_ray_reads_the_deepest_floor_as_material_and_the_corner_ring_exactly() {
    let body = side_turned_contour();
    // The deepest level's floor (Y' 20): no level cuts below it, so its
    // tie is the uncut block; a hair above it the level clears the ray.
    assert_eq!(body.continuous_spans_at(17.0, 20.0), Ok(vec![(-15.0, 15.0)]));
    assert_eq!(body.continuous_spans_at(17.0, 20.0 - 1e-4), Ok(Vec::new()));
    // Past the wall's reach (X' 24) the corner rings end at
    // |Z' -+ 10| = sqrt(19): the blank corners the round contour leaves.
    let got = body.continuous_spans_at(24.0, 7.5).expect("an exact read");
    let c = 10.0 + 19f64.sqrt();
    assert!(
        got.len() == 2 && (got[0].0 + 15.0).abs() < 1e-9 && (got[0].1 + c).abs() < 1e-9 && (got[1].0 - c).abs() < 1e-9 && (got[1].1 - 15.0).abs() < 1e-9,
        "the corners at X' 24: {got:?}"
    );
}

#[test]
fn a_side_face_between_column_centres_stays_inside_the_holding_box() {
    // #7396: full-height walls at X -+15.3 and the top faced to Z -0.7 on a
    // 1 mm lattice, turned on its side (X' = X, Y' = -Z, Z' = Y). Each face
    // stands between a cell edge and the empty centre beyond it, so the
    // centre-read box stops 0.3 mm inside the material; the holding box
    // reaches each face (outward only, within the bisection's 1e-6).
    let mut stock = CarriedStock::Column(Body::on_floor(Dexel::block(-25.0, -15.0, 25.0, 15.0, 0.0, 1.0).expect("block"), -40.0));
    let line = |a: Point3, b: Point3| Move::new(MoveKind::Feed, a, b, Some(800.0));
    let walls = [line(p(20.3, -20.0, -41.0), p(20.3, 20.0, -41.0)), line(p(-20.3, -20.0, -41.0), p(-20.3, 20.0, -41.0))];
    stock.simulate(&[SimOp { moves: &walls, radius: 5.0, ball: false, cone: None, corner: None }]).expect("walls");
    let face: Vec<Move> = [-20.0, -10.0, 0.0, 10.0, 20.0].iter().map(|&y| line(p(-30.0, y, -0.7), p(30.0, y, -0.7))).collect();
    stock.simulate(&[SimOp { moves: &face, radius: 6.0, ball: false, cone: None, corner: None }]).expect("face");
    let side = CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]], [0.0; 3]).expect("side turn");
    let body = stock.carry_through(&side).expect("carry").into_body().expect("body");
    assert!(body.has_continuous_history());
    let (blo, bhi) = body.bounds().expect("material");
    assert!(blo.x > -15.3 && bhi.x < 15.3 && blo.y > 0.7, "the centre-read box stops inside: {blo:?} {bhi:?}");
    let (lo, hi) = body.holding_bounds().expect("material");
    let out = |got: f64, face: f64, sign: f64| (got - face) * sign >= 0.0 && (got - face).abs() < 1e-6;
    assert!(out(lo.x, -15.3, -1.0) && out(hi.x, 15.3, 1.0) && out(lo.y, 0.7, -1.0), "the holding box: {lo:?} {hi:?}");
    // The lattice's own edge (the blank's face at Y' 40) and the heights stay.
    assert_eq!((hi.y, lo.z, hi.z), (bhi.y, blo.z, bhi.z));
}
