//! Tests of law (d7) (#9056): the shank and the holder on a leaning rapid; our own fixtures.

use super::*;
use crate::geo2d::{Loop, Region};
use crate::geometry::{Mesh, Triangle, cube};
use crate::stock_sim::{Columns, Dexel};
use crate::tools::ToolGeom;
use crate::verify::verify;

#[path = "rapid_stack_lean_turn_tests.rs"]
mod turns;

/// A 6 mm cutter with a holder of `holder_d` from 12 mm over the tip.
fn tool(holder_d: f64) -> ToolGeom {
    ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 8.0, shank_radius: 3.0, shank_len: 4.0, holder_radius: holder_d / 2.0, holder_len: 25.0 }
}

/// The issue's block: 100 x 100, its top at Z 30, and its outline.
fn block() -> (Mesh, Region) {
    let solid = cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, 30.0));
    let corner = |x: f64, y: f64| Point2::new(x, y);
    let ring = Loop::new(vec![corner(-50.0, -50.0), corner(50.0, -50.0), corner(50.0, 50.0), corner(-50.0, 50.0)]).expect("loop");
    (solid, Region::new(vec![ring]).expect("region"))
}

/// The axis `deg` off the upright, toward +Y.
fn lean(deg: f64) -> Option<[f64; 3]> {
    Some([0.0, deg.to_radians().sin(), deg.to_radians().cos()])
}

fn go(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64), axis: Option<[f64; 3]>) -> Move {
    let p = |(x, y, z): (f64, f64, f64)| Point3::new(x, y, z);
    Move { rotary: None, kind, from: p(from), to: p(to), feed: None, arc: None, axis }
}

/// The issue's rapid: 40 mm along X at `z`, through the middle of the block.
fn hop(z: f64, axis: Option<[f64; 3]>) -> Move {
    go(MoveKind::Rapid, (-20.0, 0.0, z), (20.0, 0.0, z), axis)
}

/// The findings of `verify` and of this law after it. `verify` does not get
/// `prior`: a tip in the raw block is its `RapidInStock` also where the program
/// ahead cut. [`alone`] reads such a row.
fn judged(moves: Vec<Move>, tool: &ToolGeom, mode: Mode, prior: Option<&Dexel>) -> Vec<Warning> {
    findings(moves, tool, mode, prior, true)
}

/// The findings of this law alone.
fn alone(moves: Vec<Move>, tool: &ToolGeom, mode: Mode, prior: Option<&Dexel>) -> Vec<Warning> {
    findings(moves, tool, mode, prior, false)
}

fn findings(moves: Vec<Move>, tool: &ToolGeom, mode: Mode, prior: Option<&Dexel>, after_verify: bool) -> Vec<Warning> {
    let (solid, outline) = block();
    let path = Toolpath::new(moves);
    let cx = VerifyContext { stock: Some(&outline), region: &outline, tool, mode, stock_top_z: 30.0, clearance_z: 50.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let columns = prior.map(Columns::of_grid);
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: columns.as_ref() };
    let mut w = if after_verify { verify(&path, &cx) } else { Vec::new() };
    w.retain(|w| matches!(w, Warning::RapidInStock { .. } | Warning::ShankHit { .. }));
    leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
    w
}

fn one(m: Move, holder_d: f64) -> Vec<Warning> {
    judged(vec![m], &tool(holder_d), Mode::Boundary, None)
}

fn hit(at: usize) -> Vec<Warning> {
    vec![Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }]
}

/// The block on a grid, each column of `cut` lowered to Z 5.
fn grid(cut: impl Fn(Point2) -> bool) -> Dexel {
    let mut d = Dexel::block(-50.0, -50.0, 50.0, 50.0, 30.0, 0.5).expect("block");
    for k in 0..d.nx * d.ny {
        if cut(d.center(k % d.nx, k / d.nx)) {
            d.lower(k, 5.0);
        }
    }
    d
}

