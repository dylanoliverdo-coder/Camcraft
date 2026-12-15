//! #4855 (review of PR #4759): the flute's finish allowance on an
//! envelope rapid out of a cut is at most the engagement of that cut.
//! A rapid that drives the edge deeper than where the cut left it is a
//! `RapidInPart` by the rapid law itself, not only by the column law.
//!
//! Provenance: our own fixtures, specced from the Prime Directive and
//! the shop rule "never traverse the part you keep"; no vendor material.
//!
//! Gate map: covers camcraft_sim::verify (engine, solid, solid_index).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, cube};
use camcraft_sim::verify::{Cutter, Mode, ToolGeom, VerifyContext, Warning, verify};

/// A 2 mm flat end mill: 8 mm flute, short shank and holder.
fn flat() -> ToolGeom {
    ToolGeom {
        radius: 1.0, nose_radius: 0.0, flute_len: 8.0,
        shank_radius: 1.0, shank_len: 20.0, holder_radius: 5.0, holder_len: 10.0,
    }
}

/// Judge `moves` in Envelope against the block X/Y [-10, 10], Z [0, 4]
/// with a finish tolerance of 0.1 mm and a gouge tolerance of 0.01 mm.
fn judge(moves: Vec<Move>) -> Vec<Warning> {
    let block = cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 4.0));
    judge_on(&block.facets, moves)
}

/// [`judge`] against any model inside the same stock.
fn judge_on(model: &[camcraft_sim::geometry::Triangle], moves: Vec<Move>) -> Vec<Warning> {
    let region = match Loop::new(vec![
        Point2::new(-10.0, -10.0), Point2::new(10.0, -10.0),
        Point2::new(10.0, 10.0), Point2::new(-10.0, 10.0),
    ]).and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("stock: {e:?}"),
    };
    let tool = flat();
    verify(&Toolpath::new(moves), &VerifyContext {
        region: &region, stock: Some(&region), model: Some(model),
        mode: Mode::Envelope, tool: &tool, cutter: Some(Cutter::flat(&tool)),
        stock_top_z: 4.0, clearance_z: 30.0, gouge_tol: 0.01, z_tol: 0.001,
        finish_tol: Some(0.1), ..Default::default()
    })
}

/// A zero-depth cut (the flat bottom rides the block top, Z 4) that ends
/// at (0, 0, 4), then one rapid to (dx, 0, 4 - dive).
fn out_of_a_zero_depth_cut(dx: f64, dive: f64) -> Vec<Warning> {
    let end = Point3::new(0.0, 0.0, 4.0);
    let cut = Move::new(MoveKind::Feed, Point3::new(-3.0, 0.0, 4.0), end, None);
    let rapid = Move::new(MoveKind::Rapid, end, Point3::new(dx, 0.0, 4.0 - dive), None);
    judge(vec![cut, rapid])
}

#[test]
fn a_rapid_that_dives_below_a_zero_depth_cut_is_a_rapid_in_part() {
    // The issue's pin: 0.05 mm (and 0.09 mm) below the cut's own end,
    // under the 0.1 mm finish tolerance, straight down and sideways.
    for (dx, dive) in [(0.0, 0.05), (0.0, 0.09), (2.0, 0.05), (2.0, 0.09)] {
        let w = out_of_a_zero_depth_cut(dx, dive);
        assert!(w.contains(&Warning::RapidInPart { at: 1 }), "dx {dx} dive {dive}: {w:?}");
        assert!(w.iter().any(Warning::blocks_post), "dx {dx} dive {dive}: {w:?}");
    }
}

#[test]
fn a_rapid_level_with_a_zero_depth_cut_stays_clear_of_the_rapid_law() {
    // Control: no dive, and a dive inside the gouge tolerance.
    for (dx, dive) in [(2.0, 0.0), (0.0, 0.005), (2.0, 0.005)] {
        let w = out_of_a_zero_depth_cut(dx, dive);
        assert!(!w.iter().any(|w| matches!(w, Warning::RapidInPart { .. })), "dx {dx} dive {dive}: {w:?}");
    }
}

/// A cut 0.05 mm into the block top (inside the 0.1 mm finish
/// tolerance), then one rapid by (dx, 0, -dive) under the same pose.
fn out_of_a_finish_depth_cut(dx: f64, dive: f64) -> Vec<Warning> {
    let end = Point3::new(0.0, 0.0, 3.95);
    let cut = Move::new(MoveKind::Feed, Point3::new(-3.0, 0.0, 3.95), end, None);
    let rapid = Move::new(MoveKind::Rapid, end, Point3::new(dx, 0.0, 3.95 - dive), None);
    judge(vec![cut, rapid])
}

