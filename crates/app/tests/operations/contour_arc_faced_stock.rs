//! #9115: the job of `contour_arc_thin_dive` with a Face ahead. The first
//! plan of a Contour can read the raw stock top, so its refusal must not
//! come before the read of the stock that the program ahead left.
//!
//! Gate map (#9115): covers app::operation (generate, contour_first_plan,
//! top_stock).
//!
//! Provenance: our own synthetic block, sketch and program.

use super::*;
use camcraft_app::commands::{DxfOptions, ImportDxf};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};

const SOURCES: [&str; 3] = ["whole model", "picked face", "sketch chain"];

/// The top face of the block.
fn top_face(world: &World) -> SrcRef {
    let entity = model::find_by_name(world, "part").expect("part");
    let features = model::features_of(world, &entity).expect("features");
    let flat = |f: &&camcraft_app::geometry::feature::Face| {
        f.loops.iter().flat_map(|l| &l.verts).filter_map(|&v| features.verts.get(v as usize)).all(|p| (p[2] - TOP).abs() < 1e-8)
    };
    let face = features.faces.iter().filter(|f| f.normal[2] > 0.99).find(flat).expect("top face");
    SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(face.id) }])
}

/// The outline of the block as a closed sketch chain.
fn outline(world: &World, h: &mut History) -> SrcRef {
    let dxf = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
               0\nLWPOLYLINE\n8\nring\n90\n4\n70\n1\n10\n-20\n20\n-20\n10\n20\n20\n-20\n10\n20\n20\n20\n10\n-20\n20\n20\n\
               0\nENDSEC\n0\nEOF\n";
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("outline.dxf");
    std::fs::write(&path, dxf).expect("write dxf");
    h.execute(world, ImportDxf::new(world, None, &path, &DxfOptions::default()).expect("import"));
    let (_, sk) = camcraft_app::sketch::find(world, "outline").expect("sketch");
    let chains = sk.data.chains().by_layer("ring");
    SrcRef::Selection(vec![GeoSel { entity: "outline".into(), feature: FeatureSel::SketchChain(chains[0].id()) }])
}

/// Stock to Z28, a Face to `faced` where one is ahead, then the Contour:
/// the ends of its dives, or its refusal.
fn after_face(faced: Option<f64>, source: &str) -> Result<Vec<f64>, String> {
    let (world, mut h, mut op) = job(28.0, false);
    op.src = match source {
        "picked face" => top_face(&world),
        "sketch chain" => outline(&world, &mut h),
        _ => op.src,
    };
    if let Some(z) = faced {
        let face = OpParams::Face {
            floor_stock: 0.0,
            holes: Default::default(),
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            stepover: 6.0,
            clearance_z: Height::fixed(38.0),
            cut_z: Height::fixed(z),
            top_z: None,
            stepdown: None,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        };
        h.execute(&world, CreateOperation::new(&world, "Face", TOOL, SrcRef::Stock, face).expect("face"));
        h.execute(&world, GenerateOperation::new(&world, "Face").expect("generate face"));
    }
    h.execute(&world, CreateOperation::new(&world, "OP", TOOL, op.src.clone(), op.params.clone()).expect("create"));
    let (t, _) = operation::generate(&world, &op, "OP").map_err(|e| e.to_string())?;
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{source}, faced {faced:?}: held: {e}"));
    Ok(t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.to.z).collect())
}

#[test]
fn a_face_ahead_that_clears_the_stock_lets_the_arc_entry_post() {
    let mut wrong = Vec::new();
    for source in SOURCES {
        match after_face(Some(TOP), source) {
            Ok(ends) if ends.iter().any(|z| (z - 25.339_746).abs() < 1e-3) => {}
            other => wrong.push(format!("{source}: {other:?}")),
        }
    }
    assert!(wrong.is_empty(), "the drop ends in air at Z25.340 over the faced top: {wrong:#?}");
}

#[test]
fn stock_that_stands_over_the_drop_is_still_refused() {
    for source in SOURCES {
        // No Face ahead, a Face that leaves 2 mm over Top Z, and one that cuts nothing.
        for faced in [None, Some(27.0), Some(28.0)] {
            match after_face(faced, source) {
                Err(e) => assert!(e.contains(CENTER_CUT_REFUSAL), "{source}, faced {faced:?}: {e}"),
                Ok(ends) => panic!("{source}, faced {faced:?}: posts, and its dives end at {ends:?}"),
            }
        }
    }
}
