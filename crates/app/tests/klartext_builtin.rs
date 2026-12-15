//! The qualified Picomax and the selected Klartext post reach the normal posting gate.
//! Provenance: a Camcraft-generated synthetic facing job; the posted bounds are its stock.
//! Gate map: covers app::posting, app::project, post::machine, assets/posts/heidenhain-klartext.cps.

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    SetSetupMachine, SetSetupPost, SetStock,
};
use camcraft_app::machine::Kind;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::PostRef;
use camcraft_app::stock::StockShape;
use camcraft_app::{model, posting, project, tools, world::new_world};

#[path = "klartext_builtin/axis_top_traverse.rs"]
mod axis_top_traverse;
#[path = "klartext_builtin/readback.rs"]
mod readback;

#[path = "klartext_builtin/flipped_setup.rs"]
mod flipped_setup;

const POST: &str = "Heidenhain Klartext";
const MILL: &str = "Fehlmann Picomax 55 (iTNC 530)";

#[test]
fn klartext_posts_an_engrave_with_flat_tip_metadata() {
    let world = generated_contour_and_face();
    let mut history = History::default();
    let (_, sharp) = tools::catalog().into_iter().find(|(name, _)| *name == "CM-0600-90").expect("taper");
    let flat = tools::Tool {
        tip_form: tools::TaperTip::Flat, tip_diameter: 1.0, center_cutting: true, rpm: 3500.0, ..sharp
    };
    history.execute(&world, AddTool::new(&world, "FLAT", flat).expect("flat-tip tool"));
    let params = OpParams::Engrave {
        clearance_z: Height::fixed(30.0), retract_z: None, top_z: Height::fixed(19.5), bottom_z: Height::fixed(19.2),
        stepdown: 1.0, feed: 500.0, plunge_feed: 200.0, climb: true, tilt: None, picks: Default::default(),
    };
    let mark = CreateOperation::new(&world, "Mark", "FLAT", SrcRef::Entity("Block".into()), params).expect("mark");
    history.execute(&world, mark);
    history.execute(&world, GenerateOperation::new(&world, "Mark").expect("generate"));
    let posted = posting::post_setup_unwritten(&world).expect("Klartext accepts the canonical taper kind");
    assert!(posted.program.contains("TOOL CALL"));
}

fn generated_contour_and_face() -> flecs_ecs::prelude::World {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, CreateSetup::new(&world, None, None).unwrap());
    history.execute(
        &world,
        SetSetupMachine::builtin(&world, "Setup1", MILL).unwrap(),
    );
    history.execute(
        &world,
        SetSetupPost::new(&world, "Setup1", Some(PostRef::Named(POST.into()))).unwrap(),
    );
    let stock = StockShape::Box {
        dx: 60.0,
        dy: 60.0,
        dz: 20.0,
    };
    history.execute(
        &world,
        SetStock::new(&world, stock, Default::default()).unwrap(),
    );

    let name = "EM-0600-4FL";
    let (_, mut tool) = tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == name)
        .unwrap();
    tool.rpm = 3500.0;
    history.execute(&world, AddTool::new(&world, name, tool).unwrap());
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    history.execute(
        &world,
        CreateOperation::new(&world, "Face1", name, SrcRef::Stock, face).unwrap(),
    );
    history.execute(&world, GenerateOperation::new(&world, "Face1").unwrap());

    let part = camcraft_app::geometry::cube(
        camcraft_app::geometry::Point3::ZERO,
        camcraft_app::geometry::Point3::new(10.0, 10.0, 19.5),
    );
    history.execute(&world, ImportModel::from_mesh("Block", part));
    let contour = OpParams::Contour {
        floor_stock: 0.0,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(25.0),
        retract_z: Height::fixed(24.0),
        top_z: Height::fixed(19.5),
        bottom_z: Height::fixed(15.0),
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: camcraft_app::machining2d::Side::Auto,
        lead: camcraft_app::machining2d::Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        picks: Default::default(),
    };
    history.execute(
        &world,
        CreateOperation::new(
            &world,
            "Contour1",
            name,
            SrcRef::Entity("Block".into()),
            contour,
        )
        .unwrap(),
    );
    history.execute(&world, GenerateOperation::new(&world, "Contour1").unwrap());
    world
}