/// The table of the issue. The holder's lowest point is
/// `tip + 12 cos - R sin`: 21.8, 25.6, 19.8, 32.4 and 30.8.
#[test]
fn the_rows_of_the_issue() {
    assert_eq!(one(hop(31.0, lean(45.0)), 50.0), hit(0), "8.2 mm in the block");
    assert_eq!(one(hop(31.0, lean(30.0)), 63.0), hit(0), "4.4 mm in the block");
    assert_eq!(one(hop(29.0, lean(45.0)), 50.0), vec![Warning::RapidInStock { at: 0 }], "the tip's own law, one word");
    // #9395: the rim of the flutes is 2.12 mm under the tip.
    assert_eq!(one(hop(31.0, lean(45.0)), 20.0), vec![Warning::RapidInStock { at: 0 }], "a small holder rides over, the flutes do not");
    assert_eq!(one(hop(32.2, lean(45.0)), 20.0), vec![], "the whole tool rides over");
    assert_eq!(one(hop(40.0, lean(45.0)), 50.0), vec![], "a high rapid rides over");
}

/// The boundary in Z: the holder's low rim is 9.192 mm under the tip.
#[test]
fn the_low_rim_decides_not_the_tip() {
    assert_eq!(one(hop(39.1, lean(45.0)), 50.0), hit(0), "0.09 mm under the top");
    assert_eq!(one(hop(39.3, lean(45.0)), 50.0), vec![], "0.1 mm over it");
}

/// A tip beside the block has no column under it. The holder over the edge does.
#[test]
fn a_tip_beside_the_block_is_read_too() {
    let beside = |y: f64, toward: f64| go(MoveKind::Rapid, (-20.0, y, 10.0), (20.0, y, 10.0), lean(toward));
    assert_eq!(one(beside(-60.0, 45.0), 50.0), hit(0), "leaning over the block");
    assert_eq!(one(beside(-60.0, -45.0), 50.0), vec![], "leaning away from it");
}

