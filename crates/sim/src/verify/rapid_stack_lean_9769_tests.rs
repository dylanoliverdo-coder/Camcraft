//! #9769 unit tests: leaning cuts keep stock standing above their tilted
//! flute volume and acquit leaning rapids only inside swept air.

use super::*;
use crate::cl::{ArcMove, ArcPlane, Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Mesh, Point3, cube};
use crate::stock_sim::{Columns, Dexel};
use crate::tools::ToolGeom;
use crate::verify::probe::Cutter;
use crate::verify::rapid_stack_lean_sweep::READS;
use crate::verify::types::{Mode, VerifyContext, Warning};

fn block_30() -> (Mesh, Region) {
    let solid = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 30.0));
    let corner = |x: f64, y: f64| Point2::new(x, y);
    let ring = Loop::new(vec![corner(-30.0, -30.0), corner(30.0, -30.0), corner(30.0, 30.0), corner(-30.0, 30.0)]).expect("loop");
    (solid, Region::new(vec![ring]).expect("region"))
}

fn tool_with(flute_len: f64, shank_len: f64, holder_d: f64, holder_len: f64) -> ToolGeom {
    ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len,
        shank_radius: 3.0,
        shank_len,
        holder_radius: holder_d * 0.5,
        holder_len,
    }
}

fn lean_x(deg: f64) -> [f64; 3] {
    let r = deg.to_radians();
    [r.sin(), 0.0, r.cos()]
}

fn go(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64), axis: [f64; 3]) -> Move {
    let p = |(x, y, z): (f64, f64, f64)| Point3::new(x, y, z);
    Move { rotary: None, kind, from: p(from), to: p(to), feed: None, arc: None, axis: Some(axis) }
}

fn context<'a>(outline: &'a Region, tool: &'a ToolGeom, ball: bool) -> VerifyContext<'a> {
    let cutter = Some(Cutter { corner_r: if ball { tool.radius } else { 0.0 }, ..Cutter::flat(tool) });
    VerifyContext { stock: Some(outline), region: outline, tool, cutter, mode: Mode::Boundary, stock_top_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() }
}

/// What the law says of the holder. The flutes of the rapids here stand in raw metal
/// under the swath, and #9395 names that with a word of its own: `RapidInStock`.
fn verify_one(moves: Vec<Move>, tool: &ToolGeom, ball: bool) -> Vec<Warning> {
    verify_ahead(moves, tool, ball, None)
}

/// [`verify_one`] after a program ahead that cut nothing, on a grid of `cell` mm.
fn verify_ahead(moves: Vec<Move>, tool: &ToolGeom, ball: bool, cell: Option<f64>) -> Vec<Warning> {
    let path = Toolpath::new(moves);
    let (solid, outline) = block_30();
    let cx = context(&outline, tool, ball);
    let grid = cell.map(|cell| Dexel::block(-30.0, -30.0, 30.0, 30.0, 30.0, cell).expect("block"));
    let prior = grid.as_ref().map(Columns::of_grid);
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: prior.as_ref() };
    let mut w = Vec::new();
    leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
    w.retain(|w| !matches!(w, Warning::RapidInStock { .. }));
    w
}

#[test]
fn a_leaning_cut_leaves_standing_stock_above_the_tool() {
    let t = tool_with(10.0, 15.0, 50.0, 25.0);
    // Leaning cut along Y at X = 0, Z = 10, tilted 60 deg toward +X:
    // its 10 mm flutes stay below Z = 17.6 mm. The rapid at tip (-18, 0, 33)
    // leaning -60 deg puts its 50 mm holder rim into uncut metal around Z ~ 23.8 mm.
    let cut = go(MoveKind::Feed, (0.0, -20.0, 10.0), (0.0, 20.0, 10.0), lean_x(60.0));
    let rapid = go(MoveKind::Rapid, (-18.0, 0.0, 33.0), (-18.0, 0.0, 33.0), lean_x(-60.0));
    assert_eq!(verify_one(vec![cut, rapid], &t, false), vec![Warning::ShankHit { at: 1, part: false, point: None, short_mm: 0.0 }]);
}

