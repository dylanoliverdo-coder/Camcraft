//! #9200: the floor of an engraved letter is wound inwards, so it looks down
//! and the rules of #9097 and #9170 do not find it. A V-Carve of the whole
//! model, or of the stock over the part, is refused by name when a body that
//! it reaches does not tell its outside. The same holds for a pick on the stock
//! that covers land of the part (#9193).
//!
//! Provenance: the issue's own block, built in code; no vendor material.
//!
//! Gate map (#9200): covers app::operation::vcarve_op,
//! app::operation::vcarve_stock, app::operation::vcarve_winding.

use camcraft_app::geometry::cube;
use camcraft_app::mesh_solids;

use super::super::vcarve_stock_picks::{copy_job, flat_face, posts, second, stock_face, stock_name, top_face};
use super::*;

#[path = "vcarve_winding_base.rs"] mod base;
#[path = "vcarve_winding_gaps.rs"] mod gaps;

const BOTH_WAYS: &str = "a body with facets that are wound both ways";

/// `f` with each facet turned that lies flat at one of `heights`.
fn inward(f: Vec<Triangle>, heights: &[f64]) -> Vec<Triangle> {
    let at = |t: &Triangle| heights.iter().any(|z| [t.a, t.b, t.c].iter().all(|p| (p.z - z).abs() < 1e-9));
    f.into_iter().map(|t| if at(&t) { Triangle::new(t.a, t.c, t.b) } else { t }).collect()
}

/// `f` moved down by `dz`.
fn down(f: Vec<Triangle>, dz: f64) -> impl Iterator<Item = Triangle> {
    let t = move |p: Point3| Point3::new(p.x, p.y, p.z - dz);
    f.into_iter().map(move |q| Triangle::new(t(q.a), t(q.b), t(q.c)))
}

#[test]
fn an_engraving_whose_floor_is_wound_inwards_is_refused() {
    for (cells, heights, tag) in [(L, &[9.8][..], "floor"), (L, &[9.8, 10.0], "floor-land"), (O, &[9.8], "island")] {
        for source in [whole(), SrcRef::Stock] {
            let tag = format!("inward-{tag}-{}", source == SrcRef::Stock);
            let (world, h) = job(inward(grid(cells, 9.8, 10.0), heights));
            refused_in(&world, h, source.clone(), carve(true, false), BOTH_WAYS, &tag);
            // The same block on its side, on the tilted plane.
            let (world, h) = job(on_the_side(inward(grid(cells, 9.8, 10.0), heights)));
            refused_in(&world, h, source, carve(true, true), BOTH_WAYS, &format!("{tag}-side"));
        }
    }
}

/// The refusal of a stock names the part.
#[test]
fn the_refusal_of_a_stock_names_the_part_that_is_wound_both_ways() {
    let (world, h) = job(inward(grid(L, 9.8, 10.0), &[9.8]));
    refused_in(&world, h, SrcRef::Stock, carve(true, false), "the part 'part' stands in it", "inward-name");
}

/// Where the rule of the flat floor sees the engraving, its words stay.
#[test]
fn a_land_that_is_wound_inwards_keeps_the_words_of_the_floor() {
    for source in [whole(), SrcRef::Stock] {
        let (world, h) = job(inward(grid(L, 9.8, 10.0), &[10.0]));
        refused_in(&world, h, source, carve(true, false), "flat floor 0.200 mm under Top", "inward-land");
    }
}

/// A body that the carve of the stock does not reach is not judged.
#[test]
fn a_body_under_bottom_that_is_wound_both_ways_is_not_judged() {
    let mut part = grid(&[], 10.0, 10.0);
    part.extend(down(inward(grid(L, 9.8, 10.0), &[9.8]), 25.0));
    let (world, mut h) = job(part);
    stock_carve_posts(&world, &mut h, carve(true, false), "both-ways-under");
}

#[test]
fn a_flat_block_with_no_engraving_still_carves_as_the_source() {
    let all: Vec<(usize, usize)> = (0..5).flat_map(|i| (0..5).map(move |j| (i, j))).collect();
    let (world, mut h) = job(grid(&[], 10.0, 10.0));
    carves_in(&world, &mut h, whole(), &all);
}

/// A round stock is a solid of our own: its winding tells its outside.
#[test]
fn a_round_stock_still_carves() {
    let (world, mut h) = job(grid(&[], -5.0, -5.0));
    let at = Location { pos: Point3::new(20.0, 0.0, -10.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 20.0, height: 20.0 }, at).expect("stock"));
    stock_carve_posts(&world, &mut h, carve(false, false), "round-stock");
}

/// The refusal of the whole-model V-Carve of `part`.
fn why_not(part: Vec<Triangle>) -> String {
    let (world, mut h) = job(part);
    h.execute(&world, CreateOperation::new(&world, "V", VBIT, whole(), carve(true, false)).expect("create"));
    GenerateOperation::new(&world, "V").err().map(|e| e.to_string()).expect("refused")
}

/// Two cells of a letter that meet at one edge only, in a mesh with no solids
/// (an STL file), have no section: the slicer refuses them before this rule.
#[test]
fn a_letter_whose_cells_meet_at_one_edge_has_no_section() {
    let why = why_not(grid(&[(1, 1), (2, 2)], 10.0, -10.0));
    assert!(why.contains("cannot be sliced") && why.contains("non-manifold contact"), "{why}");
}

/// A block that meets the grid at one edge only: X40 Y10.
fn at_one_edge() -> Vec<Triangle> {
    cube(Point3::new(40.0, 10.0, -10.0), Point3::new(50.0, 20.0, 10.0)).facets.to_vec()
}

