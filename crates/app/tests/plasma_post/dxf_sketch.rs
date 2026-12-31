//! #1870: the Plasma Profile operation over a DXF sketch (no 3D mesh) -
//! the whole sketch cut inner-first with the small-hole rule and posted,
//! layer and chain picks with side and direction overrides, open chains
//! cut on the centerline (kerf side and G41/G42 refused by name), the
//! fixture strike that blocks the post, and the round-trip of the chain
//! overrides. Split from `plasma_profile.rs` at its 400-line seam, and
//! kept in the `plasma_post` directory suite (no new test binary); the
//! suite header names what it covers.
//! Provenance: our own tests over our own DXF fixtures; the plasma rules
//! they pin are cited in `crates/motion/src/plasma/mod.rs`.

use crate::common;

// #9675: drawings with a ring in an open contour.
#[path = "../common/open_contours.rs"]
pub(super) mod open_contours;
#[path = "../common/dxf_layouts.rs"]
pub(super) mod layouts;

use flecs_ecs::prelude::World;

use camcraft_app::cl::{ContourRole, Toolpath};
use camcraft_app::commands::{
    AddTool, CreateOperation, DxfOptions, EditOperationParams, GenerateOperation, History, ImportDxf, ImportModel,
    LoadMachine, SelectPost, SetOperationGeometry, SetStock, TagFixture,
};
use camcraft_app::geometry::sketch_chains::ChainId;
use camcraft_app::geometry::Point3;
use camcraft_app::machine::{self, check_document};
use camcraft_app::model;
use camcraft_app::operation::{
    ChainOverride, ChainSide, FeatureSel, GeoSel, Height, HeightReference, OpParams, PlasmaComp, PlasmaOp, SrcRef,
};
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::sketch;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::torch_tool;
use camcraft_app::world::new_world;
use std::path::{Path, PathBuf};

pub(super) const TORCH: &str = "PT-KERF-150";

fn tmp_dir(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("camcraft-1870-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("temp dir");
    p
}

fn plasma_sheet_dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nLWPOLYLINE\n8\nouter\n90\n4\n70\n1\n10\n0\n20\n0\n10\n120\n20\n0\n10\n120\n20\n80\n10\n0\n20\n80\n\
     0\nLWPOLYLINE\n8\nholes\n90\n4\n70\n1\n10\n15\n20\n20\n10\n55\n20\n20\n10\n55\n20\n60\n10\n15\n20\n60\n\
     0\nCIRCLE\n8\nholes\n10\n90\n20\n40\n40\n8\n\
     0\nLINE\n8\nopen\n10\n20\n20\n5\n11\n100\n21\n5\n\
     0\nENDSEC\n0\nEOF\n"
}

fn closed_only_dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nLWPOLYLINE\n8\nouter\n90\n4\n70\n1\n10\n0\n20\n0\n10\n120\n20\n0\n10\n120\n20\n80\n10\n0\n20\n80\n\
     0\nLWPOLYLINE\n8\nholes\n90\n4\n70\n1\n10\n15\n20\n20\n10\n55\n20\n20\n10\n55\n20\n60\n10\n15\n20\n60\n\
     0\nCIRCLE\n8\nholes\n10\n90\n20\n40\n40\n8\n\
     0\nENDSEC\n0\nEOF\n"
}

fn write_dxf(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("write dxf");
    path
}

pub(super) fn setup_sketch_plasma_world(tag: &str, dxf: &str) -> (PathBuf, World, History) {
    let dir = tmp_dir(tag);
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "Tormach 1300PL").expect("mounts"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Tormach PathPilot Plasma".into())).expect("post"));
    h.execute(&world, AddTool::new(&world, TORCH, torch_tool(1.5)).expect("torch"));
    let stock = StockShape::Box { dx: 200.0, dy: 150.0, dz: 6.0 };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let path = write_dxf(&dir, "plate.dxf", dxf);
    h.execute(&world, ImportDxf::new(&world, None, &path, &DxfOptions::default()).expect("dxf"));
    (dir, world, h)
}

