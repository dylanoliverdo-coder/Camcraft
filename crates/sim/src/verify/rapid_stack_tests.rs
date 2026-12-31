//! Tests of law (d6) (#9001): the shank and the holder on a lateral rapid; our own fixtures.

use super::*;
use crate::geo2d::Loop;
use crate::geometry::{Mesh, Point3, cube};
use crate::stock_sim::Dexel;
use crate::tools::ToolGeom;

/// A 6 mm cutter: 8 mm of flute, 4 mm of shank, a 20 mm holder from 12 mm up.
const TOOL: ToolGeom = ToolGeom {
    radius: 3.0,
    nose_radius: 0.0,
    flute_len: 8.0,
    shank_radius: 3.0,
    shank_len: 4.0,
    holder_radius: 10.0,
    holder_len: 25.0,
};

/// The block X-17..17, Y-20..20, Z0..30, and its outline.
fn block() -> (Mesh, Region) {
    let solid = cube(Point3::new(-17.0, -20.0, 0.0), Point3::new(17.0, 20.0, 30.0));
    let corner = |x: f64, y: f64| Point2::new(x, y);
    let ring = Loop::new(vec![corner(-17.0, -20.0), corner(17.0, -20.0), corner(17.0, 20.0), corner(-17.0, 20.0)]).expect("loop");
    (solid, Region::new(vec![ring]).expect("region"))
}

fn go(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
    let p = |(x, y, z): (f64, f64, f64)| Point3::new(x, y, z);
    Move { rotary: None, kind, from: p(from), to: p(to), feed: None, arc: None, axis: None }
}

/// A hop at `z` along `y`, X-30 to X30.
fn hop(y: f64, z: f64) -> Move {
    go(MoveKind::Rapid, (-30.0, y, z), (30.0, y, z))
}

/// The findings on `moves` over the block, with `prior` ahead of them.
fn judged(moves: Vec<Move>, mode: Mode, solid_known: bool, prior: Option<&Dexel>) -> Vec<Warning> {
    judged_on(moves, mode, solid_known.then_some(&block().0.facets[..]), prior)
}

/// [`judged`] with `facets` as the known solid of the block.
fn judged_on(moves: Vec<Move>, mode: Mode, facets: Option<&[Triangle]>, prior: Option<&Dexel>) -> Vec<Warning> {
    judged_with(&TOOL, moves, mode, facets, prior)
}

fn judged_with(tool: &ToolGeom, moves: Vec<Move>, mode: Mode, facets: Option<&[Triangle]>, prior: Option<&Dexel>) -> Vec<Warning> {
    let (_, outline) = block();
    let path = Toolpath::new(moves);
    let cx = VerifyContext { stock: Some(&outline), tool, mode, stock_top_z: 30.0, clearance_z: 50.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let columns = prior.map(Columns::of_grid);
    let stock = StandingStock { solid: facets, outline: Some(&outline), facets, prior: columns.as_ref() };
    let mut w = Vec::new();
    rapid_stack_hits(&path, &cx, &[], &rapid_stack_suspects(&path, &cx, facets), &stock, &mut w);
    w
}

fn hit(at: usize) -> Vec<Warning> {
    vec![Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }]
}

/// The block on a grid, each column of `cut` lowered to Z 10.
fn grid(cell: f64, cut: impl Fn(Point2) -> bool) -> Dexel {
    let mut d = Dexel::block(-17.0, -20.0, 17.0, 20.0, 30.0, cell).expect("block");
    for k in 0..d.nx * d.ny {
        if cut(d.center(k % d.nx, k / d.nx)) {
            d.lower(k, 10.0);
        }
    }
    d
}

#[test]
fn a_holder_over_the_edge_is_a_hit_and_beside_it_is_air() {
    let raw = |y: f64, z: f64| judged(vec![hop(y, z)], Mode::Boundary, true, None);
    assert_eq!(raw(24.0, 12.0), hit(0), "6 mm into the block");
    assert_eq!(raw(29.9, 12.0), hit(0), "0.1 mm into the block");
    assert_eq!(raw(30.1, 12.0), vec![], "0.1 mm clear of it");
    assert_eq!(raw(24.0, 18.0), vec![], "the holder's bottom at the stock top");
    assert_eq!(raw(24.0, 17.9), hit(0), "0.1 mm under it");
}

