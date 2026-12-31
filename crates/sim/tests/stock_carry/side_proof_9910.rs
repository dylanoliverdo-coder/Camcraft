//! #9910: regression pins for abutting stepover-equals-diameter facing chords,
//! small-box and two-axis corner thin splits in `carried_boundary_scan`, and
//! fine-pitch helical bore side-on carry speed and exactness.
//! Provenance: our own synthetic milling, vise-jaw, and helical-bore fixtures.
//! Gate map (#9910): covers sim::stock_sim (carry_side_section,
//! carried_boundary_scan, carry_cut, field_arc).

use std::time::Instant;

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::fixture::FixtureBox;
use camcraft_sim::fixture_mesh::FixtureMesh;
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::stock_sim::{
    Body, CarriedStock, CarryTurn, Dexel, SCAN_WORK_BUDGET, ScanWork, SimOp,
    boundary_box_penetration, boundary_mesh_penetration_within,
};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn closed_boxes(boxes: &[(Point3, Point3)]) -> (FixtureMesh, FixtureBox) {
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
    (mesh, FixtureBox { min: lo, max: hi })
}

/// B1/B2 (#9910): facing passes with stepover equal to the tool diameter leave
/// no 1e-9 mm skin at row seams against `FIXTURE_HIT_TOL` (`1e-9 mm`) in box
/// fixture checks.
#[test]
fn abutting_stepover_equals_diameter_facing_rows_leave_no_skin_in_cleared_air() {
    let side = CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]], [0.0; 3]).expect("side turn");
    // 80 x 56 x 20 stock faced to Z = 10 with a 6 mm flat end mill at stepover 6.0 mm.
    let mut stock = CarriedStock::Column(Body::on_floor(Dexel::block(-40.0, -28.0, 40.0, 28.0, 20.0, 1.0).expect("block"), 0.0));
    let mut rows = Vec::new();
    for k in 0..11 {
        let y = -30.0 + 6.0 * f64::from(k);
        rows.push(Move::new(MoveKind::Feed, p(-45.0, y, 10.0), p(45.0, y, 10.0), Some(800.0)));
    }
    stock.simulate(&[SimOp { moves: &rows, radius: 3.0, ball: false, cone: None, corner: None }]).expect("face");
    let body = stock.carry_through(&side).expect("carry").into_body().expect("body");
    // Box wholly in faced-off air (2 mm above the Z = 10 floor -> Y' in [-18, -12]),
    // straddling multiple abutting row seams along Z'.
    for offset in [-15.0, -3.0, 0.0, 9.0] {
        let air = FixtureBox { min: p(-20.0, -18.0, offset - 5.0), max: p(20.0, -12.0, offset + 5.0) };
        assert_eq!(boundary_box_penetration(&body, &air, None), None, "box in cleared air at Z' {offset}");
    }
}

/// SHOULD-FIX 1 (#9910): a small (<= 2 mm) two-axis touching corner enters
/// local-tris collection, preserves `thin` across the local-tris handoff, and
/// forces a halving between the X and Y thin splits (`thin: halved`).
#[test]
fn a_small_touching_corner_preserves_thin_into_local_tris_and_halves_before_second_thin_split() {
    let side = CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]], [0.0; 3]).expect("side turn");
    // Small 1.5 mm x 1.5 mm stock (<= 2.0 mm so `collect_tris_in_xy` runs on root),
    // with top faced down to Z = 1.5 (Y' = -1.5) leaving a 5e-6 mm eroded margin
    // outside both X' = 0.0 and Y' = -1.5.
    let mut stock = CarriedStock::Column(Body::on_floor(
        Dexel::block(-0.010_005, -10.0, 1.5, 10.0, 1.510_005, 0.5).expect("block"),
        0.0,
    ));
    let face = [Move::new(MoveKind::Feed, p(-10.0, 0.0, 1.5), p(10.0, 0.0, 1.5), Some(800.0))];
    stock.simulate(&[SimOp { moves: &face, radius: 15.0, ball: false, cone: None, corner: None }]).expect("face");
    let body = stock.carry_through(&side).expect("carry").into_body().expect("body");
    // Corner jaw touches X' = 0.0 and Y' = -1.5 (clear of stock in Y' >= -1.5);
    // disjoint far box expands AABB across the full 1.5 x 1.5 mm region.
    let (mesh, vise) = closed_boxes(&[
        (p(-5.0, -5.0, -8.0), p(0.0, -1.5, 8.0)),
        (p(1.45, 0.5, -8.0), p(2.0, 1.0, 8.0)),
    ]);
    let mut budget = 50_000_000;
    let mut work = ScanWork::new(SCAN_WORK_BUDGET);
    let got = boundary_mesh_penetration_within(&body, &vise, &mesh, 0.01, &mut budget, None, &mut work);
    assert_eq!(got, None);
    assert!(!work.spent());
    // With local-tris `thin` preserved, X splits thin immediately (not >100 leaf visits);
    // with `thin: halved`, Y halves once before its thin split (8 regions, vs 6 if `thin: true`).
    assert!(
        work.regions() >= 7 && work.regions() < 20,
        "expected halving between X and Y thin splits (8 regions), got {} regions ({} facet visits)",
        work.regions(),
        50_000_000 - budget,
    );
}

/// B3 (#9910): fine-pitch helical bores (0.4 mm and 0.2 mm pitch, 110-220
/// quarter-turn pieces) carry side-on in closed form without falling back to
/// the column hull and without regressing into multi-second bisection.
#[test]
fn fine_pitch_helical_bores_carry_side_on_exact_and_fast() {
    let side = CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]], [0.0; 3]).expect("side turn");
    let q = std::f64::consts::FRAC_PI_2;
    let (r, rad, z0, z1): (f64, f64, f64, f64) = (3.0, 1.0, 19.0, 8.0);
    for pitch in [0.4_f64, 0.2_f64] {
        let quarters = ((z0 - z1) / (pitch * 0.25)).round() as usize;
        let at = |k: usize| {
            let t = q * k as f64;
            let z = (z0 - pitch * 0.25 * k as f64).max(z1);
            p(rad * t.cos(), rad * t.sin(), z)
        };
        let helix: Vec<Move> = (0..quarters)
            .map(|k| Move::new(MoveKind::Feed, at(k), at(k + 1), Some(600.0)).with_arc(Point2::new(0.0, 0.0), true))
            .collect();
        let mut stock = CarriedStock::Column(Body::on_floor(Dexel::block(-40.0, -28.0, 40.0, 28.0, 20.0, 0.5).expect("block"), 0.0));
        stock.simulate(&[SimOp { moves: &helix, radius: r, ball: false, cone: None, corner: None }]).expect("helix bore");
        let start = Instant::now();
        let body = stock.carry_through(&side).expect("side carry").into_body().expect("body");
        let elapsed = start.elapsed();
        assert!(!body.is_hull(), "pitch {pitch} mm bore must carry exact, not fall back to hull");
        assert!(elapsed.as_secs_f64() < 5.0, "pitch {pitch} mm bore side-on carry took {elapsed:?}");
        // Mid-bore ray along Y sees the 8 mm diameter cavity (-4..4).
        let spans = body.continuous_spans_at(0.0, -14.0).expect("mid-bore ray");
        assert_eq!(spans.len(), 2, "pitch {pitch} mm mid-bore cavity: {spans:?}");
        assert!((spans[0].1 + 4.0).abs() < 0.02 && (spans[1].0 - 4.0).abs() < 0.02, "pitch {pitch}: {spans:?}");
    }
}
