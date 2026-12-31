//! Tests of `prior_reread` (#6260): a dive, feed plunge and undercut into a ridge narrower than one cell stay convicted; our own fixtures.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;
use crate::stock_sim::{simulate, simulate_sure, Dexel, SimOp};
use crate::tools::ToolKind;

fn mv(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
    Move {
        rotary: None,
        kind,
        from: Point3::new(from.0, from.1, from.2),
        to: Point3::new(to.0, to.1, to.2),
        feed: (kind != MoveKind::Rapid).then_some(500.0),
        arc: None,
        axis: None,
    }
}

/// The block -3..3 (top Z 10, cell 0.375) faced to Z 5 by a 3 mm flat
/// end along x = -3.18 and x = 3.18 (#6224's fixture): the ridge
/// x = -0.18..0.18 stands 5 mm tall between the cell centres at
/// x = -0.1875 and 0.1875. The centre grid reads it as cut; the sure
/// grid keeps it. Both grids sit in one prior cell, as generate holds them.
fn ridge() -> PriorCell {
    let block = match Dexel::block(-3.0, -3.0, 3.0, 3.0, 10.0, 0.375) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    let moves = [
        mv(MoveKind::Feed, (-3.18, -10.0, 5.0), (-3.18, 10.0, 5.0)),
        mv(MoveKind::Feed, (3.18, -10.0, 5.0), (3.18, 10.0, 5.0)),
    ];
    let op = SimOp { moves: &moves, radius: 3.0, ball: false, cone: None, corner: None };
    let (mut centre, mut kept) = (block.clone(), block);
    if let Err(e) = simulate(&mut centre, &[op]).and_then(|()| simulate_sure(&mut kept, &[op])) {
        panic!("simulate: {e:?}");
    }
    let ridge_top = |d: &Dexel| d.col(crate::geo2d::Point2::new(0.1, 0.0)).map(|k| d.top_at(k));
    assert_eq!(ridge_top(&centre), Some(5.0), "the centre grid hides the ridge");
    assert_eq!(ridge_top(&kept), Some(10.0), "the sure grid keeps the ridge");
    PriorCell::of_grids(Some(centre), Some(kept))
}

/// The mesh of that block.
fn block_mesh() -> Vec<Triangle> {
    crate::geometry::cube(Point3::new(-3.0, -3.0, 0.0), Point3::new(3.0, 3.0, 10.0)).facets.to_vec()
}

fn on_block<'a>(stock: &'a [Triangle], tool: &'a ToolGeom) -> verify::VerifyContext<'a> {
    verify::VerifyContext { stock_facets: Some(stock), tool, gouge_tol: 0.01, z_tol: 1e-6, ..Default::default() }
}

/// A vertical descent at `x` on y = 0 from Z 15 to Z 6, after a rapid
/// over the block: move 1 is a rapid dive, or a feed plunge.
fn descent(x: f64, kind: MoveKind) -> Toolpath {
    Toolpath::new(vec![mv(MoveKind::Rapid, (-10.0, 0.0, 15.0), (x, 0.0, 15.0)), mv(kind, (x, 0.0, 15.0), (x, 0.0, 6.0))])
}

