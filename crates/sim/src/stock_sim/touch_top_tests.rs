//! #9432: the height at a touch on a grid with a cell of about 2 mm.
//! Provenance: our own blocks, our own numbers.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;
use crate::stock_sim::{Body, CarryTurn, SimOp, clip_columns_under, simulate};

const FLOOR: f64 = 19.6;
const FINE: f64 = 0.25;
const TOUCH: Point2 = Point2 { x: 0.0, y: 0.0 };

fn long_block() -> Dexel {
    Dexel::block(-1000.0, -100.0, 1000.0, 100.0, 20.0, 2000.0 / 1023.0).expect("block")
}

/// A pass of a 50 mm cutter along X to Z19.6, with its wall at `wall` (Y), on
/// the low side or on the high side of it.
fn pass(dex: &mut Dexel, wall: f64, low_side: bool) {
    let y = if low_side { wall - 25.0 } else { wall + 25.0 };
    let m = Move::new(MoveKind::Feed, Point3::new(-60.0, y, FLOOR), Point3::new(60.0, y, FLOOR), None);
    simulate(dex, &[SimOp { moves: &[m], radius: 25.0, ball: false, cone: None, corner: None }]).expect("cut");
}

#[test]
fn a_wall_beside_the_touch_is_not_its_height() {
    for wall in [0.05, 0.3, 0.6, 0.8, 1.5, 3.0] {
        for low_side in [true, false] {
            // The touch is on the floor of the cut, then on the block.
            for (at, want) in [(wall, FLOOR), (-wall, 20.0)] {
                let mut dex = long_block();
                pass(&mut dex, if low_side { at } else { -at }, low_side);
                assert_eq!(dex.touch_top(TOUCH, 0.0, FINE), Ok(Some(want)), "wall {at}, low side {low_side}");
            }
        }
    }
}

#[test]
fn a_fine_grid_answers_with_its_column() {
    let mut dex = long_block();
    pass(&mut dex, 0.6, true);
    let column = dex.col(TOUCH).map(|k| dex.top_at(k));
    assert_eq!(column, Some(20.0), "the column of the touch has the height of the wall");
    assert_eq!(dex.touch_top(TOUCH, 0.0, dex.cell), Ok(column));
}

/// The columns cannot show each cut: a slot of 1.9 mm lies between two rows of them,
/// so all of them near the touch have the height of the uncut block.
#[test]
fn a_coarse_grid_that_keeps_no_cuts_has_no_height() {
    for wall in [10.0, 0.6, -0.6, -10.0] {
        let mut dex = long_block();
        dex.drop_cut_records();
        pass(&mut dex, wall, true);
        assert_eq!(dex.touch_top(TOUCH, 0.0, FINE), Err(NOT_KEPT), "wall {wall}");
        assert!(dex.touch_top(TOUCH, 0.0, dex.cell).is_ok(), "a grid that is fine enough needs no cuts");
    }
    let mut dex = Dexel::block(-1000.0, -99.7, 1000.0, 99.7, 20.0, 2000.0 / 1023.0).expect("block");
    dex.drop_cut_records();
    let m = Move::new(MoveKind::Feed, Point3::new(-60.0, 0.0, FLOOR), Point3::new(60.0, 0.0, FLOOR), None);
    simulate(&mut dex, &[SimOp { moves: &[m], radius: 0.95, ball: false, cone: None, corner: None }]).expect("cut");
    assert_eq!(dex.col(TOUCH).map(|k| dex.top_at(k)), Some(20.0), "the column does not show the slot");
    assert_eq!(dex.touch_top(TOUCH, 0.0, FINE), Err(NOT_KEPT));
}

#[test]
fn no_stock_at_the_touch_is_no_height() {
    let mut dex = long_block();
    let m = Move::new(MoveKind::Feed, Point3::new(-60.0, 0.0, -1.0), Point3::new(60.0, 0.0, -1.0), None);
    simulate(&mut dex, &[SimOp { moves: &[m], radius: 25.0, ball: false, cone: None, corner: None }]).expect("cut");
    assert_eq!(dex.touch_top(TOUCH, 0.0, FINE), Ok(None));
    assert_eq!(long_block().touch_top(Point2::new(5000.0, 0.0), 0.0, FINE), Ok(None));
}

#[test]
fn the_block_of_a_later_setup_counts_only_away_from_its_edge() {
    let clipped = |half: f64| {
        let mut dex = long_block();
        pass(&mut dex, 0.6, true);
        clip_columns_under(&mut dex, &Dexel::block(-half, -half, half, half, 19.0, 1.0).expect("block"));
        dex
    };
    assert_eq!(clipped(40.0).touch_top(TOUCH, 0.0, FINE), Ok(Some(19.0)));
    assert_eq!(clipped(40.0).touch_top(Point2::new(40.3, 0.0), 0.0, FINE), Err(CLIP_EDGE));
}

/// The quarter turn about X that takes Y to Z.
fn on_its_side(dex: Dexel) -> Dexel {
    let turn = CarryTurn::from_matrix([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]], [0.0; 3]).expect("turn");
    let CarryTurn::Side(side) = turn else { panic!("a side turn") };
    Body::on_floor(dex, 0.0).carry_side(&side).expect("carry").dex
}

/// The slot is open to Y+ and Z+. On its side the ray at X0 comes from Y+.
#[test]
fn a_turned_stock_is_read_through_its_cuts() {
    let mut dex = long_block();
    pass(&mut dex, 60.0, false);
    let turned = on_its_side(dex);
    // Y -19.8 is Z19.8 of the first setup, over the floor: the wall is the top.
    for (y, want) in [(-19.8, 60.0), (-19.4, 100.0)] {
        let z = turned.touch_top(Point2::new(0.0, y), -100.0, FINE).expect("read").expect("stock");
        assert!((z - want).abs() < 1e-3, "Y{y}: Z{z}");
    }
}

/// The reader samples a helix that it sees from the side, so its height there can
/// be too high by the step of the samples.
#[test]
fn a_helix_from_the_side_is_refused() {
    use crate::cl::{ArcMove, ArcPlane};
    let read = |drop: f64| {
        let mut dex = long_block();
        let (a, b) = (Point3::new(-30.0, 60.0, 15.0), Point3::new(30.0, 60.0, 15.0 - drop));
        let arc = ArcMove { center: Point2::new(0.0, 60.0), ccw: true, plane: ArcPlane::Xy };
        let m = Move { arc: Some(arc), ..Move::new(MoveKind::Feed, a, b, None) };
        simulate(&mut dex, &[SimOp { moves: &[m], radius: 25.0, ball: false, cone: None, corner: None }]).expect("cut");
        on_its_side(dex).touch_top(Point2::new(0.0, -17.0), -100.0, FINE)
    };
    assert_eq!(read(4.0), Err(SIDE_ARC));
    assert!(matches!(read(0.0), Ok(Some(_))), "a level arc is read exactly");
}
