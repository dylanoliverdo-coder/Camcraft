//! #7346: a 2D Contour reads the stock over all the places its tool goes
//! (the leads and the radial stock to leave), not only the band of one
//! tool diameter beside the wall. An entry over uncut stock starts above
//! that stock and feeds down, with the `Carried stock:` note.
//! Provenance: original synthetic block and the public issue's input.
//! Gate map: covers app::operation (generate, top_stock), motion::machining2d
//! (contour, contour_region), sim::verify (RapidInStock).

use super::carried_stock_depths::run;
use super::*;
use camcraft_app::cl::{MoveKind, Toolpath as ClPath};
use camcraft_app::commands::{DxfOptions, ImportDxf};
use camcraft_app::sketch;
use camcraft_app::geometry::feature;
use camcraft_app::machining2d::Lead;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{CARRIED_STOCK_NOTE, EXIT_STOCK_NOTE, FeatureSel, GeoSel};
use camcraft_app::verify::Warning;

const TOOL: &str = "EM-0600-4FL";

/// The issue's part (60 x 60 x 36) in a 100 x 100 x 47 stock, faced over
/// the part to Z36.5.
fn faced_block() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let part = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 36.0));
    history.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(part.facets.to_vec())));
    history.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 47.0 }, Location::default()).expect("stock"),
    );
    history.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(60.0),
        cut_z: Height::fixed(36.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    run(&world, &mut history, "Face", SrcRef::Entity("part".into()), face);
    (world, history)
}

/// The part's top face (Z36).
fn top_face(world: &World) -> SrcRef {
    let entity = model::find_by_name(world, "part").expect("part");
    let features = model::features_of(world, &entity).expect("features");
    let face = features
        .faces
        .iter()
        .filter(|face| face.normal[2] > 0.99)
        .find(|face| {
            face.loops.iter().filter(|ring| ring.kind == feature::LoopKind::Outer).any(|ring| {
                ring.verts
                    .iter()
                    .filter_map(|&v| features.verts.get(v as usize))
                    .all(|p| (p[2] - 36.0).abs() < 1e-8)
            })
        })
        .expect("top face");
    SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(face.id) }])
}

fn contour(stock_to_leave: f64, lead: Lead) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave,
        clearance_z: Height::fixed(60.0),
        retract_z: Height::fixed(52.0),
        top_z: Height::fixed(36.5),
        bottom_z: Height::fixed(36.0),
        stepdown: 2.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Outside,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

/// The part's outline as a closed DXF polyline (sketch `outline`).
const OUTLINE_DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n-30\n20\n-30\n10\n30\n20\n-30\n10\n30\n20\n30\n10\n-30\n20\n30\n\
     0\nENDSEC\n0\nEOF\n";

/// Where the last contour takes its geometry from.
#[derive(Clone, Copy, Debug)]
enum Source {
    TopFace,
    Sketch,
    WholeModel,
}

fn source_of(world: &World, history: &mut History, kind: Source) -> SrcRef {
    match kind {
        Source::TopFace => top_face(world),
        Source::WholeModel => SrcRef::Entity("part".into()),
        Source::Sketch => {
            let import = ImportDxf::from_bytes(world, None, "outline.dxf", OUTLINE_DXF.as_bytes(), &DxfOptions::default());
            history.execute(world, import.expect("import dxf"));
            let (_, sk) = sketch::find(world, "outline").expect("outline sketch");
            let chain = sk.data.chains().by_layer("cut")[0].id();
            SrcRef::Selection(vec![GeoSel { entity: "outline".into(), feature: FeatureSel::SketchChain(chain) }])
        }
    }
}

/// Operations 2 and 3 of the issue clear a band of 10 mm beside the wall;
/// the last contour then runs with `stock_to_leave` and `lead`. Returns
/// its path and its findings; no rapid of it travels through stock.
fn last_contour(stock_to_leave: f64, lead: Lead) -> (ClPath, Vec<Warning>) {
    last_contour_on(Source::TopFace, stock_to_leave, lead, true)
}

