//! #9193: a V-Carve with a pick on the stock carves the area of the pick. When
//! that area covers the land of an engraved part in the stock, the operation is
//! refused by name and nothing posts. The edges of the engraving, and the
//! ground round raised letters, still carve.
//!
//! Provenance: the issue's own block, built in code; no vendor material.
//!
//! Gate map (#9193): covers app::operation::selection,
//! app::operation::vcarve_stock, app::posting.

use super::vcarve_whole_model::{L, VBIT, bar, carve, carve_from, carves_in, grid, job, letter_rim, lowered, on_the_side, refused_in, terrain};
use camcraft_app::commands::{CreateOperation, GenerateOperation, History, ImportModel, MoveModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{self, FeatureSel, GeoSel, OpParams, OpType, SrcRef, Tilt, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::{model, posting, setup};
use flecs_ecs::prelude::World;

const IN_IT: &str = "a pick is on the stock, and the part 'part' stands in it (read with Top at Z 10.000): V-Carve";

const FLOOR: &str = "the picked area has a finished floor at Z 9.800, and Bottom of Part Z is under it";

pub(super) fn stock_name(world: &World) -> String {
    setup::stock_entity_name(world, None)
}

/// The flat face of the stock at the height `rank`: 0 is the highest.
pub(super) fn stock_face(world: &World, rank: usize) -> GeoSel {
    flat_face(world, stock_name(world), rank)
}

/// The same for the model or the stock `entity`.
pub(super) fn flat_face(world: &World, entity: String, rank: usize) -> GeoSel {
    let e = model::find_by_name(world, &entity).expect("the entity");
    let f = model::features_of(world, &e).expect("features");
    let mut flat: Vec<(f64, _)> =
        f.faces.iter().filter(|f| f.normal[2].abs() > 0.999).map(|f| (f.offset * f.normal[2], f.id)).collect();
    flat.sort_by(|a, b| b.0.total_cmp(&a.0));
    GeoSel { entity, feature: FeatureSel::Face(flat.get(rank).expect("a flat face").1) }
}

pub(super) fn top_face(world: &World) -> SrcRef {
    SrcRef::Selection(vec![stock_face(world, 0)])
}

/// `part` in a stock that is a copy of it.
pub(super) fn copy_job(part: Vec<Triangle>) -> (World, History) {
    let (world, mut h) = job(part);
    let shape = StockShape::FromModel { source: "part".into() };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    (world, h)
}

/// The cells of the grid that are not in the letter.
fn ground() -> Vec<(usize, usize)> {
    (0..5).flat_map(|i| (0..5).map(move |j| (i, j))).filter(|c| !L.contains(c)).collect()
}

/// The V-Carve of `source` generates, and it posts.
pub(super) fn posts(world: &World, h: &mut History, source: SrcRef, params: OpParams, tag: &str) {
    h.execute(world, CreateOperation::new(world, "V", VBIT, source, params).expect("create"));
    h.execute(world, GenerateOperation::new(world, "V").unwrap_or_else(|e| panic!("{tag}: {e}")));
    let out = std::env::temp_dir().join(format!("camcraft-9193-{tag}-{}.nc", std::process::id()));
    posting::post_setup(world, &out).unwrap_or_else(|e| panic!("{tag}: {e}"));
    let _ = std::fs::remove_file(&out);
}

#[test]
fn a_pick_of_the_stock_top_over_an_engraved_block_is_refused() {
    let (world, h) = job(grid(L, 9.8, 10.0));
    let top = top_face(&world);
    refused_in(&world, h, top, carve(true, false), IN_IT, "pick-box");
    // The letter as an island of the pick: the carve goes round it, on the land.
    let (world, h) = job(grid(L, 9.8, 10.0));
    let mut picks = letter_rim(&world, "part", 10.0);
    picks.push(stock_face(&world, 0));
    refused_in(&world, h, SrcRef::Selection(picks), carve(true, false), IN_IT, "pick-island");
    // The land of a stock that is a copy of the engraved block.
    let (world, h) = copy_job(grid(L, 9.8, 10.0));
    let top = top_face(&world);
    refused_in(&world, h, top, carve(true, false), IN_IT, "pick-copy");
}

/// The section of such a part at its highest point is only a strip or a line.
#[test]
fn a_pick_of_the_stock_top_over_a_sloped_or_a_round_top_is_refused() {
    let slope = 0.5_f64.to_radians().tan();
    // Steep walls count too when the area covers land: here those of a hole
    // through the part, which is no engraving.
    let through = with_draft(grid(&[(2, 2)], -10.0, 10.0), -10.0, 1.0);
    let sloped = lowered(grid(L, 9.8, 10.0), |x| x * slope);
    for (part, tag) in [(sloped, "pick-slope"), (bar(35), "pick-bar"), (bar(36), "pick-ridge"), (through, "pick-through")] {
        let (world, h) = job(part);
        let top = top_face(&world);
        refused_in(&world, h, top, carve(true, false), "a sloped or a round face", tag);
    }
    // The sloped ground round a raised letter: the letter is the island, so the
    // area covers no land at Top, and the ground is in no hole of the part.
    let t = |p: Point3| if p.z > 0.0 && p.z < 9.9 { Point3::new(p.x, p.y, p.z - p.x * slope) } else { p };
    let ground = grid(L, 10.0, 9.8).into_iter().map(|q| Triangle::new(t(q.a), t(q.b), t(q.c))).collect();
    let (world, h) = job(ground);
    let mut picks = letter_rim(&world, "part", 10.0);
    picks.push(stock_face(&world, 0));
    refused_in(&world, h, SrcRef::Selection(picks), carve_from(10.0, 9.0), "a sloped or a round face", "pick-ground");
}

#[test]
fn the_picked_edges_of_the_engraving_on_a_copied_stock_carve_in_the_letter() {
    let (world, mut h) = copy_job(grid(L, 9.8, 10.0));
    let rim = SrcRef::Selection(letter_rim(&world, &stock_name(&world), 10.0));
    carves_in(&world, &mut h, rim, L);
}

#[test]
fn the_picked_ground_round_raised_letters_carves_beside_the_letters() {
    // The top face of a box stock, with the letter of the part as the island.
    let (world, mut h) = job(grid(L, 10.0, 9.8));
    let mut picks = letter_rim(&world, "part", 10.0);
    picks.push(stock_face(&world, 0));
    carves_in(&world, &mut h, SrcRef::Selection(picks), &ground());
    // The ground face of a stock that is a copy of the part.
    let (world, mut h) = copy_job(grid(L, 10.0, 9.8));
    let low = SrcRef::Selection(vec![stock_face(&world, 1)]);
    carves_in(&world, &mut h, low, &ground());
    // Without the island the carve covers the letter.
    let (world, h) = job(grid(L, 10.0, 9.8));
    let top = top_face(&world);
    refused_in(&world, h, top, carve(true, false), IN_IT, "pick-raised");
}

/// The cell (2, 2) is engraved 0.3 mm deep in the floor of a pocket, and the
/// pocket is 0.2 mm deep. The pick is that floor of a copied stock: it covers
/// no land at Top, but a deep Bottom cuts the floor.
#[test]
fn a_picked_pocket_floor_round_an_engraving_carves_only_down_to_that_floor() {
    let part = || {
        terrain(|i, j| match (i, j) {
            (2, 2) => 9.5,
            (1..=3, 1..=3) => 9.8,
            _ => 10.0,
        })
    };
    let (world, h) = copy_job(part());
    let floor = SrcRef::Selection(vec![stock_face(&world, 1)]);
    refused_in(&world, h, floor, carve_from(10.0, 9.5), FLOOR, "pick-pocket");
    let (world, mut h) = copy_job(part());
    let floor = SrcRef::Selection(vec![stock_face(&world, 1)]);
    let beside: Vec<_> = (1..4).flat_map(|i| (1..4).map(move |j| (i, j))).filter(|c| *c != (2, 2)).collect();
    carves_in(&world, &mut h, floor, &beside);
}

/// `f` with walls that lean at the cell (2, 2): its corners at `z` go `d` to
/// the middle of the cell.
pub(super) fn with_draft(f: Vec<Triangle>, z: f64, d: f64) -> Vec<Triangle> {
    let t = |p: Point3| {
        if (p.z - z).abs() > 1e-9 {
            return p;
        }
        Point3::new(p.x - d * (p.x - 20.0).signum(), p.y - d * p.y.signum(), p.z)
    };
    f.into_iter().map(|q| Triangle::new(t(q.a), t(q.b), t(q.c))).collect()
}

/// The walls that a V-bit leaves lean. In an engraving they are what the carve
/// cuts, and round a raised letter they are beside the picked ground.
#[test]
fn walls_with_draft_do_not_refuse_the_engraving_or_the_ground() {
    let cell = &[(2, 2)];
    // Walls of 60 degrees from flat, and of 45: the flank of the V-bit.
    for d in [0.2 / 3.0_f64.sqrt(), 0.2] {
        let (world, mut h) = copy_job(with_draft(grid(cell, 9.8, 10.0), 9.8, d));
        let rim = SrcRef::Selection(letter_rim(&world, &stock_name(&world), 10.0));
        carves_in(&world, &mut h, rim, cell);
    }
    let (world, mut h) = copy_job(with_draft(grid(cell, 10.0, 9.8), 10.0, 0.2));
    let low = SrcRef::Selection(vec![stock_face(&world, 1)]);
    let beside: Vec<_> = (0..5).flat_map(|i| (0..5).map(move |j| (i, j))).filter(|c| *c != (2, 2)).collect();
    carves_in(&world, &mut h, low, &beside);
}

/// #9229: the flank of the V-bit is 45 degrees from flat. A steeper wall of the
/// picked letter carves, and the V-bit cuts into a flatter one.
#[test]
fn a_picked_letter_with_walls_flatter_than_the_flank_of_the_v_bit_is_refused() {
    let letter = |deg: f64| copy_job(with_draft(grid(&[(2, 2)], 9.0, 10.0), 9.0, 1.0 / deg.to_radians().tan()));
    let rim = |world: &World| SrcRef::Selection(letter_rim(world, &stock_name(world), 10.0));
    for (deg, tag) in [(60.0, "wall-60"), (45.0, "wall-45")] {
        let (world, mut h) = letter(deg);
        let rim = rim(&world);
        posts(&world, &mut h, rim, carve_from(10.0, 9.0), tag);
    }
    for (deg, deep, tag) in [(40.0, "0.16 mm", "wall-40"), (35.0, "0.30 mm", "wall-35"), (31.0, "0.40 mm", "wall-31")] {
        let (world, h) = letter(deg);
        let rim = rim(&world);
        refused_in(&world, h, rim, carve_from(10.0, 9.0), &format!("would cut up to {deep} into it"), tag);
    }
}

/// #9229: the faces of a point that stands in a picked pocket are as steep as
/// the flank, but they do not start at the picked edge.
#[test]
fn a_ridge_in_a_picked_recess_is_refused() {
    let pocket = terrain(|i, j| if (1..=3).contains(&i) && (1..=3).contains(&j) { 7.9 } else { 10.0 });
    // The floor of the cell (2, 2) goes up to a point at Z 9.9.
    let near = |p: &Point3| (p.z - 7.9).abs() < 1e-9 && (p.x - 20.0).abs() < 2.1 && p.y.abs() < 2.1;
    let mut part: Vec<Triangle> = pocket.into_iter().filter(|t| ![t.a, t.b, t.c].iter().all(near)).collect();
    let c = [(18.0, -2.0), (22.0, -2.0), (22.0, 2.0), (18.0, 2.0)].map(|(x, y)| Point3::new(x, y, 7.9));
    part.extend((0..4).map(|k| Triangle::new(c[k], c[(k + 1) % 4], Point3::new(20.0, 0.0, 9.9))));
    let (world, h) = copy_job(part);
    let mouth = SrcRef::Selection(letter_rim(&world, &stock_name(&world), 10.0));
    refused_in(&world, h, mouth, carve_from(10.0, 7.9), "a steep finished face that the V-bit cannot follow", "ridge");
}

/// #9229: the pick is the floor of a letter, and Top is in a low cell on one
/// side of it. The land on the other sides is 0.2 mm over Top, and the flank of
/// the V-bit cuts it. With Top at the land the same pick carves.
#[test]
fn land_over_top_beside_the_picked_area_is_refused() {
    let part = || {
        terrain(|i, j| match (i, j) {
            (2, 2) => 9.5,
            (1, 2) => 9.8,
            _ => 10.0,
        })
    };
    let floor = |world: &World| SrcRef::Selection(vec![stock_face(world, 2)]);
    let (world, h) = copy_job(part());
    let words = "the flank of the V-bit would cut up to 0.20 mm into it";
    refused_in(&world, h, floor(&world), carve_from(9.8, 9.5), words, "land-over-top");
    let (world, mut h) = copy_job(part());
    posts(&world, &mut h, floor(&world), carve_from(10.0, 9.5), "land-at-top");
}

/// The pick is the mouth of a pocket whose floor holds an engraving, flat or
/// sloped by 0.5 degrees. A sloped floor is not a wall of an engraving.
#[test]
fn a_picked_pocket_mouth_with_a_flat_or_a_sloped_finished_floor_is_refused() {
    let slope = 0.5_f64.to_radians().tan();
    for (slope, words, tag) in [(0.0, FLOOR, "mouth-flat"), (slope, "a sloped or a round floor", "mouth-slope")] {
        let part = terrain(|i, j| match (i, j) {
            (2, 2) => 9.5,
            (1..=3, 1..=3) => 9.8,
            _ => 10.0,
        });
        let t = |p: Point3| if p.z > 0.0 && p.z < 9.9 { Point3::new(p.x, p.y, p.z - (p.x - 14.0) * slope) } else { p };
        let (world, h) = copy_job(part.into_iter().map(|q| Triangle::new(t(q.a), t(q.b), t(q.c))).collect());
        let mouth = SrcRef::Selection(letter_rim(&world, &stock_name(&world), 10.0));
        refused_in(&world, h, mouth, carve_from(10.0, 9.5), words, tag);
    }
}

/// `part` as the model 'second', 60 mm along X: beside the stock of [`job`].
pub(super) fn second(world: &World, h: &mut History, part: Vec<Triangle>) {
    h.execute(world, ImportModel::from_mesh("second", Mesh::from_facets(part)));
    let to = Location { pos: Point3::new(60.0, 0.0, 0.0), ..Location::default() };
    h.execute(world, MoveModel::new(world, "second", to).expect("move"));
}

/// The picks can reach a part that the stock does not hold: one pick is on the
/// stock, and one is on the land of an engraved block beside it.
#[test]
fn a_picked_engraved_part_beside_the_stock_is_refused() {
    let (world, mut h) = job(grid(&[], 10.0, 10.0));
    second(&world, &mut h, grid(L, 9.8, 10.0));
    let picks = vec![stock_face(&world, 0), flat_face(&world, "second".into(), 0)];
    refused_in(&world, h, SrcRef::Selection(picks), carve(true, false), "the part 'second' stands beside it", "beside");
    // Not picked, it is not in the carve.
    let (world, mut h) = job(grid(&[], 10.0, 10.0));
    second(&world, &mut h, grid(L, 9.8, 10.0));
    let top = top_face(&world);
    posts(&world, &mut h, top, carve(true, false), "beside-not-picked");
}

/// One carve of two engravings with draft, each in its own part: the recess of
/// a part is read for that part only.
#[test]
fn the_picked_engravings_with_draft_of_two_parts_carve() {
    let part = || with_draft(grid(&[(2, 2)], 9.8, 10.0), 9.8, 0.2);
    let (world, mut h) = copy_job(part());
    second(&world, &mut h, part());
    let mut picks = letter_rim(&world, &stock_name(&world), 10.0);
    picks.extend(letter_rim(&world, "second", 10.0));
    h.execute(&world, CreateOperation::new(&world, "V", VBIT, SrcRef::Selection(picks), carve(true, false)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "V").expect("it carves"));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "V").expect("op")).expect("a path");
    for x in [18.0, 78.0] {
        let cuts = tp.path.moves.iter().filter(|m| m.to.z < 9.999 && (x..=x + 4.0).contains(&m.to.x)).count();
        assert!(cuts > 5, "the engraving at X {x} is carved: {cuts} cuts");
    }
    assert!(tp.path.moves.iter().all(|m| m.to.z >= 9.999 || [18.0, 78.0].iter().any(|x| (*x..=x + 4.0).contains(&m.to.x))));
}

