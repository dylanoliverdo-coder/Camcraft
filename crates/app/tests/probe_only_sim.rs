//! #592: a probe-only program posted with "stock sim did not judge this
//! program: invalid stock simulation setup ... box non-empty" - the
//! probe stays out of the sim's plan (it removes nothing), so no tool
//! sized the lattice and the cell came out infinite. Now the uncut
//! stock is judged on a span-sized lattice: the program sim speaks, and
//! a stock that equals the part is clean. A genuinely missing stock
//! still refuses by name.
//!
//! Gate map (#592, #9085): covers app::stock_sim, sim::stock_sim (stock_grid's lattice sizing,
//! simulate_document, part_facets), app::stock_view, app::stock_play, app::setup_sheet, app::posting (verification_report's sim clause).
//! Provenance: our own fixtures.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, EditOperationParams,
    GenerateOperation, History, ImportModel, SetSetupMachine, SetSetupStockSource, SetStock,
};
use camcraft_app::geometry::{cube, Point3, IDENTITY_Q};
use camcraft_app::operation::{Height, HeightReference, OpParams, PlasmaComp, PlasmaOp, SrcRef};
use camcraft_app::posting;
use camcraft_app::probing::{ProbeDir, ProbeMode};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_sheet;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_play::PlaySeed;
use camcraft_app::stock_view::field_view_with;
use camcraft_app::tools::{catalog, torch_tool};
use camcraft_app::world::new_world;

fn probe_params(target_z: f64) -> OpParams {
    OpParams::Probe {
        clearance_z: Height::of(HeightReference::TopOfModel, 25.0),
        mode: ProbeMode::Face,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: [0.0, 0.0, target_z],
        radius: 10.0,
        size: [0.0, 0.0],
        approach: 5.0,
        overtravel: 1.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        set_wcs: Some(0),
        tolerance: 0.5,
    }
}

fn face_params(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        blend_turns: false,
        blend_radius: None,
        picks: Default::default(),
    }
}

fn plasma_params() -> OpParams {
    OpParams::PlasmaProfile(PlasmaOp {
        clearance_z: Height::fixed(30.0),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(0.0),
        kerf: None,
        comp: PlasmaComp::Computer,
        reversed: false,
        lead_in: 4.0,
        lead_out: 3.0,
        small_hole_dia: 32.0,
        small_hole_feed: 0.65,
        overburn: 1.0,
        feed: Some(2500.0),
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        picks: Default::default(),
        rules: Default::default(),
        tabs: None,
        leads: Default::default(),
        chain_overrides: Vec::new(),
        finish: Default::default(),
    })
}

/// A 76 x 51 x 25 mm part (3 x 2 x 1 in), Z -25..0, and one top-face
/// probe touch at its centre; `stock` the stock to give it, if any.
fn probe_only(stock: Option<StockShape>) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-38.1, -25.4, -25.4), Point3::new(38.1, 25.4, 0.0))));
    if let Some(shape) = stock {
        let at = Location { pos: Point3::new(0.0, 0.0, -25.4), rot: IDENTITY_Q };
        h.execute(&world, SetStock::new(&world, shape, at).expect("stock"));
    }
    let probe = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("catalog probe");
    h.execute(&world, AddTool::new(&world, "PRB-0400", probe).expect("probe tool"));
    let src = SrcRef::Entity("part".into());
    h.execute(&world, CreateOperation::new(&world, "Probe1", "PRB-0400", src, probe_params(0.0)).expect("probe op"));
    h.execute(&world, GenerateOperation::new(&world, "Probe1").expect("generate"));
    world
}

#[test]
fn a_probe_only_program_is_judged_not_refused_as_an_invalid_setup() {
    // The stock is the part itself: nothing to cut, nothing left.
    let world = probe_only(Some(StockShape::Box { dx: 76.2, dy: 50.8, dz: 25.4 }));
    let report = posting::verification_report(&world);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(report.not_judged, None, "the program sim judged the uncut stock - no misleading note");
}

#[test]
fn a_probe_only_program_without_a_stock_still_says_why() {
    let world = probe_only(None);
    let report = posting::verification_report(&world);
    let line = report.not_judged.expect("a program with no stock is not judged - and says so");
    assert!(!line.contains("invalid stock simulation setup"), "never the wrong cause: {line}");
    assert!(line.contains("no stock"), "the refusal names its own reason: {line}");
}

