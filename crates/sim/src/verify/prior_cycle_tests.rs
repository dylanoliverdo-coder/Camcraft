//! The #9651 pin of the reach acquittal at the R plane: a cycle chain
//! that opens with the zero-length opening rapid. The exemption names
//! the cycle's cut - the plunge past the opening rapid - and a holder
//! hit at the cut stands; the same read acquits a traverse over the
//! cleared stock. Our own fixtures: a made-up block on the small lattice
//! of `prior_tests.rs`.

use super::*;
use crate::cl::{Cycle, CycleKind, Move};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::Dexel;

/// A 40 x 40 block, top Z 25, that an earlier operation faced to `z`
/// right across (the fixture of `prior_tests.rs`, made here because the
/// two files are separate modules).
fn faced(z: f64) -> Dexel {
    let mut d = match Dexel::block(-20.0, -20.0, 20.0, 20.0, 25.0, 0.25) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            if let Some(k) = d.col(d.center(ix, iy)) {
                d.lower(k, z);
            }
        }
    }
    d
}

/// The chain a Drill op states with the clearance AT the R plane
/// (#9651): the zero-length opening rapid at the stock top, the plunge
/// to Z 10, the lift back to R, then a traverse over the block at
/// Z 25. The cycle record stamps `first_move` at the opening rapid, and
/// the cut is the plunge (index 1).
fn drill_at_r() -> Toolpath {
    let mv = |kind: MoveKind, a: (f64, f64, f64), b: (f64, f64, f64), feed: Option<f64>| Move {
        rotary: None,
        kind,
        from: Point3::new(a.0, a.1, a.2),
        to: Point3::new(b.0, b.1, b.2),
        feed,
        arc: None,
        axis: None,
    };
    Toolpath {
        moves: vec![
            mv(MoveKind::Rapid, (0.0, 0.0, 25.0), (0.0, 0.0, 25.0), None),
            mv(MoveKind::Plunge, (0.0, 0.0, 25.0), (0.0, 0.0, 10.0), Some(100.0)),
            mv(MoveKind::Rapid, (0.0, 0.0, 10.0), (0.0, 0.0, 25.0), None),
            mv(MoveKind::Feed, (0.0, 0.0, 25.0), (10.0, 0.0, 25.0), Some(500.0)),
        ],
        cycles: vec![Cycle {
            kind: CycleKind::Drill,
            xy: Point2::new(0.0, 0.0),
            r_z: 25.0,
            bottom_z: 10.0,
            entry_z: 25.0,
            peck: 0.0,
            dwell: 0.0,
            first_move: 0,
            deep: None,
        }],
        notes: Vec::new(),
        comps: Vec::new(),
        threads: Vec::new(),
        probes: Vec::new(),
        breaks: Vec::new(),
        plasma: None,
        skipped: 0,
        lost: Vec::new(),
    }
}

#[test]
fn at_r_the_cycle_cut_keeps_its_holder_hit_while_the_traverse_is_acquitted() {
    // #9651: the clearance sits at the R plane, so the chain opens with
    // the zero-length opening rapid and the cut is the plunge past it.
    // The holder hit at the cut stands: the acquittal does not reach the
    // move that cuts the hole. The traverse over the same cleared stock
    // reads as cleared, and its hit is acquitted.
    use super::super::types::ToolGeom;
    let tool = ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 10.0,
        shank_radius: 3.0,
        shank_len: 0.0,
        holder_radius: 15.0,
        holder_len: 30.0,
    };
    let cx = VerifyContext { tool: &tool, stock_top_z: 25.0, gouge_tol: 0.01, z_tol: 1e-6, ..Default::default() };
    let mut w = vec![
        Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 },
        Warning::ShankHit { at: 3, part: false, point: None, short_mm: 0.0 },
    ];
    acquit_reach_by_prior(&drill_at_r(), &cx, &[], &Columns::of_grid(&faced(5.0)), 1e-3, 1, &mut w);
    assert_eq!(
        w,
        vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }],
        "the cut keeps its holder hit; the traverse over the cleared stock is acquitted: {w:?}"
    );
}
