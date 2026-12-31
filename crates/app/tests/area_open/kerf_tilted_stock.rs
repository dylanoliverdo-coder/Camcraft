//! #5448: law (c4) on a Stock-sourced 2D Pocket under a compound index
//! (A30 B20), the stock a box laid along the frame. In the plane's frame
//! the verdict caps an uncut column at the corner max of the stock's
//! world box (local Z 58.2 here, for a stock whose own top is local Z
//! 10), so law (c4) read the first level - its tip at the stock's top, on
//! 22 mm of flute - as a shank 26 mm under uncut stock. The re-read
//! against the solids under the band had no stock to read: a Stock source
//! has no separate judged stock. It now reads the source itself, the
//! stock, turned into the frame: the pass is clear. The guard: the same
//! stock on 3 mm of flute, cut 10 deep in one level, keeps its word.
//!
//! Gate map (#5448): covers app::operation (generate, stock_top_law),
//! sim::verify (kerf_reach, kerf_stock_top).
//! Provenance: our own fixtures; the turn is Shepperd's textbook
//! matrix-to-quaternion method.

use super::*;
use camcraft_app::operation::Tilt;

// #5695: law (c)'s twin of this re-read, on a stepped stock given as a model.
#[path = "stepped_holder.rs"]
mod stepped_holder;
use camcraft_app::verify::Warning;

const A30B20: Tilt = Tilt { basis_version: 1, a_deg: 30.0, b_deg: 20.0, origin: [0.0; 3] };

/// In the frame: the stock box -10..70 x -10..50 x -40..10, its top at
/// local Z 10, and the catalog D10 with `flute` mm of flute. The stock's
/// turn takes the world axes onto the frame's u, v and tool axis, stored
/// (x, y, z, w): Shepperd's method, its positive-trace arm (a turn of
/// less than 180 degrees), checked against the frame's own door.
fn stocked(flute: f64) -> World {
    let f = A30B20.frame().expect("the A30 B20 frame");
    let m = |r: usize, c: usize| [f.u, f.v, f.axis][c][r];
    let tr = m(0, 0) + m(1, 1) + m(2, 2);
    assert!(tr > 0.0, "a turn of less than 180 degrees: {tr}");
    let s = (tr + 1.0).sqrt() * 2.0;
    let q = [(m(2, 1) - m(1, 2)) / s, (m(0, 2) - m(2, 0)) / s, (m(1, 0) - m(0, 1)) / s, 0.25 * s];
    let c = Point3::new(70.0, -10.0, 10.0);
    let (want, got) = (f.to_world(c) - f.to_world(Point3::new(0.0, 0.0, 0.0)), camcraft_app::geometry::quat_rotate_point(q, c));
    assert!((want.x - got.x).abs() + (want.y - got.y).abs() + (want.z - got.z).abs() < 1e-9, "the stock turn is the frame's: {want:?} vs {got:?}");
    let world = new_world();
    let mut h = History::default();
    let mut tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    tool.flute_len = flute;
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let loc = Location { pos: f.to_world(Point3::new(30.0, 20.0, -40.0)), rot: q };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 60.0, dz: 50.0 }, loc).expect("stock"));
    world
}

/// The Stock-sourced pocket on the A30 B20 plane, from local Z 10 down to
/// `bottom` in levels `step` apart.
fn shank_hits(world: &World, bottom: f64, step: f64) -> Vec<Warning> {
    let mut p = pocket(10.0, bottom);
    if let OpParams::Pocket { tilt, clearance_z, retract_z, stepdown, .. } = &mut p {
        *tilt = Some(A30B20);
        *clearance_z = Height::fixed(70.0);
        *retract_z = Some(Height::fixed(60.0));
        *stepdown = step;
    }
    let (path, warns) = operation::generate(world, &op(SrcRef::Stock, p, AreaControls::default()), "").expect("the pocket generates");
    assert!(path.moves.iter().any(|m| m.kind == MoveKind::Feed), "the pocket feeds");
    warns.into_iter().filter(|w| matches!(w, Warning::ShankHit { .. })).collect()
}

/// The tip at the stock's own top, then 5 under it, on 22 mm of flute:
/// the shank stands 17 mm or more over the stock everywhere. (The rapid
/// check's world-box reading of this turned stock is its own matter,
/// #5640, and is not asked here.)
#[test]
fn a_stock_pocket_on_a_compound_index_reads_the_turned_stock_not_its_world_box() {
    let hits = shank_hits(&stocked(22.0), 5.0, 5.0);
    assert!(hits.is_empty(), "no shank meets the turned stock: {hits:?}");
}

/// The guard: on 3 mm of flute, one level 10 under the stock's own top.
/// The shank runs 7 mm deep in the stock the plunge did not cut, and the
/// re-read against the turned stock bears that out.
#[test]
fn a_shank_under_the_turned_stock_top_keeps_its_word_on_a_compound_index() {
    let hits = shank_hits(&stocked(3.0), 0.0, 10.0);
    assert!(hits.iter().any(|w| matches!(w, Warning::ShankHit { part: false, .. })), "the shank in stock: {hits:?}");
}
