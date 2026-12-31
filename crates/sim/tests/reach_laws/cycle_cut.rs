//! #10162 point 1, the reach row: a holder that strikes at the cut of a
//! Drill with the clearance at R stays a finding (#9651's chain). The
//! opening rapid stands inside the group (`first_move` at it): the cut
//! steps past it to the plunge, and the holder hit names the plunge. Red
//! with `first_move`: the mutation names the opening rapid, and the
//! finding moves off the cut. The fixture's opening rapid has real length
//! (Z5 down to the R plane at Z0); the generator states a zero-length rapid
//! at the seed on the at-R chain - the cut steps past the opening rapid in
//! either shape, and the real-length rapid keeps the geometry of the step
//! visible.
//!
//! Provenance: our own fixtures, specced from the #9651 chain shape at R and
//! the #10162 review point; no vendor material.
//!
//! Gate map: covers camcraft_sim::verify (reach, the cycle cut).

use camcraft_sim::cl::{Cycle, CycleKind, Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

fn rect(half_width: f64) -> Region {
    let l = Loop::new(vec![
        Point2::new(-half_width, -half_width),
        Point2::new(half_width, -half_width),
        Point2::new(half_width, half_width),
        Point2::new(-half_width, half_width),
    ]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("rect: {e:?}"),
    }
}

fn at(kind: MoveKind, a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move {
        rotary: None,
        kind,
        from: Point3::new(a.0, a.1, a.2),
        to: Point3::new(b.0, b.1, b.2),
        feed: if kind == MoveKind::Rapid { None } else { Some(80.0) },
        arc: None,
        axis: None,
    }
}

const DRILL: ToolGeom = ToolGeom {
    radius: 4.0,
    nose_radius: 0.0,
    flute_len: 20.0,
    shank_radius: 4.0,
    shank_len: 30.0,
    holder_radius: 15.0,
    holder_len: 40.0,
};
const CYCLE_HIT: Warning = Warning::ShankHit { at: 1, part: true, point: None, short_mm: 0.0 };

/// The #9651 chain shape at R: the opening rapid has real length (Z5 down to
/// the anchor at the R plane) and `first_move` stands at it, inside the
/// group; the cut steps past the rapid to the plunge. The geometry is
/// `plunge_depth`'s cycle row (R 0, the
/// plate 100 mm off, the bottom -55); only `first_move` differs - it names
/// the opening rapid here, the plunge there.
fn judge_at_r(bottom_z: f64) -> Vec<Warning> {
    let region = rect(100.0);
    let path = Toolpath {
        moves: vec![
            at(MoveKind::Rapid, (0.0, 0.0, 5.0), (0.0, 0.0, 0.0)),
            at(MoveKind::Feed, (0.0, 0.0, 0.0), (0.0, 0.0, bottom_z)),
        ],
        cycles: vec![Cycle {
            kind: CycleKind::Drill,
            xy: Point2::new(0.0, 0.0),
            r_z: 0.0,
            bottom_z,
            entry_z: 0.0,
            peck: 0.0,
            dwell: 0.0,
            first_move: 0,
            deep: None,
        }],
        ..Toolpath::default()
    };
    let cx = VerifyContext {
        region: &region,
        stock: Some(&region),
        tool: &DRILL,
        cutter: None,
        mode: Mode::Area,
        stock_top_z: 0.0,
        clearance_z: 10.0,
        gouge_tol: 0.05,
        z_tol: 0.05,
        ..Default::default()
    };
    verify(&path, &cx)
}

#[test]
fn the_holder_hit_stands_at_the_cut_not_at_the_opening_rapid() {
    // #10162 point 1: the reach row. The cut steps past the opening rapid to
    // the plunge; the holder hit names the plunge (at: 1). Red with
    // `first_move`: the mutation names the opening rapid (at: 0).
    assert_eq!(judge_at_r(-55.0), [CYCLE_HIT]);
    assert!(CYCLE_HIT.blocks_post());
}