/// An unknown chord proves no air, and its outline still bounds the block.
#[test]
fn a_stock_with_no_known_solid_is_read_by_its_outline() {
    let raw = |y: f64| judged(vec![hop(y, 12.0)], Mode::Boundary, false, None);
    assert_eq!(raw(24.0), hit(0));
    assert_eq!(raw(32.0), vec![]);
}

/// An open shell bounds nothing: the floor of the block alone lies under the
/// holder, and it is no proof that the block is not there.
#[test]
fn an_open_shell_is_read_by_its_outline() {
    let floor: Vec<Triangle> = block().0.facets.iter().filter(|t| [t.a.z, t.b.z, t.c.z] == [0.0; 3]).copied().collect();
    assert_eq!(floor.len(), 2, "the floor alone");
    assert_eq!(judged_on(vec![hop(24.0, 12.0)], Mode::Boundary, Some(&floor), None), hit(0));
}

/// #9350: an outline from slices ends 2.6 mm inside a block on its edge. The
/// facets show the rest, with a known solid and without one, and the cuts of
/// this path before the rapid still count.
#[test]
fn the_shadow_of_the_facets_is_stock_past_the_outline() {
    let (_, outline) = block();
    // Its widest line is at Y22.6, Z14, and the outline ends at Y20.
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let ring = [(0.0, -8.6), (22.6, 14.0), (0.0, 36.6), (-22.6, 14.0)];
    let mut facets = Vec::new();
    for k in 0..4 {
        let ((y0, z0), (y1, z1)) = (ring[k], ring[(k + 1) % 4]);
        facets.push(Triangle::new(p(-17.0, y0, z0), p(17.0, y1, z1), p(17.0, y0, z0)));
        facets.push(Triangle::new(p(-17.0, y0, z0), p(-17.0, y1, z1), p(17.0, y1, z1)));
    }
    for (x, flip) in [(17.0, false), (-17.0, true)] {
        for (b, c) in [(1, 2), (2, 3)] {
            let (b, c) = if flip { (c, b) } else { (b, c) };
            let at = |k: usize| p(x, ring[k].0, ring[k].1);
            facets.push(Triangle::new(at(0), at(b), at(c)));
        }
    }
    let run = |moves: Vec<Move>, known: bool, shadow: bool| {
        let path = Toolpath::new(moves);
        let cx = VerifyContext { stock: Some(&outline), tool: &TOOL, mode: Mode::Boundary, stock_top_z: 36.6, clearance_z: 50.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
        let solid = known.then_some(&facets[..]);
        let stock = StandingStock { solid, outline: Some(&outline), facets: shadow.then_some(&facets[..]), prior: None };
        let mut w = Vec::new();
        rapid_stack_hits(&path, &cx, &[], &rapid_stack_suspects(&path, &cx, solid), &stock, &mut w);
        w
    };
    // The holder starts at Z12, 2 mm under the widest line.
    for known in [true, false] {
        for deep in [0.1, 1.0, 2.0] {
            assert_eq!(run(vec![hop(32.6 - deep, 0.0)], known, true), hit(0), "known {known}, {deep} mm in it");
        }
        assert_eq!(run(vec![hop(32.6 + 0.5, 0.0)], known, true), vec![], "known {known}, clear of it");
    }
    assert_eq!(run(vec![hop(31.6, 0.0)], true, false), vec![], "the outline alone misses it");
    let mut cut: Vec<Move> = (0..6).map(|k| 19.0 + f64::from(k)).map(|y| go(MoveKind::Feed, (-25.0, y, 0.0), (25.0, y, 0.0))).collect();
    cut.push(hop(31.6, 0.0));
    assert!(!run(cut, true, true).contains(&hit(6)[0]), "this path cut the edge away");
}

/// A sloped rapid is read level at its low end: the holder is under the top of
/// the block where it gets to it, and over it at the high end.
#[test]
fn a_sloped_rapid_is_read_at_its_low_end() {
    for (from, to) in [(12.0, 40.0), (40.0, 12.0)] {
        let sloped = go(MoveKind::Rapid, (-30.0, 24.0, from), (30.0, 24.0, to));
        assert_eq!(judged(vec![sloped], Mode::Boundary, true, None), hit(0), "Z{from} to Z{to}");
    }
    let over = go(MoveKind::Rapid, (-30.0, 24.0, 18.0), (30.0, 24.0, 40.0));
    assert_eq!(judged(vec![over], Mode::Boundary, true, None), vec![], "the low end is over the block");
}

/// With no known solid, a hop that is clear of the outline is named only when
/// it takes more cells than the law reads.
#[test]
fn a_hop_over_too_many_cells_is_named() {
    let away = |end: f64| judged(vec![go(MoveKind::Rapid, (30.0, -30.0, 12.0), (end, end, 12.0))], Mode::Boundary, false, None);
    assert_eq!(away(300.0), vec![], "read, and clear");
    assert_eq!(away(800.0), hit(0), "too many cells to read");
}

#[test]
fn what_the_program_ahead_cut_is_air() {
    let ahead = |d: &Dexel| judged(vec![hop(24.0, 12.0)], Mode::Boundary, true, Some(d));
    assert_eq!(ahead(&grid(0.375, |_| false)), hit(0), "nothing cut there");
    assert_eq!(ahead(&grid(0.375, |c| c.y > 13.0)), vec![], "the edge cut down");
    assert_eq!(ahead(&grid(0.375, |c| c.y > 13.0 && c.x < 10.0)), hit(0), "a part of it still stands");
    // 0.5 mm of air beside the block, on a grid coarser than that.
    assert_eq!(judged(vec![hop(30.5, 12.0)], Mode::Boundary, true, Some(&grid(1.0, |_| false))), vec![]);
}

/// #9049: one cell stands, and a sloped trace takes the holder over one of
/// its corners by less than the point nearest to the centre can show.
#[test]
fn a_cell_whose_corner_alone_is_under_the_holder_is_a_hit() {
    let far = |c: Point2| (c.x - 0.5).hypot(c.y - 0.5) > 0.6;
    let d = grid(1.0, far);
    let left: Vec<Point2> = (0..d.nx * d.ny).map(|k| d.center(k % d.nx, k / d.nx)).filter(|c| !far(*c)).collect();
    assert_eq!(left.len(), 1, "one cell stands: {left:?}");
    let (c, half) = (left[0], d.cell * 0.5);
    // The band is read at 9.99 mm. The trace passes the corner at `off`.
    let hop_off = |sx: f64, sy: f64, off: f64| {
        let s = 0.025_f64;
        let k = (1.0 - s * s).sqrt();
        let q = Point2::new(c.x + sx * (half + off * s), c.y + sy * (half + off * k));
        let end = |t: f64| (q.x - sx * t * k, q.y + sy * t * s, 12.0);
        go(MoveKind::Rapid, end(-40.0), end(40.0))
    };
    for (sx, sy) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let at = |off: f64| judged(vec![hop_off(sx, sy, off)], Mode::Boundary, true, Some(&d));
        assert_eq!(at(9.987), hit(0), "0.003 mm over the corner ({sx}, {sy})");
        assert_eq!(at(9.991), vec![], "0.001 mm clear of the corner ({sx}, {sy})");
    }
}