/// Without a solid the outline says where the raw stock stands, to its cap.
#[test]
fn without_a_solid_the_outline_bounds_the_block() {
    let (_, outline) = block();
    let t = tool(50.0);
    let named = |toward: f64| {
        let path = Toolpath::new(vec![go(MoveKind::Rapid, (-20.0, -60.0, 10.0), (20.0, -60.0, 10.0), lean(toward))]);
        let cx = VerifyContext { region: &outline, tool: &t, mode: Mode::Boundary, stock_top_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
        let stock = StandingStock { solid: None, outline: Some(&outline), facets: None, prior: None };
        let mut w = Vec::new();
        leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
        w
    };
    assert_eq!(named(45.0), hit(0), "leaning over the block");
    assert_eq!(named(-45.0), vec![], "leaning away from it");
}

/// #9350, #9360: an outline from slices can end inside the metal. The facets are
/// read there. The block stands on its edge: a square of 60 mm across the corners,
/// its widest line at Z 0. This outline ends 10 mm inside that line.
#[test]
fn metal_past_the_outline_is_read_from_the_facets() {
    let on_edge = |p: Point3| Point3::new(p.x, 15.0 * (p.y - p.z), 15.0 * (p.y + p.z));
    let square = cube(Point3::new(-50.0, -1.0, -1.0), Point3::new(50.0, 1.0, 1.0));
    let solid: Vec<Triangle> = square.facets.iter().map(|t| Triangle::new(on_edge(t.a), on_edge(t.b), on_edge(t.c))).collect();
    let corner = |x: f64, y: f64| Point2::new(x, y);
    let ring = Loop::new(vec![corner(-50.0, -20.0), corner(50.0, -20.0), corner(50.0, 20.0), corner(-50.0, 20.0)]).expect("loop");
    let short = Region::new(vec![ring]).expect("region");
    let t = tool(50.0);
    // Leaning 45 degrees: the top rim of the holder's far end is the nearest to the
    // block, 43.8 mm from the tip in Y and 8.5 mm over it.
    let named = |y: f64, facets: Option<&[Triangle]>| {
        let path = Toolpath::new(vec![go(MoveKind::Rapid, (-20.0, y, -8.5), (20.0, y, -8.5), lean(45.0))]);
        let cx = VerifyContext { region: &short, tool: &t, mode: Mode::Boundary, stock_top_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
        let stock = StandingStock { solid: None, outline: Some(&short), facets, prior: None };
        let mut w = Vec::new();
        leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
        w
    };
    assert_eq!(named(-68.0, Some(&solid)), hit(0), "the holder is in the block");
    assert_eq!(named(-68.0, None), vec![], "the outline alone does not reach it");
    assert_eq!(named(-76.0, Some(&solid)), vec![], "the holder stops short of the block");
}

#[test]
fn what_the_program_ahead_cut_is_air() {
    let rapid = || vec![hop(31.0, lean(45.0))];
    let ahead = |d: &Dexel| judged(rapid(), &tool(50.0), Mode::Boundary, Some(d));
    assert_eq!(ahead(&grid(|_| false)), hit(0), "nothing cut there");
    assert_eq!(ahead(&grid(|_| true)), vec![], "the whole block cut down");
    assert_eq!(ahead(&grid(|c| c.x < 0.0)), hit(0), "a half of it still stands");
}

/// This path mills the ground under the whole tool, then leans over it.
#[test]
fn what_this_path_cut_before_the_rapid_is_air() {
    let own = || -> Vec<Move> {
        (0..=50).map(|k| -50.0 + 2.0 * f64::from(k)).map(|y| go(MoveKind::Feed, (-50.0, y, 5.0), (50.0, y, 5.0), None)).collect()
    };
    // The long shank keeps the holder of the feeds over the block.
    let t = ToolGeom { flute_len: 30.0, ..tool(50.0) };
    let named = |moves: Vec<Move>| judged(moves, &t, Mode::Boundary, None);
    // Holder from 34 mm: low rim at tip + 34 cos 60 - 25 sin 60 = tip - 4.65.
    let rapid = || hop(31.0, lean(60.0));
    assert_eq!(named(vec![rapid()]), hit(0), "raw ground");
    let mut after = own();
    after.push(rapid());
    assert_eq!(named(after), vec![], "the ground is cut");
    let mut before = vec![rapid()];
    before.extend(own());
    assert_eq!(named(before), hit(0), "a later cut is no alibi");
}

/// The pose is modal and turns on the move: each case leans somewhere on it.
#[test]
fn a_held_pose_and_a_turn_are_read() {
    let up = Some([0.0, 0.0, 1.0]);
    let high = go(MoveKind::Rapid, (-20.0, 0.0, 60.0), (-20.0, 0.0, 60.0), lean(45.0));
    assert_eq!(judged(vec![high, hop(31.0, None)], &tool(50.0), Mode::Boundary, None), hit(1), "a held pose");
    assert_eq!(judged(vec![high, hop(31.0, up)], &tool(50.0), Mode::Boundary, None), hit(1), "leaves the lean");
    let start = go(MoveKind::Rapid, (-20.0, 0.0, 60.0), (-20.0, 0.0, 60.0), lean(-50.0));
    assert_eq!(judged(vec![start, hop(36.0, lean(50.0))], &tool(50.0), Mode::Boundary, None), hit(1), "between two leans");
}

/// A swing at a standstill whose pose turns in both letters. Over ground that
/// the program ahead cut to Z 5 it is clean. A block that only the poses
/// between the two ends reach is named.
#[test]
fn a_turn_in_two_letters_reads_the_stock() {
    let (s, c) = 60.0f64.to_radians().sin_cos();
    let at = (0.0, 0.0, 24.0);
    let swing = || vec![go(MoveKind::Rapid, at, at, Some([-s, 0.0, c])), go(MoveKind::Rapid, at, at, Some([0.0, -s, c]))];
    let named = |g: &Dexel| alone(swing(), &tool(20.0), Mode::Boundary, Some(g));
    assert_eq!(named(&grid(|p| p.x > -11.0 || p.y > -11.0)), hit(1), "a block under the turn");
    assert_eq!(named(&grid(|_| true)), vec![], "only air under the swing");
}

/// No step of a turn is over [`STEP`], whichever letters it turns in: only a
/// walk at its count cap is too coarse to read.
#[test]
fn each_step_of_a_turn_is_short_enough_to_read() {
    use crate::cl::{ArcMove, ArcPlane, angles_to_axis};
    let leans = [[0.0, -60.0], [60.0, 0.0], [-75.0, 20.0], [80.0, 85.0], [30.0, -90.0], [-5.0, 40.0]];
    let axis = |l: [f64; 2]| angles_to_axis([l[0], l[1], 0.0]).expect("axis");
    let still = hop(31.0, None);
    let still = Move { to: still.from, ..still };
    let round = go(MoveKind::Rapid, (10.0, 0.0, 40.0), (-10.0, 0.0, 45.0), None);
    let round = Move { arc: Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy }), ..round };
    for (from, to) in leans.iter().flat_map(|a| leans.iter().map(move |b| (*a, *b))).filter(|(a, b)| a != b) {
        for m in [still, hop(31.0, None), round] {
            let (at, widest) = places(&m, (Some(axis(from)), Some(axis(to))), 37.0, 0.01).expect("places");
            assert!(widest <= STEP + 1e-6, "{from:?} to {to:?}: a step of {widest} mm in {} places", at.len());
        }
    }
    let (at, widest) = places(&still, (Some(axis([0.0, 100.0])), Some(axis([0.0, -100.0]))), 37.0, 0.01).expect("places");
    assert!(widest <= STEP + 1e-6, "B100 to B-100: a step of {widest} mm in {} places", at.len());
    let (at, widest) = places(&still, (Some([1.0, 0.0, 0.0]), Some([-1.0, 0.0, 0.0])), 37.0, 0.01).expect("places");
    assert!(widest <= STEP + 1e-6, "B90 to B-90: a step of {widest} mm in {} places", at.len());
    let (at, widest) = places(&still, (Some([0.0, 1.0, 0.0]), Some([0.0, -1.0, 0.0])), 37.0, 0.01).expect("places");
    assert!(widest <= STEP + 1e-6, "A-90 to A90: a step of {widest} mm in {} places", at.len());
}