/// Where each box stock of 24 mm stands: `Z -2..22` round a part at `Z 0..20`.
const STOCK_AT: Location = Location { pos: Point3 { x: 0.0, y: 0.0, z: -2.0 }, rot: IDENTITY_Q };

/// A part of `part` mm in X and Y (`Z 0..20`), a box stock of `stock` mm
/// round it, an end mill and a touch probe; no setup yet.
fn part_stock_mill_and_probe(part: [f64; 2], stock: [f64; 2]) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let (x, y) = (0.5 * part[0], 0.5 * part[1]);
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-x, -y, 0.0), Point3::new(x, y, 20.0))));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: stock[0], dy: stock[1], dz: 24.0 }, STOCK_AT).expect("stock"));
    for name in ["EM-0400-2FL", "PRB-0400"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
    }
    (world, h)
}

/// Setup1 holds the part as modelled (`Z 0..20`) with a 24 mm box stock (`Z -2..22`)
/// and one Face operation down to `cut_z`. Setup2 flips the part over X (`Z 0..20`)
/// and holds only a top-face touch probe.
fn cut_then_turned_probe(cut_z: f64, suppress_probe: bool) -> World {
    let (world, mut h) = part_stock_mill_and_probe([40.0, 40.0], [60.0, 60.0]);

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params(cut_z)).expect("face op"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate face"));

    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip Setup2"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    h.execute(&world, CreateOperation::new(&world, "Probe1", "PRB-0400", SrcRef::Entity("part".into()), probe_params(20.0)).expect("probe op"));
    h.execute(&world, GenerateOperation::new(&world, "Probe1").expect("generate probe"));
    if suppress_probe {
        h.execute(&world, EditOperationParams::with_suppressed(&world, "Probe1", true).expect("suppress probe"));
    }
    world
}

/// The reverse order, on a 40 x 20 mm part: Setup1 holds it as modelled in a
/// 60 x 40 stock and only probes; Setup2 turns it by `align`, has its own
/// 40 x 60 stock and one generated Face down to `cut_z`.
fn probe_then_turned_cut(align: AlignPreset, cut_z: f64, probe_has_path: bool) -> World {
    let (world, mut h) = part_stock_mill_and_probe([40.0, 20.0], [60.0, 40.0]);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Probe1", "PRB-0400", SrcRef::Entity("part".into()), probe_params(20.0)).expect("probe op"));
    if probe_has_path {
        h.execute(&world, GenerateOperation::new(&world, "Probe1").expect("generate probe"));
    }

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", align).expect("turn Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("setup2 own stock"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 60.0, dz: 24.0 }, STOCK_AT).expect("setup2 stock"));
    h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params(cut_z)).expect("face op"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate face"));
    world
}

const COARSE_TEXELS: f64 = 60.0 * 60.0 * 24.0 / 3.6;

#[test]
fn a_playback_that_stops_before_its_first_cut_keeps_the_span_refusal() {
    // The plan of the playback ends before the probe with no toolpath, so it
    // draws the block of Setup1; the part of the turned Setup2 is no match for it.
    for align in [AlignPreset::TurnZ90, AlignPreset::FlipX] {
        let world = probe_then_turned_cut(align, 20.0, false);
        let why = PlaySeed::gather(&world, true, COARSE_TEXELS).expect_err("the part of Setup2 against the block of Setup1");
        assert!(why.contains("spans setups"), "{why}");
        PlaySeed::gather(&world, false, COARSE_TEXELS).expect("the picture that judges nothing still plays");
    }
}

#[test]
fn a_probe_first_and_a_cut_in_a_turned_setup2_is_judged() {
    for align in [AlignPreset::TurnZ90, AlignPreset::FlipX] {
        let clean = probe_then_turned_cut(align, 20.0, true);
        let clause = posting::sim_clause(&clean);
        assert_eq!((clause.problem, clause.not_judged), (None, None), "a cut on the top of the part");
        PlaySeed::gather(&clean, true, COARSE_TEXELS).expect("the playback judges the cut of Setup2");

        let clause = posting::sim_clause(&probe_then_turned_cut(align, 18.0, true));
        let problem = clause.problem.expect("a cut 2 mm into the part must hold the post");
        assert!(problem.contains("gouge:") && problem.contains("Face1"), "{problem}");
        assert_eq!(clause.not_judged, None);
    }
}

