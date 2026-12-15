//! Review pins for saved spindle mode, cached generation and edits (#3406).
//! Gate map (M4.4): covers app::project, app::operation::stamp, app::commands.
use super::*;
use camcraft_app::commands::{DeleteEntity, DeleteTool, RenameTool, SetOperationSetup, SetSetupMachine};

fn saved_mode(tag: &str, axial_drill: bool) -> serde_json::Value {
    let (world, mut h) = mill_bar();
    h.execute(
        &world,
        SetPartInSpindle::new(&world, "Setup1", Some(holding())).expect("mode on"),
    );
    h.execute(
        &world,
        SetTableStation::put(&world, "Setup1", station(DRILL, 2)).expect("station"),
    );
    if axial_drill {
        h.execute(
            &world,
            create(&world, "D1", DRILL, drill(vec![])).expect("axial drill"),
        );
    }
    let path = std::env::temp_dir().join(format!(
        "camcraft-4489-{tag}-{}.camproj",
        std::process::id()
    ));
    project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    std::fs::remove_file(&path).expect("remove fixture");
    serde_json::from_str(&text).expect("saved JSON")
}

#[test]
fn an_axial_drill_only_file_has_a_version_barrier_for_older_readers() {
    let file = saved_mode("version", true);
    let version = file["version"].as_u64().expect("version");
    // #4627 writes v88 for every file, above main's v85, the v86
    // spindle sub-format and #4379's v87 radial-heights rung.
    assert_eq!(
        version, 88,
        "a reader below #4627's v88 rung refuses this file with the Drill mode"
    );
    project::open(&new_world(), &file.to_string()).expect("current reader keeps the mode");
    let mut newer = file.clone();
    // The first version beyond all supported formats stays refused.
    newer["version"] = serde_json::Value::from(u64::from(project::NEWEST_PROJECT_VERSION) + 1);
    assert!(
        project::open(&new_world(), &newer.to_string()).is_err(),
        "a version past the newest step stays refused"
    );
}

#[test]
fn a_plain_mill_file_keeps_the_existing_version() {
    let (world, _h) = mill_bar();
    let path = std::env::temp_dir().join(format!(
        "camcraft-4489-plain-{}.camproj",
        std::process::id()
    ));
    project::save(&world, &path).expect("save plain mill");
    let text = std::fs::read_to_string(&path).expect("read plain mill");
    std::fs::remove_file(&path).expect("remove fixture");
    let file: serde_json::Value = serde_json::from_str(&text).expect("saved JSON");
    assert_eq!(
        file["version"].as_u64(),
        Some(88),
        "ordinary files keep #4627's unconditional v88 version"
    );
    project::open(&new_world(), &text).expect("ordinary file still loads");
}

#[test]
fn enabling_the_mode_makes_a_cached_mill_drill_stale() {
    let (world, mut h) = mill_bar();
    h.execute(
        &world,
        create(&world, "D1", DRILL, drill_at(3.0, vec![])).expect("mill drill"),
    );
    h.execute(
        &world,
        GenerateOperation::new(&world, "D1").expect("generate mill drill"),
    );
    let op = model::find_by_name(&world, "D1").expect("drill");
    assert_eq!(
        camcraft_app::operation::status_of(&world, &op),
        OpStatus::Ok
    );
    h.execute(
        &world,
        SetPartInSpindle::new(&world, "Setup1", Some(holding())).expect("mode on"),
    );
    assert_eq!(
        camcraft_app::operation::status_of(&world, &op),
        OpStatus::Stale
    );
    let why = GenerateOperation::new(&world, "D1")
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(
        why.contains("D1") && why.contains("spindle"),
        "off-axis drill is refused by name: {why}"
    );
}

#[test]
fn loading_refuses_a_station_that_does_not_name_a_tool() {
    let mut file = saved_mode("tool", false);
    let setup = file["entities"]
        .as_array_mut()
        .expect("entities")
        .iter_mut()
        .find(|e| e["name"] == "Setup1")
        .expect("setup");
    setup["setup"]["part_in_spindle"]["stations"][0]["tool"] = "NoSuchTool".into();
    let why = project::open(&new_world(), &file.to_string())
        .expect_err("missing tool must be refused")
        .to_string();
    assert!(
        why.contains("Setup1") && why.contains("NoSuchTool"),
        "{why}"
    );
}

