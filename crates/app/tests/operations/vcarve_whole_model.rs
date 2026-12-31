//! #9097: a V-Carve of a whole model carves inside the section at Top. For
//! a block with an engraved letter that is the land round the letter, so
//! the operation is refused by name and nothing posts. The picked letter,
//! and a model of only the letters, still carve.
//!
//! #9170: the same for a V-Carve of the stock, when the block stands in it.
//!
//! Provenance: the issue's own block, built in code; no vendor material.
//!
//! Gate map (#9097, #9170): covers app::operation::material_source,
//! app::operation::vcarve_op, app::operation::vcarve_stock,
//! motion::machining2d::vcarve_source, app::posting.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupRelative,
    SetStock,
};
use camcraft_app::geometry::feature;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef, Tilt, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

#[path = "vcarve_winding.rs"] mod winding; // #9200

pub(super) const VBIT: &str = "CM-0600-90";
const XS: [f64; 6] = [0.0, 14.0, 18.0, 22.0, 26.0, 40.0];
const YS: [f64; 6] = [-10.0, -6.0, -2.0, 2.0, 6.0, 10.0];

/// The cells of the letter L, and of a square letter O.
pub(super) const L: &[(usize, usize)] = &[(1, 1), (1, 2), (1, 3), (2, 1), (3, 1)];
const O: &[(usize, usize)] = &[(1, 1), (2, 1), (3, 1), (1, 2), (3, 2), (1, 3), (2, 3), (3, 3)];

/// The grid from Z-10: the letter's cells up to `letter`, the others up to
/// `land`. A height of -10 is no material.
pub(super) fn grid(cells: &[(usize, usize)], letter: f64, land: f64) -> Vec<Triangle> {
    terrain(|i, j| if cells.contains(&(i, j)) { letter } else { land })
}

/// The grid with each cell up to its own height `h`.
pub(super) fn terrain(h: impl Fn(usize, usize) -> f64) -> Vec<Triangle> {
    // The height of the neighbour; outside the grid there is no material.
    let at = |i: Option<usize>, j: Option<usize>| match (i, j) {
        (Some(i), Some(j)) if i < 5 && j < 5 => h(i, j),
        _ => -10.0,
    };
    let p = Point3::new;
    let mut f = Vec::new();
    let mut quad = |a, b, c, d| f.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    for i in 0..5 {
        for j in 0..5 {
            let z = h(i, j);
            if z <= -10.0 {
                continue;
            }
            let (x0, x1, y0, y1) = (XS[i], XS[i + 1], YS[j], YS[j + 1]);
            quad(p(x0, y0, z), p(x1, y0, z), p(x1, y1, z), p(x0, y1, z));
            quad(p(x0, y0, -10.0), p(x0, y1, -10.0), p(x1, y1, -10.0), p(x1, y0, -10.0));
            for (n, a, b) in [
                (at(Some(i + 1), Some(j)), (x1, y0), (x1, y1)),
                (at(i.checked_sub(1), Some(j)), (x0, y1), (x0, y0)),
                (at(Some(i), Some(j + 1)), (x1, y1), (x0, y1)),
                (at(Some(i), j.checked_sub(1)), (x0, y0), (x1, y0)),
            ] {
                if n < z {
                    quad(p(a.0, a.1, n), p(b.0, b.1, n), p(b.0, b.1, z), p(a.0, a.1, z));
                }
            }
        }
    }
    f
}

/// The model turned so that its top is its -Y side.
pub(super) fn on_the_side(f: Vec<Triangle>) -> Vec<Triangle> {
    let t = |p: Point3| Point3::new(p.x, -p.z, p.y);
    f.into_iter().map(|q| Triangle::new(t(q.a), t(q.b), t(q.c))).collect()
}

pub(super) fn carve(flat: bool, tilted: bool) -> OpParams {
    let mut p = seed_params(OpType::VCarve.ordinal());
    if let OpParams::VCarve { clearance_z, top_z, bottom_z, flat_clear, tilt, .. } = &mut p {
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(40.0), Height::fixed(10.0), Height::fixed(9.8));
        *flat_clear = flat;
        *tilt = tilted.then_some(Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] });
    }
    if let OpParams::VCarve { flat_stepover, .. } = &mut p {
        *flat_stepover = 0.1;
    }
    p
}

