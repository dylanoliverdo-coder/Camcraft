//! #5172: the per-operation spindle speed override at the post: the S
//! word, the machine and workholding limits, the setup sheet, cutting data
//! and the lathe's G96 to G97 switch.

use camcraft_app::commands::{ApplyCuttingData, EditOperationParams, SetSetupWorkholdingRpm, SetWorkMaterial};

use super::*;

#[test]
fn operation_spindle_rpm_override_posts_checks_limits_and_setup_sheet() {
    let world = new_world();
    let mut history = History::default();
    box_stock(&world, &mut history, 60.0, 60.0, 20.0);
    add_tool(&world, &mut history, "EM-0400-2FL"); // catalog 12000 rpm
    history.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    history.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params())
            .expect("create Face1"),
    );
    history.execute(
        &world,
        CreateOperation::with_spindle_rpm(
            &world,
            "Face2",
            "EM-0400-2FL",
            SrcRef::Stock,
            face_params(),
            Some(4500.0),
            false,
        )
        .expect("create Face2"),
    );
    history.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen1"));
    history.execute(&world, GenerateOperation::new(&world, "Face2").expect("gen2"));

    // Both operations share EM-0400-2FL: Face1 posts 12000, Face2 posts 4500.
    let path = tmp_nc("op_spindle_override");
    posting::post_setup(&world, &path).expect("posts with no machine limit");
    let nc = std::fs::read_to_string(&path).expect("nc");
    let _ = std::fs::remove_file(&path);
    assert!(nc.contains("S12000"), "blank op uses tool rpm:\n{nc}");
    assert!(nc.contains("S4500"), "override op uses its own rpm:\n{nc}");

    // Setup sheet prints each operation's effective speed.
    let sheet = camcraft_app::setup_sheet::render(&world, None).expect("sheet");
    let face1_line = sheet.lines().find(|l| l.contains("Face1")).expect("Face1 row");
    let face2_line = sheet.lines().find(|l| l.contains("Face2")).expect("Face2 row");
    assert!(face1_line.contains("12000"), "{face1_line}");
    assert!(face2_line.contains("4500"), "{face2_line}");

    // Machine limits judge each operation by its effective speed (Face1 12000 fails 10000 max; Face2 4500 passes).
    let tight = camcraft_app::machine::Machine {
        model: "TestMill 1".into(),
        vendor: "CamCraft Testbench".into(),
        spindle_min: Some(2000.0),
        spindle_max: Some(10000.0),
        ..Default::default()
    };
    history.execute(
        &world,
        LoadMachine::new(&world, "tight.mch".into(), Some(tight.clone())).expect("sane"),
    );
    let check = camcraft_app::machine::check_document(&world, &tight).expect("check");
    assert!(check.problems.iter().any(|p| p.starts_with("Face1:") && p.contains("above the machine's 10000")), "{:?}", check.problems);
    assert!(!check.problems.iter().any(|p| p.starts_with("Face2:")), "Face2 4500 is inside 2000..10000: {:?}", check.problems);

    // Lowering Face2 below machine minimum refuses Face2 by name, and cutting-data notes flag it.
    history.execute(&world, EditOperationParams::with_spindle_rpm(&world, "Face2", Some(1500.0)).expect("low override"));
    let check_low = camcraft_app::machine::check_document(&world, &tight).expect("check low");
    assert!(check_low.problems.iter().any(|p| p.starts_with("Face2:") && p.contains("below the machine's 2000")), "{:?}", check_low.problems);
    let f2_entity = model::find_by_name(&world, "Face2").expect("Face2");
    let f2_op = model::operation_of(&world, &f2_entity).expect("op");
    let tool = model::tool_of(&world, &model::find_by_name(&world, "EM-0400-2FL").expect("t")).expect("tool");
    let notes = camcraft_app::cutting::spindle_override_notes(&world, &f2_op, &tool);
    assert!(notes.iter().any(|n| n.contains("below TestMill 1's minimum 2000")), "{notes:?}");

    // ApplyCuttingData updates Face2's override without mutating EM-0400-2FL for Face1.
    history.execute(&world, LoadMachine::new(&world, String::new(), None).expect("clear machine"));
    history.execute(&world, SetWorkMaterial::new(&world, Some(camcraft_app::tools::WorkMaterial::Aluminium6061)).expect("mat"));
    history.execute(&world, ApplyCuttingData::new(&world, "Face2").expect("apply"));
    let tool_after = model::tool_of(&world, &model::find_by_name(&world, "EM-0400-2FL").expect("t")).expect("tool");
    assert_eq!(tool_after.rpm, 12000.0, "shared tool rpm stays untouched");
    let f2_after = model::operation_of(&world, &f2_entity).expect("op");
    assert!(f2_after.spindle_rpm.is_some_and(|r| (r - 1500.0).abs() > 1.0), "override updated to suggestion: {:?}", f2_after.spindle_rpm);

    // Workholding rpm limit (#1031) judges turning G97 override too.
    let mill_turn = camcraft_app::machine::Machine {
        model: "TestTurn 1".into(),
        vendor: "CamCraft Testbench".into(),
        kind: Some("mill-turn".into()),
        ..Default::default()
    };
    history.execute(&world, LoadMachine::new(&world, "millturn.mch".into(), Some(mill_turn)).expect("mill-turn"));
    let (turn_name, mut turn_tool) = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Turning)
        .expect("turning tool in catalog");
    turn_tool.rpm = 1800.0;
    history.execute(&world, AddTool::new(&world, turn_name, turn_tool.clone()).expect("turn tool"));
    let turn_params = camcraft_app::operation::seed_params(camcraft_app::operation::OpType::ProfileRough.ordinal());
    history.execute(
        &world,
        CreateOperation::with_spindle_rpm(&world, "Turn1", turn_name, SrcRef::Stock, turn_params, Some(3500.0), false)
            .expect("create turn"),
    );
    model::find_by_name(&world, "Turn1")
        .expect("Turn1")
        .entity_view(&world)
        .set(camcraft_app::schema::Toolpath::new(Default::default(), Vec::new()));
    history.execute(&world, SetSetupWorkholdingRpm::new(&world, "Setup1", Some(2500.0)).expect("wh"));
    let wh_probs = camcraft_app::setup_workholding::program_problems(&world);
    assert!(wh_probs.iter().any(|p| p.contains("Turn1") && p.contains("3500") && p.contains("2500")), "{wh_probs:?}");
    history.execute(&world, EditOperationParams::with_spindle_rpm(&world, "Turn1", Some(2200.0)).expect("lower turn"));
    assert!(camcraft_app::setup_workholding::program_problems(&world).is_empty());

    // Turning tool max_rpm refusal on override.
    let mut capped = turn_tool;
    capped.turning = Some(camcraft_app::tools::TurningData { vc: 180.0, feed_per_rev: 0.2, max_rpm: Some(3000.0) });
    history.execute(&world, camcraft_app::commands::ChangeTool::new(&world, turn_name, capped).expect("cap tool"));
    let err = EditOperationParams::with_spindle_rpm(&world, "Turn1", Some(3200.0))
        .err()
        .expect("above tool max_rpm must refuse");
    assert!(err.to_string().contains("turning max rpm 3000"), "{err}");
}