/// #9049: against a dense sample of the cell's rim, on many traces: a cell in
/// reach is never dropped, and the point that answers is in the cell.
#[test]
fn a_cell_in_reach_is_never_dropped() {
    let (c, half) = (Point2::new(3.0, -2.0), 0.5);
    let rim: Vec<Point2> = (0..=200)
        .map(|i| f64::from(i) / 200.0 * 2.0 * half - half)
        .flat_map(|v| [(v, -half), (v, half), (-half, v), (half, v)])
        .map(|(x, y)| Point2::new(c.x + x, c.y + y))
        .collect();
    for k in 0..720 {
        let turn = f64::from(k) * std::f64::consts::TAU / 720.0;
        for (away, len) in [(2.0, 0.3), (4.0, 1.0), (8.0, 30.0)] {
            let foot = Point2::new(c.x + away * turn.sin(), c.y - away * turn.cos());
            let end = |t: f64| Point2::new(foot.x + t * turn.cos(), foot.y + t * turn.sin());
            let (a, b) = (end(-0.4 * len), end(len));
            let truth = rim.iter().map(|p| dist2_seg(*p, a, b)).fold(f64::INFINITY, f64::min).sqrt();
            let p = reached(c, half, (a, b), truth + 1e-9).expect("a cell in reach");
            assert!((p.x - c.x).abs() <= half + 1e-12 && (p.y - c.y).abs() <= half + 1e-12, "in the cell at {k}, {away}");
            assert!(reached(c, half, (a, b), truth - 0.01).is_none(), "clear of the cell at {k}, {away}");
        }
    }
}