pub(super) fn job(part: Vec<Triangle>) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(part)));
    let at = Location { pos: Point3::new(20.0, 0.0, -10.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 20.0, dz: 20.0 }, at).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == VBIT).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, VBIT, t).expect("tool"));
    (world, h)
}

fn whole() -> SrcRef {
    SrcRef::Entity("part".into())
}

/// The edges at `z` in the middle of `name`, as picks.
pub(super) fn letter_rim(world: &World, name: &str, z: f64) -> Vec<GeoSel> {
    let e = model::find_by_name(world, name).expect("the model");
    let f = model::features_of(world, &e).expect("features");
    let on_rim = |p: &[f64; 3]| (p[2] - z).abs() < 1e-6 && p[0] > 13.9 && p[0] < 26.1 && p[1].abs() < 6.1;
    let picks: Vec<GeoSel> = feature::chains(&f)
        .into_iter()
        .filter(|c| feature::chain_points(&f, c).iter().all(on_rim))
        .map(|c| GeoSel { entity: name.into(), feature: FeatureSel::Chain(c.id) })
        .collect();
    assert!(!picks.is_empty(), "the letter has edges in the top face");
    picks
}

/// The whole-model V-Carve of `part` is refused with `words`, it draws no
/// outline, and nothing posts.
fn refused(part: Vec<Triangle>, params: OpParams, words: &str, tag: &str) {
    let (world, h) = job(part);
    refused_in(&world, h, whole(), params, words, tag);
}