/// The plasma op of `plasma_profile.rs`, with its heights on the stock.
pub(super) fn stock_plasma_op() -> PlasmaOp {
    PlasmaOp {
        clearance_z: Height::of(HeightReference::TopOfStock, 20.0),
        top_z: Height::of(HeightReference::TopOfStock, 0.0),
        bottom_z: Height::of(HeightReference::BottomOfStock, 0.0),
        kerf: None,
        comp: PlasmaComp::Computer,
        reversed: false,
        lead_in: 4.0,
        lead_out: 3.0,
        small_hole_dia: 32.0,
        small_hole_feed: 0.65,
        overburn: 1.0,
        feed: Some(2500.0),
        pierce_height: Some(3.8),
        cut_height: None,
        pierce_delay: Some(0.4),
        picks: Default::default(),
        rules: Default::default(),
        tabs: None,
        leads: Default::default(),
        chain_overrides: Vec::new(),
        finish: Default::default(),
    }
}

fn chain_ids(world: &World) -> (ChainId, ChainId, ChainId, Option<ChainId>) {
    let (_, sk) = sketch::find(world, "plate").expect("plate sketch");
    let outer = sk.data.chains().by_layer("outer")[0].id();
    let holes = sk.data.chains().by_layer("holes");
    let big_hole = holes.iter().find(|c| c.length() > 100.0).expect("rect hole").id();
    let small_hole = holes.iter().find(|c| c.length() <= 100.0).expect("circle hole").id();
    let open_line = sk.data.chains().by_layer("open").first().map(|c| c.id());
    (outer, big_hole, small_hole, open_line)
}

fn span_signed_area(path: &Toolpath, idx: usize) -> f64 {
    let t = &path.plasma.as_ref().expect("plasma").torches[idx];
    let mut pts = Vec::new();
    for m in &path.moves[t.on..=t.off] {
        for (_, b) in m.chords(0.05) {
            pts.push(b);
        }
    }
    pts.windows(2).map(|w| w[0].x * w[1].y - w[1].x * w[0].y).sum()
}

