//! #9581: tests of [`super`], on our own synthetic solids. The rows of the round, the bar and the block on its edge are those of
//! #9289, #9335 and #9360, now read by the proof.

use super::*;
use crate::cl::{ArcMove, ArcPlane, MoveKind};
use crate::geo2d::{Loop, Region};
use crate::geometry::{cube, cylinder, quat_from_axis_angle, transform_point};
use crate::stock_sim::{Dexel, simulate_sure};
use crate::verify::RoundBar;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn feed(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Feed, a, b, Some(500.0))
}

fn flat(moves: &[Move], radius: f64) -> SimOp<'_> {
    SimOp { moves, radius, ball: false, cone: None, corner: None }
}

/// A block of 100 x 60 x 60 mm.
fn block() -> Vec<Triangle> {
    cube(p(-50.0, -30.0, 0.0), p(50.0, 30.0, 60.0)).facets.to_vec()
}

/// Whether a rapid of a mill of radius `r` down at `q` to Z`z` is held over `raw`, whose uncut grid is `grid`, after `cuts`.
fn held(raw: &RawMetal<'_>, mut grid: Dexel, cuts: &[SimOp<'_>], r: f64, q: Point2, z: f64) -> bool {
    simulate_sure(&mut grid, cuts).expect("cut");
    let places = [Place { cuts: cuts.to_vec(), ..Place::default() }];
    let path = Toolpath { moves: vec![Move::new(MoveKind::Rapid, p(q.x, q.y, 200.0), p(q.x, q.y, z), None)], ..Toolpath::default() };
    let mut warns = vec![Warning::RapidInStock { at: 0 }];
    let proof = DiveProof { raw, prior: &Columns::of_grid(&grid), places: &places, own: None, radii: (r, r - 0.01), z_tol: 1e-6 };
    acquit_dives_by_proof(&path, &proof, &mut warns);
    !warns.is_empty()
}

fn raw(facets: &[Triangle]) -> RawMetal<'_> {
    RawMetal::of(&VerifyContext { stock_facets: Some(facets), ..VerifyContext::default() }, None)
}

/// The uncut side of a block with a cut elsewhere, and the wall of a channel, at eight places of the wall in its cell.
#[test]
fn a_thin_contact_is_held_at_a_side_and_at_a_wall() {
    let block = block();
    let raw = raw(&block);
    for (r, k) in [3.0, 10.0].into_iter().flat_map(|r| (0..8).map(move |k| (r, k))) {
        let (cell, y) = (r / 8.0, f64::from(k) * r / 64.0);
        let grid = || Dexel::from_facets(&block, cell).expect("grid");
        let pass = |y: f64| feed(p(-90.0, y, 40.0), p(90.0, y, 40.0));
        // A channel 2 mm wider than the tool: its wall is at y + r + 1.
        let moves = [pass(y - 1.0), pass(y), pass(y + 1.0)];
        for deep in [0.02, 0.05, 0.1, 0.15, 0.45, 1.0] {
            let at = |far: f64| Point2::new(1.3, far);
            assert!(held(&raw, grid(), &[flat(&moves, r)], r, at(30.0 + r - deep), 24.0), "mill {r}, place {k}, {deep} mm in the side");
            assert!(held(&raw, grid(), &[flat(&moves, r)], r, at(y + 1.0 + deep), 44.0), "mill {r}, place {k}, {deep} mm in the wall");
        }
        assert!(!held(&raw, grid(), &[flat(&moves, r)], r, Point2::new(1.3, y + 0.95), 44.0), "mill {r}, place {k}, 0.05 mm clear of the wall");
        assert!(!held(&raw, grid(), &[flat(&moves[1..2], r)], r, Point2::new(1.3, y), 40.0), "mill {r}, place {k}, a channel as wide as the tool");
        assert!(held(&raw, grid(), &[flat(&moves, r)], r, Point2::new(1.3, y), 39.9), "mill {r}, place {k}, under the floor");
    }
}

/// A cut that ends at the side of the block, under a tool that is over that side. One that ends before it leaves a skin.
#[test]
fn a_cut_that_ends_at_the_side_takes_all_the_metal() {
    let block = block();
    let raw = raw(&block);
    for (skin, stands) in [(0.0, false), (0.001, true), (0.03, true)] {
        // The grid has no edge of a cell at the side.
        let grid = Dexel::from_facets(&block, 0.37).expect("grid");
        let pass = [feed(p(-90.0, 27.0 - skin, 20.0), p(90.0, 27.0 - skin, 20.0))];
        assert_eq!(held(&raw, grid, &[flat(&pass, 3.0)], 5.0, Point2::new(0.0, 30.5), 24.0), stands, "a skin of {skin} mm");
    }
}

