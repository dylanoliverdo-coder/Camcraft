//! #9021: a hole between the jaws of the built-in vise. The box of the vise
//! holds the gap, so V2 used to refuse a hole the mesh leaves clear. A blind
//! hole in that gap is planned, and so is a through hole whose bed is under
//! the part. A through hole that sits on the vise floor stays refused: the
//! floor is steel. Provenance: our own test, from the issue.

use super::*;
use camcraft_app::commands::{InsertVise, TagFixture, VisePlacement};
use camcraft_app::geometry::{Aabb, Point3, cube};
use camcraft_app::operation::Height;
use camcraft_app::verify::{FixturePart, Warning};
use camcraft_app::vise;

fn blind(p: &mut OpParams) {
    set_hole(p, 8.0);
}

fn through(p: &mut OpParams) {
    set_hole(p, 0.0);
}

fn set_hole(p: &mut OpParams, bottom: f64) {
    let OpParams::Circular { radius, top_z, bottom_z, stepover, .. } = p else { return };
    (*radius, *top_z, *bottom_z, *stepover) = (8.0, Height::fixed(20.0), Height::fixed(bottom), 1.0);
}

/// `drop` is how far the vise floor sits under the stock. Zero is Fit to stock.
fn with_vise(f: &Fix, drop: f64) -> (World, History) {
    let (world, mut h) = world_of(f, SrcRef::Stock);
    let row = vise::size("100 mm").map(vise::ViseSize::half_open).expect("the 100 mm vise");
    let cmd = if drop == 0.0 {
        InsertVise::new(&world, &row, None, VisePlacement::FitStock).expect("the vise fits the stock")
    } else {
        let stock = Aabb { min: Point3::new(-30.0, -30.0, 0.0), max: Point3::new(30.0, 30.0, 20.0) };
        let (fitted, mut loc) = vise::fit_to_stock(&row, &stock).expect("the vise fits the stock");
        loc.pos.z -= drop;
        InsertVise::new(&world, &fitted, None, VisePlacement::At(loc)).expect("the vise is placed")
    };
    h.execute(&world, cmd);
    (world, h)
}

fn silent(world: &World, what: &str) {
    let e = camcraft_app::model::find_by_name(world, OP).expect("op");
    let warnings = camcraft_app::model::toolpath_of(world, &e).expect("path").warnings.clone();
    assert!(warnings.is_empty(), "{what}: {warnings:?}");
}

/// The issue's job: 100 mm vise, 10 mm end mill, Ø16 hole, blind to Z8, the
/// part on the vise floor. The closed mesh of the jaws leaves that band clear.
#[test]
fn a_blind_hole_between_vise_jaws_is_planned() {
    let f = Fix { stock: [60.0, 60.0, 20.0], tool: EM10, part: None, edit: blind };
    let (world, mut h) = with_vise(&f, 0.0);
    let path = path_of(generated(&world, &mut h, true), "blind Z8 between the jaws of the 100 mm vise");
    assert!(path.moves.len() > 1, "the hole is cut");
    silent(&world, "blind Z8");
}

/// The part sits on the vise floor and the hole goes through to that floor.
#[test]
fn a_through_hole_on_the_vise_floor_stays_refused() {
    let f = Fix { stock: [60.0, 60.0, 20.0], tool: EM10, part: None, edit: through };
    let (world, mut h) = with_vise(&f, 0.0);
    let why = refusal(generated(&world, &mut h, true), "through on the floor");
    assert!(why.contains("fixture 'Vise 100 mm'"), "{why}");
}

/// The move warnings of a job with one jaw 4 mm off the wall of the hole, up to `top`: which part of the tool hits it.
fn hits_of_jaw(top: f64) -> Vec<FixturePart> {
    let f = Fix { stock: [60.0, 60.0, 20.0], tool: EM10, part: None, edit: blind };
    let (world, mut h) = world_of(&f, SrcRef::Stock);
    let jaw = cube(Point3::new(12.0, -20.0, -10.0), Point3::new(32.0, 20.0, top));
    h.execute(&world, ImportModel::from_mesh("jaw", jaw));
    h.execute(&world, TagFixture::new(&world, "jaw", None).expect("tag"));
    path_of(generated(&world, &mut h, true), "a jaw beside the hole");
    let e = camcraft_app::model::find_by_name(&world, OP).expect("op");
    let warnings = camcraft_app::model::toolpath_of(&world, &e).expect("path").warnings.clone();
    warnings.iter().filter_map(|w| if let Warning::FixtureHit { fixture_part, .. } = w { Some(*fixture_part) } else { None }).collect()
}

/// The band about the hole is only as wide as the hole. A jaw that the wider holder meets passes that proof, and the
/// shared fixture law names the hit. A jaw that ends under the holder gives no hit.
#[test]
fn a_tall_jaw_that_the_holder_meets_is_named_on_the_path() {
    assert_eq!(hits_of_jaw(65.0), Vec::new(), "the holder starts at Z70 when the tip is at Z8");
    let hits = hits_of_jaw(100.0);
    assert!(hits.contains(&FixturePart::Holder), "{hits:?}");
}

/// The vise floor is 10 mm under the part. A through hole to Z0 does not meet it.
#[test]
fn a_through_hole_with_the_bed_under_the_part_is_planned() {
    let f = Fix { stock: [60.0, 60.0, 20.0], tool: EM10, part: None, edit: through };
    let (world, mut h) = with_vise(&f, 10.0);
    let path = path_of(generated(&world, &mut h, true), "through Z0, bed 10 mm under");
    assert!(path.moves.len() > 1, "the hole is cut");
    silent(&world, "bed under");
}