/// The picked edges carve down to the floor of the engraving, and not through
/// it. A pocket at a different place, also over Bottom, is not in the carve.
#[test]
fn the_picked_edges_carve_down_to_the_floor_of_the_engraving_and_not_through_it() {
    let part = || {
        terrain(|i, j| match (i, j) {
            (2, 2) => 9.8,
            (4, 4) => 9.9,
            _ => 10.0,
        })
    };
    let (world, mut h) = copy_job(part());
    let rim = SrcRef::Selection(letter_rim(&world, &stock_name(&world), 10.0));
    carves_in(&world, &mut h, rim, &[(2, 2)]);
    let (world, h) = copy_job(part());
    let rim = SrcRef::Selection(letter_rim(&world, &stock_name(&world), 10.0));
    refused_in(&world, h, rim, carve_from(10.0, 8.0), FLOOR, "through");
}

/// The stock as the source, on a tilted plane whose origin is not at 0: the
/// heights are read from that origin (a finding of the review of #9187).
#[test]
fn a_tilted_plane_with_its_own_origin_reads_the_part_at_the_same_height() {
    let (world, h) = job(on_the_side(grid(L, 9.8, 10.0)));
    let mut params = carve_from(11.0, 10.8);
    if let OpParams::VCarve { tilt, .. } = &mut params {
        *tilt = Some(Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [5.0, -4.0, 5.0] });
    }
    refused_in(&world, h, SrcRef::Stock, params, "the part 'part' stands in it (read with Top at Z 11.000)", "origin");
}