/// From B 100 to B -100 the letters go through the upright, but a machine can go
/// the short way, under the tip. The rim of the holder is 0.25 mm over the block
/// at both ends (61.3 + 37 cos 100 - 25 sin 100) and 5.7 mm in it on the short way.
#[test]
fn a_turn_that_can_go_two_ways_round_stays_named() {
    let at = |z: f64| (0.0, 0.0, z);
    let b = |deg: f64| Some([deg.to_radians().sin(), 0.0, deg.to_radians().cos()]);
    let swing = |z: f64| vec![go(MoveKind::Rapid, at(z), at(z), b(100.0)), go(MoveKind::Rapid, at(z), at(z), b(-100.0))];
    assert_eq!(alone(swing(61.3), &tool(50.0), Mode::Boundary, None), hit(1));
    assert_eq!(alone(swing(80.0), &tool(50.0), Mode::Boundary, None), vec![], "clear each way");
}

/// #9729: every turn of more than 180 degrees in B whose short way round comes
/// under the stock top is named, also when the ends clear the block by more
/// than one pose step.
#[test]
fn a_turn_over_180_in_b_is_named_when_the_short_way_meets_the_block() {
    let t = tool(50.0);
    let reach = t.flute_len + t.shank_len + t.holder_len;
    let tip_z = |deg: f64, over_block: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        30.0 + over_block - (reach * c - t.holder_radius * s)
    };
    let swing = |from_deg: f64, to_deg: f64, over_block: f64| {
        let z = tip_z(from_deg.abs(), over_block);
        let b = |d: f64| Some([d.to_radians().sin(), 0.0, d.to_radians().cos()]);
        vec![go(MoveKind::Rapid, (0.0, 0.0, z), (0.0, 0.0, z), b(from_deg)), go(MoveKind::Rapid, (0.0, 0.0, z), (0.0, 0.0, z), b(to_deg))]
    };
    for over in [0.1, 0.4, 0.8, 1.5, 3.0, 5.0] {
        assert_eq!(alone(swing(100.0, -100.0, over), &t, Mode::Boundary, None), hit(1), "B100..-100 with ends {over} mm over block");
    }
    assert_eq!(alone(swing(-100.0, 100.0, 0.8), &t, Mode::Boundary, None), hit(1), "B-100..100 with ends 0.8 mm over block");
    assert_eq!(alone(swing(100.0, -100.0, 0.8), &t, Mode::Envelope, None), hit(1), "Envelope mode with ends 0.8 mm over block");
    assert_eq!(alone(swing(91.0, -91.0, 0.8), &t, Mode::Boundary, None), hit(1), "B91..-91 with ends 0.8 mm over block");
    assert_eq!(alone(swing(90.1, -90.1, 0.1), &t, Mode::Boundary, None), hit(1), "B90.1..-90.1 with ends 0.1 mm over block");
    assert_eq!(alone(swing(100.0, -100.0, 0.8), &t, Mode::Boundary, Some(&grid(|_| true))), vec![], "clear over cut-down air");
}