/// A Fanuc Lathe document with a 12 mm bar (`bar`) and `Setup1`.
fn lathe_with_bar(world: &World, history: &mut History) -> camcraft_app::machine::Machine {
    let at = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
    history.execute(
        world,
        SetStock::new(world, StockShape::Cylinder { diameter: 12.0, height: 32.0 }, at).expect("cylinder stock"),
    );
    let lathe = camcraft_app::machine::Machine {
        model: "TestTurn CSS".into(),
        vendor: "CamCraft Testbench".into(),
        kind: Some("lathe".into()),
        spindle_min: Some(25.0),
        spindle_max: Some(12000.0),
        coolants: vec![camcraft_app::machine::Coolant { name: "Flood".into(), m_code: "M8".into() }],
        ..Default::default()
    };
    history.execute(world, LoadMachine::new(world, "lathe.mch".into(), Some(lathe.clone())).expect("lathe"));
    history.execute(world, SelectPost::new(world, PostRef::Named("Fanuc Lathe".into())).expect("Fanuc Lathe"));
    history.execute(world, CreateSetup::new(world, None, None).expect("Setup1"));

    let mut facets = Vec::new();
    let segs = 16usize;
    let meridian = [(0.0, -16.0), (6.0, -16.0), (6.0, 15.0), (0.0, 15.0)];
    let v = |j: usize, r: f64, z: f64| {
        let th = std::f64::consts::TAU * j as f64 / segs as f64;
        Point3::new(r * th.cos(), r * th.sin(), z)
    };
    for seg in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..segs {
            let (a1, a2, b1, b2) = (v(j, ra, za), v(j + 1, ra, za), v(j, rb, zb), v(j + 1, rb, zb));
            if ra <= 1e-12 {
                facets.push(camcraft_app::geometry::Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                facets.push(camcraft_app::geometry::Triangle::new(a1, a2, b2));
            } else {
                facets.push(camcraft_app::geometry::Triangle::new(a1, a2, b2));
                facets.push(camcraft_app::geometry::Triangle::new(a1, b2, b1));
            }
        }
    }
    history.execute(world, ImportModel::from_mesh("bar", camcraft_app::geometry::Mesh::from_facets(facets)));
    lathe
}