#[test]
fn setup1_cuts_and_turned_setup2_only_probes_is_judged() {
    let world = cut_then_turned_probe(20.0, false);
    let clause = posting::sim_clause(&world);
    assert_eq!(clause.problem, None, "clean cut in Setup1 has no gouge problem");
    assert_eq!(clause.not_judged, None, "turned probe-only Setup2 must not disable stock sim");
    let report = posting::verification_report(&world);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(report.not_judged, None, "verification_report must carry no did-not-judge line");
    let view = field_view_with(&world, COARSE_TEXELS).expect("field_view judges Setup1");
    assert!(view.target.is_some(), "field_view target judged: {:?}", view.target_note);
    assert_eq!(view.target_note, None);
    PlaySeed::gather(&world, true, COARSE_TEXELS).expect("judged PlaySeed succeeds");
}

#[test]
fn setup1_gouge_with_turned_probe_only_setup2_blocks_post() {
    let world = cut_then_turned_probe(18.0, false);
    let clause = posting::sim_clause(&world);
    let problem = clause.problem.expect("Setup1 cut below model must block via stock sim gouge clause");
    assert!(problem.contains("gouge:"), "{problem}");
    assert_eq!(clause.not_judged, None, "gouged cut must be judged, not marked not-judged");
    let report = posting::verification_report(&world);
    assert!(!report.problems.is_empty(), "verification_report must block the post");
    assert_eq!(report.not_judged, None);
}

#[test]
fn setup1_cuts_with_suppressed_probe_in_turned_setup2_is_judged() {
    let world = cut_then_turned_probe(20.0, true);
    let clause = posting::sim_clause(&world);
    assert_eq!(clause.problem, None);
    assert_eq!(clause.not_judged, None);
    let report = posting::verification_report(&world);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(report.not_judged, None);
}

#[test]
fn turned_setup1_cuts_in_its_own_frame_when_turned_setup2_only_probes() {
    // Non-square part (40 x 20 x 20): Setup1 turns it 90 deg about Z (to 20 x 40 x 20)
    // and faces a clean Z 20 floor over a 30 x 50 stock; Setup2 flips over X and probes only.
    let (world, mut h) = part_stock_mill_and_probe([40.0, 20.0], [30.0, 50.0]);

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup1", AlignPreset::TurnZ90).expect("turn Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params(20.0)).expect("face op"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate face"));

    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip Setup2"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    h.execute(&world, CreateOperation::new(&world, "Probe1", "PRB-0400", SrcRef::Entity("part".into()), probe_params(20.0)).expect("probe op"));
    h.execute(&world, GenerateOperation::new(&world, "Probe1").expect("generate probe"));

    let clause = posting::sim_clause(&world);
    assert_eq!(clause.problem, None);
    assert_eq!(clause.not_judged, None);
    let view = field_view_with(&world, COARSE_TEXELS).expect("field_view judges Setup1");
    assert!(view.target.is_some(), "Setup1's turned frame produces a target: {:?}", view.target_note);
    assert_eq!(view.target_note, None);
    PlaySeed::gather(&world, true, COARSE_TEXELS).expect("judged PlaySeed succeeds");
}

#[test]
fn setup1_cuts_and_turned_setup2_plasma_torch_keeps_not_judged() {
    // Setup1 mills the top face; Setup2 flips over X on a plasma table with
    // its own stock and a Plasma Profile (`Cut::NotCounted`). Leaving Setup2
    // in `part_facets` keeps the "not judged" line on the sheet, in Checks,
    // and in the field view while the torch cut is not simulated.
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0))));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), rot: IDENTITY_Q };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 24.0 }, at).expect("stock"));
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("mill tool");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", mill).expect("add mill"));
    h.execute(&world, AddTool::new(&world, "PT-KERF-150", torch_tool(1.5)).expect("add torch"));

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params(20.0)).expect("face op"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate face"));

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 1300PL").expect("1300PL"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("setup2 own stock"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 24.0 }, at).expect("setup2 stock"));
    h.execute(&world, CreateOperation::new(&world, "Plasma1", "PT-KERF-150", SrcRef::Entity("part".into()), plasma_params()).expect("plasma op"));
    h.execute(&world, GenerateOperation::new(&world, "Plasma1").expect("generate plasma"));

    let clause = posting::sim_clause(&world);
    let note = clause.not_judged.expect("Checks card keeps not-judged notice for turned torch cut");
    assert!(note.contains("spans setups"), "{note}");
    let sheet = setup_sheet::simulate_verdict(&world);
    assert!(sheet.starts_with("SIM: not judged - ") && sheet.contains("spans setups"), "{sheet}");
    let report = posting::verification_report(&world);
    assert!(report.not_judged.as_deref().is_some_and(|s| s.contains("spans setups")), "{:?}", report.not_judged);
    let view = field_view_with(&world, COARSE_TEXELS).expect("field_view returns view with target_note");
    assert!(view.target.is_none(), "field view must not drop its span refusal while Setup2 cuts with a torch");
    assert!(view.target_note.as_deref().is_some_and(|s| s.contains("spans setups")), "{:?}", view.target_note);
}

