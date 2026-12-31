//! #5448: law (c4) judges an upright band no wider than the cutter above
//! the flutes. Law (c) excuses such a band as standing in the flutes'
//! kerf, but the kerf reaches only the flute length above the tip. A D10
//! cutter with 15 mm of flute and a D10 shank runs an outside contour
//! round a made-up 40 x 30 part, 25 mm below the top of an 80 x 60 block:
//! in one level the shank runs in 10 mm of solid stock and every contour
//! move is a shank hit; in 5 mm levels, with a 25 mm flute, or as a plunge
//! (a hole cut all the way down) it is clear. A ramp that goes deeper
//! into the block than the flutes reach, and an arbor narrower than its
//! head, are read the same way. The program ahead that faced the block below the flutes' reach
//! acquits the hit; one that left the block above it does not. A program ahead whose grid covers
//! less than the block (a body carried in from an earlier setup, cut smaller) leaves air past its
//! edge, as law (c)'s re-read reads it: the hit is acquitted there, and a tall column on the grid
//! still convicts.
//!
//! A plunge is never convicted. And the stock's top under the tool: a column no move has cut is
//! read at the stock's highest point, so a level pass 1 mm into the floor of a recess whose
//! walls stand 8 mm above the setup's stock was named on its short flute. The stock and part
//! solids under the band acquit it (`acquit_kerf_by_stock_top`), a sloped stock at its own
//! height there; stock that really stands over the pass, a wall under the band, a holder under
//! the walls' top, an open shell and a conviction that is not law (c4)'s keep it.
//!
//! Provenance: our own fixtures, specced from the #5448 report and the
//! shop rule that the axial depth of cut stays within the flute length;
//! no vendor material.
//!
//! Gate map: covers camcraft_sim::verify (kerf_reach, kerf_stock_top, reach,
//! prior::acquit_reach_by_prior).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::stock_sim::{Columns, Dexel};
use camcraft_sim::verify::{Cutter, Mode, ToolGeom, VerifyContext, Warning, acquit_kerf_by_stock_top, verify, verify_bodies_with_prior};

/// The block's top.
pub(super) const TOP: f64 = 40.0;

/// The block's bounds (x0, y0, x1, y1).
const BLOCK: [f64; 4] = [-40.0, -30.0, 40.0, 30.0];

fn sq(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    let pts = vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)];
    match Loop::new(pts) {
        Ok(l) => l,
        Err(e) => panic!("loop: {e:?}"),
    }
}

fn reg(loops: Vec<Loop>) -> Region {
    match Region::new(loops) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

pub(super) fn mv(kind: MoveKind, a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    let feed = (kind != MoveKind::Rapid).then_some(500.0);
    Move::new(kind, Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), feed)
}

/// A D10 end mill with `flute` mm of flute, a shank of radius `shank_r`
/// 35 long and a D40 holder.
pub(super) fn mill(flute: f64, shank_r: f64) -> ToolGeom {
    ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: flute, shank_radius: shank_r, shank_len: 35.0, holder_radius: 20.0, holder_len: 40.0 }
}

/// The outside contour of the 40 x 30 part at `z`: four feeds round
/// X +-25, Y +-20 from the corner (25, -20).
fn ring(m: &mut Vec<Move>, z: f64) {
    let c = [(25.0, -20.0), (25.0, 20.0), (-25.0, 20.0), (-25.0, -20.0), (25.0, -20.0)];
    for k in 0..4 {
        m.push(mv(MoveKind::Feed, (c[k].0, c[k].1, z), (c[k + 1].0, c[k + 1].1, z)));
    }
}

/// A rapid over the corner, a plunge to the first level, each level's
/// ring, a feed down to the next.
fn contour(levels: &[f64]) -> Vec<Move> {
    let mut m = vec![mv(MoveKind::Rapid, (25.0, -20.0, 50.0), (25.0, -20.0, 45.0))];
    let mut z0 = 45.0;
    for &z in levels {
        m.push(mv(MoveKind::Plunge, (25.0, -20.0, z0), (25.0, -20.0, z)));
        ring(&mut m, z);
        z0 = z;
    }
    m
}

fn path(moves: Vec<Move>) -> Toolpath {
    Toolpath { moves, ..Toolpath::default() }
}