fn face_turn() -> OpParams {
    OpParams::Facing {
        tolerance: 0.05,
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(16.0),
        bottom_z: Height::fixed(15.0),
        stepdown: 0.5,
        feed: 150.0,
        plunge_feed: 80.0,
        picks: Default::default(),
    }
}

fn turning_tool(world: &World, name: &str) -> camcraft_app::tools::Tool {
    let t = model::find_by_name(world, name).expect("tool entity");
    model::tool_of(world, &t).expect("tool")
}

#[test]
fn lathe_css_and_op_spindle_rpm_override() {
    let world = new_world();
    let mut history = History::default();
    let lathe = lathe_with_bar(&world, &mut history);

    // Turning tool with turning.max_rpm = 2500: under CSS (spindle_rpm == None),
    // the post emits G96 clamped to G50 S2500.
    let (_, mut turn_tool) = catalog()
        .into_iter()
        .find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Turning)
        .expect("turning tool");
    turn_tool.rpm = 2000.0;
    turn_tool.turning = Some(camcraft_app::tools::TurningData { vc: 170.0, feed_per_rev: 0.2, max_rpm: Some(2500.0) });
    history.execute(&world, AddTool::new(&world, "TN-CSS", turn_tool.clone()).expect("turn tool"));
    history.execute(&world, CreateOperation::new(&world, "TurnFace", "TN-CSS", SrcRef::Entity("bar".into()), face_turn()).expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "TurnFace").expect("gen turn"));

    let css_check = camcraft_app::machine::check_document(&world, &lathe).expect("check");
    assert!(css_check.problems.is_empty(), "G96 op with tool.rpm > max_rpm is clamped by G50: {:?}", css_check.problems);

    let path = tmp_nc("lathe_css_override");
    posting::post_setup(&world, &path).expect("posts G96");
    let g96 = std::fs::read_to_string(&path).expect("nc");
    assert!(g96.contains("G96") && g96.contains("G50 S2500"), "un-overridden op posts G96:\n{g96}");
    assert!(!g96.contains("G97 S"), "un-overridden CSS op does not emit G97 S-word:\n{g96}");
    // The setup sheet names constant surface speed, not the tool's 2000 rpm.
    let turn_face_row =
        |sheet: &str| sheet.lines().find(|l| l.contains("TurnFace")).expect("TurnFace row").to_owned();
    let css_row = turn_face_row(&camcraft_app::setup_sheet::render(&world, None).expect("sheet"));
    assert!(css_row.contains("G96") && !css_row.contains("2000"), "{css_row}");

    // An explicit spindle_rpm override switches this CSS op to G97 S1500 and
    // subjects it to the setup's workholding limit.
    history.execute(&world, EditOperationParams::with_spindle_rpm(&world, "TurnFace", Some(1500.0)).expect("override"));
    posting::post_setup(&world, &path).expect("posts G97");
    let g97 = std::fs::read_to_string(&path).expect("nc g97");
    let _ = std::fs::remove_file(&path);
    assert!(g97.contains("G97 S1500"), "override posts G97 S1500:\n{g97}");
    assert!(!g97.contains("G96"), "override drops G96:\n{g97}");
    let g97_row = turn_face_row(&camcraft_app::setup_sheet::render(&world, None).expect("sheet"));
    assert!(g97_row.contains("1500") && !g97_row.contains("G96"), "{g97_row}");

    history.execute(&world, SetSetupWorkholdingRpm::new(&world, "Setup1", Some(1200.0)).expect("wh 1200"));
    let wh_probs = camcraft_app::setup_workholding::program_problems(&world);
    assert!(wh_probs.iter().any(|p| p.contains("TurnFace") && p.contains("1500") && p.contains("1200")), "{wh_probs:?}");
    let op = model::operation_of(&world, &model::find_by_name(&world, "TurnFace").expect("op")).expect("op");
    let notes = camcraft_app::cutting::spindle_override_notes(&world, &op, &turn_tool);
    assert!(notes.iter().any(|n| n.contains("workholding maximum 1200")), "{notes:?}");
}