/// Down through the block is a hit in any direction. A run back up the tool's
/// own axis is clear here: the far end of the holder starts over the block.
#[test]
fn a_run_up_the_own_axis_reads_the_far_end_alone_and_one_down_it_the_stack() {
    let s = 45f64.to_radians().sin();
    let (low, high) = ((0.0, 0.0, 31.0), (0.0, 40.0 * s, 31.0 + 40.0 * s));
    assert_eq!(one(go(MoveKind::Rapid, high, low, lean(45.0)), 50.0), hit(0));
    assert_eq!(one(go(MoveKind::Rapid, low, high, lean(45.0)), 50.0), vec![]);
    assert_eq!(one(go(MoveKind::Rapid, low, (0.0, 0.0, 80.0), lean(45.0)), 50.0), hit(0), "straight up is across the lean");
}

/// `mm` up the axis `deg` from the tip `from`.
fn lift(from: (f64, f64, f64), deg: f64, mm: f64) -> Move {
    let (s, c) = deg.to_radians().sin_cos();
    go(MoveKind::Rapid, from, (from.0, from.1 + mm * s, from.2 + mm * c), lean(deg))
}

/// The far end of the holder goes where the stack never stood. At the start the
/// low rim of the far end is at Y 43.8, Z 28.5 (45 degrees) and Y 44.5, Z 17.9
/// (60 degrees). Each tip starts in the raw block, in what the program ahead cut.
#[test]
fn a_run_up_the_own_axis_into_a_wall_is_named() {
    let named = |m: Move, wall: f64| alone(vec![m], &tool(50.0), Mode::Boundary, Some(&grid(|c| c.y < wall)));
    assert_eq!(named(lift((0.0, 0.0, 20.0), 45.0, 10.0), 44.5), hit(0), "0.8 mm in the wall");
    assert_eq!(named(lift((0.0, 0.0, 21.0), 60.0, 10.0), 45.0), hit(0), "12 mm in the wall");
    assert_eq!(named(lift((0.0, 0.0, 21.0), 60.0, 10.0), 80.0), vec![], "no wall in the block");
    assert_eq!(named(lift((0.0, 0.0, 21.0), 60.0, 0.1), 46.0), vec![], "it stops short of the wall");
}

