//! #7134: a V-Carve on a placed outline-text profile. The whole profile's
//! closed chains bound the region (the counter of the "O" is a hole), the
//! V-bit carves it, the mark law and the program sim judge it, and it posts.
//! A top under the stock top is a gouge that holds the post. Open chains
//! and picked chains are refused by name. An outline that import lost at a
//! branch is refused by the carve and by the line marks (#9556).
//! Provenance: original fixtures over CamCraft's generated sample font and
//! its own DXF group codes; no vendor material consulted.

use std::path::PathBuf;

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, InsertOutlineText, OutlineTextOptions, SetStock,
};
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{GeoSel, FeatureSel, Height, HeightReference, OpParams, OpType, SrcRef};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, sketch, stock_sim};
use camcraft_geometry::outline_text::sample_font::sample_font;
use camcraft_geometry::sketch_chains::LoopRole;

use super::{PROFILE, drawing_job};

/// A 10 mm, 90 degree chamfer mill: its cone is 5 mm high.
const VBIT: &str = "CM-1000-90";
const V_OP: &str = "V2D";
/// The stock top: a 100 x 60 x 10 box whose origin is at Z 5.
const STOCK_TOP: f64 = 15.0;
const TEXT: &str = "Text HOD";

fn font_file(tag: &str) -> PathBuf {
    let mut dir = std::env::temp_dir();
    dir.push(format!("camcraft-vcarve-text-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("sample.ttf");
    std::fs::write(&path, sample_font()).expect("write the font");
    path
}

fn add_vbit(world: &World, h: &mut History) {
    let tool = catalog().into_iter().find(|(n, _)| *n == VBIT).map(|(_, t)| t).expect("V-bit");
    h.execute(world, AddTool::new(world, VBIT, tool).expect("V-bit"));
}

/// Setup `Plate`, its stock, the V-bit and the text "HOD" on the stock top (the sample font has no "2").
fn text_job(tag: &str) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, Some("Plate"), None).expect("setup"));
    let at = Location { pos: Point3::new(0.0, 0.0, 5.0), ..Default::default() };
    let stock = StockShape::Box { dx: 100.0, dy: 60.0, dz: 10.0 };
    h.execute(&world, SetStock::new(&world, stock, at).expect("stock"));
    add_vbit(&world, &mut h);
    let o = OutlineTextOptions {
        font: font_file(tag),
        text: "HOD".into(),
        height: 12.0,
        letter_spacing: 0.0,
        x: 20.0,
        y: 20.0,
        angle_deg: 0.0,
        name: None,
    };
    h.execute(&world, InsertOutlineText::new(&world, None, &o).expect("text"));
    (world, h)
}

/// A V-carve from the top of the profile, at most `depth` deep.
fn carve(depth: f64) -> OpParams {
    carve_at(Height::of(HeightReference::TopOfSelection, 0.0), Height::of(HeightReference::TopOfSelection, -depth))
}

fn carve_at(top_z: Height, bottom_z: Height) -> OpParams {
    OpParams::VCarve {
        clearance_z: Height::fixed(STOCK_TOP + 10.0),
        retract_z: None,
        top_z,
        bottom_z,
        stepdown: 10.0,
        feed: 800.0,
        plunge_feed: 200.0,
        flat_clear: false,
        flat_stepover: 0.25,
        tilt: None,
        picks: Default::default(),
    }
}

/// Create and generate the V-Carve; its path, or the refusal by name.
fn generate(world: &World, h: &mut History, src: SrcRef, params: OpParams) -> Result<Toolpath, String> {
    h.execute(world, CreateOperation::new(world, V_OP, VBIT, src, params).map_err(|e| e.to_string())?);
    h.execute(world, GenerateOperation::new(world, V_OP).map_err(|e| e.to_string())?);
    let e = model::find_by_name(world, V_OP).ok_or("no operation")?;
    let tp = model::toolpath_of(world, &e).ok_or("no cached path")?.clone();
    if tp.path.moves.is_empty() {
        return Err(tp.path.notes.join("\n"));
    }
    Ok(tp)
}