#[test]
fn a_leaning_rapid_inside_air_swept_by_leaning_cuts_is_clear() {
    // 8 mm holder (r = 4 > cutter r = 3) at s = 22..26, 45 deg lean.
    let t = tool_with(20.0, 2.0, 8.0, 4.0);
    // Three parallel 45 deg cuts at X = -7, -5, -3, Z = 10 clear a swath
    // covering Z - X in [8.76, 21.24], leaving Z = 25..30 standing above.
    let cuts = [-7.0, -5.0, -3.0].map(|x| go(MoveKind::Feed, (x, -20.0, 10.0), (x, 20.0, 10.0), lean_x(45.0)));
    // Rapid tip at (-14, -5..5, 1) puts the 8 mm holder strictly inside Z - X in [9.34, 20.66].
    let rapid = go(MoveKind::Rapid, (-14.0, -5.0, 1.0), (-14.0, 5.0, 1.0), lean_x(45.0));
    let mut seq = cuts.to_vec();
    seq.push(rapid);
    assert_eq!(verify_one(seq, &t, false), vec![]);
    assert_eq!(verify_one(vec![rapid], &t, false), vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }]);
}

#[test]
fn a_ball_nose_leaning_cut_and_turning_cut_model_exact_flute_volume() {
    let t = tool_with(20.0, 2.0, 8.0, 4.0);
    // Overlapping turning cuts clear the swath around Z - X = 15, leaving Z = 25..30 standing.
    // The first and the last are there for the half cell of the lattice round the holder.
    let cuts = vec![
        go(MoveKind::Feed, (-8.0, -10.0, 10.0), (-8.0, 10.0, 10.0), lean_x(45.0)),
        go(MoveKind::Feed, (-7.0, -10.0, 10.0), (-7.0, 10.0, 10.0), lean_x(45.0)),
        go(MoveKind::Feed, (-5.0, -10.0, 10.0), (-5.0, 10.0, 10.0), [0.705, -0.05, 0.707]),
        go(MoveKind::Feed, (-3.0, -10.0, 10.0), (-3.0, 10.0, 10.0), [0.705, 0.05, 0.707]),
        go(MoveKind::Feed, (-2.0, -10.0, 10.0), (-2.0, 10.0, 10.0), [0.705, 0.05, 0.707]),
    ];
    let rapid_in_kerf = go(MoveKind::Rapid, (-14.0, -2.0, 1.0), (-14.0, 2.0, 1.0), lean_x(45.0));
    let rapid_above_kerf = go(MoveKind::Rapid, (-14.0, 0.0, 10.0), (-14.0, 0.0, 10.0), lean_x(45.0));
    let mut clear = cuts.clone();
    clear.push(rapid_in_kerf);
    assert_eq!(verify_one(clear, &t, true), vec![]);
    let mut hit = cuts;
    hit.push(rapid_above_kerf);
    assert_eq!(verify_one(hit, &t, true), vec![Warning::ShankHit { at: 5, part: false, point: None, short_mm: 0.0 }]);
}

/// A cut clears a rapid after it, and no rapid before it.
#[test]
fn a_leaning_cut_after_the_rapid_clears_nothing() {
    let t = tool_with(20.0, 2.0, 8.0, 4.0);
    let cuts = [-7.0, -5.0, -3.0].map(|x| go(MoveKind::Feed, (x, -20.0, 10.0), (x, 20.0, 10.0), lean_x(45.0)));
    let rapid = go(MoveKind::Rapid, (-14.0, -5.0, 1.0), (-14.0, 5.0, 1.0), lean_x(45.0));
    let mut seq = vec![rapid];
    seq.extend(cuts);
    assert_eq!(verify_one(seq, &t, false), vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }]);
}