/// Two passes that leave a rib between them, and two that touch each other over the whole block.
#[test]
fn a_rib_between_two_passes_is_held() {
    let block = block();
    let raw = raw(&block);
    let grid = || Dexel::from_facets(&block, 0.375).expect("grid");
    for (rib, stands) in [(0.02, true), (0.2, true), (-0.02, false)] {
        let y = 3.0 + rib * 0.5;
        let moves = [-y, y].map(|y| feed(p(-90.0, y + 0.13, 40.0), p(90.0, y + 0.13, 40.0)));
        assert_eq!(held(&raw, grid(), &[flat(&moves, 3.0)], 2.0, Point2::new(0.0, 0.13), 44.0), stands, "a rib of {rib} mm");
    }
}

/// The wall of a round hole that an arc cut: no chord makes the cut smaller, with each size of mill.
#[test]
fn the_wall_of_an_arc_is_read_at_its_place() {
    let block = block();
    let raw = raw(&block);
    for (r, turn) in [3.0, 10.0].into_iter().flat_map(|r| (0..12).map(move |k| (r, f64::from(k) * 0.53))) {
        // A round pocket about (2, 1) whose wall is at 1.9 r.
        let centre = Point2::new(2.0, 1.0);
        let at = |a: f64, far: f64| Point2::new(centre.x + far * a.cos(), centre.y + far * a.sin());
        let half = |a: f64| {
            let (from, to) = (at(a, 0.9 * r), at(a + std::f64::consts::PI, 0.9 * r));
            let arc = ArcMove { center: centre, ccw: true, plane: ArcPlane::Xy };
            Move { arc: Some(arc), ..feed(p(from.x, from.y, 40.0), p(to.x, to.y, 40.0)) }
        };
        let moves = [half(0.0), half(std::f64::consts::PI)];
        let grid = || Dexel::from_facets(&block, r / 8.0).expect("grid");
        assert!(!held(&raw, grid(), &[flat(&moves, r)], r, at(turn, 0.9 * r - 0.05), 41.0), "mill {r}, {turn}: 0.05 mm clear of the wall");
        assert!(held(&raw, grid(), &[flat(&moves, r)], r, at(turn, 0.9 * r + 0.05), 41.0), "mill {r}, {turn}: 0.05 mm in the wall");
    }
}

/// A turn round a post cuts its four corners, and not its middle.
#[test]
fn a_post_in_the_middle_of_a_turn_is_held() {
    let post = cube(p(-5.0, -5.0, 0.0), p(5.0, 5.0, 60.0)).facets.to_vec();
    let raw = raw(&post);
    let at = |a: f64| p(7.0 * a.cos(), 7.0 * a.sin(), 40.0);
    let turn = Move { arc: Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy }), ..feed(at(0.3), at(0.2)) };
    let grid = || Dexel::from_facets(&post, 0.375).expect("grid");
    assert!(held(&raw, grid(), &[flat(&[turn], 3.0)], 12.0, Point2::new(0.0, 0.0), 44.0), "the middle of the post stands");
    assert!(!held(&raw, grid(), &[flat(&[turn], 7.1)], 12.0, Point2::new(0.0, 0.0), 44.0), "a cutter that takes the middle too");
}

/// Only the part of a ramp that is under the tip counts, and the profile of a ball over its tip.
#[test]
fn a_cut_counts_only_where_it_is_deep_enough() {
    let block = block();
    let raw = raw(&block);
    let grid = || Dexel::from_facets(&block, 0.375).expect("grid");
    let ramp = [feed(p(-40.0, 0.0, 60.0), p(40.0, 0.0, 20.0))];
    // At X the floor under the rim of the tool is that at X - 6: the disc of the ramp leaves it there.
    assert!(!held(&raw, grid(), &[flat(&ramp, 3.0)], 2.9, Point2::new(0.0, 0.0), 41.7), "over the ramp");
    assert!(held(&raw, grid(), &[flat(&ramp, 3.0)], 2.9, Point2::new(0.0, 0.0), 39.0), "under it");
    let pass = [feed(p(-90.0, 0.0, 40.0), p(90.0, 0.0, 40.0))];
    let ball = SimOp { ball: true, ..flat(&pass, 5.0) };
    assert!(!held(&raw, grid(), &[ball], 4.9, Point2::new(0.0, 0.0), 45.0), "over the side of the ball");
    assert!(held(&raw, grid(), &[ball], 4.9, Point2::new(0.0, 0.0), 44.0), "in the side that it left");
    assert!(!held(&raw, grid(), &[ball], 2.9, Point2::new(0.0, 0.0), 41.1), "in its middle");
}

