//! #5858: a Waterjet Profile's geometry prepared outside the generation
//! dispatcher - a test builds the prepared profile directly (the plate's
//! through-silhouette as both the cut and the part) and the cut over it
//! is the cut the command's entry generates, move for move and note for
//! note.
//! A DXF profile is refused as a source, broken or whole (#9556).
//! Provenance: our own test over the holed plate of `waterjet_profile.rs`,
//! and drawings from public DXF group codes.

use super::*;
use camcraft_app::geometry::slice;
use camcraft_app::operation::sheet_profile::SheetProfile;
use camcraft_app::operation::waterjet_op::{cut_waterjet, waterjet_params};
use camcraft_app::commands::{DxfOptions, ImportDxf};
use camcraft_app::operation::{FeatureSel, GeoSel, ResolvedHeights};

/// The footprint sampling of a profile's silhouette (the generator's
/// own `FOOTPRINT_SAMPLES`).
const SAMPLES: usize = 16;

#[test]
fn a_prepared_waterjet_profile_cuts_as_the_command_entry_does() {
    let (world, mut h) = waterjet_doc();
    cut(&world, &mut h, OpParams::WaterjetProfile(waterjet_op()));
    let entry = path(&world);
    let silhouette = slice::project(&holed_plate().facets, SAMPLES).expect("the plate's silhouette");
    let profile = SheetProfile { loops: silhouette.loops().to_vec(), chains: Vec::new(), part: silhouette, plate: None };
    let hs = ResolvedHeights { clearance: 25.0, top: Some(5.0), bottom: Some(0.0), face_top: None, retract: None };
    let p = waterjet_params(&waterjet_op(), &waterjet_tool(0.8), &hs, 0.0).expect("the waterjet's inputs stand");
    let (direct, warnings) = cut_waterjet(&p, &profile).expect("the prepared profile cuts");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(!direct.moves.is_empty());
    assert_eq!(direct.moves, entry.moves, "the same moves through both doors");
    assert_eq!(direct.notes, entry.notes, "the same notes through both doors");
}

/// A coarse model's excess (#1053): an import flagged 0.012 mm against
/// the promised 0.005 mm carries 0.007 mm of excess.
const TIGHT: f64 = 0.012;

/// A 5 mm slab whose walls taper out 0.015 mm: a 40x40 top over a
/// 40.03x40.03 bottom (0.021 mm out at the corners).
fn tapered_slab() -> Mesh {
    let (lo, hi) = (ring(20.015, 0.0), ring(20.0, 5.0));
    let mut f = Vec::new();
    f.extend(quad(hi[0], hi[1], hi[2], hi[3]));
    f.extend(quad(lo[0], lo[3], lo[2], lo[1]));
    for i in 0..4 {
        f.extend(quad(lo[i], lo[(i + 1) % 4], hi[(i + 1) % 4], hi[i]));
    }
    Mesh::from_facets(f)
}

/// The waterjet cut of the slab's picked top face, the slab imported at
/// `coarse_mm`: the cut follows the top's outline, the part it must
/// keep is the 0.015 mm wider silhouette.
fn picked_top(coarse_mm: Option<f64>) -> Result<camcraft_app::cl::Toolpath, String> {
    let world = new_world();
    let mut h = History::default();
    let m = machine::parse_mch(WATERJET).expect("valid waterjet");
    h.execute(&world, LoadMachine::new(&world, "wj.mch".into(), Some(m)).expect("mounts"));
    h.execute(&world, AddTool::new(&world, NOZZLE, waterjet_tool(0.8)).expect("nozzle"));
    h.execute(&world, ImportModel::from_mesh("plate", tapered_slab()).with_fidelity(coarse_mm));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 5.0 }, Location::default()).expect("stock"));
    let e = model::find_by_name(&world, "plate").expect("slab");
    let f = model::features_of(&world, &e).expect("features");
    let top = f.faces.iter().find(|fa| fa.normal[2] > 0.9 && (fa.offset - 5.0).abs() < 1e-3).map(|fa| fa.id).expect("top face");
    let src = SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::Face(top) }]);
    h.execute(&world, CreateOperation::new(&world, "Jet1", NOZZLE, src, OpParams::WaterjetProfile(waterjet_op())).expect("op"));
    let g = GenerateOperation::new(&world, "Jet1").map_err(|e| e.to_string())?;
    h.execute(&world, g);
    Ok(path(&world))
}