/// #5172: a constant-rpm (`G97`) turning operation above its tool's
/// `turning.max_rpm` is refused by the machine check and by the post. No
/// command sets such an override, so the tool's maximum is lowered under
/// an override that was inside it.
#[test]
fn g97_turning_operation_above_the_tools_max_rpm_is_refused_by_check_and_post() {
    let world = new_world();
    let mut history = History::default();
    let lathe = lathe_with_bar(&world, &mut history);
    let (_, mut turn_tool) = catalog()
        .into_iter()
        .find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Turning)
        .expect("turning tool");
    turn_tool.rpm = 2000.0;
    turn_tool.turning = Some(camcraft_app::tools::TurningData { vc: 170.0, feed_per_rev: 0.2, max_rpm: Some(2500.0) });
    history.execute(&world, AddTool::new(&world, "TN-CSS", turn_tool.clone()).expect("turn tool"));
    let create = CreateOperation::with_spindle_rpm(&world, "TurnFace", "TN-CSS", SrcRef::Entity("bar".into()), face_turn(), Some(2400.0), false);
    history.execute(&world, create.expect("2400 rpm is inside the tool's 2500"));
    history.execute(&world, GenerateOperation::new(&world, "TurnFace").expect("gen turn"));
    let said = |problems: &[String]| problems.iter().any(|p| p.starts_with("TurnFace:") && p.contains("above the tool's turning max rpm 2000"));

    let inside = camcraft_app::machine::check_document(&world, &lathe).expect("check");
    assert!(inside.problems.is_empty(), "2400 rpm under the tool's 2500: {:?}", inside.problems);

    turn_tool.turning = Some(camcraft_app::tools::TurningData { vc: 170.0, feed_per_rev: 0.2, max_rpm: Some(2000.0) });
    history.execute(&world, camcraft_app::commands::ChangeTool::new(&world, "TN-CSS", turn_tool).expect("lower the cap"));
    if let Ok(again) = GenerateOperation::new(&world, "TurnFace") {
        history.execute(&world, again);
    }
    let check = camcraft_app::machine::check_document(&world, &lathe).expect("check");
    assert!(said(&check.problems), "G97 S2400 over the tool's 2000: {:?}", check.problems);
    assert!(check.problems.iter().any(|p| p.contains("runs 2400 rpm")), "{:?}", check.problems);

    let path = tmp_nc("lathe_g97_over_tool_cap");
    let _ = std::fs::remove_file(&path);
    let err = posting::post_setup(&world, &path).expect_err("the post must refuse");
    assert!(err.contains("above the tool's turning max rpm 2000"), "{err}");
    assert!(!path.exists(), "a refused post writes no file");

    // Without the override the operation runs G96, clamped by G50: no refusal.
    history.execute(&world, EditOperationParams::with_spindle_rpm(&world, "TurnFace", None).expect("clear"));
    let css = camcraft_app::machine::check_document(&world, &lathe).expect("check");
    assert!(!said(&css.problems), "{:?}", css.problems);
}