/// The grid keeps the credit of a cut that ends at the edge of a cell, where no one move covers the line between two passes. A column
/// that is low because the raw stock is low there proves nothing for the rest of its cell.
#[test]
fn a_cell_is_credited_only_where_a_cut_lowered_it() {
    let block = block();
    let stock = raw(&block);
    // The grid starts one cell out of the block, thus Y-0.5 is an edge of a cell.
    let moves = [-3.5, 2.5].map(|y| feed(p(-90.0, y, 40.0), p(90.0, y, 40.0)));
    let grid = Dexel::from_facets(&block, 0.5).expect("grid");
    assert!(!held(&stock, grid, &[flat(&moves, 3.0)], 2.0, Point2::new(0.25, -0.5), 41.0), "two passes that meet at the edge of a cell");
    // A step from Z20 to Z60 at Y0.3: the cell from Y0 to Y1 has its centre over the low part of the raw stock, and it is uncut.
    let mut step = cube(p(-50.0, -30.0, 0.0), p(50.0, 0.6, 20.0)).facets.to_vec();
    step.extend(cube(p(-50.0, 0.6, 0.0), p(50.0, 30.0, 60.0)).facets.iter().copied());
    let grid = Dexel::from_facets(&step, 1.0).expect("grid");
    assert!(held(&raw(&step), grid.clone(), &[], 3.0, Point2::new(0.0, -2.3), 30.0), "0.1 mm in the step");
    assert!(!held(&raw(&step), grid, &[], 3.0, Point2::new(0.0, -2.5), 30.0), "0.1 mm beside it");
}

/// The path's own cuts before the rapid count, and those after it do not.
#[test]
fn a_rapid_back_into_its_own_cut_is_clear() {
    let block = block();
    let raw = raw(&block);
    let grid = Dexel::from_facets(&block, 0.375).expect("grid");
    let cut = feed(p(-90.0, 0.1, 40.0), p(90.0, 0.1, 40.0));
    let down = Move::new(MoveKind::Rapid, p(0.0, 0.1, 90.0), p(0.0, 0.1, 41.0), None);
    for (moves, at) in [(vec![cut, down], 1), (vec![down, cut], 0)] {
        let path = Toolpath { moves, ..Toolpath::default() };
        let mut warns = vec![Warning::RapidInStock { at }];
        let proof = DiveProof { raw: &raw, prior: &Columns::of_grid(&grid), places: &[], own: Some(flat(&path.moves, 3.0)), radii: (3.0, 2.99), z_tol: 1e-6 };
        acquit_dives_by_proof(&path, &proof, &mut warns);
        assert_eq!(warns.is_empty(), at == 1);
    }
}

/// Only a tool that takes all the metal over its profile has its own cuts counted. The verifier reads the others here as a plain
/// cylinder.
#[test]
fn only_a_tool_that_cuts_its_whole_profile_has_an_own_cut() {
    let (_, mill) = crate::tools::catalog().into_iter().find(|(_, t)| t.kind == ToolKind::EndMill).expect("an end mill");
    let own = |kind: ToolKind, corner_r: f64, tip_angle: f64| {
        own_cut(&Tool { kind, diameter: 6.0, corner_r, tip_angle, ..mill.clone() }, &[]).map(|op| (op.radius, op.ball, op.corner))
    };
    assert_eq!(own(ToolKind::EndMill, 0.0, 0.0), Some((3.0, false, None)));
    assert_eq!(own(ToolKind::BullNose, 1.0, 0.0), Some((3.0, false, Some(1.0))));
    assert_eq!(own(ToolKind::BallNose, 0.0, 0.0), Some((3.0, true, None)));
    assert_eq!(own(ToolKind::Drill, 0.0, 180.0), Some((3.0, false, None)), "a flat drill");
    assert_eq!(own(ToolKind::BullNose, f64::NAN, 0.0), None);
    for (kind, tip) in [(ToolKind::Drill, 118.0), (ToolKind::Taper, 90.0), (ToolKind::Taper, 0.0), (ToolKind::SpotDrill, 90.0)] {
        assert_eq!(own(kind, 0.0, tip), None, "{kind:?}, {tip}");
    }
    for kind in [ToolKind::CenterDrill, ToolKind::Reamer, ToolKind::Counterbore, ToolKind::Tap, ToolKind::ThreadMill, ToolKind::ThreadMillSingle, ToolKind::FormMill, ToolKind::TSlot, ToolKind::Dovetail, ToolKind::Lollipop, ToolKind::Bore] {
        assert_eq!(own(kind, 0.0, 60.0), None, "{kind:?}");
    }
}