#[test]
fn text_on_the_stock_is_v_carved_verified_and_posted() {
    let (world, mut h) = text_job("posts");
    let tp = generate(&world, &mut h, SrcRef::Entity(TEXT.into()), carve(3.0))
        .unwrap_or_else(|why| panic!("a V-Carve on outline text generates: {why}"));
    let blocking: Vec<_> = tp.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "{blocking:?}");

    // Every cut stays inside the letters' box, between the stock top and
    // the depth that the letters' half width allows the cone.
    let (lo, hi) = sketch::find(&world, TEXT).and_then(|(_, s)| s.data.bounds()).expect("bounds");
    let cuts: Vec<_> = tp.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).collect();
    assert!(!cuts.is_empty(), "the letters are carved");
    for m in &cuts {
        let (x, y) = (m.to.x - 20.0, m.to.y - 20.0);
        assert!(x >= lo.x - 1e-6 && x <= hi.x + 1e-6 && y >= lo.y - 1e-6 && y <= hi.y + 1e-6, "{m:?} is off the text");
        assert!(m.to.z <= STOCK_TOP + 1e-6 && m.to.z >= STOCK_TOP - 3.0 - 1e-6, "{m:?} is out of depth");
    }
    let floor = cuts.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!(floor < STOCK_TOP - 0.1, "the carve goes into the stock: {floor}");

    // The counter of the "O" is a hole of the region: the cone rides
    // between the outline and the counter and never enters the middle of
    // the counter. A filled letter would be carved there. (The sample
    // font's "D" has no counter.)
    let (_, profile) = sketch::find(&world, TEXT).expect("text");
    let chains = profile.data.chains();
    let holes: Vec<_> = chains
        .all()
        .filter(|c| matches!(c.nesting(), Some(Ok(n)) if n.role == LoopRole::Hole))
        .filter_map(|c| c.bounds())
        .collect();
    assert_eq!(holes.len(), 1, "the O has a counter");
    for (a, b) in holes {
        let (cx, cy) = (20.0 + (a.x + b.x) / 2.0, 20.0 + (a.y + b.y) / 2.0);
        let r = 0.25 * (b.x - a.x).min(b.y - a.y);
        assert!(cuts.iter().all(|m| (m.to.x - cx).hypot(m.to.y - cy) > r), "a cut enters the counter at ({cx}, {cy})");
    }
    let dev = stock_sim::simulate_document(&world).expect("the carve is judged").dev;
    assert_eq!(dev.gouge_cells, 0, "worst {} at {:?}", dev.max_gouge, dev.max_gouge_at);

    let out = std::env::temp_dir().join(format!("camcraft-vcarve-text-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    posting::post_setup(&world, &out).unwrap_or_else(|e| panic!("a legal V-carve on text posts: {e}"));
    assert!(out.exists(), "the program is written");
    let _ = std::fs::remove_file(&out);
}

#[test]
fn a_top_typed_under_the_profile_is_refused_by_name() {
    // Top 1 mm under the stock top, where the outlines lie: the cone
    // would cut past the outlines. There is no solid to judge it against,
    // so it is refused before a path, and nothing posts.
    let (world, mut h) = text_job("low-top");
    let low = carve_at(Height::fixed(STOCK_TOP - 1.0), Height::fixed(STOCK_TOP - 1.5));
    let why = generate(&world, &mut h, SrcRef::Entity(TEXT.into()), low).expect_err("a low top is refused");
    assert!(why.contains("is under DXF profile 'Text HOD'"), "{why}");
    let err = posting::post_setup_unwritten(&world).expect_err("a refused carve never posts");
    assert!(err.contains(V_OP), "{err}");
}

#[test]
fn a_bottom_under_the_stock_is_refused_by_name() {
    // The stock is 10 mm thick: a bottom 12 mm down could carve through.
    let (world, mut h) = text_job("through");
    let why = generate(&world, &mut h, SrcRef::Entity(TEXT.into()), carve(12.0)).expect_err("a bottom under the stock");
    assert!(why.contains("under the stock bottom"), "{why}");
}

#[test]
fn an_open_chain_of_the_profile_is_refused_by_name() {
    // The shared mark drawing has an open stroke: it bounds no region.
    let (world, mut h) = drawing_job(super::TOP, super::DXF);
    add_vbit(&world, &mut h);
    let why = generate(&world, &mut h, SrcRef::Entity(PROFILE.into()), carve(1.0)).expect_err("an open chain is no region");
    assert!(why.contains("open chain"), "{why}");
}

/// A 40 x 20 rectangle with a stray line on one corner, and a circle inside.
const BRANCHED: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
    0\nLINE\n8\ncut\n10\n0\n20\n0\n11\n40\n21\n0\n\
    0\nLINE\n8\ncut\n10\n40\n20\n0\n11\n40\n21\n20\n\
    0\nLINE\n8\ncut\n10\n40\n20\n20\n11\n0\n21\n20\n\
    0\nLINE\n8\ncut\n10\n0\n20\n20\n11\n0\n21\n0\n\
    0\nLINE\n8\ncut\n10\n40\n20\n20\n11\n50\n21\n30\n\
    0\nCIRCLE\n8\ncut\n10\n20\n20\n10\n40\n4\n\
    0\nENDSEC\n0\nEOF\n";

#[test]
fn an_outline_lost_at_a_branch_is_refused_by_the_carve_and_the_marks() {
    // #9556: import keeps the circle and loses the outline. None of the three may cut the circle alone.
    let (world, mut h) = drawing_job(super::TOP, BRANCHED);
    let (_, profile) = sketch::find(&world, PROFILE).expect("profile");
    assert_eq!(profile.data.chains().closed.len(), 1, "only the circle is left");
    add_vbit(&world, &mut h);
    let why = generate(&world, &mut h, SrcRef::Entity(PROFILE.into()), carve(1.0)).expect_err("a lost outline is not carved");
    assert!(why.contains("unusable geometry on layer 'cut'"), "{why}");
    for kind in [OpType::Trace, OpType::Engrave] {
        let (world, mut h) = drawing_job(super::TOP, BRANCHED);
        super::add_op(&world, &mut h, SrcRef::Entity(PROFILE.into()), super::params(kind, true, 0.5, 0.5));
        let Err(why) = GenerateOperation::new(&world, super::OP) else { panic!("{kind:?} marked a drawing that lost its outline") };
        assert!(why.to_string().contains("unusable geometry on layer 'cut'"), "{kind:?}: {why}");
    }
}

#[test]
fn picked_chains_of_the_text_stay_refused_by_name() {
    let (world, _h) = text_job("picked");
    let (_, profile) = sketch::find(&world, TEXT).expect("text");
    let chain = profile.data.chains().closed[0].id;
    let src = SrcRef::Selection(vec![GeoSel { entity: TEXT.into(), feature: FeatureSel::SketchChain(chain) }]);
    let Err(err) = CreateOperation::new(&world, V_OP, VBIT, src, carve(1.0)) else {
        panic!("a picked chain of a V-Carve is refused");
    };
    assert!(err.to_string().contains("picked chains of a profile are not supported yet"), "{err}");
}