/// The two halves of the strip under the holder: one cut ahead, one by this
/// path. Neither reading alone clears the rapid.
#[test]
fn the_cuts_of_this_path_and_of_the_program_ahead_clear_a_rapid_together() {
    let own = |x0: f64| -> Vec<Move> {
        (0..5).map(|k| 13.0 + 2.0 * f64::from(k)).map(|y| go(MoveKind::Feed, (x0, y, 10.0), (20.0, y, 10.0))).collect()
    };
    let half = grid(0.375, |c| c.y > 13.0 && c.x < 0.0);
    let run = |mut moves: Vec<Move>, d: Option<&Dexel>| {
        let at = moves.len();
        moves.push(hop(24.0, 12.0));
        (judged(moves, Mode::Boundary, true, d), at)
    };
    assert_eq!(run(own(0.0), Some(&half)).0, vec![], "both halves are air");
    let (alone, at) = run(own(0.0), None);
    assert_eq!(alone, hit(at), "the other half is raw stock");
    assert_eq!(run(own(-20.0), None).0, vec![], "this path cut the whole strip");
    // A cut AFTER the rapid is no alibi.
    let mut late = vec![hop(24.0, 12.0)];
    late.extend(own(-20.0));
    assert_eq!(judged(late, Mode::Boundary, true, None), hit(0));
}

#[test]
fn a_rapid_that_another_law_named_gets_one_word() {
    let (solid, outline) = block();
    let path = Toolpath::new(vec![hop(24.0, 12.0)]);
    let cx = VerifyContext { stock: Some(&outline), tool: &TOOL, mode: Mode::Boundary, stock_top_z: 30.0, z_tol: 1e-3, ..Default::default() };
    let stock = StandingStock { solid: Some(&solid.facets), outline: None, facets: None, prior: None };
    for named in [Warning::RapidInStock { at: 0 }, hit(0).remove(0)] {
        let mut w = vec![named];
        rapid_stack_hits(&path, &cx, &[], &[0], &stock, &mut w);
        assert_eq!(w, vec![named]);
    }
}

#[test]
fn feeds_vertical_and_leaning_rapids_and_other_laws_modes_are_not_read() {
    let feed = go(MoveKind::Feed, (-30.0, 24.0, 12.0), (30.0, 24.0, 12.0));
    let down = go(MoveKind::Rapid, (0.0, 24.0, 50.0), (0.0, 24.0, 12.0));
    let lean = Move { axis: Some([0.0, 0.5, 0.75_f64.sqrt()]), ..hop(24.0, 12.0) };
    for m in [feed, down, lean] {
        assert_eq!(judged(vec![m], Mode::Boundary, true, None), vec![]);
    }
    for mode in [Mode::Undercut, Mode::Radial, Mode::Rotary, Mode::Revolve] {
        assert_eq!(judged(vec![hop(24.0, 12.0)], mode, true, None), vec![], "{mode:?}");
    }
}

/// The suspects over the box of 34 x 40 x 30 that `solids` with `error` leave,
/// for hops along Y20 + `over` at Z12.
fn left(solids: &[Vec<Triangle>], error: f64, over: &[f64]) -> Vec<usize> {
    let path = Toolpath::new(over.iter().map(|o| hop(20.0 + o, 12.0)).collect());
    let cx = VerifyContext { tool: &TOOL, stock_top_z: 30.0, gouge_tol: 0.0, z_tol: 1e-3, ..Default::default() };
    let all: Vec<usize> = (0..over.len()).collect();
    rapid_stack_unproved(&path, &cx, solids, error, &all)
}

/// The holder, radius 10, against a true solid that ends at Y15.
#[test]
fn a_rapid_that_clears_each_true_solid_is_no_suspect() {
    let to = |y: f64, z: f64| cube(Point3::new(-17.0, -20.0, 0.0), Point3::new(17.0, y, z)).facets.to_vec();
    assert_eq!(left(&[to(15.0, 30.0)], 0.0, &[4.9, 5.1]), vec![0], "0.1 mm in it, 0.1 mm clear of it");
    assert_eq!(left(&[to(15.0, 30.0)], 0.2, &[5.1, 5.3]), vec![0], "the true stock can stand 0.2 mm past the mesh");
    assert_eq!(left(&[to(20.0, 23.9)], 0.0, &[0.0]), Vec::<usize>::new(), "the holder rides over a low solid at Z24");
    assert_eq!(left(&[to(20.0, 23.9)], 0.2, &[0.0]), vec![0], "and not with an error of 0.2 mm");
    assert_eq!(left(&[to(15.0, 30.0), to(18.0, 30.0)], 0.0, &[5.1, 8.1]), vec![0], "each solid counts");
}

