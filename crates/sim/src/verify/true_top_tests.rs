//! Tests of [`super`] (#9921). Provenance: our own synthetic bars.

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle, cylinder, quat_from_axis_angle, quat_mul, transform_point};
use crate::verify::{Mode, ToolGeom, Warning, acquit_kerf_by_stock_top, verify_bodies_with_prior};

const R: f64 = 150.0;

/// A bar of 300 mm with a side of its mesh on top, `lean` degrees from upright.
/// At 90 it lies along Y with its axis at Z0.
fn mesh(lean: f64) -> Vec<Triangle> {
    let rot = quat_mul(quat_from_axis_angle(0, -lean.to_radians()), quat_from_axis_angle(2, 5.625_f64.to_radians()));
    let p = |q: Point3| transform_point(q, Point3::new(0.0, -60.0, 0.0), rot);
    cylinder(2.0 * R, 120.0, 32).facets.iter().map(|t| Triangle::new(p(t.a), p(t.b), p(t.c))).collect()
}

fn outline() -> Region {
    let p = |x: f64, y: f64| Point2::new(x, y);
    Region::new(vec![Loop::new(vec![p(-149.0, -60.0), p(149.0, -60.0), p(149.0, 60.0), p(-149.0, 60.0)]).expect("loop")]).expect("region")
}

fn mesh_top(facets: &[Triangle]) -> f64 {
    facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max)
}

/// Whether a feed along the bar at `x` is held. Its shank of radius `shank` starts
/// `under` below the true top over `x`. `ahead`: the grid of the program ahead.
fn held(x: f64, shank: f64, under: f64, ahead: Option<&Dexel>) -> bool {
    let (facets, region) = (mesh(90.0), outline());
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 8.0, shank_radius: shank, shank_len: 40.0, holder_radius: shank, holder_len: 20.0 };
    let z = (R * R - x * x).sqrt() - under - 8.0;
    let path = Toolpath { moves: vec![Move::new(MoveKind::Feed, Point3::new(x, -20.0, z), Point3::new(x, 20.0, z), Some(500.0))], ..Toolpath::default() };
    let cx = VerifyContext {
        region: &region,
        stock: Some(&region),
        tool: &tool,
        stock_top_z: mesh_top(&facets),
        clearance_z: 200.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        analytic_stock: true,
        round_bar: RoundBar::of(&facets),
        ..Default::default()
    };
    let mut warns = verify_bodies_with_prior(&path, &cx, &[], || ahead.map(Columns::of_grid), 1e-6);
    acquit_kerf_by_stock_top(&path, &cx, &[], &[&facets], 1e-6, &mut warns);
    warns.iter().any(|w| matches!(w, Warning::ShankHit { .. }))
}

/// The grid of the uncut mesh, with the columns of `cut` taken down to a height.
fn grid(cut: impl Fn(Point2) -> Option<f64>) -> Dexel {
    let inside = RoundBar::of(&mesh(90.0)).expect("a bar").inside();
    let block = Dexel::block(-149.0, -60.0, 149.0, 60.0, inside.top(), 1.0).expect("block");
    let tops: Vec<f64> = (0..block.nx * block.ny)
        .map(|k| {
            let q = block.center(k % block.nx, k / block.nx);
            let own = inside.top_at(q).unwrap_or(f64::NEG_INFINITY);
            cut(q).map_or(own, |z| z.min(own))
        })
        .collect();
    block.with_tops(&tops)
}

/// 0.72 mm of the bar is over its mesh. A wide shank and a neck, on the crest and off it.
#[test]
fn a_band_in_the_metal_over_the_mesh_is_held_and_one_over_it_is_not() {
    for shank in [5.0, 2.0] {
        for under in [0.5, 0.15] {
            assert!(held(0.0, shank, under, None), "shank {shank}, {under} under the crest");
        }
        assert!(!held(0.0, shank, -0.1, None), "shank {shank}, over the crest");
    }
    // 40 mm off the crest the bar is 5.4 mm lower. The wide shank meets the higher side first.
    assert!(held(40.0, 2.0, 0.3, None), "in the bar off the crest");
    assert!(!held(40.0, 2.0, -1.0, None), "over the bar there, under the crest");
    assert!(!held(40.0, 5.0, -3.0, None), "the same for a wide shank");
}

/// A cut far away does not clear the metal over the mesh, and a cut at the feed does.
#[test]
fn the_program_ahead_clears_only_what_it_cut() {
    let far = grid(|q| (q.y > 50.0).then_some(100.0));
    let here = grid(|q| (q.x.abs() < 12.0).then_some(145.0));
    for shank in [5.0, 2.0] {
        assert!(held(0.0, shank, 0.5, Some(&far)), "shank {shank}: a cut far away");
        assert!(!held(0.0, shank, 0.5, Some(&here)), "shank {shank}: a cut at the feed");
    }
}

#[test]
fn a_column_is_raised_only_where_nothing_cut_it() {
    let bar = RoundBar::of(&mesh(90.0)).expect("a bar");
    let mut cut = grid(|q| (q.x.abs() < 12.0).then_some(145.0));
    let unread = cut.col(Point2::new(60.5, 0.5)).expect("a column");
    cut.set(unread, f64::NAN);
    let up = uncut_to_the_round(bar, &Columns::of_grid(&cut)).expect("a grid");
    let k = |x: f64| up.col(Point2::new(x, 0.5)).expect("a column");
    assert_eq!(up.top_at(k(0.5)), 145.0, "cut");
    let far = k(40.5);
    assert_eq!(Some(up.top_at(far)), bar.top_at(up.center(far % up.nx, far / up.nx)), "uncut");
    assert!(up.top_at(unread).is_nan(), "a height that is no number stays one");
}

/// Only a bar that does not stand upright, and only the modes of the feed laws.
#[test]
fn each_other_context_keeps_its_top() {
    let facets = mesh(90.0);
    let cx = |facets: &[Triangle], stock_top_z: f64| VerifyContext { round_bar: RoundBar::of(facets), stock_top_z, ..Default::default() };
    let low = cx(&facets, mesh_top(&facets));
    assert!(raised(&low).is_some_and(|c| (c.stock_top_z - R).abs() < 1e-9));
    assert!(raised(&cx(&facets, R + 1.0)).is_none(), "a higher top stays");
    assert!(raised(&VerifyContext { round_bar: None, ..low.clone() }).is_none(), "no bar");
    assert!(raised(&VerifyContext { mode: Mode::Radial, ..low }).is_none(), "a mode that the laws do not read");
    assert!(lying(&cx(&mesh(0.0), 0.0)).is_none(), "an upright round");
}