#[test]
fn loading_refuses_spindle_mode_on_a_lathe_including_setup_overrides() {
    let original = saved_mode("machine", false);
    for own_machine in [false, true] {
        let mut file = original.clone();
        if own_machine {
            let mut own = file["machine"].clone();
            own["machine"]["kind"] = "lathe".into();
            let setup = file["entities"]
                .as_array_mut()
                .expect("entities")
                .iter_mut()
                .find(|e| e["name"] == "Setup1")
                .expect("setup");
            setup["setup"]["machine"] = own;
        } else {
            file["machine"]["machine"]["kind"] = "lathe".into();
        }
        let why = project::open(&new_world(), &file.to_string())
            .expect_err("lathe mode must be refused")
            .to_string();
        assert!(
            why.contains("Setup1") && why.contains("mill") && why.contains("lathe"),
            "{why}"
        );
    }
}

fn spindle_setup() -> (World, History) {
    let (world, mut h) = mill_bar();
    h.execute(
        &world,
        SetPartInSpindle::new(&world, "Setup1", Some(holding())).expect("mode on"),
    );
    (world, h)
}

fn spindle_setup_and_mill_face() -> (World, History) {
    let (world, mut h) = spindle_setup();
    h.execute(
        &world,
        CreateSetup::new(&world, Some("Setup2"), None).expect("ordinary mill setup"),
    );
    let tool_name = "EM-0400-2FL";
    let tool = catalog().into_iter().find(|(name, _)| *name == tool_name).expect("end mill").1;
    h.execute(&world, AddTool::new(&world, tool_name, tool).expect("add end mill"));
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(15.5),
        top_z: None,
        stepdown: None,
        feed: 150.0,
        plunge_feed: 80.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, create(&world, "P1", tool_name, params).expect("mill face"));
    (world, h)
}

#[test]
fn moving_milling_into_a_spindle_setup_is_refused_by_name() {
    let (world, _h) = spindle_setup_and_mill_face();
    for target in [Some("Setup1"), None] {
        let why = SetOperationSetup::new(&world, "P1", target)
            .err()
            .expect("milling cannot move into the spindle setup")
            .to_string();
        assert!(why.contains("milling work") && why.contains("setup 'Setup1'"), "{why}");
    }
}

#[test]
fn posting_family_refuses_milling_in_a_spindle_setup_by_name() {
    let (world, mut h) = spindle_setup_and_mill_face();
    h.execute(&world, GenerateOperation::new(&world, "P1").expect("generate mill face"));
    let entity = model::find_by_name(&world, "P1").expect("face operation");
    let mut op = model::operation_of(&world, &entity).expect("face definition");
    // Seed a fresh cache under an invalid setup so the stream gate reaches the family check.
    op.setup = Some("Setup1".into());
    op.stamp = camcraft_app::operation::op_stamp(&world, &op, "P1");
    entity.entity_view(&world).set(op);

    let why = posting::op_streams(&world).expect_err("the stream must refuse the milling family");
    assert!(
        why.starts_with("P1:") && why.contains("milling work") && why.contains("setup 'Setup1'")
            && why.contains("part-in-spindle mode"),
        "{why}"
    );
}

fn with_drill_station() -> (World, History) {
    let (world, mut h) = spindle_setup();
    h.execute(
        &world,
        SetTableStation::put(&world, "Setup1", station(DRILL, 2)).expect("station"),
    );
    (world, h)
}

fn reopen(world: &World) -> World {
    let text = project::save_text(world).expect("save after edit");
    let back = new_world();
    project::open(&back, &text).expect("reopen after edit");
    back
}

#[test]
fn delete_tool_refuses_a_tool_named_by_a_table_station() {
    let (world, mut h) = with_drill_station();
    let why = DeleteTool::new(&world, DRILL)
        .err()
        .expect("the table station keeps the drill in use")
        .to_string();
    assert!(why.contains("Setup1") && why.contains(DRILL), "{why}");
    assert!(model::find_by_name(&reopen(&world), DRILL).is_some());

    h.execute(
        &world,
        SetTableStation::remove(&world, "Setup1", DRILL).expect("remove reference"),
    );
    h.execute(
        &world,
        DeleteTool::new(&world, DRILL).expect("delete unreferenced drill"),
    );
    assert!(model::find_by_name(&reopen(&world), DRILL).is_none());
}