#[test]
fn two_turned_probe_only_setups_keep_not_judged_refusal() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0))));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), rot: IDENTITY_Q };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 24.0 }, at).expect("stock"));
    let probe = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("probe tool");
    h.execute(&world, AddTool::new(&world, "PRB-0400", probe).expect("add probe"));

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Probe1", "PRB-0400", SrcRef::Entity("part".into()), probe_params(20.0)).expect("probe1"));
    h.execute(&world, GenerateOperation::new(&world, "Probe1").expect("generate probe1"));

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("setup2 own stock"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 24.0 }, at).expect("setup2 stock"));
    h.execute(&world, CreateOperation::new(&world, "Probe2", "PRB-0400", SrcRef::Entity("part".into()), probe_params(20.0)).expect("probe2"));
    h.execute(&world, GenerateOperation::new(&world, "Probe2").expect("generate probe2"));

    let clause = posting::sim_clause(&world);
    assert_eq!(clause.problem, None);
    assert_eq!(clause.not_judged, None);
    let view = field_view_with(&world, COARSE_TEXELS).expect("field_view returns view with target_note");
    assert!(view.target.is_none(), "probe-only turned setups must still refuse field view target");
    assert!(view.target_note.as_deref().is_some_and(|s| s.contains("spans setups")), "{:?}", view.target_note);
    let play_err = match PlaySeed::gather(&world, true, COARSE_TEXELS) {
        Ok(_) => panic!("probe-only turned setups must still refuse judged PlaySeed"),
        Err(e) => e,
    };
    assert!(play_err.contains("spans setups"), "{play_err}");
}

#[test]
fn probe_setup1_and_turned_setup2_plasma_torch_keep_not_judged_refusal() {
    // The plan of each caller is empty: Setup1 probes, Setup2 flips on a
    // plasma table with `Cut::NotCounted`. `part_facets` must count each
    // setup, so the field view and the judged PlaySeed keep the "spans
    // setups" refusal.
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0))));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), rot: IDENTITY_Q };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 24.0 }, at).expect("stock"));
    let probe = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("probe tool");
    h.execute(&world, AddTool::new(&world, "PRB-0400", probe).expect("add probe"));
    h.execute(&world, AddTool::new(&world, "PT-KERF-150", torch_tool(1.5)).expect("add torch"));

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Probe1", "PRB-0400", SrcRef::Entity("part".into()), probe_params(20.0)).expect("probe1"));
    h.execute(&world, GenerateOperation::new(&world, "Probe1").expect("generate probe1"));

    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 1300PL").expect("1300PL"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("setup2 own stock"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 24.0 }, at).expect("setup2 stock"));
    h.execute(&world, CreateOperation::new(&world, "Plasma1", "PT-KERF-150", SrcRef::Entity("part".into()), plasma_params()).expect("plasma op"));
    h.execute(&world, GenerateOperation::new(&world, "Plasma1").expect("generate plasma"));

    let view = field_view_with(&world, COARSE_TEXELS).expect("field_view returns view with target_note");
    assert!(view.target.is_none(), "empty-plan probe + turned torch must refuse field view target");
    assert!(view.target_note.as_deref().is_some_and(|s| s.contains("spans setups")), "{:?}", view.target_note);
    let play_err = match PlaySeed::gather(&world, true, COARSE_TEXELS) {
        Ok(_) => panic!("empty-plan probe + turned torch must refuse judged PlaySeed"),
        Err(e) => e,
    };
    assert!(play_err.contains("spans setups"), "{play_err}");
}
