//! #9636: the page of an operation, a copy and the Tool Library window know which feed
//! nobody gave. Structural only: parameters, no golden PNG.
//! Provenance: our own shell harness tests over the app's feed rule.

use camcraft_app::commands::ImportMode;
use serde_json::json;

use super::operation_seed_parity::mcp_allowed;
use super::*;

type Shell = Harness<'static, ShellUi>;

fn op_of(h: &Shell, name: &str) -> OpParams {
    let st = &h.state().state;
    let entity = model::find_by_name(&st.world, name).expect("the operation by name");
    model::operation_of(&st.world, &entity).expect("the operation").params.clone()
}

/// The page of an operation in brass, over two tools and back; a typed feed; a copy; and a
/// library file through the Tool Library window. The page shows what the command then gives.
#[test]
fn the_page_a_copy_and_the_library_window_know_which_feed_nobody_gave() {
    let mut h = Harness::builder().with_size(egui::Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank());
    h.run();
    let row = |material: &str, feed: f64| json!({ "material": material, "rpm": 2000.0, "feed": feed });
    for (name, feed, steel) in [("MILL", 400.0, 150.0), ("MILL 2", 60.0, 90.0), ("MILL 3", 500.0, 70.0)] {
        mcp_allowed(&mut h, "add_tool", json!({ "catalog": "EM-1000-4FL", "name": name }));
        mcp_allowed(&mut h, "edit_tool", json!({ "name": name, "patch": { "rpm": 4000.0, "feed": feed, "cutting_data": [row("unknown", feed), row("mild_steel", steel)] } }));
    }
    mcp_allowed(&mut h, "set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    mcp_allowed(&mut h, "set_stock_material", json!({ "material": "mild_steel" }));
    mcp_allowed(&mut h, "face_to_size", json!({ "name": "FACE", "tool": "MILL", "top_z": 20.0, "final_z": 19.0, "stepdown": 0.5, "stepover": 6.0 }));
    mcp_allowed(&mut h, "set_stock_material", json!({ "material": "brass" }));
    let of = |p: &OpParams| match p {
        OpParams::Face { feed, plunge_feed, .. } => (*feed, *plunge_feed),
        other => panic!("a Face: {other:?}"),
    };
    let open = |h: &mut Shell| {
        let state = &mut h.state_mut().state;
        state.pending.push_back(CommandKind::Select(Some("FACE".into())));
        state.ui_target = UiTarget::Operation("FACE".into());
        h.run_steps(3);
    };
    assert_eq!(of(&op_of(&h, "FACE")), (400.0, 100.0));
    open(&mut h);
    let state = &mut h.state_mut().state;
    for (tool, want) in [("MILL 2", (60.0, 15.0)), ("MILL 3", (500.0, 125.0)), ("MILL", (400.0, 100.0)), ("MILL 2", (60.0, 15.0))] {
        state.put_tool_in_draft(tool);
        assert_eq!(of(&state.op_ui.params), want, "the page with {tool}");
    }
    // The page goes in as one edit: the feed is still one that nobody gave.
    let (params, open) = state.op_ui.to_store();
    let edit = camcraft_app::commands::PageEdit { tool: Some("MILL 2".into()), params: Some(params), open: Some(open), ..Default::default() };
    state.pending.push_back(CommandKind::EditOperationPage { name: "FACE".into(), edit: Box::new(edit), count: 1, draft: Box::new(state.op_ui.clone()) });
    h.run_steps(3);
    assert_eq!(of(&op_of(&h, "FACE")), (60.0, 15.0));
    mcp_allowed(&mut h, "set_stock_material", json!({ "material": "mild_steel" }));
    assert_eq!(of(&op_of(&h, "FACE")), (90.0, 22.0));

    // A copy of it follows; a copy of a given feed, the same number, does not.
    for (given, want) in [(false, (30.0, 7.0)), (true, (90.0, 7.0))] {
        if given {
            mcp_allowed(&mut h, "edit_operation", json!({ "name": "FACE", "params": { "feed": 90.0 } }));
        }
        let before = op_names(&h);
        h.state_mut().state.copy_operation("FACE");
        h.state_mut().state.paste_operation();
        h.run_steps(3);
        let copy = op_names(&h).into_iter().find(|n| !before.contains(n)).expect("the copy");
        assert_eq!(of(&op_of(&h, &copy)), (90.0, 22.0));
        mcp_allowed(&mut h, "edit_tool", json!({ "name": "MILL 2", "patch": { "cutting_data": [row("unknown", 60.0), row("mild_steel", 30.0)] } }));
        assert_eq!(of(&op_of(&h, &copy)), want, "given: {given}");
        mcp_allowed(&mut h, "undo", json!({}));
    }

    // The window imports a file with the two modes that change a tool of the document.
    let dir = std::env::temp_dir().join(format!("camcraft-ui-9636-lib-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join("lib.camtools");
    mcp_allowed(&mut h, "face_to_size", json!({ "name": "LIB", "tool": "MILL", "top_z": 20.0, "final_z": 19.0, "stepdown": 0.5, "stepover": 6.0 }));
    mcp_allowed(&mut h, "edit_tool", json!({ "name": "MILL", "patch": { "cutting_data": [row("unknown", 400.0), row("mild_steel", 40.0)] } }));
    mcp_allowed(&mut h, "export_tool_library", json!({ "path": file.display().to_string() }));
    mcp_allowed(&mut h, "undo", json!({}));
    let was = of(&op_of(&h, "LIB"));
    assert_eq!(was, (150.0, 37.0));
    for mode in [ImportMode::Update, ImportMode::Replace] {
        let state = &mut h.state_mut().state;
        state.tool_import_mode = mode;
        state.import_tool_library_from(&file);
        assert_eq!(of(&op_of(&h, "LIB")), (40.0, 10.0), "{mode:?}");
        mcp_allowed(&mut h, "undo", json!({}));
        assert_eq!(of(&op_of(&h, "LIB")), was, "{mode:?}: undo");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A copy that is pasted after the material changed. The feed that nobody gave is that of the
/// tool there; a given one is the number of the copy, and it is given there too.
#[test]
fn a_copy_that_lands_in_another_material_remembers_which_feed_nobody_gave() {
    let mut h = Harness::builder().with_size(egui::Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank());
    h.run();
    let row = |material: &str, rpm: f64, feed: f64| json!({ "material": material, "rpm": rpm, "feed": feed });
    let rows = |steel: f64| json!({ "name": "MILL", "patch": { "rpm": 4000.0, "feed": 400.0, "cutting_data": [row("unknown", 4000.0, 400.0), row("mild_steel", 2000.0, steel)] } });
    mcp_allowed(&mut h, "add_tool", json!({ "catalog": "EM-1000-4FL", "name": "MILL" }));
    mcp_allowed(&mut h, "edit_tool", rows(150.0));
    mcp_allowed(&mut h, "set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    let mut job = json!({ "name": "OPEN", "tool": "MILL", "top_z": 20.0, "final_z": 19.0, "stepdown": 0.5, "stepover": 6.0 });
    mcp_allowed(&mut h, "face_to_size", job.clone());
    (job["name"], job["feed"]) = (json!("GIVEN"), json!(390.0));
    mcp_allowed(&mut h, "face_to_size", job);
    let feed = |h: &Shell, name: &str| match op_of(h, name) {
        OpParams::Face { feed, .. } => feed,
        other => panic!("a Face: {other:?}"),
    };
    for (from, want, edited) in [("OPEN", 150.0, 90.0), ("GIVEN", 390.0, 390.0)] {
        h.state_mut().state.copy_operation(from);
        mcp_allowed(&mut h, "set_stock_material", json!({ "material": "mild_steel" }));
        let before = op_names(&h);
        h.state_mut().state.paste_operation();
        h.run_steps(3);
        let copy = op_names(&h).into_iter().find(|n| !before.contains(n)).expect("the copy");
        assert_eq!(feed(&h, &copy), want, "{from}: in mild steel");
        mcp_allowed(&mut h, "edit_tool", rows(90.0));
        assert_eq!(feed(&h, &copy), edited, "{from}: after the edit");
        mcp_allowed(&mut h, "undo", json!({}));
        mcp_allowed(&mut h, "undo", json!({}));
        mcp_allowed(&mut h, "undo", json!({}));
    }
    // The other way: copied in mild steel, pasted where the general numbers of the tool run.
    mcp_allowed(&mut h, "set_stock_material", json!({ "material": "mild_steel" }));
    let new = json!({ "name": "NEW", "tool": "MILL", "top_z": 20.0, "final_z": 19.0, "stepdown": 0.5, "stepover": 6.0 });
    mcp_allowed(&mut h, "face_to_size", new);
    // OPEN went from F1200 to F150 with the material under the rule of before, and stays there.
    for (from, stands, lands, want) in [("NEW", 150.0, 400.0, 380.0), ("OPEN", 150.0, 150.0, 150.0), ("GIVEN", 390.0, 390.0, 390.0)] {
        assert_eq!(feed(&h, from), stands);
        h.state_mut().state.copy_operation(from);
        mcp_allowed(&mut h, "set_stock_material", json!({ "material": "brass" }));
        let before = op_names(&h);
        h.state_mut().state.paste_operation();
        h.run_steps(3);
        let copy = op_names(&h).into_iter().find(|n| !before.contains(n)).expect("the copy");
        assert_eq!(feed(&h, &copy), lands, "{from}: the feed of the tool there, at most the stored one");
        mcp_allowed(&mut h, "edit_tool", json!({ "name": "MILL", "patch": { "cutting_data": [row("unknown", 4000.0, 380.0), row("mild_steel", 2000.0, 150.0)] } }));
        assert_eq!(feed(&h, &copy), want, "{from}: after the edit");
        mcp_allowed(&mut h, "undo", json!({}));
        mcp_allowed(&mut h, "undo", json!({}));
        mcp_allowed(&mut h, "undo", json!({}));
    }
}

fn op_names(h: &Shell) -> Vec<String> {
    let world = &h.state().state.world;
    camcraft_app::model::named_entities(world).into_iter().filter(|(_, e)| camcraft_app::model::operation_of(world, e).is_some()).map(|(n, _)| n).collect()
}

/// The page of an open feed on MILL (F400), with MILL 3 (F700) and MILL 2 (steel F100) beside it.
fn on_the_page() -> Shell {
    let mut h = Harness::builder().with_size(egui::Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank());
    h.run();
    for (name, feed, steel) in [("MILL", 400.0, None), ("MILL 2", 400.0, Some(100.0)), ("MILL 3", 700.0, None)] {
        mcp_allowed(&mut h, "add_tool", json!({ "catalog": "EM-1000-4FL", "name": name }));
        let mut patch = json!({ "rpm": 4000.0, "feed": feed });
        if let Some(steel) = steel {
            patch["cutting_data"] = json!([{ "material": "unknown", "rpm": 4000.0, "feed": feed }, { "material": "mild_steel", "rpm": 4000.0, "feed": steel }]);
        }
        mcp_allowed(&mut h, "edit_tool", json!({ "name": name, "patch": patch }));
    }
    mcp_allowed(&mut h, "set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    mcp_allowed(&mut h, "set_stock_material", json!({ "material": "mild_steel" }));
    mcp_allowed(&mut h, "face_to_size", json!({ "name": "FACE", "tool": "MILL", "top_z": 20.0, "final_z": 19.0, "stepdown": 0.5, "stepover": 6.0 }));
    let state = &mut h.state_mut().state;
    state.pending.push_back(CommandKind::Select(Some("FACE".into())));
    state.ui_target = UiTarget::Operation("FACE".into());
    h.run_steps(3);
    assert_eq!((h.state().state.op_ui.name.as_str(), shown(&h)), ("FACE", (400.0, 100.0)));
    assert!(!h.state().state.has_page_edits(), "the running feeds are no edit");
    h
}

fn pair_of(p: &OpParams) -> (f64, f64) {
    camcraft_app::open_feeds::pair(p).expect("the feeds")
}

fn shown(h: &Shell) -> (f64, f64) {
    pair_of(&h.state().state.op_ui.params)
}

/// The stored feeds, and the feeds that nobody gave.
fn stored(h: &Shell, name: &str) -> ((f64, f64), (bool, bool)) {
    let w = &h.state().state.world;
    let e = model::find_by_name(w, name).expect("the operation");
    let open = camcraft_app::open_feeds::of(w, &e);
    (pair_of(&model::stored_operation_of(w, &e).expect("the operation").params), (open.feed, open.plunge_feed))
}

fn type_feeds(h: &mut Shell, typed: (f64, f64)) {
    camcraft_app::open_feeds::put(&mut h.state_mut().state.op_ui.params, typed);
}

fn apply(h: &mut Shell) {
    assert!(h.state_mut().state.apply_open_page(""), "{}", h.state().state.status);
    h.run_steps(3);
    assert!(!h.state().state.has_page_edits());
}

/// Two tools on one page, one after the other: the stored number goes the way of each one.
#[test]
fn two_tools_on_one_page_leave_the_number_of_before() {
    let mut h = on_the_page();
    for (tool, want) in [("MILL 2", 100.0), ("MILL 3", 100.0)] {
        h.state_mut().state.put_tool_in_draft(tool);
        assert_eq!(shown(&h).0, want, "{tool}");
    }
    apply(&mut h);
    // The row of MILL 2 gave F100, as it does without this rule; MILL 3 has no row.
    assert_eq!((stored(&h, "FACE"), pair_of(&op_of(&h, "FACE"))), (((100.0, 300.0), (true, true)), (100.0, 25.0)));
}

/// A number that the user types is given, also the one that ran before the tool was changed.
#[test]
fn a_typed_feed_is_given_and_stays() {
    let mut h = on_the_page();
    h.state_mut().state.put_tool_in_draft("MILL 3");
    assert_eq!(shown(&h), (700.0, 175.0));
    type_feeds(&mut h, (400.0, 100.0));
    apply(&mut h);
    assert_eq!(stored(&h, "FACE"), ((400.0, 100.0), (false, false)));
    for feed in [900.0, 50.0] {
        mcp_allowed(&mut h, "edit_tool", json!({ "name": "MILL 3", "patch": { "feed": feed } }));
        assert_eq!(pair_of(&op_of(&h, "FACE")), (400.0, 100.0), "a typed feed is never raised or lowered by the tool");
        h.run_steps(3);
        assert_eq!(shown(&h), (400.0, 100.0));
    }
}

/// The number that is shown, typed again in its field: it is given then. The plunge feed is not.
#[test]
fn the_shown_number_typed_again_is_given() {
    let mut h = on_the_page();
    let at = |h: &mut Shell| match &h.state_mut().state.op_ui.params {
        OpParams::Face { feed, .. } => std::ptr::from_ref(feed).addr(),
        other => panic!("a Face: {other:?}"),
    };
    let place = at(&mut h);
    h.state_mut().state.op_ui.give_feed_at(place, 400.0);
    assert!(h.state().state.has_page_edits());
    apply(&mut h);
    assert_eq!(stored(&h, "FACE"), ((400.0, 300.0), (false, true)));
    mcp_allowed(&mut h, "edit_tool", json!({ "name": "MILL", "patch": { "feed": 200.0 } }));
    h.run_steps(3);
    assert_eq!((pair_of(&op_of(&h, "FACE")), shown(&h)), ((400.0, 50.0), (400.0, 50.0)));
    mcp_allowed(&mut h, "undo", json!({}));
    mcp_allowed(&mut h, "undo", json!({}));
    assert_eq!(stored(&h, "FACE"), ((1200.0, 300.0), (true, true)));
}

/// An agent gives the feeds under an open page that has another tool: they are not lost.
#[test]
fn an_open_page_does_not_take_back_the_feeds_that_an_agent_gave() {
    let mut h = on_the_page();
    h.state_mut().state.put_tool_in_draft("MILL 3");
    mcp_allowed(&mut h, "edit_operation", json!({ "name": "FACE", "params": { "feed": 200.0, "plunge_feed": 50.0 } }));
    h.state_mut().state.doc_version += 1;
    h.run_steps(3);
    assert_eq!(shown(&h), (200.0, 50.0));
    apply(&mut h);
    assert_eq!(stored(&h, "FACE"), ((200.0, 50.0), (false, false)));
}

/// The feed that another tool brought is the one that an agent then gives: it is given, and the
/// page has no edit left that takes it back.
#[test]
fn a_mark_of_the_draft_does_not_come_back_over_a_given_feed() {
    let mut h = on_the_page();
    h.state_mut().state.put_tool_in_draft("MILL 2");
    h.state_mut().state.put_tool_in_draft("MILL");
    assert_eq!(shown(&h).0, 100.0, "the row of MILL 2");
    mcp_allowed(&mut h, "edit_operation", json!({ "name": "FACE", "params": { "feed": 100.0 } }));
    h.state_mut().state.doc_version += 1;
    h.run_steps(3);
    apply(&mut h);
    assert_eq!(stored(&h, "FACE"), ((100.0, 300.0), (false, true)));
    mcp_allowed(&mut h, "edit_tool", json!({ "name": "MILL", "patch": { "feed": 60.0 } }));
    assert_eq!(pair_of(&op_of(&h, "FACE")), (100.0, 15.0));
}

/// Duplicate and the clipboard: each copy has the marks of its own operation. A tool that is
/// deleted under the operation leaves the stored number.
#[test]
fn a_duplicate_has_its_own_marks_and_a_deleted_tool_leaves_the_stored_feed() {
    let mut h = on_the_page();
    mcp_allowed(&mut h, "face_to_size", json!({ "name": "GIVEN", "tool": "MILL", "top_z": 20.0, "final_z": 19.0, "stepdown": 0.5, "stepover": 6.0, "feed": 75.0, "plunge_feed": 20.0 }));
    h.state_mut().state.copy_operation("FACE");
    let before = op_names(&h);
    let ctx = h.ctx.clone();
    crate::egui_app::tree_menu::act(&ctx, &mut h.state_mut().state, &TreeMenuTarget::Operation("GIVEN".into()), crate::egui_app::tree_menu::MENU_DUPLICATE);
    h.run_steps(3);
    let copy = op_names(&h).into_iter().find(|n| !before.contains(n)).expect("the duplicate");
    mcp_allowed(&mut h, "edit_tool", json!({ "name": "MILL", "patch": { "feed": 800.0 } }));
    assert_eq!(stored(&h, &copy), ((75.0, 20.0), (false, false)));
    assert_eq!(pair_of(&op_of(&h, "FACE")), (800.0, 200.0));

    let state = &mut h.state_mut().state;
    let delete = camcraft_app::commands::DeleteTool::new(&state.world, "MILL").expect("delete");
    state.history.execute(&state.world, delete);
    assert_eq!((stored(&h, "FACE").0, pair_of(&op_of(&h, "FACE"))), ((1200.0, 300.0), (1200.0, 300.0)), "no tool: the number of before, and nothing generates");
    mcp_allowed(&mut h, "set_tool", json!({ "operation": "FACE", "tool": "MILL 2" }));
    assert_eq!((stored(&h, "FACE").0.0, pair_of(&op_of(&h, "FACE")).0), (100.0, 100.0));
}