/// [`job`] for a model of two solids, with their ranges as the STEP reader
/// lands them.
fn job_of_solids(a: Vec<Triangle>, b: Vec<Triangle>) -> (World, History) {
    let (first, len) = (a.len(), a.len() + b.len());
    let (world, h) = job(a.into_iter().chain(b).collect());
    let e = model::find_by_name(&world, "part").expect("part");
    mesh_solids::set(&world, &e, &[0..first, first..len]);
    assert_eq!(mesh_solids::of(&world, &e).len(), 2, "the model has two solids");
    (world, h)
}

/// Each solid is closed and wound outwards, so the edge that they share is no
/// fault: the section reads each solid alone too.
#[test]
fn two_solids_that_meet_at_one_edge_still_carve() {
    let (world, mut h) = job_of_solids(grid(&[(1, 1)], 10.0, -10.0), grid(&[(2, 2)], 10.0, -10.0));
    carves_in(&world, &mut h, whole(), &[(1, 1), (2, 2)]);
    let (world, mut h) = job_of_solids(grid(&[], 10.0, 10.0), at_one_edge());
    stock_carve_posts(&world, &mut h, carve(true, false), "solids-at-an-edge");
}

/// The solid with the floor that is wound inwards is found in each place.
#[test]
fn an_inward_floor_in_one_of_two_solids_is_refused() {
    let engraved = || inward(grid(L, 9.8, 10.0), &[9.8]);
    for source in [whole(), SrcRef::Stock] {
        let (world, h) = job_of_solids(engraved(), at_one_edge());
        refused_in(&world, h, source.clone(), carve(true, false), BOTH_WAYS, "solids-first");
        let (world, h) = job_of_solids(at_one_edge(), engraved());
        refused_in(&world, h, source, carve(true, false), BOTH_WAYS, "solids-second");
    }
}

/// The section at Top is whole, but the shell has no bottom.
#[test]
fn a_letter_with_an_open_bottom_is_refused() {
    let no_bottom = |t: &Triangle| [t.a, t.b, t.c].iter().any(|p| p.z > -10.0);
    let why = why_not(grid(L, 10.0, -10.0).into_iter().filter(no_bottom).collect());
    assert!(why.contains("a body with an open shell"), "{why}");
}

/// The pick covers the land, and Bottom is at the floor: no rule of #9193
/// sees the floor. The letter as an island of the pick is the same.
#[test]
fn a_pick_of_the_stock_top_over_an_inward_floor_is_refused() {
    const PICKED: &str = "a pick is on the stock, and the part 'part' stands in it (read with Top at Z 10.000): V-Carve finds an engraving in a model by the side of each facet that is outside, and the model has a body with facets that are wound both ways";
    for (heights, tag) in [(&[9.8][..], "floor"), (&[9.8, 10.0], "floor-land")] {
        let part = || inward(grid(L, 9.8, 10.0), heights);
        let (world, h) = job(part());
        let top = top_face(&world);
        refused_in(&world, h, top, carve(true, false), PICKED, &format!("inward-pick-{tag}"));
        let (world, h) = job(part());
        let mut picks = letter_rim(&world, "part", 10.0);
        picks.push(stock_face(&world, 0));
        refused_in(&world, h, SrcRef::Selection(picks), carve(true, false), PICKED, &format!("inward-island-{tag}"));
    }
}

/// The way out that the refusal names: the edges of the engraving, picked on a
/// stock that is a copy of the part. The pick covers no land, so no rule reads
/// which side is outside.
#[test]
fn the_picked_edges_of_an_engraving_with_an_inward_floor_carve_in_the_letter() {
    let (world, mut h) = copy_job(inward(grid(L, 9.8, 10.0), &[9.8]));
    let rim = SrcRef::Selection(letter_rim(&world, &stock_name(&world), 10.0));
    carves_in(&world, &mut h, rim, L);
}

/// A body under Bottom, and two solids that meet at one edge, are no fault
/// for a pick on the stock either.
#[test]
fn a_pick_of_the_stock_top_judges_only_the_solids_that_it_reaches() {
    let mut part = grid(&[], 10.0, 10.0);
    part.extend(down(inward(grid(L, 9.8, 10.0), &[9.8]), 25.0));
    let (world, mut h) = job(part);
    let top = top_face(&world);
    posts(&world, &mut h, top, carve(true, false), "pick-under");
    let (world, mut h) = job_of_solids(grid(&[], 10.0, 10.0), at_one_edge());
    let top = top_face(&world);
    posts(&world, &mut h, top, carve(true, false), "pick-solids");
}

/// One pick is on the stock, and one on the land of a part beside it. That part
/// is judged too, and not when it is not picked.
#[test]
fn a_picked_part_beside_the_stock_with_an_inward_floor_is_refused() {
    let part = || inward(grid(L, 9.8, 10.0), &[9.8]);
    let (world, mut h) = job(grid(&[], 10.0, 10.0));
    second(&world, &mut h, part());
    let picks = vec![stock_face(&world, 0), flat_face(&world, "second".into(), 0)];
    refused_in(&world, h, SrcRef::Selection(picks), carve(true, false), BOTH_WAYS, "inward-beside");
    let (world, mut h) = job(grid(&[], 10.0, 10.0));
    second(&world, &mut h, part());
    let top = top_face(&world);
    posts(&world, &mut h, top, carve(true, false), "inward-beside-not-picked");
}