#[test]
fn delete_entity_refuses_a_tool_named_by_a_table_station() {
    let (world, mut h) = with_drill_station();
    let why = DeleteEntity::new(&world, DRILL)
        .err()
        .expect("generic deletion must keep the station's tool")
        .to_string();
    assert!(why.contains("Setup1") && why.contains(DRILL), "{why}");
    assert!(model::find_by_name(&reopen(&world), DRILL).is_some());

    h.execute(
        &world,
        SetTableStation::remove(&world, "Setup1", DRILL).expect("remove reference"),
    );
    h.execute(
        &world,
        DeleteEntity::new(&world, DRILL).expect("delete unreferenced drill"),
    );
    assert!(model::find_by_name(&reopen(&world), DRILL).is_none());
}

fn lathe() -> Machine {
    Machine {
        model: "TestBench lathe".into(),
        kind: Some("lathe".into()),
        ..Default::default()
    }
}

fn assert_lathe_mount_refused(why: camcraft_app::commands::CommandError) {
    let why = why.to_string();
    assert!(
        why.contains("Setup1") && why.contains("mill") && why.contains("lathe"),
        "{why}"
    );
}

#[test]
fn spindle_setup_refuses_a_lathe_override() {
    let (world, _h) = spindle_setup();
    let next = Some(("lathe.mch".into(), Some(lathe())));
    let why = SetSetupMachine::new(&world, "Setup1", next)
        .expect_err("lathe override must be refused");
    assert_lathe_mount_refused(why);
    reopen(&world);
}

#[test]
fn spindle_setup_cannot_clear_its_mill_override_to_follow_a_lathe() {
    let (world, mut h) = spindle_setup();
    let mount = camcraft_app::machine::document_of(&world);
    h.execute(
        &world,
        SetSetupMachine::new(&world, "Setup1", Some(mount)).expect("mount a mill on Setup1"),
    );
    h.execute(
        &world,
        LoadMachine::new(&world, "lathe.mch".into(), Some(lathe()))
            .expect("the setup keeps its own mill when the document mounts a lathe"),
    );
    let why = SetSetupMachine::new(&world, "Setup1", None)
        .expect_err("following the document lathe must be refused");
    assert_lathe_mount_refused(why);
    reopen(&world);
}

#[test]
fn document_refuses_a_lathe_if_an_inactive_spindle_setup_follows_it() {
    let (world, mut h) = spindle_setup();
    h.execute(
        &world,
        CreateSetup::new(&world, Some("OtherSetup"), None).expect("second setup"),
    );
    assert_eq!(camcraft_app::setup::active(&world).as_deref(), Some("OtherSetup"));
    let why = LoadMachine::new(&world, "lathe.mch".into(), Some(lathe()))
        .expect_err("all document followers must be checked");
    assert_lathe_mount_refused(why);
    reopen(&world);
}

#[test]
fn renaming_a_station_tool_moves_the_station_and_the_file_reopens() {
    const NEW: &str = "TableDrill";
    let station_tools = |w: &World| -> Vec<String> {
        let mode = part_in_spindle::of(w, Some("Setup1")).expect("mode stated");
        mode.stations.into_iter().map(|s| s.tool).collect()
    };
    let (world, mut h) = with_drill_station();
    h.execute(&world, RenameTool::new(&world, DRILL, NEW).expect("rename the station's tool"));
    assert_eq!(station_tools(&world), [NEW], "the station follows its tool");

    // Save and load: the loader refuses a station that names no tool.
    let back = reopen(&world);
    assert_eq!(station_tools(&back), [NEW]);
    assert!(model::find_by_name(&back, NEW).is_some() && model::find_by_name(&back, DRILL).is_none());

    assert!(h.undo(&world), "one undo step");
    assert_eq!(station_tools(&world), [DRILL], "undo restores the station's tool name");
    assert_eq!(station_tools(&reopen(&world)), [DRILL]);
    assert!(h.redo(&world), "one redo step");
    assert_eq!(station_tools(&reopen(&world)), [NEW]);
}