/// `moves` with `tool` in `mode`: round the part (`part`) or over the
/// whole block.
/// `prior`: the program ahead's grid, its top and its bounds (x0, y0, x1, y1).
pub(super) fn judge_with(moves: &[Move], tool: &ToolGeom, mode: Mode, part: bool, prior: Option<(f64, [f64; 4])>) -> Vec<Warning> {
    judge_cutter(moves, tool, None, mode, part, prior)
}

/// [`judge_with`] with the real tip of the tool.
pub(super) fn judge_cutter(moves: &[Move], tool: &ToolGeom, cutter: Option<Cutter>, mode: Mode, part: bool, prior: Option<(f64, [f64; 4])>) -> Vec<Warning> {
    let block = || sq(-40.0, -30.0, 40.0, 30.0);
    let region = if part { reg(vec![block(), sq(-20.0, -15.0, 20.0, 15.0)]) } else { reg(vec![block()]) };
    let stock = reg(vec![block()]);
    let cx = VerifyContext {
        region: &region,
        stock: Some(&stock),
        tool,
        cutter,
        mode,
        stock_top_z: TOP,
        clearance_z: 50.0,
        gouge_tol: 0.01,
        z_tol: 0.05,
        ..Default::default()
    };
    let p = path(moves.to_vec());
    let Some((top, [x0, y0, x1, y1])) = prior else { return verify(&p, &cx) };
    let dex = match Dexel::block(x0, y0, x1, y1, top, 0.5) {
        Ok(d) => d,
        Err(e) => panic!("prior: {e:?}"),
    };
    verify_bodies_with_prior(&p, &cx, &[], || Some(Columns::of_grid(&dex)), 0.05)
}

fn judge(moves: &[Move], tool: &ToolGeom) -> Vec<Warning> {
    judge_with(moves, tool, Mode::Boundary, true, None)
}

