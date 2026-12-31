//! #5695: a stepped stock given as a model - a base 100 x 60 x 20 with a
//! post 20 x 60 standing to Z 80 at its -X end - and, as the first
//! operation, a 2D Pocket 30 x 20, 10 deep, in the base's top, 35 mm from
//! the post, with a D12 end mill 62 out of a D34 holder. Law (c) read
//! every column the pocket had not cut at the post's top, so each move
//! whose holder bottom stood under Z 80 was a shank hit, 24 mm off the
//! post, and the post was held. Generate's re-read against the stock and
//! part solids under the band (`stock_top_law`, sim's
//! `acquit_kerf_by_stock_top`) now reads law (c)'s word too: the pocket is
//! clean. The guard: the same pocket 2 mm from the post (the report's rub
//! test) puts the holder in it, and keeps its shank hits.
//!
//! Gate map (#5695): covers app::operation (generate, stock_top_law),
//! sim::verify (kerf_stock_top, reach).
//! Provenance: our own fixtures, specced from the #5695 report; no vendor
//! material consulted.

use super::super::*;
use camcraft_app::commands::SetStockSourceOnly;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::verify::Warning;

fn quad(a: Point3, b: Point3, c: Point3, d: Point3, f: &mut Vec<Triangle>) {
    f.push(Triangle::new(a, b, c));
    f.push(Triangle::new(a, c, d));
}

/// The stepped block as one closed, outward shell: its profile in XZ (the
/// base Z 0..20 over X 0..100, the post Z 20..80 over X 0..20) run along
/// Y 0..60. With `recess` (x0, y0, x1, y1), the base's top has a pocket
/// to Z 10 there: the part.
fn stepped(recess: Option<[f64; 4]>) -> Mesh {
    let prof = [(0.0, 0.0), (20.0, 0.0), (100.0, 0.0), (100.0, 20.0), (20.0, 20.0), (20.0, 80.0), (0.0, 80.0)];
    let p = |(x, z): (f64, f64), y: f64| Point3::new(x, y, z);
    let mut f = Vec::new();
    // The end caps, wound in the profile's order: the base, then the post as a fan.
    for c in [[1, 2, 3], [1, 3, 4], [0, 1, 4], [0, 4, 5], [0, 5, 6]] {
        f.push(Triangle::new(p(prof[c[0]], 0.0), p(prof[c[1]], 0.0), p(prof[c[2]], 0.0)));
        f.push(Triangle::new(p(prof[c[0]], 60.0), p(prof[c[2]], 60.0), p(prof[c[1]], 60.0)));
    }
    for k in 0..prof.len() {
        let (a, b) = (prof[k], prof[(k + 1) % prof.len()]);
        if k == 3 && recess.is_some() {
            continue; // the base's top, ringed round the recess below
        }
        quad(p(b, 0.0), p(a, 0.0), p(a, 60.0), p(b, 60.0), &mut f);
    }
    if let Some([x0, y0, x1, y1]) = recess {
        let o = [(20.0, 0.0), (100.0, 0.0), (100.0, 60.0), (20.0, 60.0)];
        let i = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        let top = |(x, y): (f64, f64)| Point3::new(x, y, 20.0);
        for k in 0..4 {
            let n = (k + 1) % 4;
            quad(top(o[k]), top(o[n]), top(i[n]), top(i[k]), &mut f);
        }
        let flip = |t: &Triangle| Triangle::new(t.a, t.c, t.b);
        let hole = cube(Point3::new(x0, y0, 10.0), Point3::new(x1, y1, 20.0)).facets;
        f.extend(hole.iter().take(2).map(flip)); // the floor
        f.extend(hole.iter().skip(4).map(flip)); // the walls
    }
    Mesh::from_facets(f)
}

/// The report's job with the pocket from X `x0`: the shank hits of its
/// verdict, and every warning.
fn pocket_from(x0: f64) -> (Vec<Warning>, Vec<Warning>) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("PART", stepped(Some([x0, 20.0, x0 + 30.0, 40.0]))));
    h.execute(&world, ImportModel::from_mesh("STK", stepped(None)));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "STK".into() }, Location::default()).expect("stock"));
    h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
    let mut tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    (tool.diameter, tool.flute_len, tool.shank_d, tool.shank_len, tool.holder_d, tool.holder_len) = (12.0, 26.0, 12.0, 36.0, 34.0, 110.0);
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let mut p = pocket(20.0, 10.0);
    if let OpParams::Pocket { clearance_z, .. } = &mut p {
        *clearance_z = Height::fixed(100.0);
    }
    let floor = top_face(&world, "PART", 10.0);
    let (path, warns) = operation::generate(&world, &op(sel("PART", floor), p, AreaControls::default()), "").expect("the pocket generates");
    assert!(path.moves.iter().any(|m| m.kind == MoveKind::Feed && m.to.z < 10.5), "the pocket reaches its floor");
    (warns.iter().copied().filter(|w| matches!(w, Warning::ShankHit { .. })).collect(), warns)
}

#[test]
fn a_first_pocket_beside_a_tall_post_of_a_from_model_stock_is_clean() {
    let (shank, all) = pocket_from(55.0);
    assert!(shank.is_empty(), "the holder stays 24 mm off the post: {shank:?}");
    assert!(all.is_empty(), "nothing else holds the post: {all:?}");
}

#[test]
fn the_holder_in_the_post_keeps_its_shank_hits() {
    // The rub test: the pocket 2 mm from the post, its near cutter centre at X 28, the
    // holder's edge at X 11, 9 mm over the post at its bottom Z 72 and 77.
    let (shank, _) = pocket_from(22.0);
    assert!(shank.iter().any(|w| matches!(w, Warning::ShankHit { .. })), "the holder in the post: {shank:?}");
}