/// Top is in the plane of a step, and the engraving with draft is in the step.
#[test]
fn an_engraving_with_draft_in_a_lower_step_carves_from_that_step() {
    let step = terrain(|i, j| match (i, j) {
        (2, 2) => 9.6,
        (4, _) => 10.0,
        _ => 9.8,
    });
    let (world, mut h) = copy_job(with_draft(step, 9.6, 0.2));
    let rim = SrcRef::Selection(letter_rim(&world, &stock_name(&world), 9.8));
    posts(&world, &mut h, rim, carve_from(9.8, 9.6), "pick-step");
}

#[test]
fn a_pick_of_the_stock_top_that_cuts_no_engraved_part_posts() {
    let (world, mut h) = job(grid(&[], 10.0, 10.0));
    let top = top_face(&world);
    posts(&world, &mut h, top, carve(true, false), "plain");
    // A layer of stock lies on the engraved block, and Bottom is in the layer.
    let (world, mut h) = job(grid(L, 9.8, 10.0));
    let at = Location { pos: Point3::new(20.0, 0.0, -10.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 20.0, dz: 20.5 }, at).expect("stock"));
    let top = top_face(&world);
    posts(&world, &mut h, top, carve_from(10.5, 10.3), "pick-layer");
}

/// The number of the parts stays the same here: the stamp holds the shape and
/// the pose of each part, for a pick on the stock and for the stock itself.
#[test]
fn the_shape_and_the_pose_of_a_part_are_in_the_stamp() {
    let stamps = |depth: f64, shift: Option<f64>| {
        let (world, mut h) = job(grid(&[], 10.0, 10.0));
        h.execute(&world, ImportModel::from_mesh("late", Mesh::from_facets(grid(L, 10.0 - depth, 10.0))));
        if let Some(x) = shift {
            let to = Location { pos: Point3::new(x, 0.0, 0.0), ..Location::default() };
            h.execute(&world, MoveModel::new(&world, "late", to).expect("move"));
        }
        let of = |src: &SrcRef| operation::current_stamp(&world, VBIT, src, &carve(true, false), "V", None).expect("stamp");
        [of(&top_face(&world)), of(&SrcRef::Stock)]
    };
    let before = stamps(0.2, None);
    assert_eq!(before, stamps(0.2, None), "the same job has the same stamp");
    for (i, what) in ["the pick", "the stock"].into_iter().enumerate() {
        assert_ne!(before[i], stamps(0.3, None)[i], "{what}: the shape");
        assert_ne!(before[i], stamps(0.2, Some(1.0))[i], "{what}: the pose");
    }
}