/// The moves the shank law named on stock, in order.
pub(super) fn shank_hits(w: &[Warning]) -> Vec<usize> {
    w.iter()
        .filter_map(|w| match *w {
            Warning::ShankHit { at, part, .. } => {
                assert!(!part, "the band's disc is inside the cutter's: stock, never the part: {w:?}");
                Some(at)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn one_level_deeper_than_the_flutes_puts_the_shank_in_stock() {
    let w = judge(&contour(&[15.0]), &mill(15.0, 5.0));
    // The plunge (1) cut its own column; every ring move runs the shank
    // through the 10 mm of block the flutes left above Z 30.
    assert_eq!(shank_hits(&w), vec![2, 3, 4, 5], "{w:?}");
    assert!(w.iter().any(Warning::blocks_post), "a shank in stock holds the post: {w:?}");
}

#[test]
fn levels_within_the_flute_keep_the_shank_clear() {
    let w = judge(&contour(&[35.0, 30.0, 25.0, 20.0, 15.0]), &mill(15.0, 5.0));
    assert_eq!(shank_hits(&w), Vec::<usize>::new(), "{w:?}");
}

#[test]
fn a_flute_that_reaches_the_level_keeps_the_shank_clear() {
    // 25 mm of flute: exactly the depth.
    let w = judge(&contour(&[15.0]), &mill(25.0, 5.0));
    assert_eq!(shank_hits(&w), Vec::<usize>::new(), "{w:?}");
}

#[test]
fn a_plunge_cuts_its_own_column_all_the_way_down() {
    let moves = [mv(MoveKind::Rapid, (30.0, 0.0, 50.0), (30.0, 0.0, 45.0)), mv(MoveKind::Plunge, (30.0, 0.0, 45.0), (30.0, 0.0, 15.0))];
    assert_eq!(shank_hits(&judge(&moves, &mill(15.0, 5.0))), Vec::<usize>::new());
}

#[test]
fn a_plunge_that_starts_under_the_stocks_highest_point_is_not_convicted() {
    // A spot drill's cycle on a floor 8 mm under the stock's highest point - the walls round a
    // recess, or a pocket an earlier operation cut: 4.5 mm of flute, the plunge from 2 mm over
    // the floor to 1 mm into it. 34 + 4.5 is under the top, and nothing stands over the hole.
    let spot = mill(4.5, 5.0);
    let hole = [mv(MoveKind::Rapid, (0.0, 0.0, 50.0), (0.0, 0.0, 34.0)), mv(MoveKind::Plunge, (0.0, 0.0, 34.0), (0.0, 0.0, 31.0))];
    assert_eq!(shank_hits(&judge_with(&hole, &spot, Mode::Area, false, None)), Vec::<usize>::new());
    // A feed that takes the tool to the same point through the block is the move the law names.
    let fed = [
        mv(MoveKind::Rapid, (-50.0, 0.0, 50.0), (-50.0, 0.0, 34.0)),
        mv(MoveKind::Feed, (-50.0, 0.0, 34.0), (0.0, 0.0, 34.0)),
        mv(MoveKind::Plunge, (0.0, 0.0, 34.0), (0.0, 0.0, 31.0)),
    ];
    assert_eq!(shank_hits(&judge_with(&fed, &spot, Mode::Area, false, None)), vec![1]);
}

#[test]
fn a_ramp_deeper_than_the_flutes_reach_puts_the_shank_in_stock() {
    let ramp = |z1: f64| [mv(MoveKind::Rapid, (-30.0, 0.0, 50.0), (-30.0, 0.0, TOP)), mv(MoveKind::Feed, (-30.0, 0.0, TOP), (10.0, 0.0, z1))];
    let tool = mill(15.0, 5.0);
    // Down 30 in one pass: from Z 25 the block ahead stands over the flutes.
    assert_eq!(shank_hits(&judge_with(&ramp(10.0), &tool, Mode::Area, false, None)), vec![1]);
    // Down 12: within the flutes the whole way.
    assert_eq!(shank_hits(&judge_with(&ramp(28.0), &tool, Mode::Area, false, None)), Vec::<usize>::new());
}

#[test]
fn an_arbor_narrower_than_its_head_is_read_the_same_way() {
    let arbor = mill(15.0, 3.0);
    assert_eq!(shank_hits(&judge(&contour(&[15.0]), &arbor)), vec![2, 3, 4, 5]);
    assert_eq!(shank_hits(&judge(&contour(&[35.0, 30.0, 25.0, 20.0, 15.0]), &arbor)), Vec::<usize>::new());
}

#[test]
fn the_program_ahead_that_faced_below_the_flutes_reach_acquits_the_hit() {
    let (moves, tool) = (contour(&[15.0]), mill(15.0, 5.0));
    // Faced to Z 28: under the flutes' reach (Z 30) everywhere.
    let w = judge_with(&moves, &tool, Mode::Boundary, true, Some((28.0, BLOCK)));
    assert_eq!(shank_hits(&w), Vec::<usize>::new(), "{w:?}");
    // Faced only to Z 35: 5 mm still stands over the flutes.
    let w = judge_with(&moves, &tool, Mode::Boundary, true, Some((35.0, BLOCK)));
    assert_eq!(shank_hits(&w), vec![2, 3, 4, 5], "{w:?}");
}

#[test]
fn past_a_program_ahead_smaller_than_the_block_is_air() {
    let (moves, tool) = (contour(&[15.0]), mill(15.0, 5.0));
    // The body carried in stands only to X +-27, Y +-22: the shank's disc
    // round the ring reaches X +-30, Y +-25, over the block the setup
    // declares but past every column the program ahead holds.
    let carried = [-27.0, -22.0, 27.0, 22.0];
    let w = judge_with(&moves, &tool, Mode::Boundary, true, Some((28.0, carried)));
    assert_eq!(shank_hits(&w), Vec::<usize>::new(), "{w:?}");
    // Its columns 5 mm over the flutes' reach still meet the shank.
    let w = judge_with(&moves, &tool, Mode::Boundary, true, Some((35.0, carried)));
    assert_eq!(shank_hits(&w), vec![2, 3, 4, 5], "{w:?}");
}

/// A D10 cutter with `flute` mm of flute, a D10 shank `shank` long and a
/// D50 holder over it.
pub(super) fn short(flute: f64, shank: f64) -> ToolGeom {
    ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: flute, shank_radius: 5.0, shank_len: shank, holder_radius: 25.0, holder_len: 40.0 }
}

fn quad(a: Point3, b: Point3, c: Point3, d: Point3, f: &mut Vec<Triangle>) {
    f.push(Triangle::new(a, b, c));
    f.push(Triangle::new(a, c, d));
}

fn flip(t: &Triangle) -> Triangle {
    Triangle::new(t.a, t.c, t.b)
}

/// The made-up part as one closed, outward shell: a 100 x 60 block, Z -4
/// to 16, with a 60 x 30 recess from its top down to Z 8. `floor` false
/// leaves the recess's two floor facets out: an open shell.
pub(super) fn tray(floor: bool) -> Vec<Triangle> {
    let outer = cube(Point3::new(-50.0, -30.0, -4.0), Point3::new(50.0, 30.0, 16.0)).facets;
    let recess = cube(Point3::new(-30.0, -15.0, 8.0), Point3::new(30.0, 15.0, 16.0)).facets;
    let mut f: Vec<Triangle> = outer.iter().take(2).cloned().collect(); // bottom
    f.extend(outer.iter().skip(4).cloned()); // sides
    let o = [(-50.0, -30.0), (50.0, -30.0), (50.0, 30.0), (-50.0, 30.0)];
    let i = [(-30.0, -15.0), (30.0, -15.0), (30.0, 15.0), (-30.0, 15.0)];
    let p = |(x, y): (f64, f64)| Point3::new(x, y, 16.0);
    for k in 0..4 {
        let n = (k + 1) % 4;
        quad(p(o[k]), p(o[n]), p(i[n]), p(i[k]), &mut f); // the top, ringed round the recess
    }
    if floor {
        f.extend(recess.iter().take(2).map(flip));
    }
    f.extend(recess.iter().skip(4).map(flip)); // the recess's walls
    f
}

/// The setup's stock: the block's outline, Z -4 up to `top`.
pub(super) fn slab(top: f64) -> Vec<Triangle> {
    cube(Point3::new(-50.0, -30.0, -4.0), Point3::new(50.0, 30.0, top)).facets.to_vec()
}

/// A level pass at Z 7, 1 mm into the recess floor, along Y from -5 to 5
/// at X `x` (move 2, after a rapid and a plunge).
fn with_pass<T>(x: f64, tool: &ToolGeom, excess: f64, f: impl FnOnce(&Toolpath, &VerifyContext) -> T) -> T {
    let moves = vec![
        mv(MoveKind::Rapid, (x, -5.0, 45.0), (x, -5.0, 10.0)),
        mv(MoveKind::Plunge, (x, -5.0, 10.0), (x, -5.0, 7.0)),
        mv(MoveKind::Feed, (x, -5.0, 7.0), (x, 5.0, 7.0)),
    ];
    over_the_tray(moves, tool, excess, f)
}

/// `moves` over the tray's block, with the stock's highest point at the
/// walls' top (Z 16) on a model `excess` coarser than promised: `f` gets
/// the path and its context.
pub(super) fn over_the_tray<T>(moves: Vec<Move>, tool: &ToolGeom, excess: f64, f: impl FnOnce(&Toolpath, &VerifyContext) -> T) -> T {
    let block = reg(vec![sq(-50.0, -30.0, 50.0, 30.0)]);
    let cx = VerifyContext {
        region: &block,
        stock: Some(&block),
        tool,
        mode: Mode::Area,
        stock_top_z: 16.0,
        clearance_z: 45.0,
        gouge_tol: 0.01,
        z_tol: 0.05,
        model_excess: excess,
        ..Default::default()
    };
    f(&path(moves), &cx)
}

/// The shank's hits on that pass as the laws give them, and after the
/// re-read against `solids`.
fn floor_pass(x: f64, tool: &ToolGeom, excess: f64, solids: &[&[Triangle]]) -> (Vec<usize>, Vec<usize>) {
    with_pass(x, tool, excess, |p, cx| {
        let mut w = verify(p, cx);
        let before = shank_hits(&w);
        acquit_kerf_by_stock_top(p, cx, &[], solids, 0.05, &mut w);
        (before, shank_hits(&w))
    })
}

#[test]
fn a_pass_under_walls_higher_than_its_stock_is_acquitted_by_the_solids() {
    // The stock stands to Z 8, the recess floor; the walls round it to Z 16. 7 + 4.5 < 16: read
    // at the stock's highest point the shank runs in stock.
    let (before, after) = floor_pass(0.0, &short(4.5, 40.5), 0.0, &[&slab(8.0), &tray(true)]);
    assert_eq!(before, vec![2], "the over-read this re-read is for");
    assert_eq!(after, Vec::<usize>::new(), "nothing stands over Z 8 under the shank");
}

#[test]
fn stock_that_stands_over_the_pass_keeps_the_hit() {
    // The same job with the stock really 16 tall: the pass runs 9 mm under its top.
    let (before, after) = floor_pass(0.0, &short(4.5, 40.5), 0.0, &[&slab(16.0), &tray(true)]);
    assert_eq!((before, after), (vec![2], vec![2]));
}

#[test]
fn a_wall_beside_the_shank_is_clear_and_one_under_it_keeps_the_hit() {
    let solids: [&[Triangle]; 2] = [&slab(8.0), &tray(true)];
    // The wall at X 30 is 1 mm from the shank.
    assert_eq!(floor_pass(24.0, &short(4.5, 40.5), 0.0, &solids), (vec![2], vec![]));
    // The shank's disc reaches X 31.5, over the wall's top.
    assert_eq!(floor_pass(26.5, &short(4.5, 40.5), 0.0, &solids), (vec![2], vec![2]));
}

#[test]
fn a_holder_under_the_walls_top_keeps_the_hit() {
    // A 3 mm shank: the D50 holder comes down to Z 14.5, over walls that stand to Z 16 at
    // Y +-15. Law (c) names the plunge (1) and the pass (2). The plunge is not law (c4)'s word;
    // the pass is read again, and stands because the holder does not clear the solids.
    let (before, after) = floor_pass(0.0, &short(4.5, 3.0), 0.0, &[&slab(8.0), &tray(true)]);
    assert_eq!((before, after), (vec![1, 2], vec![1, 2]), "the word may be law (c)'s: its band must clear the solids too");
}

#[test]
fn a_conviction_that_is_not_the_kerf_laws_keeps_its_verdict() {
    let solids: [&[Triangle]; 2] = [&slab(8.0), &tray(true)];
    let reread = |tool: &ToolGeom, given: &[Warning]| {
        with_pass(0.0, tool, 0.0, |p, cx| {
            let mut w = given.to_vec();
            acquit_kerf_by_stock_top(p, cx, &[], &solids, 0.05, &mut w);
            w
        })
    };
    // 9.5 mm of flute reach Z 16.5 from the pass, over the stock's highest point: law (c4) does
    // not name the pass, so a stock word on it is law (c)'s, re-read since #5695 by its bands:
    // the holder stands 45 mm over the walls' top.
    let other = [Warning::ShankHit { at: 2, part: false, point: None, short_mm: 0.0 }];
    assert_eq!(reread(&short(9.5, 35.5), &other), Vec::<Warning>::new());
    // A hit on the part is never law (c4)'s.
    let on_part = [Warning::ShankHit { at: 2, part: true, point: None, short_mm: 0.0 }];
    assert_eq!(reread(&short(4.5, 40.5), &on_part), on_part.to_vec());
}

/// The block's outline as a wedge: Z -4 up to a top that climbs from
/// Z 8 at X -50 to Z 16 at X 50.
fn wedge() -> Vec<Triangle> {
    let lift = |p: Point3| if p.z > 0.0 { Point3::new(p.x, p.y, 8.0 + (p.x + 50.0) * 0.08) } else { p };
    slab(16.0).iter().map(|t| Triangle::new(lift(t.a), lift(t.b), lift(t.c))).collect()
}

#[test]
fn a_sloped_stock_is_read_at_its_own_height_under_the_band() {
    let solids: [&[Triangle]; 1] = [&wedge()];
    // At X -40 the stock stands to Z 9.2 under the shank, inside the flutes' reach from the
    // pass (Z 11.5), though its far end stands to Z 16.
    assert_eq!(floor_pass(-40.0, &short(4.5, 40.5), 0.0, &solids), (vec![2], vec![]));
    // At X 30 it stands to Z 14.8 under the shank.
    assert_eq!(floor_pass(30.0, &short(4.5, 40.5), 0.0, &solids), (vec![2], vec![2]));
}

#[test]
fn an_open_shell_acquits_nothing() {
    let (before, after) = floor_pass(0.0, &short(4.5, 40.5), 0.0, &[&slab(8.0), &tray(false)]);
    assert_eq!((before, after), (vec![2], vec![2]), "a solid that is not closed bounds nothing");
}

#[test]
fn a_coarse_model_lifts_every_top_by_its_excess() {
    // The stock stands to Z 11.503: 7 um under the flutes' reach from the pass (11.51).
    let solids: [&[Triangle]; 2] = [&slab(11.503), &tray(true)];
    assert_eq!(floor_pass(0.0, &short(4.5, 40.5), 0.0, &solids), (vec![2], vec![]));
    // A model 5 um coarser than promised may stand at 11.508, over the reach it is then held to (11.505).
    assert_eq!(floor_pass(0.0, &short(4.5, 40.5), 0.005, &solids), (vec![2], vec![2]));
}