#[test]
fn a_coarse_models_excess_tightens_the_waterjet_kerf_law_through_the_entry() {
    // The kerf stands up to 0.021 mm (at a corner) inside the part's
    // silhouette: inside the plain 0.025 mm tolerance, past the
    // 0.018 mm a 0.007 mm excess leaves.
    let full = picked_top(None).expect("silent at full fidelity");
    assert!(!full.moves.is_empty());
    let why = picked_top(Some(TIGHT)).expect_err("refused on the coarse model");
    assert!(why.contains("would carry the kerf into the part"), "refused by the kerf law, by name: {why}");
}

#[test]
fn an_open_model_is_refused_by_the_waterjet_in_its_own_words_before_its_contours_are_read() {
    // One wall gone: the part's silhouette is read first and refused.
    let mut f: Vec<Triangle> = tapered_slab().facets.to_vec();
    f.truncate(f.len() - 2);
    let world = new_world();
    let mut h = History::default();
    let m = machine::parse_mch(WATERJET).expect("valid waterjet");
    h.execute(&world, LoadMachine::new(&world, "wj.mch".into(), Some(m)).expect("mounts"));
    h.execute(&world, AddTool::new(&world, NOZZLE, waterjet_tool(0.8)).expect("nozzle"));
    h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(f)));
    h.execute(&world, CreateOperation::new(&world, "Jet1", NOZZLE, SrcRef::Entity("plate".into()), OpParams::WaterjetProfile(waterjet_op())).expect("op"));
    let why = GenerateOperation::new(&world, "Jet1").err().expect("refused").to_string();
    assert!(why.contains("waterjet profile: the part's silhouette is unreadable: the mesh is open"), "{why}");
}

/// A 40 x 20 mm rectangle of four lines whose last end stops `gap` mm above the first point.
fn rectangle_dxf(gap: f64) -> String {
    let mut text = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for (x0, y0, x1, y1) in [(0.0, 0.0, 40.0, 0.0), (40.0, 0.0, 40.0, 20.0), (40.0, 20.0, 0.0, 20.0), (0.0, 20.0, 0.0, gap)] {
        text.push_str(&format!("0\nLINE\n8\ncut\n10\n{x0}\n20\n{y0}\n11\n{x1}\n21\n{y1}\n"));
    }
    text.push_str("0\nENDSEC\n0\nEOF\n");
    text
}

#[test]
fn a_dxf_profile_is_no_waterjet_source_so_a_broken_outline_is_never_cut() {
    // #9556: a Waterjet Profile reads no DXF chains today. When it does, an outline with a gap must refuse.
    for gap in [0.0, 0.05] {
        let (world, mut h) = waterjet_doc();
        let options = DxfOptions { name: Some("sheet".into()), ..Default::default() };
        h.execute(&world, ImportDxf::from_bytes(&world, None, "sheet.dxf", rectangle_dxf(gap).as_bytes(), &options).expect("import"));
        let made = CreateOperation::new(&world, "Jet1", NOZZLE, SrcRef::Entity("sheet".into()), OpParams::WaterjetProfile(waterjet_op()));
        let why = match made {
            Err(e) => e.to_string(),
            Ok(create) => {
                h.execute(&world, create);
                GenerateOperation::new(&world, "Jet1").err().expect("a waterjet cut a DXF profile").to_string()
            }
        };
        assert!(why.contains("DXF profile"), "gap {gap}: {why}");
    }
}
