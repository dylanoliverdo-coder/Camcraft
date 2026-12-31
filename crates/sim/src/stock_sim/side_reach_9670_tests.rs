use std::f64::consts::FRAC_PI_6;

use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;

use crate::stock_sim::cut::SimOp;
use crate::stock_sim::{Body, CarriedStock, CarryTurn, Dexel, TiltRead};

fn turn_x(deg: f64) -> [[f64; 3]; 3] {
    let r = deg.to_radians();
    let (c, s) = (r.cos(), r.sin());
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

fn turn_z(deg: f64) -> [[f64; 3]; 3] {
    let r = deg.to_radians();
    let (c, s) = (r.cos(), r.sin());
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

#[test]
fn case1_steep_cone_flank_beside_shelf_is_held_within_close() {
    let block = Dexel::block(-10.0, -10.0, 10.0, 10.0, 20.0, 0.375).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(block.clone(), 0.0));
    let m = |ax, ay, bx, by, z| Move::new(MoveKind::Feed, Point3::new(ax, ay, z), Point3::new(bx, by, z), Some(600.0));
    let flats = vec![
        m(-9.0, -12.0, -9.0, 12.0, 10.90),
        m(-3.05, -12.0, -3.05, 12.0, 10.0),
        m(3.165, -12.0, 3.165, 12.0, 10.0),
    ];
    let cones = vec![
        m(-0.05, -12.0, -0.05, 12.0, 10.0),
        m(0.165, -12.0, 0.165, 12.0, 10.0),
    ];
    let cot = 1.0 / 5.0_f64.to_radians().tan(); // Taper10: slope ~ 11.43 > 4.0
    let cusp = 10.0 + 0.1075 * cot;
    stock.simulate(&[SimOp { moves: &flats, radius: 3.0, ball: false, cone: None, corner: None }]).expect("flats");
    stock.simulate(&[SimOp { moves: &cones, radius: 3.0, ball: false, cone: Some(cot), corner: None }]).expect("cones");
    let turn = CarryTurn::from_matrix(turn_x(90.0), [0.0; 3]).expect("x90");
    let body = stock.carry_through(&turn).expect("carried").into_body().expect("body");
    let (lo, _) = body.side_reach().expect("side reach");
    assert!(-lo.y >= cusp - 0.005, "steep flank peak {cusp} must be held, got {}", -lo.y);
}

#[test]
fn case2_thin_tooth_between_crossing_slanted_and_round_cuts_is_held() {
    let block = Dexel::block(-10.0, -10.0, 10.0, 10.0, 20.0, 0.375).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(block.clone(), 0.0));
    let c20 = 20.0_f64.to_radians().cos();
    let s20 = 20.0_f64.to_radians().sin();
    let mut moves = Vec::new();
    for n in [-10.04_f64, 10.04] {
        let (px, py) = (0.0575 + n * c20, -n * s20);
        moves.push(Move::new(MoveKind::Feed, Point3::new(px - 20.0 * s20, py - 20.0 * c20, 15.0), Point3::new(px + 20.0 * s20, py + 20.0 * c20, 15.0), Some(600.0)));
    }
    for y in [-10.04_f64, 10.04] {
        moves.push(Move::new(MoveKind::Feed, Point3::new(-12.0, y, 15.0), Point3::new(12.0, y, 15.0), Some(600.0)));
    }
    stock.simulate(&[SimOp { moves: &moves, radius: 10.0, ball: false, cone: None, corner: None }]).expect("cuts");
    let turn = CarryTurn::from_matrix(turn_x(90.0), [0.0; 3]).expect("x90");
    let body = stock.carry_through(&turn).expect("carried").into_body().expect("body");
    let (lo, _) = body.side_reach().expect("side reach");
    assert!(-lo.y >= 20.0 - 0.005, "0.08mm tooth must hold Z=20 -> -Y'=20, got {}", -lo.y);

    // Crossing round (ball-nose) cuts leaving a thin central spike at (0, 0).
    let mut round_stock = CarriedStock::Column(Body::on_floor(block, 0.0));
    let mut round_moves = Vec::new();
    for n in [-10.04_f64, 10.04] {
        let (px, py) = (0.0575 + n * c20, -n * s20);
        round_moves.push(Move::new(MoveKind::Feed, Point3::new(px - 20.0 * s20, py - 20.0 * c20, 15.0), Point3::new(px + 20.0 * s20, py + 20.0 * c20, 15.0), Some(600.0)));
    }
    for y in [-10.04_f64, 10.04] {
        round_moves.push(Move::new(MoveKind::Feed, Point3::new(-12.0, y, 15.0), Point3::new(12.0, y, 15.0), Some(600.0)));
    }
    round_stock.simulate(&[SimOp { moves: &round_moves, radius: 10.0, ball: true, cone: None, corner: None }]).expect("round cuts");
    let round_body = round_stock.carry_through(&turn).expect("carried").into_body().expect("body");
    let (rlo, _) = round_body.side_reach().expect("round side reach");
    assert!(-rlo.y >= 20.0 - 0.01, "crossing round cuts tooth must hold Z=20 -> -Y'=20, got {}", -rlo.y);
}