/// #5172 review BLOCKER 1: applying cutting data to a turning operation with
/// its own spindle speed moves that override and its feeds only. The shared
/// tool keeps its Vc and feed per rev, so a G96 operation on the same tool
/// posts the surface speed it posted before.
#[test]
fn apply_cutting_data_on_overridden_turning_op_leaves_shared_tool() {
    let world = new_world();
    let mut history = History::default();
    lathe_with_bar(&world, &mut history);
    let (_, mut turn_tool) = catalog()
        .into_iter()
        .find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Turning)
        .expect("turning tool");
    turn_tool.rpm = 2000.0;
    history.execute(&world, AddTool::new(&world, "TN-CSS", turn_tool).expect("turn tool"));
    let bar = || SrcRef::Entity("bar".into());
    history.execute(
        &world,
        CreateOperation::with_spindle_rpm(&world, "A", "TN-CSS", bar(), face_turn(), Some(1500.0), false)
            .expect("create A"),
    );
    history.execute(&world, CreateOperation::new(&world, "B", "TN-CSS", bar(), face_turn()).expect("create B"));
    history.execute(
        &world,
        SetWorkMaterial::new(&world, Some(camcraft_app::tools::WorkMaterial::MildSteel)).expect("material"),
    );
    // State the tool's turning data after the material seeded it, and away
    // from the suggestion, so a write to the tool would show.
    let mut stated = turning_tool(&world, "TN-CSS");
    stated.turning = Some(camcraft_app::tools::TurningData { vc: 90.0, feed_per_rev: 0.07, max_rpm: Some(2500.0) });
    history.execute(&world, camcraft_app::commands::ChangeTool::new(&world, "TN-CSS", stated).expect("state"));
    let before = turning_tool(&world, "TN-CSS");

    let apply = ApplyCuttingData::new(&world, "A").expect("apply to A");
    let (s_vc, s_fz, s_rpm) = (apply.suggestion().vc, apply.suggestion().fz, apply.suggestion().rpm);
    assert!(
        (s_vc - 90.0).abs() > 1.0 || (s_fz - 0.07).abs() > 1e-3,
        "the suggestion must differ from the tool's turning data, else this test proves nothing: vc {s_vc} fz {s_fz}"
    );
    history.execute(&world, apply);

    let after = turning_tool(&world, "TN-CSS");
    assert_eq!(after, before, "an overridden operation writes nothing to the shared tool");
    let a = model::operation_of(&world, &model::find_by_name(&world, "A").expect("A")).expect("op A");
    assert!(
        a.spindle_rpm.is_some_and(|r| (r - s_rpm).abs() < 1e-9),
        "A's override takes the suggested rpm: {:?} vs {s_rpm}",
        a.spindle_rpm
    );

    history.execute(&world, GenerateOperation::new(&world, "A").expect("gen A"));
    history.execute(&world, GenerateOperation::new(&world, "B").expect("gen B"));
    let path = tmp_nc("apply_cutting_override_turn");
    posting::post_setup(&world, &path).expect("posts");
    let nc = std::fs::read_to_string(&path).expect("nc");
    let _ = std::fs::remove_file(&path);
    let g96 = nc.lines().find(|l| l.contains("G96")).expect("B posts G96");
    assert!(g96.contains("S90"), "B keeps Vc 90 m/min: {g96}\n{nc}");
}