#[test]
fn a_rapid_level_with_a_finish_depth_cut_keeps_that_cuts_engagement() {
    // Along the kerf at the cut's own depth: the finish law judged it.
    let w = out_of_a_finish_depth_cut(2.0, 0.0);
    assert!(!w.iter().any(|w| matches!(w, Warning::RapidInPart { .. })), "{w:?}");
}

#[test]
fn a_rapid_deeper_than_a_finish_depth_cut_is_a_rapid_in_part() {
    // 0.03 mm below the cut's end: 0.08 mm in, still under the finish
    // tolerance, but deeper than that cut went.
    for dx in [0.0, 2.0] {
        let w = out_of_a_finish_depth_cut(dx, 0.03);
        assert!(w.contains(&Warning::RapidInPart { at: 1 }), "dx {dx}: {w:?}");
    }
}

/// The block with a wall standing on it whose face is at X `wall_x`
/// (X [wall_x, 10], Z [4, 10]); a cut along Y that ends at (0, 0, 4),
/// the flat bottom on the block top (zero depth) and the flank biting
/// the wall by `1 - wall_x`; then one rapid to `to`.
fn out_of_a_side_wall_bite(wall_x: f64, to: Point3) -> Vec<Warning> {
    let mut model = cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 4.0)).facets.to_vec();
    model.extend_from_slice(&cube(Point3::new(wall_x, -10.0, 4.0), Point3::new(10.0, 10.0, 10.0)).facets);
    let end = Point3::new(0.0, 0.0, 4.0);
    let cut = Move::new(MoveKind::Feed, Point3::new(0.0, -3.0, 4.0), end, None);
    judge_on(&model, vec![cut, Move::new(MoveKind::Rapid, end, to, None)])
}

#[test]
fn a_side_wall_bite_licenses_no_dive_into_the_floor() {
    // PR #6586, first head: the flank's 0.05 / 0.08 mm in the wall (under
    // the 0.1 mm finish tolerance) is that cut's engagement sideways; the
    // tip had none, so a dive of 0.03 / 0.05 mm into the floor is ours.
    for (wall_x, dive) in [(0.95, 0.03), (0.92, 0.05), (0.92, 0.03)] {
        for dy in [0.0, 2.0] {
            let w = out_of_a_side_wall_bite(wall_x, Point3::new(0.0, dy, 4.0 - dive));
            assert!(w.contains(&Warning::RapidInPart { at: 1 }), "wall {wall_x} dive {dive} dy {dy}: {w:?}");
        }
    }
}

#[test]
fn a_rapid_along_a_side_wall_bite_keeps_that_cuts_engagement() {
    // Control: along the wall at the cut's own depth, and away from it.
    for to in [Point3::new(0.0, 3.0, 4.0), Point3::new(-2.0, 0.0, 4.0)] {
        let w = out_of_a_side_wall_bite(0.92, to);
        assert!(!w.iter().any(|w| matches!(w, Warning::RapidInPart { .. })), "to {to:?}: {w:?}");
    }
}

/// The block with a wall standing on it whose face is at X 1.5 (X
/// [1.5, 10], Z [4, 10]); the cut of [`out_of_a_finish_depth_cut`],
/// 0.05 mm into the block top and clear of the wall; then one rapid to
/// `to`.
fn out_of_a_finish_depth_cut_by_a_wall(to: Point3) -> Vec<Warning> {
    let mut model = cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 4.0)).facets.to_vec();
    model.extend_from_slice(&cube(Point3::new(1.5, -10.0, 4.0), Point3::new(10.0, 10.0, 10.0)).facets);
    let end = Point3::new(0.0, 0.0, 3.95);
    let cut = Move::new(MoveKind::Feed, Point3::new(-3.0, 0.0, 3.95), end, None);
    judge_on(&model, vec![cut, Move::new(MoveKind::Rapid, end, to, None)])
}

#[test]
fn a_tip_depth_licenses_no_step_into_a_wall() {
    // PR #6586 re-check: the tip's 0.05 mm in the floor is that cut's
    // engagement downward; the flank touched nothing, so a rapid at the
    // cut's own depth whose flank enters the wall by 0.04 / 0.08 mm
    // (under the 0.1 mm finish tolerance) is ours.
    for bite in [0.04, 0.08] {
        let w = out_of_a_finish_depth_cut_by_a_wall(Point3::new(0.5 + bite, 0.0, 3.95));
        assert!(w.contains(&Warning::RapidInPart { at: 1 }), "bite {bite}: {w:?}");
    }
    // Control: along the floor short of the wall, at the cut's depth.
    let w = out_of_a_finish_depth_cut_by_a_wall(Point3::new(0.4, 0.0, 3.95));
    assert!(!w.iter().any(|w| matches!(w, Warning::RapidInPart { .. })), "{w:?}");
}