#[test]
fn whole_dxf_profile_cuts_inner_first_with_small_hole_rule_and_posts_g30() {
    let (dir, world, mut h) = setup_sketch_plasma_world("whole", closed_only_dxf());
    let src = SrcRef::Entity("plate".into());
    h.execute(&world, CreateOperation::new(&world, "P1", TORCH, src, OpParams::PlasmaProfile(stock_plasma_op())).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "P1").expect("generates"));

    let e = model::find_by_name(&world, "P1").expect("P1");
    let tp = model::toolpath_of(&world, &e).expect("toolpath");
    let rec = tp.path.plasma.as_ref().expect("plasma record");
    assert_eq!(rec.torches.len(), 3, "{:?}", rec.torches);
    assert_eq!(rec.torches[0].role, ContourRole::Inner);
    assert_eq!(rec.torches[1].role, ContourRole::Inner);
    assert_eq!(rec.torches[2].role, ContourRole::Outer);
    assert_eq!(rec.torches.iter().filter(|t| t.small == Some(0.65)).count(), 1);

    let large_hole_idx = rec.torches.iter().position(|t| t.role == ContourRole::Inner && t.small.is_none()).expect("large hole");
    assert!(span_signed_area(&tp.path, large_hole_idx) > 0.0, "hole must cut CCW");
    assert!(span_signed_area(&tp.path, 2) < 0.0, "outer must cut CW");

    // #1870 done-means: the DXF-sketch cut (no 3D mesh) is pinned as golden CL.
    let text = common::gen_to_cltext(&tp.path);
    assert_eq!(camcraft_app::cl::text::to_text(&tp.path).expect("cl text"), text);
    assert_eq!(camcraft_app::cl::text::from_text(&text).expect("reads").plasma, tp.path.plasma);
    common::write_golden("plasma_dxf_sketch_profile.cl", &text);

    let (_, m) = machine::of_setup(&world, None);
    let c = check_document(&world, &m.expect("1300PL")).expect("checks");
    assert!(c.problems.is_empty(), "{:?}", c.problems);

    let nc = dir.join("whole.nc");
    let posted = posting::post_setup(&world, &nc).expect("post succeeds cleanly on DXF sketch");
    let code = posted.program;
    assert!(code.contains("G30"), "expected G30 probe in:\n{code}");
    assert!(code.contains("M200") && code.contains("M205"), "expected PathPilot plasma M200/M205 in:\n{code}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sketch_layer_and_chain_picks_honor_side_and_direction_overrides() {
    let (dir, world, mut h) = setup_sketch_plasma_world("layers", plasma_sheet_dxf());
    let (outer, big_hole, _, _) = chain_ids(&world);

    // 1. Pick only SketchLayer("holes") without outer loop.
    let holes_src = SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer("holes".into()) }]);
    // #9675: the drawing has an open line, so Auto asks: the sides are stated.
    let stated = open_contours::stated_sides(&world, "plate");
    let op = PlasmaOp { chain_overrides: stated.clone(), ..stock_plasma_op() };
    h.execute(&world, CreateOperation::new(&world, "HolesOnly", TORCH, holes_src, OpParams::PlasmaProfile(op)).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "HolesOnly").expect("holes generate"));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "HolesOnly").expect("op")).expect("tp");
    let rec = tp.path.plasma.as_ref().expect("plasma");
    assert_eq!(rec.torches.len(), 2);
    assert!(rec.torches.iter().all(|t| t.role == ContourRole::Inner));
    let prog = camcraft_sim::verify::plasma::PlasmaProgram::from_toolpath(&tp.path).expect("program");
    assert_eq!(camcraft_sim::verify::plasma::judge(&prog), vec![]);
    let nc = dir.join("holes.nc");
    assert!(posting::post_setup(&world, &nc).is_ok(), "standalone holes layer must post cleanly");

    // 2. Override a standalone picked hole to reverse direction (CW instead of CCW).
    let single_hole = vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(big_hole) }];
    let ov_rev = vec![ChainOverride { entity: "plate".into(), chain: big_hole, side: Some(ChainSide::Inside), reverse: true }];
    h.execute(&world, SetOperationGeometry::with_chain_overrides(&world, "HolesOnly", single_hole, ov_rev).expect("geom"));
    h.execute(&world, GenerateOperation::new(&world, "HolesOnly").expect("reversed hole generates"));
    let rev_tp = model::toolpath_of(&world, &model::find_by_name(&world, "HolesOnly").expect("op")).expect("tp");
    assert_eq!(rev_tp.path.plasma.as_ref().expect("p").torches[0].role, ContourRole::Inner);
    assert!(span_signed_area(&rev_tp.path, 0) < 0.0, "reversed inner hole must cut CW");

    // 3. Force Outside side on hole picked alongside outer contour.
    let both = vec![
        GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(outer) },
        GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(big_hole) },
    ];
    let ov_out = stated.into_iter().map(|row| ChainOverride { side: Some(ChainSide::Outside), ..row }).filter(|row| row.chain == outer || row.chain == big_hole).collect();
    h.execute(&world, SetOperationGeometry::with_chain_overrides(&world, "HolesOnly", both, ov_out).expect("geom"));
    h.execute(&world, GenerateOperation::new(&world, "HolesOnly").expect("outside override generates"));
    let out_tp = model::toolpath_of(&world, &model::find_by_name(&world, "HolesOnly").expect("op")).expect("tp");
    assert!(out_tp.path.plasma.as_ref().expect("p").torches.iter().all(|t| t.role == ContourRole::Outer));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn open_sketch_chain_cuts_centerline_and_refuses_kerf_side_or_control_comp() {
    let (dir, world, mut h) = setup_sketch_plasma_world("open", plasma_sheet_dxf());
    let (_, _, _, open_opt) = chain_ids(&world);
    let open_id = open_opt.expect("open line");
    let open_pick = vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(open_id) }];

    // Clean centerline cut on open chain + reverse direction flip.
    h.execute(&world, CreateOperation::new(&world, "OpenCut", TORCH, SrcRef::Selection(open_pick.clone()), OpParams::PlasmaProfile(stock_plasma_op())).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "OpenCut").expect("open generates"));
    let fwd_tp = model::toolpath_of(&world, &model::find_by_name(&world, "OpenCut").expect("op")).expect("tp");
    assert_eq!(fwd_tp.path.plasma.as_ref().expect("p").torches[0].role, ContourRole::Open);
    let fwd_on = fwd_tp.path.moves[fwd_tp.path.plasma.as_ref().expect("p").torches[0].on].to;
    assert!((fwd_on.x - 100.0).abs() < 1e-3 || (fwd_on.x - 20.0).abs() < 1e-3);

    let rev_ov = vec![ChainOverride { entity: "plate".into(), chain: open_id, side: None, reverse: true }];
    h.execute(&world, SetOperationGeometry::with_chain_overrides(&world, "OpenCut", open_pick.clone(), rev_ov).expect("rev"));
    h.execute(&world, GenerateOperation::new(&world, "OpenCut").expect("rev open generates"));
    let rev_tp = model::toolpath_of(&world, &model::find_by_name(&world, "OpenCut").expect("op")).expect("tp");
    let rev_on = rev_tp.path.moves[rev_tp.path.plasma.as_ref().expect("p").torches[0].on].to;
    assert!((rev_on.x - fwd_on.x).abs() > 50.0, "reverse should swap open cut endpoint: fwd={} rev={}", fwd_on.x, rev_on.x);

    // Side overrides (Inside, Outside, Left, Right) on open chain refused by name.
    for bad_side in [ChainSide::Inside, ChainSide::Outside, ChainSide::Left, ChainSide::Right] {
        let bad_ov = vec![ChainOverride { entity: "plate".into(), chain: open_id, side: Some(bad_side), reverse: false }];
        let err = SetOperationGeometry::with_chain_overrides(&world, "OpenCut", open_pick.clone(), bad_ov)
            .err()
            .expect("side override on open plasma chain must refuse");
        let msg = err.to_string();
        assert!(msg.to_ascii_lowercase().contains("open") && msg.contains("side"), "{bad_side:?}: {msg}");
    }

    // Control compensation (G41/G42) on open chain refused by name.
    h.execute(&world, SetOperationGeometry::with_chain_overrides(&world, "OpenCut", open_pick, Vec::new()).expect("clear"));
    let ctrl_params = OpParams::PlasmaProfile(PlasmaOp { comp: PlasmaComp::Control, ..stock_plasma_op() });
    h.execute(&world, EditOperationParams::new(&world, "OpenCut", ctrl_params).expect("edit"));
    let err = GenerateOperation::new(&world, "OpenCut").err().expect("G41/G42 on open chain must refuse");
    assert!(err.to_string().contains("control compensation (G41/G42) does not ride open sketch chain"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sketch_only_fixture_safety_blocks_collision_and_roundtrips_chain_overrides() {
    use camcraft_app::geometry::cube;
    use camcraft_app::project::{params_from_json, params_to_json};

    let (dir, world, mut h) = setup_sketch_plasma_world("fixture", closed_only_dxf());
    let (outer, big_hole, _, _) = chain_ids(&world);
    let picks = vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(outer) }];
    h.execute(&world, CreateOperation::new(&world, "PFix", TORCH, SrcRef::Selection(picks), OpParams::PlasmaProfile(stock_plasma_op())).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "PFix").expect("gen"));

    // Place a clamp fixture across X=-5..15 Y=-5..15 Z=0..30 blocking rapid/cut path.
    let clamp = cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(15.0, 15.0, 30.0));
    h.execute(&world, ImportModel::from_mesh("clamp", clamp));
    h.execute(&world, TagFixture::new(&world, "clamp", None).expect("tag"));
    let err = posting::post_setup(&world, &dir.join("blocked.nc")).expect_err("fixture strike must block posting");
    assert!(err.contains("clamp"), "{err}");

    // Round-trip PlasmaProfile chain_overrides in JSON.
    let op = OpParams::PlasmaProfile(PlasmaOp {
        chain_overrides: vec![ChainOverride {
            entity: "plate".into(),
            chain: big_hole,
            side: Some(ChainSide::Outside),
            reverse: true,
        }],
        ..stock_plasma_op()
    });
    let j = params_to_json(&op);
    assert_eq!(params_from_json(&j).expect("reads"), op);
    let plain = params_to_json(&OpParams::PlasmaProfile(stock_plasma_op()));
    assert!(plain["plasma_profile"].get("chain_overrides").is_none(), "{plain}");
    let _ = std::fs::remove_dir_all(&dir);
}