/// The parts are inputs of a V-Carve with a pick on the stock, and not of one
/// with picks on the part only.
#[test]
fn a_part_that_changes_after_a_v_carve_of_a_stock_pick_makes_it_stale() {
    let (world, mut h) = job(grid(&[], 10.0, 10.0));
    let top = top_face(&world);
    posts(&world, &mut h, top.clone(), carve(true, false), "pick-before");
    let part = model::features_of(&world, &model::find_by_name(&world, "part").expect("part")).expect("features");
    let face = part.faces.first().expect("a face").id;
    let on_part = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(face) }]);
    let pocket = seed_params(OpType::Pocket.ordinal());
    let stamps = |world: &World| {
        let of = |src: &SrcRef, p: &OpParams| operation::current_stamp(world, VBIT, src, p, "V", None).expect("stamp");
        (of(&top, &carve(true, false)), of(&on_part, &carve(true, false)), of(&top, &pocket))
    };
    let before = stamps(&world);
    h.execute(&world, ImportModel::from_mesh("late", Mesh::from_facets(grid(L, 9.8, 10.0))));
    let after = stamps(&world);
    assert_ne!(before.0, after.0, "a V-Carve of a stock pick reads the parts");
    assert_eq!((before.1, before.2), (after.1, after.2), "a pick on the part and another kind keep their stamps");
    let out = std::env::temp_dir().join(format!("camcraft-9193-late-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    assert!(posting::post_setup(&world, &out).is_err(), "the old path does not post");
    let why = GenerateOperation::new(&world, "V").err().map(|e| e.to_string()).expect("refused");
    assert!(why.contains("the part 'late' stands in it"), "{why}");
    h.undo(&world);
    assert_eq!(before.0, stamps(&world).0, "undo gives the stamp back");
}
