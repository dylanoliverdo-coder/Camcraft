//! Tests of a leaning rapid over the walls that upright cuts ahead left (#9395): the grid of those cuts keeps a whole cell at each wall, and the proof of #9581 says what of it is metal; our own fixtures.

use super::super::super::dive_proof::{DiveProof, Place, RawMetal};
use super::super::super::rapid_stack::StandingStock;
use super::super::super::{leaning_stack_hits, leaning_stack_hits_under, leaning_stack_suspects};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{cube, Point3};
use crate::stock_sim::{simulate_sure, Columns, Dexel, SimOp};
use crate::tools::ToolGeom;
use crate::verify::{Cutter, VerifyContext, Warning};

const CELL: f64 = 0.375;

/// A pass of a mill of 12 mm along Y at `x`, to Z 10: it takes X `x - 6` to `x + 6`.
fn pass(x: f64) -> Move {
    Move::new(MoveKind::Feed, Point3::new(x, -40.0, 10.0), Point3::new(x, 40.0, 10.0), Some(500.0))
}

/// Whether a ball of 6 mm that leans 45 degrees toward +Y is named on a rapid along Y at `x`, 1 mm over the floor of `cuts`
/// in a block of 40 x 40 x 30 mm: read with the proof, and on the grid alone.
fn named(cuts: &[Move], x: f64) -> (bool, bool) {
    let block = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 30.0)).facets.to_vec();
    let tool = ToolGeom { radius: 3.0, nose_radius: 3.0, flute_len: 10.0, shank_radius: 1.5, shank_len: 40.0, holder_radius: 1.5, holder_len: 10.0 };
    let cutter = Some(Cutter { corner_r: 3.0, ..Cutter::flat(&tool) });
    let cx = VerifyContext { stock_facets: Some(&block), tool: &tool, cutter, stock_top_z: 30.0, clearance_z: 60.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let rapid = Move { axis: Some([0.0, half, half]), ..Move::new(MoveKind::Rapid, Point3::new(x, -3.0, 11.0), Point3::new(x, 3.0, 11.0), None) };
    let path = Toolpath::new(vec![rapid]);
    let ahead = [SimOp { moves: cuts, radius: 6.0, ball: false, cone: None, corner: None }];
    let mut grid = Dexel::from_facets(&block, CELL).expect("grid");
    simulate_sure(&mut grid, &ahead).expect("cut");
    let (prior, raw) = (Columns::of_grid(&grid), RawMetal::of(&cx, None));
    let places = [Place { cuts: ahead.to_vec(), ..Place::default() }];
    let proof = DiveProof { raw: &raw, prior: &prior, places: &places, own: None, radii: (0.0, 0.0), z_tol: 1e-3 };
    let proof = proof.cut_ahead();
    let stock = StandingStock { solid: None, outline: None, facets: None, prior: Some(&prior) };
    let suspects = leaning_stack_suspects(&path, &cx);
    let (mut proved, mut grid) = (Vec::new(), Vec::new());
    leaning_stack_hits_under(&path, &cx, &[], &suspects, (&stock, Some(&proof)), &mut proved);
    leaning_stack_hits(&path, &cx, &[], &suspects, &stock, &mut grid);
    // The shank stands over the flutes, so it is in a wall where they are.
    let words = |w: &[Warning]| w.len() <= 1 && w.iter().all(|w| matches!(w, Warning::RapidInStock { at: 0 } | Warning::ShankHit { at: 0, part: false, .. }));
    assert!(words(&proved) && words(&grid), "{proved:?} {grid:?}");
    (!proved.is_empty(), !grid.is_empty())
}

/// The places of a wall in its cell.
fn walls() -> impl Iterator<Item = f64> {
    (0..8).map(|k| 0.02 + CELL * f64::from(k) / 8.0)
}

/// Two cuts that overlap by 0.02 mm leave no metal. The grid keeps the cell that no cut alone takes, and names the rapid. A line
/// where two cuts only touch is not proved to be cut, as in #9581: that rapid is named, on the safe side.
#[test]
fn two_cuts_that_overlap_leave_nothing_and_a_ridge_between_them_is_named() {
    let mut whole_cells = 0;
    for wall in walls() {
        let (proved, grid) = named(&[pass(wall - 6.0), pass(wall + 5.98)], wall);
        assert!(!proved, "no metal at X {wall}");
        whole_cells += usize::from(grid);
        for ridge in [0.0, 0.02, 0.05, 0.1, 0.3, 1.0] {
            let cuts = [pass(wall - 6.0), pass(wall + 6.0 + ridge)];
            assert!(named(&cuts, wall).0, "a ridge of {ridge} mm at X {wall}");
        }
    }
    assert!(whole_cells > 0, "the grid alone names one: else this proves nothing");
}

/// The side of the ball is 3 mm from its tip. It is in the wall that a cut left, or beside it, by less than a cell.
#[test]
fn a_thin_contact_with_a_wall_that_a_cut_ahead_left_is_named() {
    for wall in walls() {
        let cuts = [pass(wall - 6.0)];
        for deep in [0.05, 0.1, 0.2, 0.5] {
            assert!(named(&cuts, wall - 3.0 + deep).0, "{deep} mm in the wall at X {wall}");
        }
        assert!(!named(&cuts, wall - 3.05).0, "0.05 mm beside the wall at X {wall}");
    }
}