/// Each place must be clear, and a place has no metal out of its parts.
#[test]
fn each_place_must_be_clear() {
    let block = block();
    let raw = raw(&block);
    let grid = Dexel::from_facets(&block, 0.375).expect("grid");
    let pass = [feed(p(-90.0, 0.1, 40.0), p(90.0, 0.1, 40.0))];
    let read = |places: &[Place<'_>]| {
        let path = Toolpath { moves: vec![Move::new(MoveKind::Rapid, p(0.0, 0.1, 90.0), p(0.0, 0.1, 41.0), None)], ..Toolpath::default() };
        let mut warns = vec![Warning::RapidInStock { at: 0 }];
        let proof = DiveProof { raw: &raw, prior: &Columns::of_grid(&grid), places, own: None, radii: (3.0, 2.99), z_tol: 1e-6 };
        acquit_dives_by_proof(&path, &proof, &mut warns);
        warns.is_empty()
    };
    let cut = || Place { cuts: vec![flat(&pass, 3.0)], ..Place::default() };
    assert!(read(&[cut(), cut()]));
    assert!(!read(&[cut(), Place::default()]), "the second place is uncut");
    assert!(read(&[cut(), Place { parts: vec![[-50.0, 50.0, 5.0, 30.0]], ..Place::default() }]), "it has no stock there");
    assert!(!read(&[cut(), Place { parts: vec![[-50.0, 50.0, 3.0, 30.0]], ..Place::default() }]), "0.1 mm of it");
    assert!(read(&[Place { top: Some(41.0), ..Place::default() }]) && !read(&[Place { top: Some(41.1), ..Place::default() }]), "a faced top");
}

/// Two blocks side by side are two shells. A mesh with a hole, or with a number that is not finite, bounds nothing.
#[test]
fn a_stock_that_bounds_nothing_is_metal_everywhere() {
    let mut two = block();
    two.extend(cube(p(-50.0, 40.0, 0.0), p(50.0, 60.0, 60.0)).facets.iter().copied());
    let grid = || Dexel::from_facets(&block(), 0.375).expect("grid");
    let beside = Point2::new(0.0, 35.0);
    assert!(!held(&raw(&two), grid(), &[], 3.0, beside, 24.0), "between the two");
    let mut open = two.clone();
    open.pop();
    assert!(held(&raw(&open), grid(), &[], 3.0, beside, 24.0), "an open mesh");
    two[0].a.x = f64::NAN;
    assert!(held(&raw(&two), grid(), &[], 3.0, beside, 24.0), "a number that is not finite");
    assert!(held(&raw(&[]), grid(), &[], 3.0, beside, 24.0), "no facets");
    assert!(held(&raw(&block()), grid(), &[], 3.0, Point2::new(0.0, f64::NAN), 24.0), "a rapid that is not finite");
}