/// The same with no program ahead: this path mills the block up to a wall at
/// Y 44, leans high over the block, goes down its axis, feeds toward the wall
/// and runs back up its axis. Only that last run meets the wall.
#[test]
fn a_run_up_the_own_axis_into_a_wall_this_path_left_is_named() {
    let t = ToolGeom { flute_len: 30.0, ..tool(50.0) };
    let (s, c) = 60f64.to_radians().sin_cos();
    // The tip `mm` up the axis from the deepest place of the approach.
    let up = |mm: f64| (0.0, -40.0 + mm * s, 15.0 + mm * c);
    let run = |to: f64| {
        // Rows of 2 mm, no more apart than the cutter is wide, to the wall.
        let last = to - 3.0;
        let rows = (0..50).map(|k| -50.0 + 2.0 * f64::from(k)).take_while(|y| *y < last).chain([last]);
        let mut moves: Vec<Move> = rows.map(|y| go(MoveKind::Feed, (-50.0, y, 5.0), (50.0, y, 5.0), None)).collect();
        moves.push(go(MoveKind::Rapid, (50.0, last, 5.0), (50.0, last, 80.0), None));
        moves.push(go(MoveKind::Rapid, (50.0, last, 80.0), up(130.0), None));
        moves.push(go(MoveKind::Rapid, up(130.0), up(130.0), lean(60.0)));
        moves.push(go(MoveKind::Rapid, up(130.0), up(30.0), lean(60.0)));
        moves.extend((0..30).rev().map(|k| go(MoveKind::Feed, up(f64::from(k + 1)), up(f64::from(k)), lean(60.0))));
        moves.push(go(MoveKind::Feed, up(0.0), (0.0, -20.0, 15.0), lean(60.0)));
        moves.push(lift((0.0, -20.0, 15.0), 60.0, 40.0));
        moves
    };
    for mode in [Mode::Boundary, Mode::Envelope] {
        // This law alone: law (c) reads the holder of a leaning feed as the upright
        // column round it (#9000), and that column meets the wall on the approach.
        let to_the_wall = run(44.0);
        let last = to_the_wall.len() - 1;
        assert_eq!(alone(to_the_wall, &t, mode, None), hit(last), "{mode:?}: 6.9 mm under the top of the wall");
        assert_eq!(judged(run(50.0), &t, mode, None), vec![], "{mode:?}: no wall is left");
    }
}

/// A stack that stands in stock at the start is law (c)'s, but the stock past
/// its far end is this law's.
#[test]
fn a_run_up_the_own_axis_that_starts_in_stock_is_read_past_the_far_end() {
    let (solid, outline) = block();
    let t = tool(50.0);
    let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: &t, mode: Mode::Boundary, stock_top_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: None };
    let path = Toolpath::new(vec![lift((0.0, -30.0, 12.0), 60.0, 10.0)]);
    let mut w = Vec::new();
    leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
    assert_eq!(w, hit(0));
}

#[test]
fn the_new_space_of_a_run_up_the_axis_is_each_far_end() {
    assert_eq!(far_ends(&[(8.0, 3.0, 4.0), (12.0, 25.0, 25.0)], 40.0), vec![(37.0, 25.0, 40.0)], "the holder holds the shank");
    assert_eq!(far_ends(&[(8.0, 10.0, 4.0), (12.0, 5.0, 25.0)], 40.0), vec![(12.0, 10.0, 40.0), (37.0, 5.0, 40.0)], "a wide shank does not");
    assert_eq!(far_ends(&[(8.0, 3.0, 4.0), (20.0, 25.0, 10.0)], 40.0), vec![(12.0, 3.0, 8.0), (30.0, 25.0, 40.0)], "a gap is read");
    assert_eq!(far_ends(&[(8.0, 3.0, 4.0), (12.0, 3.0, 4.0)], 1.0), vec![(16.0, 3.0, 1.0)], "one width is one band");
    assert_eq!(far_ends(&[(8.0, 3.0, 4.0)], 0.0), vec![], "no run");
}