/// [`refused`] for `source` in a job that stands.
pub(super) fn refused_in(world: &World, mut h: History, source: SrcRef, params: OpParams, words: &str, tag: &str) {
    h.execute(world, CreateOperation::new(world, "V", VBIT, source, params).expect("created; generate judges it"));
    let why = GenerateOperation::new(world, "V").err().map(|e| e.to_string()).expect("the operation is refused");
    assert!(why.contains(words) && why.contains("a model of only the letters"), "{tag}: {why}");
    let e = model::find_by_name(world, "V").expect("op");
    let op = model::operation_of(world, &e).expect("op");
    assert!(operation::region_of(world, &op).is_none(), "{tag}: the preview draws no outline");
    let out = std::env::temp_dir().join(format!("camcraft-9097-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    assert!(posting::post_setup(world, &out).is_err(), "{tag}: nothing posts");
    assert!(!out.exists(), "{tag}: no file is written");
}

/// The V-Carve of `source` generates with nothing that holds the post, and
/// each cut under Top ends in one of `cells`.
pub(super) fn carves_in(world: &World, h: &mut History, source: SrcRef, cells: &[(usize, usize)]) {
    h.execute(world, CreateOperation::new(world, "V", VBIT, source, carve(true, false)).expect("create"));
    h.execute(world, GenerateOperation::new(world, "V").expect("it carves"));
    let e = model::find_by_name(world, "V").expect("op");
    let tp = model::toolpath_of(world, &e).expect("a path");
    assert!(!tp.warnings.iter().any(|w| w.blocks_post()), "{:?}", tp.warnings);
    let cuts: Vec<Point3> = tp.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < 9.999).map(|m| m.to).collect();
    assert!(cuts.len() > 20, "the floor is cleared: {} cuts", cuts.len());
    let inside = |p: &Point3| {
        cells.iter().any(|&(i, j)| p.x >= XS[i] && p.x <= XS[i + 1] && p.y >= YS[j] && p.y <= YS[j + 1])
    };
    let astray = cuts.iter().find(|p| !inside(p));
    assert!(astray.is_none(), "a cut outside the letter: {astray:?}");
}

#[test]
fn an_engraved_letter_with_the_whole_block_as_the_source_is_refused() {
    let floor = "flat floor 0.200 mm under Top";
    refused(grid(L, 9.8, 10.0), carve(true, false), floor, "top");
    refused(grid(L, 9.8, 10.0), carve(false, false), floor, "no-flat-clearing");
    refused(grid(O, 9.8, 10.0), carve(true, false), floor, "island");
}

/// The stock as the source, where the stock is the engraved block itself.
#[test]
fn an_engraved_letter_in_the_stock_as_the_source_is_refused() {
    let (world, mut h) = job(grid(L, 9.8, 10.0));
    let shape = StockShape::FromModel { source: "part".into() };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    refused_in(&world, h, SrcRef::Stock, carve(true, false), "flat floor 0.200 mm under Top", "stock");
}

#[test]
fn an_engraved_letter_on_the_side_is_refused_on_the_tilted_plane() {
    refused(on_the_side(grid(L, 9.8, 10.0)), carve(true, true), "flat floor 0.200 mm under Top", "side");
}

#[test]
fn an_engraving_over_a_thin_floor_is_refused() {
    refused(grid(L, -9.7, 10.0), carve(true, false), "flat floor 19.700 mm under Top", "thin");
}

#[test]
fn the_picked_letter_of_the_same_block_carves_in_the_letter() {
    let (world, mut h) = job(grid(L, 9.8, 10.0));
    let rim = SrcRef::Selection(letter_rim(&world, "part", 10.0));
    carves_in(&world, &mut h, rim, L);
}

#[test]
fn a_model_of_only_the_letter_carves_in_the_letter() {
    for cells in [L, O] {
        let (world, mut h) = job(grid(cells, 10.0, -10.0));
        carves_in(&world, &mut h, whole(), cells);
    }
}

/// The V-Carve from `top` down to `bottom`.
pub(super) fn carve_from(top: f64, bottom: f64) -> OpParams {
    let mut p = carve(true, false);
    if let OpParams::VCarve { top_z, bottom_z, .. } = &mut p {
        (*top_z, *bottom_z) = (Height::fixed(top), Height::fixed(bottom));
    }
    p
}

/// The V-Carve of the stock generates, and it posts.
fn stock_carve_posts(world: &World, h: &mut History, params: OpParams, tag: &str) {
    h.execute(world, CreateOperation::new(world, "V", VBIT, SrcRef::Stock, params).expect("create"));
    h.execute(world, GenerateOperation::new(world, "V").unwrap_or_else(|e| panic!("{tag}: {e}")));
    let out = std::env::temp_dir().join(format!("camcraft-9170-{tag}-{}.nc", std::process::id()));
    posting::post_setup(world, &out).unwrap_or_else(|e| panic!("{tag}: {e}"));
    let _ = std::fs::remove_file(&out);
}

fn moved(f: Vec<Triangle>, dx: f64) -> Vec<Triangle> {
    let t = |p: Point3| Point3::new(p.x + dx, p.y, p.z);
    f.into_iter().map(|q| Triangle::new(t(q.a), t(q.b), t(q.c))).collect()
}

const IN_IT: &str = "the source is the stock, and the part 'part' stands in it (read with Top at Z 10.000): V-Carve cuts inside the outline of the model at Top of Part Z, and this model has a flat floor 0.200 mm under Top";

#[test]
fn a_box_stock_over_an_engraved_block_is_refused() {
    let (world, h) = job(grid(L, 9.8, 10.0));
    refused_in(&world, h, SrcRef::Stock, carve(true, false), IN_IT, "box");
    let (world, h) = job(on_the_side(grid(L, 9.8, 10.0)));
    refused_in(&world, h, SrcRef::Stock, carve(true, true), "the part 'part' stands in it", "box-side");
}

/// 0.5 mm of stock lies on the engraved block. A carve that ends in that
/// layer cuts no part; a deeper one cuts the land.
#[test]
fn a_layer_of_stock_on_the_engraved_block_carves_only_above_it() {
    let blank = |land: f64| {
        let (world, mut h) = job(grid(L, 9.8, land));
        let at = Location { pos: Point3::new(20.0, 0.0, -10.0), ..Location::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 20.0, dz: 20.5 }, at).expect("stock"));
        (world, h)
    };
    let (world, h) = blank(10.0);
    refused_in(&world, h, SrcRef::Stock, carve_from(10.5, 9.8), IN_IT, "layer-deep");
    // Down to the land itself, also with the float noise of an import.
    for (land, bottom, tag) in [(10.0, 10.3, "layer"), (10.0, 10.0, "to-the-land"), (10.0 + 1e-12, 10.0, "noise")] {
        let (world, mut h) = blank(land);
        stock_carve_posts(&world, &mut h, carve_from(10.5, bottom), tag);
    }
}

