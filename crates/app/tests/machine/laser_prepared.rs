//! #5858: a Laser Profile's geometry prepared outside the generation
//! dispatcher - a test builds the prepared profile directly (the plate's
//! through-silhouette as both the cut and the part) and the cut over it
//! is the cut the command's entry generates, move for move and note for
//! note, the laser's power note included.
//! Provenance: our own test over the holed plate of `laser_profile.rs`.

use super::laser_profile::{cut, holed_plate, laser_doc, laser_op, path, HEAD, LASER};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::{machine, model};
use camcraft_app::geometry::slice;
use camcraft_app::operation::laser_op::{cut_laser, laser_params};
use camcraft_app::operation::sheet_profile::SheetProfile;
use camcraft_app::operation::{FeatureSel, GeoSel, OpParams, ResolvedHeights, SrcRef};
use camcraft_tools::laser::laser_tool;

/// The footprint sampling of a profile's silhouette (the generator's
/// own `FOOTPRINT_SAMPLES`).
const SAMPLES: usize = 16;

#[test]
fn a_prepared_laser_profile_cuts_as_the_command_entry_does() {
    let (world, mut h) = laser_doc();
    cut(&world, &mut h, OpParams::LaserProfile(laser_op()));
    let entry = path(&world);
    let silhouette = slice::project(&holed_plate().facets, SAMPLES).expect("the plate's silhouette");
    let profile = SheetProfile { loops: silhouette.loops().to_vec(), chains: Vec::new(), part: silhouette, plate: None };
    let hs = ResolvedHeights { clearance: 10.0, top: Some(3.0), bottom: Some(0.0), face_top: None, retract: None };
    let p = laser_params(&laser_op(), &laser_tool(0.2), &hs, 0.0).expect("the laser's inputs stand");
    let (direct, warnings) = cut_laser(&p, &profile).expect("the prepared profile cuts");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(!direct.moves.is_empty());
    assert_eq!(direct.moves, entry.moves, "the same moves through both doors");
    assert_eq!(direct.notes, entry.notes, "the same notes through both doors");
}

/// A coarse model's excess (#1053): an import flagged 0.012 mm against
/// the promised 0.005 mm carries 0.007 mm of excess.
const TIGHT: f64 = 0.012;

fn ring(h: f64, z: f64) -> [Point3; 4] {
    [Point3::new(-h, -h, z), Point3::new(h, -h, z), Point3::new(h, h, z), Point3::new(-h, h, z)]
}

fn quad(a: Point3, b: Point3, c: Point3, d: Point3) -> [Triangle; 2] {
    [Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

/// A 3 mm slab whose walls taper out 0.015 mm: a 40x40 top over a
/// 40.03x40.03 bottom (0.021 mm out at the corners).
fn tapered_slab() -> Mesh {
    let (lo, hi) = (ring(20.015, 0.0), ring(20.0, 3.0));
    let mut f = Vec::new();
    f.extend(quad(hi[0], hi[1], hi[2], hi[3]));
    f.extend(quad(lo[0], lo[3], lo[2], lo[1]));
    for i in 0..4 {
        f.extend(quad(lo[i], lo[(i + 1) % 4], hi[(i + 1) % 4], hi[i]));
    }
    Mesh::from_facets(f)
}

/// The laser cut of the slab's picked top face, the slab imported at
/// `coarse_mm`: the cut follows the top's outline, the part it must
/// keep is the 0.015 mm wider silhouette.
fn picked_top(coarse_mm: Option<f64>) -> Result<camcraft_app::cl::Toolpath, String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let m = machine::parse_mch(LASER).expect("valid laser");
    h.execute(&world, LoadMachine::new(&world, "laser.mch".into(), Some(m)).expect("mounts"));
    h.execute(&world, AddTool::new(&world, HEAD, laser_tool(0.2)).expect("laser head"));
    h.execute(&world, ImportModel::from_mesh("plate", tapered_slab()).with_fidelity(coarse_mm));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 3.0 }, Location::default()).expect("stock"));
    let e = model::find_by_name(&world, "plate").expect("slab");
    let f = model::features_of(&world, &e).expect("features");
    let top = f.faces.iter().find(|fa| fa.normal[2] > 0.9 && (fa.offset - 3.0).abs() < 1e-3).map(|fa| fa.id).expect("top face");
    let src = SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::Face(top) }]);
    h.execute(&world, CreateOperation::new(&world, "Laser1", HEAD, src, OpParams::LaserProfile(laser_op())).expect("op"));
    let g = GenerateOperation::new(&world, "Laser1").map_err(|e| e.to_string())?;
    h.execute(&world, g);
    Ok(path(&world))
}

#[test]
fn a_coarse_models_excess_tightens_the_laser_kerf_law_through_the_entry() {
    // The kerf stands up to 0.021 mm (at a corner) inside the part's
    // silhouette: inside the plain 0.025 mm tolerance, past the
    // 0.018 mm a 0.007 mm excess leaves.
    let full = picked_top(None).expect("silent at full fidelity");
    assert!(!full.moves.is_empty());
    let why = picked_top(Some(TIGHT)).expect_err("refused on the coarse model");
    assert!(why.contains("would carry the kerf into the part"), "refused by the kerf law, by name: {why}");
}

#[test]
fn an_open_model_is_refused_by_the_laser_in_its_own_words_before_its_contours_are_read() {
    // One wall gone: the part's silhouette is read first and refused.
    let mut f: Vec<Triangle> = tapered_slab().facets.to_vec();
    f.truncate(f.len() - 2);
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let m = machine::parse_mch(LASER).expect("valid laser");
    h.execute(&world, LoadMachine::new(&world, "laser.mch".into(), Some(m)).expect("mounts"));
    h.execute(&world, AddTool::new(&world, HEAD, laser_tool(0.2)).expect("laser head"));
    h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(f)));
    h.execute(&world, CreateOperation::new(&world, "Laser1", HEAD, SrcRef::Entity("plate".into()), OpParams::LaserProfile(laser_op())).expect("op"));
    let why = GenerateOperation::new(&world, "Laser1").err().expect("refused").to_string();
    assert!(why.contains("laser profile: the part's silhouette is unreadable: the mesh is open"), "{why}");
}
