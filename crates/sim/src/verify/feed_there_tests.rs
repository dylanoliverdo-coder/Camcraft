//! Our own synthetic fixtures for [`super`]: a block in front of a feed, on the solids and on a grid.

use super::*;
use crate::geometry::{Point3, cube};
use crate::stock_sim::Dexel;
use crate::tools::ToolGeom;

/// A 6 mm cutter with 8 mm of flutes, a neck of 6 mm and a holder of 20 mm from 12 mm over the tip.
const TOOL: ToolGeom = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 8.0, shank_radius: 3.0, shank_len: 4.0, holder_radius: 10.0, holder_len: 25.0 };

fn feed(to: Point3) -> Toolpath {
    let from = Point3::new(0.0, 45.0, 8.0);
    Toolpath::new(vec![Move { rotary: None, kind: MoveKind::Feed, from, to, feed: Some(80.0), arc: None, axis: None }])
}

fn with<T>(f: impl FnOnce(&VerifyContext) -> T) -> T {
    f(&VerifyContext { stock_top_z: 30.0, gouge_tol: 0.01, z_tol: 1e-6, tool: &TOOL, ..Default::default() })
}

/// The block from Y-20 to Y20, up to Z30, as columns.
fn grid() -> Dexel {
    Dexel::block(-20.0, -20.0, 20.0, 20.0, 30.0, 0.375).expect("grid")
}

#[test]
fn the_holder_is_named_only_where_the_solid_and_the_grid_have_stock() {
    with(|cx| {
        let solid = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 30.0)).facets;
        for (y, hit) in [(27.0, true), (29.5, true), (31.0, false)] {
            let path = feed(Point3::new(0.0, y, 8.0));
            assert_eq!(feed_suspects(&path, cx), vec![0], "Y{y}: the holder starts at Z20");
            assert_eq!(feeds_unproved(&path, cx, &solid, &[0]) == vec![0], hit, "Y{y}: the solid");
            let dex = grid();
            assert_eq!(FeedsThere::new(&path, cx, &[]).hits(&[0], &Columns::of_grid(&dex)) == vec![0], hit, "Y{y}: the grid");
        }
    });
}

/// #9716: a neck 1 mm thinner than the cutter on each side, 22 mm deep in the block on 8 mm of flute. Moves shorter than that gap
/// get the answer of one long move. Beside a block that ends at the reach of the flutes the feed is clear.
#[test]
fn a_neck_in_the_block_at_a_copy_is_named_in_short_moves_too() {
    let tool = ToolGeom { shank_radius: 2.0, shank_len: 60.0, holder_radius: 0.0, holder_len: 0.0, ..TOOL };
    with(|cx| {
        let cx = &VerifyContext { tool: &tool, ..cx.clone() };
        for (top, hit) in [(30.0, true), (16.0, false)] {
            let dex = Dexel::block(-20.0, -20.0, 20.0, 20.0, top, 0.375).expect("grid");
            for n in [1, 80] {
                let at = |k: usize| Point3::new(0.0, 45.0 - 45.0 * k as f64 / n as f64, 8.0);
                let path = Toolpath::new((0..n).map(|k| Move { from: at(k), ..feed(at(k + 1)).moves[0] }).collect());
                let all: Vec<usize> = (0..n).collect();
                let hits = FeedsThere::new(&path, cx, &[]).hits(&all, &Columns::of_grid(&dex));
                assert_eq!(!hits.is_empty(), hit, "top {top}, {n} moves: {hits:?}");
            }
        }
    });
}

/// A part with a hole in its side: no section of it can be read at Z8. Over air no section is asked, so the clear feed is not held.
/// Over the block the section is asked, and then nothing is proved for any of them.
#[test]
fn a_section_that_cannot_be_read_holds_each_feed_only_when_stock_stands_there() {
    let mut part = cube(Point3::new(40.0, 40.0, 0.0), Point3::new(60.0, 60.0, 10.0)).facets.to_vec();
    let side = part.iter().position(|t| t.normal().z.abs() < 0.5).expect("a side");
    part.remove(side);
    with(|cx| {
        let cx = &VerifyContext { model: Some(&part), ..cx.clone() };
        let (clear, low) = (feed(Point3::new(0.0, 31.0, 8.0)), feed(Point3::new(0.0, 27.0, 8.0)));
        let both = Toolpath::new([clear.moves.clone(), low.moves.clone()].concat());
        let dex = grid();
        let hits = |path: &Toolpath, at: &[usize]| FeedsThere::new(path, cx, &[]).hits(at, &Columns::of_grid(&dex));
        assert!(hits(&clear, &[0]).is_empty(), "each point is over air");
        assert_eq!(hits(&low, &[0]), vec![0]);
        assert_eq!(hits(&both, &[0, 1]), vec![0, 1], "the section was asked for the second one");
    });
}

#[test]
fn a_stop_inside_a_copy_proves_nothing() {
    let _scope = crate::stop::Scope::install(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)));
    with(|cx| {
        let (clear, dex) = (feed(Point3::new(0.0, 31.0, 8.0)), grid());
        assert_eq!(FeedsThere::new(&clear, cx, &[]).hits(&[0], &Columns::of_grid(&dex)), vec![0]);
        assert!(crate::stop::cut_short(), "the caller refuses the whole result");
    });
}

#[test]
fn a_stack_over_the_top_is_no_suspect_and_a_bad_number_is_one() {
    with(|cx| {
        let low = VerifyContext { stock_top_z: 16.0, ..cx.clone() };
        assert!(feed_suspects(&feed(Point3::new(0.0, 0.0, 8.0)), &low).is_empty(), "the neck starts at Z16");
        let bad = feed(Point3::new(0.0, f64::NAN, 8.0));
        assert_eq!(feed_suspects(&bad, &low), vec![0]);
        let solid = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 30.0)).facets;
        assert_eq!(feeds_unproved(&bad, cx, &solid, &[0]), vec![0]);
    });
}