/// The second setup is linked to the first, so it carries the stock of it.
#[test]
fn a_carried_stock_over_an_engraved_block_is_refused() {
    let (world, mut h) = job(grid(L, 9.8, 10.0));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0; 3]).expect("link"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    assert!(setup_stock::carried_origin_stock(&world, Some("Setup2")).is_some(), "the stock is carried");
    refused_in(&world, h, SrcRef::Stock, carve(true, false), IN_IT, "carried");
}

/// `f` with its top half lowered along X by `drop(x)`.
pub(super) fn lowered(f: Vec<Triangle>, drop: impl Fn(f64) -> f64) -> Vec<Triangle> {
    let t = |p: Point3| if p.z > 0.0 { Point3::new(p.x, p.y, p.z - drop(p.x)) } else { p };
    f.into_iter().map(|q| Triangle::new(t(q.a), t(q.b), t(q.c))).collect()
}

/// Half a round bar along X, its top at Z 10: `n` strips. An odd `n` gives
/// one flat strip at the top.
pub(super) fn bar(n: usize) -> Vec<Triangle> {
    let p = Point3::new;
    let at = |k: usize| {
        let a = std::f64::consts::PI * k as f64 / n as f64;
        // The ends of the arc lie on the bottom, with no float noise.
        (10.0 * a.cos(), if k == 0 || k == n { 0.0 } else { 10.0 * a.sin() })
    };
    let mut f = Vec::new();
    for k in 0..n {
        let ((y0, z0), (y1, z1)) = (at(k), at(k + 1));
        f.extend([Triangle::new(p(0.0, y0, z0), p(40.0, y1, z1), p(40.0, y0, z0))]);
        f.extend([Triangle::new(p(0.0, y0, z0), p(0.0, y1, z1), p(40.0, y1, z1))]);
        f.extend([Triangle::new(p(40.0, 0.0, 0.0), p(40.0, y0, z0), p(40.0, y1, z1))]);
        f.extend([Triangle::new(p(0.0, 0.0, 0.0), p(0.0, y1, z1), p(0.0, y0, z0))]);
    }
    // The bottom in two halves, as the ends meet it.
    for (y0, y1) in [(-10.0, 0.0), (0.0, 10.0)] {
        f.push(Triangle::new(p(0.0, y0, 0.0), p(40.0, y1, 0.0), p(40.0, y0, 0.0)));
        f.push(Triangle::new(p(0.0, y0, 0.0), p(0.0, y1, 0.0), p(40.0, y1, 0.0)));
    }
    f
}

const LEANS: &str = "the part 'part' stands in it (read with Top at Z 10.000): V-Carve of the stock reaches a sloped or a round face";

/// The letter follows a top that slopes or is round: no floor is flat, and
/// the section at the highest point is only a strip.
#[test]
fn a_box_stock_over_a_part_with_a_sloped_or_a_round_top_is_refused() {
    let slope = 0.5_f64.to_radians().tan();
    let (world, h) = job(lowered(grid(L, 9.8, 10.0), |x| x * slope));
    refused_in(&world, h, SrcRef::Stock, carve(true, false), LEANS, "slope");
    let (world, h) = job(on_the_side(lowered(grid(L, 9.8, 10.0), |x| x * slope)));
    refused_in(&world, h, SrcRef::Stock, carve(true, true), "a sloped or a round face", "slope-side");
    // A flat strip at the high edge does not make the rest flat.
    let (world, h) = job(lowered(grid(L, 9.8, 10.0), |x| (x - 14.0).max(0.0) * slope));
    refused_in(&world, h, SrcRef::Stock, carve(true, false), "the part 'part' stands in it", "part-slope");
    let (world, h) = job(bar(35));
    refused_in(&world, h, SrcRef::Stock, carve(true, false), "a sloped or a round face", "bar");
    // The same bar with its round faces and ends wound inwards.
    let turned = bar(35).into_iter().map(|t| if t.a.z + t.b.z + t.c.z > 0.0 { Triangle::new(t.a, t.c, t.b) } else { t });
    let (world, h) = job(turned.collect());
    refused_in(&world, h, SrcRef::Stock, carve(true, false), "a sloped or a round face", "bar-turned");
    // A round body under a flat top, and under Bottom, is not cut.
    let mut over = grid(&[], 10.0, 10.0);
    let down = |p: Point3| Point3::new(p.x, p.y, p.z - 25.0);
    over.extend(bar(35).into_iter().map(|t| Triangle::new(down(t.a), down(t.b), down(t.c))));
    let (world, mut h) = job(over);
    stock_carve_posts(&world, &mut h, carve(true, false), "round-under");
}

