//! #8281 round 3: the drain's one before/after check names every
//! anchored origin a command carries with the stock, whatever path wrote
//! the stock (Fit stock, an XY-only face to size, a part alignment, a part
//! move of a cylinder stock, an undo). Each pin moves the origin and asks
//! the status line for its posted word. Round 4: the frame's batch (the
//! Stock page's Fit is two queued commands) and an agent's calls through
//! the window's MCP host are watched too. Round 5: the origin notice keeps
//! the words after the next agent call writes the status over. Round 6:
//! a command that carries two origins names both in the notice.
//! Provenance: our own tests over our own page logic; no vendor material.

use camcraft_app::model;
use camcraft_app::stock::StockShape;

use crate::interact;
use crate::state::{CommandKind, State};
use crate::wcs_anchor_z::place_cell;

const SW: usize = 6;

fn origin(state: &State) -> [f64; 3] {
    let e = model::find_by_name(&state.world, "G54").expect("the placed WCS");
    let loc = model::transform_of(&state.world, &e).expect("its location");
    [loc.pos.x, loc.pos.y, loc.pos.z]
}

fn settle(state: &mut State) {
    state.drain_actions();
    state.sync_setup_ui();
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(p, q)| (p - q).abs() < 1e-6)
}

/// G54 on the SW top cell of the active stock.
fn anchor_sw_top(st: &mut State) -> [f64; 3] {
    st.wcs_ui.anchor_z = 2;
    let corner = interact::anchor_points(st)[SW].0;
    place_cell(st, SW, corner);
    settle(st);
    assert!(camcraft_app::wcs_stock_anchor::of_setup(&st.world, None).is_some(), "anchored: {}", st.status);
    corner
}

/// A 60 x 40 x 30 block in a 64 x 44 x 34 box, G54 on its SW top cell.
fn one_part(shape: StockShape, pos: [f64; 3]) -> State {
    let mut st = State::new();
    let block = camcraft_app::geometry::cube(camcraft_app::geometry::Point3::ZERO, camcraft_app::geometry::Point3::new(60.0, 40.0, 30.0));
    st.history.execute(&st.world, camcraft_app::commands::ImportModel::from_mesh("Block", block));
    st.pending.push_back(CommandKind::SetStock { shape, pos, yaw_deg: 0.0 });
    settle(&mut st);
    anchor_sw_top(&mut st);
    st
}

fn boxed() -> State {
    one_part(StockShape::Box { dx: 64.0, dy: 44.0, dz: 34.0 }, [30.0, 20.0, -2.0])
}

/// P1: the Stock page's Fit stock (margin 5) grows the 2 mm box by 3 mm
/// on each side, so G54 moves 3 mm in X, Y and Z; the status names it,
/// and the undo that takes it back names it too.
#[test]
fn fit_stock_names_the_origin_it_carried() {
    let mut st = boxed();
    let was = origin(&st);
    st.pending.push_back(CommandKind::StockFit { margin: 5.0, shape: 0 });
    settle(&mut st);
    assert!(near(origin(&st), [was[0] - 3.0, was[1] - 3.0, was[2] + 3.0]), "{:?} -> {:?}: {}", was, origin(&st), st.status);
    assert!(st.status.starts_with("stock fitted"), "{}", st.status);
    assert!(st.status.contains("G54 moved with the stock from X-2.000 Y-2.000 Z32.000 to X-5.000 Y-5.000 Z35.000"), "{}", st.status);
    st.pending.push_back(CommandKind::Undo);
    settle(&mut st);
    assert!(near(origin(&st), was), "{}", st.status);
    assert!(st.status.contains("G54 moved with the stock"), "the undo names it: {}", st.status);
}