fn last_contour_on(kind: Source, stock_to_leave: f64, lead: Lead, climb: bool) -> (ClPath, Vec<Warning>) {
    let (world, mut history) = faced_block();
    let bands = top_face(&world);
    run(&world, &mut history, "Band0", bands.clone(), contour(0.0, Lead::None));
    run(&world, &mut history, "Band4", bands, contour(4.0, Lead::None));
    let source = source_of(&world, &mut history, kind);
    let mut params = contour(stock_to_leave, lead);
    if let OpParams::Contour { top_z, bottom_z, climb: c, .. } = &mut params {
        *c = climb;
        if let Source::WholeModel = kind {
            // The whole model spans Z0..Z36: its wall from the top face down.
            (*top_z, *bottom_z) = (Height::fixed(36.0), Height::fixed(34.0));
        }
    }
    let path = run(&world, &mut history, "Last", source, params);
    let entity = model::find_by_name(&world, "Last").expect("op");
    let warnings = model::toolpath_of(&world, &entity).expect("path").warnings;
    assert!(
        !warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })),
        "{kind:?}: no rapid travels through stock: {warnings:?}"
    );
    (path, warnings)
}

/// The first move under the raw stock top Z47 feeds down from above it,
/// the path says the carried stock, and the one finding left is the
/// honest one: that descent plunges deeper than a level.
fn first_entry_starts_above_the_stock(path: &ClPath, warnings: &[Warning]) {
    let k = path.moves.iter().position(|m| m.to.z < 47.0 - 1e-6).expect("a descent under Z47");
    let down = &path.moves[k];
    assert!(
        down.kind != MoveKind::Rapid && down.from.z >= 47.0 - 1e-6,
        "the first move under Z47 feeds down from above the stock: {down:?}"
    );
    assert!(
        path.notes.iter().any(|n| n.starts_with(CARRIED_STOCK_NOTE) && n.contains("Z47.000")),
        "the path says the carried stock: {:?}",
        path.notes
    );
    assert!(
        warnings.iter().all(|w| matches!(w, Warning::PlungeTooDeep { at, .. } if *at == k)),
        "only the carried descent is named: {warnings:?}"
    );
}

#[test]
fn a_long_lead_over_uncut_stock_starts_above_it_and_feeds_down() {
    let (path, warnings) = last_contour(0.0, Lead::Linear { length: 14.0 });
    first_entry_starts_above_the_stock(&path, &warnings);
}

#[test]
fn a_wide_stock_to_leave_reads_the_band_it_cuts() {
    let (path, warnings) = last_contour(8.0, Lead::None);
    first_entry_starts_above_the_stock(&path, &warnings);
}

#[test]
fn a_contour_on_a_sketch_reads_its_lead_too() {
    let (path, warnings) = last_contour_on(Source::Sketch, 0.0, Lead::Linear { length: 14.0 }, true);
    first_entry_starts_above_the_stock(&path, &warnings);
}

/// The whole-model Contour reads the lead for its first level too: stock
/// stands over Top Z under the lead, so the level at Top Z stays.
#[test]
fn a_contour_on_the_whole_model_reads_its_lead_too() {
    let (path, warnings) = last_contour_on(Source::WholeModel, 0.0, Lead::Linear { length: 14.0 }, true);
    first_entry_starts_above_the_stock(&path, &warnings);
    assert_eq!(super::carried_stock_depths::levels(&path), vec![36.0, 34.0], "the level at Top Z stays");
}

/// The issue's input cut conventional: the path runs the other way, so
/// the lead-in starts in the cleared band and only the lead-out runs into
/// the uncut stock. No move law convicts it (the retract rises through
/// the slot the lead-out cut), so the path names it; the entry in air
/// keeps its plain rapid to the plunge height over Top.
#[test]
fn a_lead_out_into_uncut_stock_is_named() {
    let (path, warnings) = last_contour_on(Source::TopFace, 0.0, Lead::Linear { length: 14.0 }, false);
    assert!(warnings.is_empty(), "no move law convicts the lead-out: {warnings:?}");
    let first = path.moves.iter().find(|m| m.to.z < 47.0 - 1e-6).expect("a descent");
    assert!(
        first.kind == MoveKind::Rapid && (first.to.z - 38.5).abs() < 1e-6,
        "the entry in air is the plain one: {first:?}"
    );
    assert!(path.notes.iter().all(|n| !n.starts_with(CARRIED_STOCK_NOTE)), "{:?}", path.notes);
    let note = path.notes.iter().find(|n| n.starts_with(EXIT_STOCK_NOTE)).expect("the lead-out is named");
    assert!(note.contains("X44.252 Y-31.367") && note.contains("Z47.000") && note.contains("10.500 mm"), "{note}");
}