/// Bottom decides, not the length of the V: the carve of a high stock ends
/// above the part here, and it is refused until Bottom is above the part.
#[test]
fn a_high_stock_over_an_engraved_block_carves_with_bottom_above_the_block() {
    let blank = || {
        let (world, mut h) = job(grid(L, 9.8, 10.0));
        let at = Location { pos: Point3::new(20.0, 0.0, -10.0), ..Location::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 20.0, dz: 24.0 }, at).expect("stock"));
        (world, h)
    };
    let (world, h) = blank();
    refused_in(&world, h, SrcRef::Stock, carve_from(14.0, 9.8), IN_IT, "high");
    let (world, mut h) = blank();
    stock_carve_posts(&world, &mut h, carve_from(14.0, 11.0), "high-over");
}

/// The same sloped block as the source itself: its section at Top is the strip
/// at the high edge, and the carve stays in it.
#[test]
fn a_whole_block_with_a_sloped_top_carves_only_at_its_high_edge() {
    let slope = 0.5_f64.to_radians().tan();
    let (world, mut h) = job(lowered(grid(L, 9.8, 10.0), |x| x * slope));
    h.execute(&world, CreateOperation::new(&world, "V", VBIT, whole(), carve(true, false)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "V").expect("it carves"));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "V").expect("op")).expect("a path");
    let cuts = tp.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < 9.999);
    let far = cuts.map(|m| m.to.x).fold(f64::MIN, f64::max);
    assert!((0.0..0.2).contains(&far), "a cut in the land, X {far}");
}

/// A part with no section cannot be judged; the refusal names it.
#[test]
fn a_box_stock_over_a_part_with_an_open_mesh_names_the_part() {
    let mut open = grid(L, 9.8, 10.0);
    open.pop();
    let (world, mut h) = job(open);
    h.execute(&world, CreateOperation::new(&world, "V", VBIT, SrcRef::Stock, carve(true, false)).expect("create"));
    let why = GenerateOperation::new(&world, "V").err().map(|e| e.to_string()).expect("refused");
    assert!(why.contains("the part 'part' stands in it"), "{why}");
}

#[test]
fn a_box_stock_over_a_part_with_no_engraving_posts() {
    let (world, mut h) = job(grid(&[], 10.0, 10.0));
    // An engraved block beside the stock is not in the carve.
    h.execute(&world, ImportModel::from_mesh("beside", Mesh::from_facets(moved(grid(L, 9.8, 10.0), 60.0))));
    stock_carve_posts(&world, &mut h, carve(true, false), "plain");
}

#[test]
fn a_part_that_changes_after_a_stock_v_carve_makes_it_stale() {
    let (world, mut h) = job(grid(&[], 10.0, 10.0));
    stock_carve_posts(&world, &mut h, carve(true, false), "before");
    let pocket = seed_params(OpType::Pocket.ordinal());
    let stamps = |world: &World| {
        let of = |p: &OpParams| operation::current_stamp(world, VBIT, &SrcRef::Stock, p, "V", None).expect("stamp");
        (of(&carve(true, false)), of(&pocket))
    };
    let before = stamps(&world);
    h.execute(&world, ImportModel::from_mesh("late", Mesh::from_facets(grid(L, 9.8, 10.0))));
    let after = stamps(&world);
    assert_ne!(before.0, after.0, "the V-Carve reads the parts");
    assert_eq!(before.1, after.1, "another kind keeps its stamp");
    let out = std::env::temp_dir().join(format!("camcraft-9170-late-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    assert!(posting::post_setup(&world, &out).is_err(), "the old path does not post");
    let why = GenerateOperation::new(&world, "V").err().map(|e| e.to_string()).expect("refused");
    assert!(why.contains("the part 'late' stands in it"), "{why}");
    h.undo(&world);
    assert_eq!(before.0, stamps(&world).0, "undo gives the stamp back");
}