/// The part hangs over the whole holder: that column reads as stock to the
/// top, and the solid law owns the part.
#[test]
fn air_under_an_overhang_of_the_part_is_not_stock() {
    let (solid, outline) = block();
    let roof = cube(Point3::new(-50.0, -50.0, 28.0), Point3::new(50.0, 50.0, 30.0));
    let slim = ToolGeom { holder_len: 5.0, ..tool(20.0) };
    let path = Toolpath::new(vec![go(MoveKind::Rapid, (-5.0, 0.0, 2.0), (5.0, 0.0, 2.0), lean(45.0))]);
    let named = |model: Option<&[Triangle]>| {
        let cx = VerifyContext { stock: Some(&outline), region: &outline, model, tool: &slim, mode: Mode::Envelope, stock_top_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
        let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: None };
        let mut w = Vec::new();
        leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
        w
    };
    assert_eq!(named(Some(&roof.facets)), vec![], "under the roof");
    assert_eq!(named(None), hit(0), "no part over it");
}

#[test]
fn what_can_not_be_read_is_named() {
    assert_eq!(one(hop(31.0, Some([0.0, f64::NAN, 1.0])), 50.0).last(), hit(0).last(), "a pose that is no direction");
    // 12 m: the walk's 4096 poses stand 2.93 mm apart. The rim of the holder is
    // 1.41 mm over the tip and that of the flutes 2.12 mm under it.
    let far = |z: f64| go(MoveKind::Rapid, (-6000.0, 0.0, z), (6000.0, 0.0, z), lean(45.0));
    assert_eq!(one(far(31.0), 20.0), hit(0), "the poses are too far apart to tell");
    assert_eq!(one(far(34.9), 20.0), vec![Warning::RapidInStock { at: 0 }], "for the flutes too");
    assert_eq!(one(far(35.1), 20.0), vec![], "clear by more than that");
}

#[test]
fn feeds_upright_rapids_and_other_laws_modes_are_not_read() {
    let path = |m: Move| Toolpath::new(vec![m]);
    let (_, outline) = block();
    let t = tool(50.0);
    let of = |m: Move, mode: Mode| {
        let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: &t, mode, stock_top_z: 30.0, z_tol: 1e-3, ..Default::default() };
        leaning_stack_suspects(&path(m), &cx)
    };
    let feed = Move { kind: MoveKind::Feed, ..hop(31.0, lean(45.0)) };
    assert_eq!(of(feed, Mode::Boundary), Vec::<usize>::new());
    for upright in [None, Some([0.0, 0.0, 1.0])] {
        assert_eq!(of(hop(10.0, upright), Mode::Boundary), Vec::<usize>::new());
    }
    for mode in [Mode::Undercut, Mode::Radial, Mode::Rotary, Mode::Revolve] {
        assert_eq!(of(hop(31.0, lean(45.0)), mode), Vec::<usize>::new(), "{mode:?}");
    }
    assert_eq!(of(hop(31.0, lean(45.0)), Mode::Envelope), vec![0]);
}

#[test]
fn an_upright_cut_ahead_still_clears_a_leaning_rapid() {
    let t = ToolGeom { flute_len: 30.0, ..tool(50.0) };
    let up_passes = |y0: i32, y1: i32| -> Vec<Move> {
        (y0..=y1).map(|k| go(MoveKind::Feed, (-50.0, f64::from(k * 2), 15.0), (50.0, f64::from(k * 2), 15.0), Some([0.0, 0.0, 1.0]))).collect()
    };
    let mut cleared = up_passes(-25, 25);
    let rapid = hop(31.0, lean(60.0));
    cleared.push(rapid);
    assert_eq!(judged(cleared, &t, Mode::Boundary, None), vec![], "upright cuts clear whole column");
    let mut beside = up_passes(-25, -15);
    beside.push(rapid);
    assert_eq!(judged(beside, &t, Mode::Boundary, None), hit(11), "uncut beside stays held");
}