/// P3: a face to size that only widens the box (top and height as they
/// are) moves G54 5 mm in X, holds program Z, and the status names it.
#[test]
fn an_xy_only_face_to_size_names_the_origin_it_carried() {
    let mut st = State::new();
    st.pending.push_back(CommandKind::SetStock { shape: StockShape::Box { dx: 40.0, dy: 30.0, dz: 20.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    settle(&mut st);
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    st.history.execute(&st.world, camcraft_app::commands::AddTool::new(&st.world, "EM-1000-4FL", t).expect("add tool"));
    let corner = anchor_sw_top(&mut st);
    let spec = camcraft_app::commands::FaceToSizeSpec::new(
        Some("FTS".into()), "EM-1000-4FL".into(), Some([50.0, 30.0, 20.0]), 0.0, -1.0, 0.5, 6.0, true, 900.0, 250.0,
    );
    st.pending.push_back(CommandKind::FaceToSize(spec));
    settle(&mut st);
    assert!(near(origin(&st), [corner[0] - 5.0, corner[1], corner[2]]), "{corner:?} -> {:?}: {}", origin(&st), st.status);
    assert!(st.status.starts_with("FTS: faces"), "{}", st.status);
    assert!(st.status.contains("G54 moved with the stock"), "{}", st.status);
    assert!(!st.status.contains("kept where it is"), "nothing held: {}", st.status);
}

/// The Model page's Apply alignment (`AlignModelToZPlane` over a
/// `MoveModel`) carries the stock and G54; the status names it.
#[test]
fn a_model_alignment_names_the_origin_it_carried() {
    let mut st = boxed();
    let was = origin(&st);
    let e = model::find_by_name(&st.world, "Block").expect("Block");
    let features = model::features_of(&st.world, &e).expect("features");
    let side = features
        .faces
        .iter()
        .find(|f| f.kind == camcraft_app::geometry::feature::FaceKind::Planar && f.normal[0] > 0.999)
        .map(|f| f.id)
        .expect("the +X side");
    let pick = camcraft_app::operation::GeoSel { entity: "Block".into(), feature: camcraft_app::operation::FeatureSel::Face(side) };
    let lay = camcraft_app::pick::ModelLay { dir: camcraft_app::pick::FaceDir::Down, place: true };
    st.pending.push_back(CommandKind::AlignModelToZ { model: "Block".into(), picks: vec![pick], lay });
    settle(&mut st);
    assert!(!near(origin(&st), was), "the alignment carried G54 (precondition): {}", st.status);
    assert!(st.status.contains("G54 moved with the stock"), "{}", st.status);
}

/// NIT 2: a part move that carries a cylinder stock calls a corner anchor
/// the corner of the cylinder's bounds, as the Stock page does.
#[test]
fn a_part_move_of_a_cylinder_stock_says_bounds() {
    let mut st = one_part(StockShape::Cylinder { diameter: 80.0, height: 34.0 }, [30.0, 20.0, -2.0]);
    let was = origin(&st);
    st.pending.push_back(CommandKind::MoveModel { name: "Block".into(), pos: [10.0, 0.0, 0.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    settle(&mut st);
    assert!(near(origin(&st), [was[0] + 10.0, was[1], was[2]]), "{}", st.status);
    assert!(st.status.contains("G54 moved with the stock") && st.status.contains("(the corner of the cylinder's bounds)"), "{}", st.status);
}

/// A re-import that lands from the import worker (outside the command
/// queue) and rewrites a from-model stock names the origin it carried.
#[test]
fn a_worker_reimport_names_the_origin_it_carried() {
    let cube = |x: f64| camcraft_app::geometry::cube(camcraft_app::geometry::Point3::ZERO, camcraft_app::geometry::Point3::new(x, 30.0, 10.0));
    let mut st = State::new();
    st.land_import_for_test("part.stl".into(), camcraft_app::commands::ImportModel::from_mesh("part", cube(50.0)));
    let stock = camcraft_app::commands::SetStock::new(&st.world, StockShape::FromModel { source: "part".into() }, Default::default());
    st.history.execute(&st.world, stock.expect("stock from part"));
    let at = camcraft_app::commands::SetWcsOrigin::on_stock_point(&st.world, None, [2, 2, 2], camcraft_app::geometry::IDENTITY_Q);
    st.history.execute(&st.world, at.expect("max corner"));
    let was = origin(&st);
    st.land_import_for_test("part.stl".into(), camcraft_app::commands::ImportModel::from_mesh("part", cube(80.0)));
    assert!(st.status.starts_with("updated part"), "{}", st.status);
    assert!(near(origin(&st), [was[0] + 30.0, was[1], was[2]]), "{was:?} -> {:?}: {}", origin(&st), st.status);
    assert!(st.status.contains("G54 moved with the stock"), "{}", st.status);
}

const FROM_10: &str = "G54 moved with the stock from X-10.000 Y-10.000 Z38.000 to X-2.000 Y-2.000 Z32.000";

/// R4 BLOCKER 2 (probe U1): the Stock page's Fit queues the drafted pose
/// and then the fit in one frame. One watch over the frame's batch names
/// G54 once, from where it stood before the click - also when the draft
/// already equals the fit's box, so the fit itself changes nothing.
#[test]
fn a_fit_after_a_draft_names_the_origin_from_before_the_click() {
    let fit = |draft: StockShape, place: [f64; 3]| {
        let mut st = boxed();
        st.pending.push_back(CommandKind::SetStock { shape: StockShape::Box { dx: 80.0, dy: 60.0, dz: 40.0 }, pos: [30.0, 20.0, -2.0], yaw_deg: 0.0 });
        settle(&mut st);
        assert!(near(origin(&st), [-10.0, -10.0, 38.0]), "{}", st.status);
        st.pending.push_back(CommandKind::SetStockPose { shape: draft, pos: place, rot: camcraft_app::geometry::IDENTITY_Q });
        st.pending.push_back(CommandKind::StockFit { margin: 2.0, shape: 0 });
        settle(&mut st);
        assert!(near(origin(&st), [-2.0, -2.0, 32.0]), "{:?}: {}", origin(&st), st.status);
        assert!(st.status.starts_with("stock fitted"), "{}", st.status);
        assert!(st.status.contains(FROM_10), "{}", st.status);
        assert_eq!(st.status.matches("G54 moved").count(), 1, "named once: {}", st.status);
    };
    // The draft already equals the fit's box: the pose carries G54.
    fit(StockShape::Box { dx: 64.0, dy: 44.0, dz: 34.0 }, [30.0, 20.0, -2.0]);
    // The common case: the draft differs from both; "from" is still the
    // point before the click, not the draft's corner.
    fit(StockShape::Box { dx: 70.0, dy: 50.0, dz: 36.0 }, [30.0, 20.0, -2.0]);
}

fn agent(st: &mut State, tx: &std::sync::mpsc::Sender<camcraft_app::mcp::Request>, name: &str, args: serde_json::Value) -> serde_json::Value {
    let line = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
    let (req, rx) = camcraft_app::mcp::Request::pair(line);
    tx.send(req).expect("inbox");
    settle(st);
    let v: serde_json::Value = serde_json::from_str(&rx.try_recv().expect("answered").expect("line")).expect("json");
    assert_eq!(v["result"]["isError"], serde_json::json!(false), "{name}: {v}");
    v["result"]["structuredContent"].clone()
}

/// R4 BLOCKER 1 (probe U5): an agent's set_stock through the window's
/// live MCP host, then its undo: the status line and the answer name G54
/// at each step.
#[test]
fn an_agent_stock_change_and_its_undo_name_the_origin() {
    let mut st = boxed();
    let (tx, inbox) = camcraft_app::mcp::Inbox::channel();
    st.mcp = Some(inbox);
    let out = agent(&mut st, &tx, "set_stock", serde_json::json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 40.0 }, "origin": [30.0, 20.0, -2.0] }));
    assert!(near(origin(&st), [-10.0, -10.0, 38.0]), "{}", st.status);
    assert_eq!(out["origins_moved"], serde_json::json!(["G54"]), "{out}");
    assert!(st.status.starts_with("agent: set_stock; G54 moved with the stock from X-2.000 Y-2.000 Z32.000 to X-10.000"), "{}", st.status);
    let out = agent(&mut st, &tx, "undo", serde_json::json!({}));
    assert!(near(origin(&st), [-2.0, -2.0, 32.0]), "{}", st.status);
    assert_eq!(out["origins_moved"], serde_json::json!(["G54"]), "{out}");
    assert!(st.status.starts_with("agent: undo; ") && st.status.contains(FROM_10), "{}", st.status);
}

/// R4 BLOCKER 1 (probe U6): an agent's turn_part re-fits the setup's
/// stock and carries G54 44 mm in X; the status line and the answer say so.
#[test]
fn an_agent_part_turn_names_the_origin_it_carried() {
    let mut st = boxed();
    st.history.execute(&st.world, camcraft_app::commands::CreateSetup::new(&st.world, None, None).expect("Setup1"));
    let corner = camcraft_app::commands::SetWcsOrigin::on_stock_point(&st.world, Some("Setup1"), [0, 0, 2], camcraft_app::geometry::IDENTITY_Q);
    st.history.execute(&st.world, corner.expect("corner"));
    let (tx, inbox) = camcraft_app::mcp::Inbox::channel();
    st.mcp = Some(inbox);
    let was = origin(&st);
    let out = agent(&mut st, &tx, "turn_part", serde_json::json!({ "setup": "Setup1", "deg": [0.0, 0.0, 90.0] }));
    assert!(!near(origin(&st), was), "the turn carried G54 (precondition): {}", st.status);
    assert_eq!(out["origins_moved"], serde_json::json!(["G54"]), "{out}");
    assert!(st.status.starts_with("agent: turn_part; G54 moved with the stock"), "{}", st.status);
}

/// R5 SHOULD-FIX (probe U7): an agent's set_stock moves G54, and its very
/// next call (a read) writes the status over within a frame. The origin
/// notice keeps the words, whole and on their own (so a long status
/// cannot cut the from and to), until it is closed.
#[test]
fn the_next_agent_call_keeps_the_origin_notice() {
    let mut st = boxed();
    let (tx, inbox) = camcraft_app::mcp::Inbox::channel();
    st.mcp = Some(inbox);
    assert_eq!(st.origin_notice.text(), "", "nothing moved yet");
    agent(&mut st, &tx, "set_stock", serde_json::json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 40.0 }, "origin": [30.0, 20.0, -2.0] }));
    let told = "G54 moved with the stock from X-2.000 Y-2.000 Z32.000 to X-10.000 Y-10.000 Z38.000";
    assert_eq!(st.origin_notice.text(), told);
    agent(&mut st, &tx, "get_job", serde_json::json!({}));
    assert_eq!(*st.status, *"agent: get_job", "the read wrote the status over");
    assert_eq!(st.origin_notice.text(), told, "the notice still names G54 with its from and to");
    let serial = st.origin_notice.serial();
    agent(&mut st, &tx, "undo", serde_json::json!({}));
    assert_eq!(st.origin_notice.text(), FROM_10, "the undo's move replaces it");
    assert_ne!(st.origin_notice.serial(), serial, "a new tell shows again after a close");
}