/// #2227: the posted Picomax program reads back whole, as Klartext, and matches the plan of its
/// two operations (plan-match and coverage pass).
#[test]
fn the_picomax_program_reads_back_and_matches_its_plan() {
    let world = generated_contour_and_face();
    let outcome = readback::post_and_read(&world).expect("plans and reads");
    let problems = outcome.expect("the qualified Picomax posts");
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn facing_and_contouring_post_on_the_picomax_after_reopening() {
    let world = generated_contour_and_face();
    let nc = posting::post_setup_unwritten(&world)
        .expect("qualified machine, generated milling toolpath")
        .program;
    assert!(nc.contains("Face1") && nc.contains("Contour1"), "{nc}");
    assert!(nc.contains("BEGIN PGM") && nc.contains("END PGM"), "{nc}");
    for block in ["BLK FORM 0.1", "BLK FORM 0.2"] {
        assert!(nc.contains(block), "{nc}");
    }

    let saved = serde_json::to_string(&project::collect(&world)).unwrap();
    let reopened = new_world();
    project::open_noted(&reopened, &saved).expect("restore machine and post selection");
    assert_eq!(
        posting::post_setup_unwritten(&reopened).unwrap().program,
        nc
    );
}

#[test]
fn changing_controller_or_tool_procedure_keeps_the_previous_nc_file() {
    let world = generated_contour_and_face();
    let mut history = History::default();
    let destination =
        std::env::temp_dir().join(format!("camcraft-klartext-app-{}.H", std::process::id()));
    let accepted = posting::post_setup(&world, &destination).unwrap().program;

    let source = include_str!("../../../assets/machines/fehlmann-picomax55.mch");
    for (from, to, diagnostic) in [
        ("340490-03", "340420-03", "controller profile"),
        ("manual-retract-top", "manual", "manual-retract-top"),
        ("manual-retract-top", "changer", "manual-retract-top"),
    ] {
        let changed = camcraft_app::machine::parse_mch(&source.replace(from, to)).unwrap();
        let mount = Some(("alternate machine.mch".into(), Some(changed)));
        history.execute(
            &world,
            SetSetupMachine::new(&world, "Setup1", mount).unwrap(),
        );
        let why = posting::post_setup(&world, &destination)
            .expect_err("unsupported installation");
        assert!(why.contains(diagnostic), "{why}");
        assert_eq!(std::fs::read_to_string(&destination).unwrap(), accepted);
    }
    std::fs::remove_file(destination).unwrap();
}

/// Removes each `key` member in the JSON tree, returns how many it removed.
fn strip_key(value: &mut serde_json::Value, key: &str) -> usize {
    match value {
        serde_json::Value::Object(map) => {
            let own = usize::from(map.remove(key).is_some());
            own + map.values_mut().map(|v| strip_key(v, key)).sum::<usize>()
        }
        serde_json::Value::Array(items) => items.iter_mut().map(|v| strip_key(v, key)).sum(),
        _ => 0,
    }
}

/// #5258: a project saved before `tooling.manual_change_verified` keeps a
/// copy of the Picomax without the field. No flag is assumed: the post
/// refuses it, names both flags and says how to load the machine again.
/// A load of the library machine through the undoable command posts the
/// same program as before.
#[test]
fn an_old_project_picomax_refuses_until_the_library_machine_is_loaded_again() {
    let world = generated_contour_and_face();
    let nc = posting::post_setup_unwritten(&world).unwrap().program;
    let mut saved = serde_json::to_value(project::collect(&world)).unwrap();
    assert!(strip_key(&mut saved, "manual_change_verified") >= 1, "{saved}");

    let old = new_world();
    project::open_noted(&old, &saved.to_string()).expect("an old project opens");
    let why = match posting::post_setup_unwritten(&old) {
        Ok(out) => panic!("an unstated verification must not post: {}", out.program),
        Err(why) => why,
    };
    for part in [
        "tooling.manual_change_verified.m92_is_change_position",
        "tooling.manual_change_verified.halts_on_m0",
        "load the machine again from the machine library or its .mch file",
    ] {
        assert!(why.contains(part), "{part}: {why}");
    }

    let mut history = History::default();
    history.execute(&old, SetSetupMachine::builtin(&old, "Setup1", MILL).unwrap());
    assert_eq!(posting::post_setup_unwritten(&old).unwrap().program, nc);
}

#[test]
fn the_klartext_post_is_only_offered_for_mills() {
    assert!(posting::post_serves(POST, Kind::Mill));
    for kind in [
        Kind::Lathe,
        Kind::MillTurn,
        Kind::Plasma,
        Kind::WireEdm,
        Kind::SinkerEdm,
        Kind::Waterjet,
    ] {
        assert!(!posting::post_serves(POST, kind), "{kind:?}");
    }
}

fn facing_world(feed: f64, plunge_feed: f64) -> flecs_ecs::prelude::World {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, CreateSetup::new(&world, None, None).unwrap());
    history.execute(
        &world,
        SetSetupMachine::builtin(&world, "Setup1", MILL).unwrap(),
    );
    history.execute(
        &world,
        SetSetupPost::new(&world, "Setup1", Some(PostRef::Named(POST.into()))).unwrap(),
    );
    let stock = StockShape::Box {
        dx: 60.0,
        dy: 60.0,
        dz: 20.0,
    };
    history.execute(
        &world,
        SetStock::new(&world, stock, Default::default()).unwrap(),
    );

    let name = "EM-0600-4FL";
    let (_, mut tool) = tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == name)
        .unwrap();
    tool.rpm = 3500.0;
    history.execute(&world, AddTool::new(&world, name, tool).unwrap());
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed,
        plunge_feed,
        climb: true,
        picks: Default::default(),
    };
    history.execute(
        &world,
        CreateOperation::new(&world, "Face1", name, SrcRef::Stock, face).unwrap(),
    );
    history.execute(&world, GenerateOperation::new(&world, "Face1").unwrap());

    let entity = model::find_by_name(&world, "Face1").expect("Face1 entity");
    let cache = model::toolpath_of(&world, &entity).expect("Face1 toolpath");
    let mut has_pure_x = false;
    let mut has_pure_z = false;
    for mv in &cache.path.moves {
        let dx = (mv.to.x - mv.from.x).abs();
        let dy = (mv.to.y - mv.from.y).abs();
        let dz = (mv.to.z - mv.from.z).abs();
        if mv.feed == Some(feed) {
            assert_eq!(dz, 0.0, "horizontal feed move must not drive Z: {mv:?}");
            if dx > 0.0 && dy == 0.0 {
                has_pure_x = true;
            }
        }
        if mv.feed == Some(plunge_feed) {
            assert!(
                dx == 0.0 && dy == 0.0 && dz > 0.0,
                "plunge feed move must be pure Z: {mv:?}"
            );
            has_pure_z = true;
        }
    }
    assert!(has_pure_x, "Face1 must contain a pure-X cutting move");
    assert!(has_pure_z, "Face1 must contain a pure-Z plunge move");
    world
}