#[test]
fn case3_fine_cusps_sub_quarter_cell_pitch_held() {
    let block = Dexel::block(-10.0, -10.0, 10.0, 10.0, 20.0, 0.375).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(block.clone(), 0.0));
    let flat = vec![
        Move::new(MoveKind::Feed, Point3::new(-7.5, -12.0, 10.0), Point3::new(-7.5, 12.0, 10.0), Some(600.0)),
        Move::new(MoveKind::Feed, Point3::new(7.5, -12.0, 10.0), Point3::new(7.5, 12.0, 10.0), Some(600.0)),
    ];
    let cones: Vec<Move> = (0..=50)
        .map(|i| {
            let x = -1.5 + 0.06 * f64::from(i);
            Move::new(MoveKind::Feed, Point3::new(x, -12.0, 10.0), Point3::new(x, 12.0, 10.0), Some(600.0))
        })
        .collect();
    let cot = 1.0 / 20.0_f64.to_radians().tan();
    let cusp = 10.0 + 0.03 * cot;
    stock.simulate(&[SimOp { moves: &flat, radius: 6.0, ball: false, cone: None, corner: None }]).expect("flat");
    stock.simulate(&[SimOp { moves: &cones, radius: 3.0, ball: false, cone: Some(cot), corner: None }]).expect("cones");
    let turn = CarryTurn::from_matrix(turn_x(90.0), [0.0; 3]).expect("x90");
    let body = stock.carry_through(&turn).expect("carried").into_body().expect("body");
    let (lo, _) = body.side_reach().expect("side reach");
    assert!(-lo.y >= cusp - 0.005, "fine 0.06mm pitch cusp {cusp} must hold, got {}", -lo.y);
}

#[test]
fn case2_and_case4_thin_features_under_non_quarter_turns_survive_covering_read() {
    let block = Dexel::block(-10.0, -10.0, 10.0, 10.0, 20.0, 0.375).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(block.clone(), 0.0));
    let moves = vec![
        Move::new(MoveKind::Feed, Point3::new(-5.02, -12.0, 10.0), Point3::new(-5.02, 12.0, 10.0), Some(600.0)),
        Move::new(MoveKind::Feed, Point3::new(5.02, -12.0, 10.0), Point3::new(5.02, 12.0, 10.0), Some(600.0)),
        Move::new(MoveKind::Feed, Point3::new(-12.0, 4.0, 10.0), Point3::new(12.0, 4.0, 10.0), Some(600.0)),
        Move::new(MoveKind::Feed, Point3::new(-12.0, 14.04, 10.0), Point3::new(12.0, 14.04, 10.0), Some(600.0)),
    ];
    stock.simulate(&[SimOp { moves: &moves, radius: 5.0, ball: false, cone: None, corner: None }]).expect("cuts");
    // [0, 0, 30] leaves post at X=[-0.02..+0.02], Y=[9.00..9.04], rotated to (-4.51, 7.81).
    let turn = CarryTurn::from_matrix(turn_z(30.0), [0.0; 3]).expect("z30");
    let body = stock.clone().carry_read(&turn, TiltRead::Covering).expect("cover").into_body().expect("body");
    let (_, hi) = body.holding_bounds().expect("bounds");
    let expect_y = 9.04 * FRAC_PI_6.cos();
    assert!(hi.y >= expect_y - 0.05, "0.04mm post under [0,0,30] must stand near Y'={expect_y}, got {}", hi.y);

    // Non-quarter turn [75, 0, 0] preserves Y' = -20*sin(75) = -19.3185 on the same post.
    let turn75 = CarryTurn::from_matrix(turn_x(75.0), [0.0; 3]).expect("x75");
    let body75 = stock.carry_read(&turn75, TiltRead::Covering).expect("cover75").into_body().expect("body");
    let (lo75, _) = body75.holding_bounds().expect("bounds75");
    let expect_y75 = -(20.0 * 75.0_f64.to_radians().sin() - 9.04 * 75.0_f64.to_radians().cos());
    assert!(lo75.y <= expect_y75 + 0.05, "0.04mm post under [75,0,0] must stand near Y'={expect_y75}, got {}", lo75.y);
}

#[test]
fn case5_holding_bounds_captures_xy_and_z_cusps_between_grid_lines() {
    let block = Dexel::block(-40.0, -40.0, 40.0, 40.0, 30.0, 0.625).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(block.clone(), 0.0));
    let moves: Vec<Move> = (-42..=42)
        .step_by(6)
        .map(|cx| Move::new(MoveKind::Feed, Point3::new(f64::from(cx), -45.0, 25.0), Point3::new(f64::from(cx), 45.0, 25.0), Some(600.0)))
        .collect();
    stock.simulate(&[SimOp { moves: &moves, radius: 5.0, ball: true, cone: None, corner: None }]).expect("bn slots");
    let turn90 = CarryTurn::from_matrix(turn_x(90.0), [0.0; 3]).expect("x90");
    let body90 = stock.clone().carry_through(&turn90).expect("x90").into_body().expect("body90");
    let (lo90, _) = body90.holding_bounds().expect("holding bounds 90");
    assert!(lo90.y <= -25.995, "90-tilted XY cusp must reach -26.0, got {}", lo90.y);
    let turn180 = CarryTurn::from_matrix(turn_x(180.0), [0.0; 3]).expect("x180");
    let body180 = stock.carry_through(&turn180).expect("x180").into_body().expect("body");
    let (lo, _) = body180.holding_bounds().expect("holding bounds");
    assert!(lo.z <= -25.995, "180-flipped Z cusp must reach -26.0, got {}", lo.z);
}