/// R6 NIT (the pre-review's U4): one part move carries two origins (two
/// setups, each with its own stock made from the part and its own G54 on
/// a corner of it); the status and the notice name both, from and to,
/// joined by "; ".
#[test]
fn a_move_that_carries_two_origins_names_both_in_the_notice() {
    let mut st = State::new();
    let block = camcraft_app::geometry::cube(camcraft_app::geometry::Point3::ZERO, camcraft_app::geometry::Point3::new(50.0, 30.0, 10.0));
    st.history.execute(&st.world, camcraft_app::commands::ImportModel::from_mesh("Block", block));
    let (tx, inbox) = camcraft_app::mcp::Inbox::channel();
    st.mcp = Some(inbox);
    for (setup, point) in [("A", "min"), ("B", "max")] {
        agent(&mut st, &tx, "add_setup", serde_json::json!({ "name": setup }));
        agent(&mut st, &tx, "set_stock", serde_json::json!({ "from_model": "Block" }));
        let placed = agent(&mut st, &tx, "set_wcs", serde_json::json!({ "stock_point": { "x": point, "y": point, "z": "max" } }));
        assert!(placed.get("stock_anchor").is_some(), "{setup} anchored: {placed}");
    }
    st.pending.push_back(CommandKind::MoveModel { name: "Block".into(), pos: [10.0, 0.0, 0.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    settle(&mut st);
    let a = "G54 moved with the stock from X0.000 Y0.000 Z10.000 to X10.000 Y0.000 Z10.000";
    let b = "G54 moved with the stock from X50.000 Y30.000 Z10.000 to X60.000 Y30.000 Z10.000";
    assert_eq!(st.origin_notice.text(), format!("{b}; {a}"), "both origins, B's first (by entity name)");
    assert!(st.status.ends_with(&format!("; {b}; {a}")), "{}", st.status);
}

/// Round 7 BLOCKER 1: the Setups page's "From stock box" (the corner and
/// the centre, `CommandKind::PlaceSetupOrigin`) stores the anchor, so the
/// next stock change carries G54 to the same point of the new box and the
/// status names it.
#[test]
fn the_setups_page_from_stock_box_anchors_the_origin() {
    use camcraft_app::commands::{BoxPoint, OriginAt};
    for (point, before, after) in [
        (BoxPoint::Corner, [-2.0, -2.0, -2.0], [-30.0, -2.0, -2.0]),
        (BoxPoint::Centre, [30.0, 30.0, 15.0], [30.0, 30.0, 23.0]),
    ] {
        let mut st = State::new();
        st.pending.push_back(CommandKind::SetStock { shape: StockShape::Box { dx: 64.0, dy: 64.0, dz: 34.0 }, pos: [30.0, 30.0, -2.0], yaw_deg: 0.0 });
        st.pending.push_back(CommandKind::CreateSetup { name: Some("A".into()), datum_from: None });
        settle(&mut st);
        st.pending.push_back(CommandKind::PlaceSetupOrigin { setup: "A".into(), at: OriginAt::StockBox(point) });
        settle(&mut st);
        assert!(near(origin(&st), before), "{point:?}: {:?}: {}", origin(&st), st.status);
        let anchor = camcraft_app::wcs_stock_anchor::of_setup(&st.world, Some("A")).expect("the page stores the anchor");
        assert_eq!(anchor.cell, point.cell(), "{point:?}");
        st.pending.push_back(CommandKind::SetStock { shape: StockShape::Box { dx: 120.0, dy: 64.0, dz: 50.0 }, pos: [30.0, 30.0, -2.0], yaw_deg: 0.0 });
        settle(&mut st);
        assert!(near(origin(&st), after), "{point:?}: the origin follows: {:?}: {}", origin(&st), st.status);
        assert!(st.status.contains("G54 moved with the stock"), "{point:?}: {}", st.status);
    }
}