/// #5774: the shipped Picomax 55 states normal feed limits (X/Y 11,000 mm/min,
/// Z 6,000 mm/min). The final post result refuses pure-X feeds above 11,000 and
/// pure-Z feeds above 6,000, while feeds at or below each rating still post.
#[test]
fn picomax_milling_feeds_respect_axis_ratings_at_post() {
    for (feed, plunge_feed, x_word, z_word) in [
        (11_000.0, 6_000.0, "F11000", "F6000"),
        (1_200.0, 300.0, "F1200", "F300"),
    ] {
        let world = facing_world(feed, plunge_feed);
        let nc = posting::post_setup_unwritten(&world)
            .unwrap_or_else(|e| panic!("feed {feed}, plunge {plunge_feed} must post: {e}"))
            .program;
        assert!(nc.contains(x_word) && nc.contains(z_word), "{nc}");
    }

    for over_x in [11_001.0, 20_000.0] {
        let world = facing_world(over_x, 300.0);
        let why = posting::post_setup_unwritten(&world)
            .expect_err("pure-X feed above 11,000 mm/min must be refused");
        assert!(
            why.contains("Face1:")
                && why.contains(&format!("feeds {over_x:.0} mm/min"))
                && why.contains("X tops out at 11000"),
            "{why}"
        );
    }

    for over_z in [6_001.0, 7_000.0] {
        let world = facing_world(1_200.0, over_z);
        let why = posting::post_setup_unwritten(&world)
            .expect_err("pure-Z feed above 6,000 mm/min must be refused");
        assert!(
            why.contains("Face1:")
                && why.contains(&format!("feeds {over_z:.0} mm/min"))
                && why.contains("Z tops out at 6000"),
            "{why}"
        );
    }
}