/// An upright round at its true circle: the mesh stands inside it.
#[test]
fn a_dive_beside_a_round_is_clear_only_where_it_is_cut() {
    let at = |k: usize| (std::f64::consts::TAU * k as f64 / 32.0).sin_cos();
    let region = Region::new(vec![Loop::new((0..32).map(at).map(|(s, c)| Point2::new(50.0 * c, 50.0 * s)).collect()).expect("loop")]).expect("region");
    let mesh = cylinder(100.0, 10.0, 32).facets.to_vec();
    let cx = VerifyContext { stock: Some(&region), analytic_stock: true, stock_facets: Some(&mesh), ..VerifyContext::default() };
    let solid = RoundStock::of(&cx).expect("a round").around(&mesh);
    let raw = RawMetal::of(&cx, Some(&solid));
    let grid = Dexel::from_shape(&crate::stock::StockShape::Cylinder { diameter: 100.0, height: 10.0 }, 0.4).expect("grid");
    for step in 0..64 {
        let (s, c) = (f64::from(step) * 5.625_f64 + 0.7 * f64::from(step % 3)).to_radians().sin_cos();
        let on = |far: f64, t: f64, z: f64| p(c * far - s * t, s * far + c * t, z);
        let down = |far: f64, cuts: &[SimOp<'_>]| held(&raw, grid.clone(), cuts, 3.0, Point2::new(c * far, s * far), 5.0);
        for deep in [0.02, 0.1, 0.3] {
            let wide = [feed(on(53.0 - deep, -20.0, 0.0), on(53.0 - deep, 20.0, 0.0))];
            assert!(down(53.0 - deep, &[]), "step {step}, {deep} mm in it, uncut");
            assert!(!down(53.0 - deep, &[flat(&wide, 4.0)]), "step {step}, {deep} mm in it, in a wide channel");
        }
        let bore = [feed(on(30.0, 0.0, 20.0), on(30.0, 0.0, 0.0))];
        assert!(!down(30.0, &[flat(&bore, 3.0)]), "step {step}, down a bore of the tool's radius");
        assert!(down(30.05, &[flat(&bore, 3.0)]), "step {step}, 0.05 mm in the wall of that bore");
        assert!(!down(53.0, &[]), "step {step}, beside it");
    }
}

/// A round of 100 x 120 mm that lies along X, its axis at Z0: its mesh and its bar.
fn lying() -> (Vec<Triangle>, RoundBar) {
    let turn = quat_from_axis_angle(1, 90.0_f64.to_radians());
    let on = |q: Point3| transform_point(q, Point3::ZERO, turn);
    let mesh: Vec<Triangle> = cylinder(100.0, 120.0, 32).facets.iter().map(|t| Triangle::new(on(t.a), on(t.b), on(t.c))).collect();
    let bar = RoundBar::of(&mesh).expect("a bar");
    (mesh, bar)
}

#[test]
fn a_dive_beside_a_bar_is_clear_only_where_it_is_cut() {
    let (mesh, bar) = lying();
    let solid = bar.solid();
    let raw = RawMetal::of(&VerifyContext { stock_facets: Some(&mesh), ..VerifyContext::default() }, Some(&solid));
    let grid = || Dexel::laid_cylinder(100.0, 120.0, true, 0.4).expect("grid");
    let channel = |x: (f64, f64), y: f64| [feed(p(x.0, y, -60.0), p(x.1, y, -60.0))];
    for side in [-1.0, 1.0] {
        for (z, half) in [(-5.0, 50.0), (0.0, 50.0), (30.0, 40.0), (48.0, 14.0)] {
            for deep in [0.02, 0.1, 0.3] {
                let y = side * (half + 3.0 - deep);
                assert!(held(&raw, grid(), &[], 3.0, Point2::new(60.0, y), z), "Z{z}, {deep} mm in it, uncut");
                assert!(!held(&raw, grid(), &[flat(&channel((40.0, 80.0), y), 4.2)], 3.0, Point2::new(60.0, y), z), "Z{z}, {deep} mm in it, in a wide channel");
            }
        }
        let y = side * 20.0;
        assert!(!held(&raw, grid(), &[flat(&channel((60.0, 60.0), y), 3.0)], 3.0, Point2::new(60.0, y), 10.0), "down a bore of the tool's radius");
    }
    for x in [-2.75, 0.2] {
        assert!(!held(&raw, grid(), &[flat(&channel((-20.0, 20.0), 20.0), 4.2)], 3.0, Point2::new(x, 20.0), 10.0), "X{x}, in a wide channel at the end");
    }
    // Uncut, at its ends and in the middle. The law reads the tool less 0.01 mm.
    for (x, y) in [-2.95, -2.5, -1.0, 0.0, 0.5, 60.0, 119.5, 121.0, 122.95].into_iter().flat_map(|x| (-9..=9).map(move |k| (x, f64::from(k) * 5.0))) {
        let past = f64::max(-x, x - 120.0).max(0.0);
        let near = (f64::abs(y) - (2.99 * 2.99 - past * past).max(0.0).sqrt()).max(0.0);
        for deep in [0.05, 0.42, 2.1] {
            assert!(held(&raw, grid(), &[], 3.0, Point2::new(x, y), (2500.0 - near * near).sqrt() - deep), "X{x} Y{y}, {deep} mm in it");
        }
    }
}