#[test]
fn a_shape_that_is_not_proved_keeps_each_suspect() {
    let solid = cube(Point3::new(-17.0, -20.0, 0.0), Point3::new(17.0, 0.0, 30.0)).facets.to_vec();
    let clear = [0.0, 1.0];
    assert_eq!(left(std::slice::from_ref(&solid), 0.0, &clear), Vec::<usize>::new(), "a closed shell");
    let open = solid[1..].to_vec();
    assert_eq!(left(&[], 0.0, &clear), vec![0, 1], "no solid");
    assert_eq!(left(&[Vec::new()], 0.0, &clear), vec![0, 1], "no facet");
    assert_eq!(left(&[solid.clone(), open], 0.0, &clear), vec![0, 1], "one open shell");
    for error in [f64::NAN, f64::INFINITY, -1.0] {
        assert_eq!(left(std::slice::from_ref(&solid), error, &clear), vec![0, 1], "error {error}");
    }
}

/// #9281: what [`Reads::Whole`] names on the uncut block, with the solid read first as for a copy.
fn whole(moves: Vec<Move>, mode: Mode) -> Vec<Warning> {
    whole_with(&TOOL, moves, mode)
}

fn whole_with(tool: &ToolGeom, moves: Vec<Move>, mode: Mode) -> Vec<Warning> {
    let path = Toolpath::new(moves);
    let cx = VerifyContext { tool, mode, stock_top_z: 30.0, clearance_z: 50.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let low = rapid_suspects(&path, &cx, None, Reads::Whole);
    let struck = rapid_unproved(&path, &cx, &[block().0.facets.to_vec()], 0.0, &low, Reads::Whole);
    let grid = grid(0.375, |_| false);
    let mut w = Vec::new();
    rapid_hits(&path, &cx, &[], (&struck, Reads::Whole), &StandingStock { solid: None, outline: None, facets: None, prior: Some(&Columns::of_grid(&grid)) }, &mut w);
    w
}

/// A rapid straight down and the cutter on a lateral one are read, with the cuts of the path before them. A rapid straight up is not.
#[test]
fn the_whole_tool_is_read_on_a_rapid_down_and_on_a_lateral_one() {
    let at = |y: f64, from: f64, to: f64| go(MoveKind::Rapid, (0.0, y, from), (0.0, y, to));
    let cutter = |at: usize| vec![Warning::RapidInStock { at }];
    for mode in [Mode::Boundary, Mode::Undercut] {
        assert_eq!(whole(vec![at(0.0, 50.0, 12.0)], mode), cutter(0), "{mode:?}: the cutter goes down in the block");
        assert_eq!(whole(vec![at(24.0, 50.0, 12.0)], mode), hit(0), "{mode:?}: only the holder is over the edge");
        assert_eq!(whole(vec![at(30.1, 50.0, 12.0)], mode), vec![], "{mode:?}: beside the block");
        assert_eq!(whole(vec![at(0.0, 50.0, 30.0)], mode), vec![], "{mode:?}: down to the top");
        assert_eq!(whole(vec![at(0.0, 12.0, 50.0)], mode), vec![], "{mode:?}: up");
        assert_eq!(whole(vec![hop(0.0, 28.0)], mode), cutter(0), "{mode:?}: a hop 2 mm under the top");
    }
    let peck = |low: f64| vec![go(MoveKind::Plunge, (0.0, 0.0, 31.0), (0.0, 0.0, 20.0)), at(0.0, 20.0, 31.0), at(0.0, 31.0, low)];
    assert_eq!(whole(peck(21.0), Mode::Boundary), vec![], "back into its own hole");
    assert_eq!(whole(peck(19.0), Mode::Boundary), cutter(2), "1 mm under its own floor");
    assert_eq!(whole(vec![at(0.0, 50.0, 12.0)], Mode::Rotary), vec![], "another law has the rapids of a rotary path");
}

#[test]
fn cone_of_a_drill_clears_a_wall_beside_the_tip_at_a_copy() {
    use crate::verify::Cutter;
    let cutter = Cutter { tip_angle: 118.0, ..Cutter::flat(&TOOL) };
    let mut g = Dexel::block(-17.0, -20.0, 17.0, 20.0, 30.0, 0.375).expect("grid");
    for k in 0..g.nx * g.ny {
        let p = g.center(k % g.nx, k / g.nx);
        if p.y < 0.0 || p.y > 0.5 {
            g.lower(k, 28.0);
        }
    }
    let hop_y = -2.625; // 2.625 mm from Y0; 118-deg cone rise is ~1.58 mm (even after 0.375 cell margin: ~1.35 mm), so tip 29.5 clears Z30
    let path = Toolpath::new(vec![hop(hop_y, 29.5)]);
    let cx = VerifyContext { tool: &TOOL, cutter: Some(cutter), mode: Mode::Boundary, stock_top_z: 30.0, clearance_z: 50.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let mut warns = Vec::new();
    rapid_hits(&path, &cx, &[], (&[0], Reads::Whole), &StandingStock { solid: None, outline: None, facets: None, prior: Some(&Columns::of_grid(&g)) }, &mut warns);
    assert_eq!(warns, vec![], "118-deg cone clears Z30 wall");

    let mut tall = g.clone();
    for k in 0..tall.nx * tall.ny {
        if tall.top_at(k) > 29.0 {
            tall.set(k, 32.0);
        }
    }
    let cx_tall = VerifyContext { stock_top_z: 32.0, ..cx };
    let mut warns_tall = Vec::new();
    rapid_hits(&path, &cx_tall, &[], (&[0], Reads::Whole), &StandingStock { solid: None, outline: None, facets: None, prior: Some(&Columns::of_grid(&tall)) }, &mut warns_tall);
    assert_eq!(warns_tall, vec![Warning::RapidInStock { at: 0 }], "118-deg cone hits Z32 wall");

    let cx_flat = VerifyContext { cutter: Some(Cutter::flat(&TOOL)), ..cx };
    let mut warns_flat = Vec::new();
    rapid_hits(&path, &cx_flat, &[], (&[0], Reads::Whole), &StandingStock { solid: None, outline: None, facets: None, prior: Some(&Columns::of_grid(&g)) }, &mut warns_flat);
    assert_eq!(warns_flat, vec![Warning::RapidInStock { at: 0 }], "180-deg flat end hits Z30 wall");
}

/// #9059: a nose radius alone does not make a turned path. A boring bar on a
/// mill is read; a ride on the nose centre (`Envelope`) is not.
#[test]
fn a_boring_bar_with_a_nose_radius_is_read_and_a_turning_ride_is_not() {
    let solid = block().0.facets;
    for nose_radius in [0.0, 0.4, 2.0] {
        let bar = ToolGeom { nose_radius, ..TOOL };
        for (mode, named) in [(Mode::Boundary, true), (Mode::Area, true), (Mode::Envelope, nose_radius == 0.0), (Mode::Revolve, false)] {
            let expected = if named { hit(0) } else { vec![] };
            assert_eq!(judged_with(&bar, vec![hop(24.0, 12.0)], mode, Some(&solid), None), expected, "{mode:?}, nose {nose_radius}");
            assert_eq!(judged_with(&bar, vec![hop(30.1, 12.0)], mode, Some(&solid), None), vec![], "clear, {mode:?}, nose {nose_radius}");
        }
    }
}

/// #9059: the same where the whole tool is read, at a copy of a pattern folder. The cutter counts in each of these modes.
#[test]
fn the_holder_of_a_boring_bar_with_a_nose_is_read_at_a_copy() {
    let down = |y: f64| vec![go(MoveKind::Rapid, (0.0, y, 50.0), (0.0, y, 12.0))];
    for nose_radius in [0.0, 0.4, 2.0] {
        let bar = ToolGeom { nose_radius, ..TOOL };
        for (mode, holder) in [(Mode::Boundary, true), (Mode::Envelope, nose_radius == 0.0)] {
            let expected = if holder { hit(0) } else { vec![] };
            assert_eq!(whole_with(&bar, vec![hop(24.0, 12.0)], mode), expected, "{mode:?}, nose {nose_radius}: a hop");
            assert_eq!(whole_with(&bar, down(24.0), mode), expected, "{mode:?}, nose {nose_radius}: down beside the block");
            assert_eq!(whole_with(&bar, down(30.1), mode), vec![], "{mode:?}, nose {nose_radius}: clear");
            assert_eq!(whole_with(&bar, down(0.0), mode), vec![Warning::RapidInStock { at: 0 }], "{mode:?}, nose {nose_radius}: the cutter");
        }
    }
}