#[test]
fn a_dive_into_a_sub_cell_ridge_is_not_acquitted() {
    let dive = vec![Warning::RapidInStock { at: 1 }];
    let mut w = dive.clone();
    acquit_dives(&descent(0.0, MoveKind::Rapid), &end_mill_d2(), &mut ridge(), &on_block(&block_mesh(), &mill_d2()), None, None, &mut w);
    assert_eq!(w, dive, "the dive ends 4 mm inside the ridge");
    // The control: the same dive beside the ridge, over the faced floor.
    let mut w = dive;
    acquit_dives(&descent(-2.0, MoveKind::Rapid), &end_mill_d2(), &mut ridge(), &on_block(&block_mesh(), &mill_d2()), None, None, &mut w);
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn a_feed_plunge_into_a_sub_cell_ridge_is_not_acquitted() {
    let plunge = vec![Warning::PlungeTooDeep { at: 1, mm: 9.0, limit_mm: 2.0 }];
    let mut w = plunge.clone();
    acquit_dives(&descent(0.0, MoveKind::Plunge), &end_mill_d2(), &mut ridge(), &on_block(&block_mesh(), &mill_d2()), None, None, &mut w);
    assert_eq!(w, plunge, "the plunge bites 4 mm into the ridge, over its 2 mm limit");
    let mut w = plunge;
    acquit_dives(&descent(-2.0, MoveKind::Plunge), &end_mill_d2(), &mut ridge(), &on_block(&block_mesh(), &mill_d2()), None, None, &mut w);
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn an_undercut_plunge_into_a_sub_cell_ridge_is_not_acquitted() {
    // A 4 mm T-slot head, 2 mm high, on a 2 mm neck.
    let tool = crate::undercut::cutter(ToolKind::TSlot, 4.0, 2.0, 2.0, 20.0, 0.0);
    let geom = tool.geom();
    let lift = vec![Warning::UndercutLift { at: 1 }];
    let mut w = lift.clone();
    acquit_undercut(&descent(0.0, MoveKind::Plunge), &geom, Cutter::of(&tool), &mut ridge(), &mut w);
    assert!(w.contains(&Warning::UndercutLift { at: 1 }), "the head plunges into the ridge: {w:?}");
    // The control: the head's rim at x -2.6 +- 2 stays 0.6 mm clear of
    // the ridge, over the faced floor.
    let mut w = lift;
    acquit_undercut(&descent(-2.6, MoveKind::Plunge), &geom, Cutter::of(&tool), &mut ridge(), &mut w);
    assert!(w.is_empty(), "{w:?}");
}

/// The block's own square, the stock the ramp law reads (#5447).
fn block_region() -> crate::geo2d::Region {
    use crate::geo2d::{Loop, Point2, Region};
    let l = Loop::new(vec![Point2::new(-3.0, -3.0), Point2::new(3.0, -3.0), Point2::new(3.0, 3.0), Point2::new(-3.0, 3.0)]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("square: {e:?}"),
    }
}

/// A 2 mm flat end mill.
fn end_mill_d2() -> Tool {
    let (_, mill) = crate::tools::catalog().into_iter().find(|(_, t)| t.kind == ToolKind::EndMill).expect("an end mill");
    Tool { diameter: 2.0, ..mill }
}

/// Its geometry, as the laws read it.
fn mill_d2() -> ToolGeom {
    ToolGeom { radius: 1.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 1.0, shank_len: 20.0, holder_radius: 1.0, holder_len: 1.0 }
}

#[test]
fn a_steep_entry_into_a_sub_cell_ridge_is_not_acquitted() {
    // #5447 on #6260's grid: the ramp re-read reads the sure grid, so
    // a feed going straight down into the ridge the centre grid hides
    // keeps its (advisory) finding; beside the ridge, over the faced
    // floor, the program ahead acquits it.
    let (region, tool) = (block_region(), mill_d2());
    let cx = verify::VerifyContext { region: &region, tool: &tool, stock_top_z: 10.0, gouge_tol: 0.01, z_tol: 1e-6, max_ramp_deg: Some(5.0), ..Default::default() };
    let steep = vec![Warning::RampTooSteep { at: 1, deg: 90.0, limit_deg: 5.0, mm: 4.0 }];
    let mut w = steep.clone();
    acquit_ramps(&descent(0.0, MoveKind::Feed), &cx, &mut ridge(), &mut w);
    assert_eq!(w, steep, "the feed ends 4 mm inside the ridge");
    let mut w = steep;
    acquit_ramps(&descent(-2.0, MoveKind::Feed), &cx, &mut ridge(), &mut w);
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn a_plunge_down_a_proved_hole_stands_down_and_anywhere_else_stands() {
    // #7469: the hole at x = 0 is proved open to Z 5 for this tool.
    let hole = (crate::geo2d::Point2::new(0.0, 0.0), 5.0);
    // A plunge down the hole (tip Z 6, above the proved floor) stands down.
    let mut w = vec![Warning::CenterCutPlunge { at: 1 }];
    acquit_plunges_in_proved_holes(&descent(0.0, MoveKind::Plunge), &[hole], None, &mut w);
    assert!(w.is_empty(), "{w:?}");
    // A tip below the proved floor keeps its conviction.
    let deep = Toolpath::new(vec![
        mv(MoveKind::Rapid, (-10.0, 0.0, 15.0), (0.0, 0.0, 15.0)),
        mv(MoveKind::Plunge, (0.0, 0.0, 15.0), (0.0, 0.0, 4.0)),
    ]);
    let mut w = vec![Warning::CenterCutPlunge { at: 1 }];
    acquit_plunges_in_proved_holes(&deep, &[hole], None, &mut w);
    assert_eq!(w.len(), 1, "the tip at Z 4 is below the proved floor at Z 5: {w:?}");
    // Beside the hole, a rapid, and no proof all keep the conviction.
    let mut w = vec![Warning::CenterCutPlunge { at: 1 }];
    acquit_plunges_in_proved_holes(&descent(1.0, MoveKind::Plunge), &[hole], None, &mut w);
    assert_eq!(w.len(), 1, "x = 1 is outside the clearance ring of the hole: {w:?}");
    let mut w = vec![Warning::CenterCutPlunge { at: 1 }];
    acquit_plunges_in_proved_holes(&descent(0.0, MoveKind::Rapid), &[hole], None, &mut w);
    assert_eq!(w.len(), 1, "a rapid is not a plunge the proof acquits: {w:?}");
    let mut w = vec![Warning::CenterCutPlunge { at: 1 }];
    acquit_plunges_in_proved_holes(&descent(0.0, MoveKind::Plunge), &[], None, &mut w);
    assert_eq!(w.len(), 1, "no proof, no stand-down: {w:?}");
}

#[test]
fn a_plunge_into_a_flange_in_a_hole_drilled_ahead_is_refused_as_on_main() {
    // #7469 review: the acquittals are the prism footprint's alone. A
    // hole drilled ahead in a flange: the missed zone (#5681) reaches
    // the plunge's disc, so the proved-hole proof does not stand the
    // conviction down - the same plunge the zone-free call above acquits
    // is refused here. The block reads the zone's touch alone, not
    // metal above the tip, so the refusal is stricter than main: a low
    // flange below the tip is refused although main posts it, and the
    // strict answer stays.
    let hole = (crate::geo2d::Point2::new(0.0, 0.0), 5.0);
    let region = block_region();
    let zone = verify::MissedZone { region: &region, disc: 1.0 };
    let mut w = vec![Warning::CenterCutPlunge { at: 1 }];
    acquit_plunges_in_proved_holes(&descent(0.0, MoveKind::Plunge), &[hole], Some(zone), &mut w);
    assert_eq!(w.len(), 1, "the flange keeps main's verdict: {w:?}");
}