/// The pre-read of PR #9812: a leaning arc before a leaning rapid. Three arcs of a large
/// circle cut the swath that three lines cut above. A rapid in it is still clear, so the
/// law refuses no good program for the tolerance that an arc gives away. One 3 mm
/// higher up the tool is in metal.
#[test]
fn a_leaning_rapid_in_air_that_leaning_arcs_cut_is_clear() {
    let t = tool_with(20.0, 2.0, 8.0, 4.0);
    // Radius 200 about X 193, 195, 197: 0.13 mm from its line at Y 7.
    let arcs = [-7.0, -5.0, -3.0].map(|x: f64| {
        let dx = 200.0 - (200.0f64 * 200.0 - 100.0).sqrt();
        let arc = ArcMove { center: Point2::new(x + 200.0, 0.0), ccw: false, plane: ArcPlane::Xy };
        Move { arc: Some(arc), ..go(MoveKind::Feed, (x + dx, -10.0, 10.0), (x + dx, 10.0, 10.0), lean_x(45.0)) }
    });
    let with = |z: f64| {
        let mut seq = arcs.to_vec();
        seq.push(go(MoveKind::Rapid, (-14.0, -2.0, z), (-14.0, 2.0, z), lean_x(45.0)));
        verify_one(seq, &t, false)
    };
    assert_eq!(with(1.0), vec![], "in the swath");
    assert_eq!(with(4.0), vec![Warning::ShankHit { at: 3, part: false, point: None, short_mm: 0.0 }], "over it");
}

/// The pre-read of PR #9812: a corner of the lattice is read one time and not for each
/// of the four cells round it, with the same verdict.
#[test]
fn a_clear_rapid_reads_each_corner_of_its_lattice_one_time() {
    let t = tool_with(20.0, 2.0, 8.0, 4.0);
    let mut seq = [-7.0, -5.0, -3.0].map(|x| go(MoveKind::Feed, (x, -20.0, 10.0), (x, 20.0, 10.0), lean_x(45.0))).to_vec();
    seq.push(go(MoveKind::Rapid, (-14.0, -5.0, 1.0), (-14.0, 5.0, 1.0), lean_x(45.0)));
    let path = Toolpath::new(seq);
    let (solid, outline) = block_30();
    let cx = context(&outline, &t, false);
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: None };
    let poses = midpose::poses(&path);
    let upright = upright_only_path(&path, &poses, cx.mode).expect("leaning cuts");
    let (rest, cuts) = (Rest::new(&upright, &cx, cx.gouge_tol, &[]), LeaningCuts::new(&path, &poses, &cx, 0.0));
    let tool = Tool::of(&cx).expect("a tool");
    let Reading::Low(ways) = read(&path.moves[3], poses[3], &tool, Part::Stack, &cx) else { panic!("the rapid is under the top") };
    let placed: Vec<_> = ways.into_iter().flatten().collect();
    READS.with(|r| r.set(0));
    assert!(!meets(&rest, &cuts, (&stock, None), &Rapid { path: &path, poses: &poses, at: 3, discs: None }, &placed, false));
    let reads = READS.with(std::cell::Cell::get);
    assert!(reads > 0 && reads <= 20_000, "{reads} readings");
}

/// The findings of a rapid along Y under a flange of the part, Z 20 to 28 over the whole
/// block. Nothing is cut. The low rim of the holder, `d` wide and `len` long, is at `rim`.
fn under_a_flange(deg: f64, rim: (f64, f64), (d, len): (f64, f64)) -> Vec<Warning> {
    let (solid, outline) = block_30();
    let flange = cube(Point3::new(-30.0, -30.0, 20.0), Point3::new(30.0, 30.0, 28.0));
    let t = tool_with(8.0, 4.0, d, len);
    let (s, c) = deg.to_radians().sin_cos();
    // The rim is 12 mm up the axis and half of `d` across it.
    let (x, z) = (rim.0 - (12.0 * s + 0.5 * d * c), rim.1 - (12.0 * c - 0.5 * d * s));
    let path = Toolpath::new(vec![go(MoveKind::Rapid, (x, -5.0, z), (x, 5.0, z), lean_x(deg))]);
    let cx = VerifyContext {
        stock: Some(&outline),
        region: &outline,
        model: Some(&flange.facets),
        tool: &t,
        mode: Mode::Envelope,
        stock_top_z: 30.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        ..Default::default()
    };
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: None };
    let mut w = Vec::new();
    leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
    w
}

/// The review of PR #9812: the low rim of a leaning holder in raw stock under a flange of
/// the part, on a path that cuts nothing. The band reaches higher than the flange's plane.
#[test]
fn the_low_rim_in_raw_stock_under_a_flange_is_named() {
    for deg in [30.0, 45.0, 60.0] {
        for deep in [1.0, 2.0, 4.0] {
            assert_eq!(under_a_flange(deg, (-30.0 + deep, 10.0), (50.0, 5.0)), vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }], "{deg} degrees, {deep} mm in");
        }
    }
}

/// The second review of PR #9812: upright cuts up to Y 25.85, then a rapid 45 degrees off
/// the upright that puts the low rim of the holder at Y 26.16, Z -9.19. That is raw stock
/// under a ledge of the part. The cuts are of this path or of the program ahead.
#[test]
fn the_low_rim_past_the_upright_cuts_under_a_ledge_is_named() {
    let solid = cube(Point3::new(-60.0, -60.0, -20.0), Point3::new(60.0, 60.0, 30.0));
    let ring = Loop::new([(-60.0, -60.0), (60.0, -60.0), (60.0, 60.0), (-60.0, 60.0)].map(|(x, y)| Point2::new(x, y)).to_vec()).expect("loop");
    let outline = Region::new(vec![ring]).expect("region");
    let t = tool_with(8.0, 4.0, 50.0, 25.0);
    let (up, half) = ([0.0, 0.0, 1.0], std::f64::consts::FRAC_1_SQRT_2);
    let rapids = [((0.0, -40.0, 200.0), (0.0, -40.0, 0.0)), ((0.0, -40.0, 0.0), (0.0, 0.0, 0.0))].map(|(a, b)| go(MoveKind::Rapid, a, b, [0.0, half, half]));
    let rows = (0..42).map(|k| -60.0 + 2.0 * f64::from(k)).chain([22.85]);
    let cuts: Vec<Move> = rows.map(|y| go(MoveKind::Feed, (-60.0, y, -15.0), (60.0, y, -15.0), up)).collect();
    let mut ahead = Dexel::block(-60.0, -60.0, 60.0, 60.0, 30.0, 0.5).expect("block");
    for k in 0..ahead.nx * ahead.ny {
        if ahead.center(k % ahead.nx, k / ahead.nx).y < 25.85 {
            ahead.lower(k, -15.0);
        }
    }
    let ahead = Columns::of_grid(&ahead);
    for (under, prior) in [27.0, 28.0, 29.0].into_iter().flat_map(|z| [(z, None), (z, Some(&ahead))]) {
        let ledge = cube(Point3::new(-60.0, 25.9, under), Point3::new(60.0, 60.0, 30.0));
        let web = cube(Point3::new(-60.0, 50.0, -20.0), Point3::new(60.0, 60.0, under));
        let part = [&ledge.facets[..], &web.facets[..]].concat();
        let mut moves = if prior.is_none() { cuts.clone() } else { Vec::new() };
        moves.extend(rapids);
        let (path, last) = (Toolpath::new(moves.clone()), moves.len() - 1);
        let cx = VerifyContext {
            stock: Some(&outline),
            region: &outline,
            model: Some(&part),
            tool: &t,
            mode: Mode::Envelope,
            stock_top_z: 30.0,
            gouge_tol: 0.01,
            z_tol: 1e-3,
            ..Default::default()
        };
        let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior };
        let mut w = Vec::new();
        leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
        assert_eq!(w, vec![Warning::ShankHit { at: last, part: false, point: None, short_mm: 0.0 }], "ledge from Z {under}, program ahead: {}", prior.is_some());
    }
}

/// The same for the points of the lattice: the rim is 2 mm beside the block, so the side of
/// the holder alone is in it. Near the edge a holder 30 degrees off the upright reaches past
/// the flange, and its low side is under the flange at each point.
#[test]
fn the_side_of_a_holder_in_raw_stock_under_a_flange_is_named() {
    assert_eq!(under_a_flange(30.0, (-32.0, 2.0), (12.0, 25.0)), vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }]);
}

#[path = "rapid_stack_lean_sure_tests.rs"]
mod sure_tests;
