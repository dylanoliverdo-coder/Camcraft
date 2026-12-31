//! #7665 pinning tests: a compass cell's placement follows a later change
//! of the Z level (one undoable step), and an origin placed any other way
//! stays put while the page says a cell click applies the level. #8281: a
//! cell on the stock box also follows a later change of the stock.
//! Provenance: our own tests over our own page logic; no vendor material.

use camcraft_app::model;

use crate::interact;
use crate::state::{CommandKind, State};
use crate::wcs_anchor_z::{follow_z, live_cell, place_cell, z_level_note};

const SW: usize = 6;

fn with_stock() -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 30.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.drain_actions();
    state.sync_setup_ui();
    state
}

fn origin(state: &State) -> [f64; 3] {
    let e = model::find_by_name(&state.world, "G54").expect("the placed WCS");
    let loc = model::transform_of(&state.world, &e).expect("its location");
    [loc.pos.x, loc.pos.y, loc.pos.z]
}

fn cell(state: &State, k: usize) -> [f64; 3] {
    interact::anchor_points(state)[k].0
}

fn settle(state: &mut State) {
    state.drain_actions();
    state.sync_setup_ui();
}

/// The issue's steps: Middle, click SW, then Top: the origin goes to the
/// top SW corner at once, and one undo takes it back to mid-height.
#[test]
fn a_placed_cell_follows_a_new_z_level_in_one_undo_step() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 1;
    let mid = cell(&st, SW);
    place_cell(&mut st, SW, mid);
    settle(&mut st);
    assert_eq!(origin(&st), mid);
    assert_eq!(live_cell(&st), Some(SW));

    st.wcs_ui.anchor_z = 2;
    let top = cell(&st, SW);
    assert!(top[2] > mid[2], "top is above mid-height: {top:?} {mid:?}");
    assert!(follow_z(&mut st), "the SW cell placed the origin, so it follows");
    settle(&mut st);
    assert_eq!(origin(&st), top, "the origin moved to the top level: {}", st.status);
    assert_eq!([st.wcs_ui.x, st.wcs_ui.y, st.wcs_ui.z], top, "the fields follow");
    assert!(z_level_note(&mut st, false).is_none(), "the level shown is the level in use");

    assert!(st.history.undo(&st.world), "one undo step");
    st.sync_setup_ui();
    assert_eq!(origin(&st), mid, "undo returns to mid-height");
}

/// An origin that no cell placed (typed values) does not move on a level
/// change, and the page says that a cell click applies the level.
#[test]
fn a_typed_origin_stays_and_the_page_says_to_click_a_cell() {
    let mut st = with_stock();
    let mid = cell(&st, SW);
    place_cell(&mut st, SW, mid);
    settle(&mut st);
    st.pending.push_back(CommandKind::SetWcs { pos: [1.0, 2.0, 3.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    settle(&mut st);
    assert_eq!(live_cell(&st), None, "the typed origin is not the cell's");

    st.wcs_ui.anchor_z = 2;
    let note = z_level_note(&mut st, true);
    settle(&mut st);
    assert_eq!(origin(&st), [1.0, 2.0, 3.0], "the typed origin stays");
    assert!(note.is_some_and(|n| n.contains("click a cell")), "{note:?}");
}

/// A cell on the stock box does not follow when the page anchors on the
/// other source, and nothing is noted before any origin is placed.
#[test]
fn another_source_or_no_origin_does_not_follow() {
    let mut st = with_stock();
    assert!(z_level_note(&mut st, true).is_none(), "no origin placed: no note");
    assert!(st.pending.is_empty(), "and nothing queued");
    let mid = cell(&st, SW);
    place_cell(&mut st, SW, mid);
    settle(&mut st);
    st.wcs_ui.anchor_source = 1;
    st.wcs_ui.anchor_z = 2;
    assert!(!follow_z(&mut st), "a different source is not the cell's");
    settle(&mut st);
    assert_eq!(origin(&st), mid);
}

/// #8281, the issue's steps in the window state: SW at Top on the stock
/// box, then the Stock page grows the box about its centre. The origin
/// goes to the new corner in the same undo step, and the status line says
/// where it went from and to.
#[test]
fn a_cell_on_the_stock_box_follows_a_new_stock_in_one_undo_step() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 2;
    let corner = cell(&st, SW);
    place_cell(&mut st, SW, corner);
    settle(&mut st);
    assert_eq!(origin(&st), corner);

    st.pending.push_back(CommandKind::SetStock {
        shape: camcraft_app::stock::StockShape::Box { dx: 120.0, dy: 30.0, dz: 50.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    settle(&mut st);
    let grown = cell(&st, SW);
    assert!(grown[0] < corner[0] && grown[2] > corner[2], "the box grew: {grown:?} {corner:?}");
    assert_eq!(origin(&st), grown, "the origin is on the new SW top corner");
    assert!(st.status.contains("G54 moved with the stock"), "{}", st.status);
    assert_eq!(live_cell(&st), Some(SW), "the page's cell is still the origin's");

    assert!(st.history.undo(&st.world), "one undo step");
    st.sync_setup_ui();
    assert_eq!(origin(&st), corner, "undo returns stock and origin");
}

fn grow(st: &mut State, shape: camcraft_app::stock::StockShape) {
    st.pending.push_back(CommandKind::SetStock { shape, pos: [0.0, 0.0, 0.0], yaw_deg: 0.0 });
    settle(st);
}

fn bigger() -> camcraft_app::stock::StockShape {
    camcraft_app::stock::StockShape::Box { dx: 120.0, dy: 30.0, dz: 50.0 }
}

/// B1 (probe P7): the page's turn (a plain `SetWcs` at the same point with
/// new angles) keeps the cell's anchor, so the stock change still moves
/// the origin and the status line says so.
#[test]
fn a_turn_on_the_page_keeps_the_follow() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 2;
    let corner = cell(&st, SW);
    place_cell(&mut st, SW, corner);
    settle(&mut st);
    st.pending.push_back(CommandKind::SetWcs { pos: corner, roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 90.0 });
    settle(&mut st);
    assert_eq!(origin(&st), corner);
    assert_eq!(live_cell(&st), Some(SW), "the turned origin is still on the cell");
    grow(&mut st, bigger());
    assert_eq!(origin(&st), cell(&st, SW), "the origin is on the new SW top corner: {}", st.status);
    assert!(st.status.contains("G54 moved with the stock"), "{}", st.status);
}

/// S5 (probe P8): the status line names the word the post writes (G57
/// here), not the WCS entity's name.
#[test]
fn the_status_names_the_posted_word() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 2;
    let corner = cell(&st, SW);
    place_cell(&mut st, SW, corner);
    settle(&mut st);
    let cmd = camcraft_app::commands::SetSetupWorkOffset::for_context(&st.world, None, Some(3)).expect("G57");
    st.history.execute(&st.world, cmd);
    assert_eq!(camcraft_app::setup::wcs_name(&st.world, None), "G57");
    grow(&mut st, bigger());
    assert!(st.status.contains("G57 moved with the stock"), "{}", st.status);
    assert!(!st.status.contains("G54"), "{}", st.status);
}

/// S2: an anchored origin that something moved off its point stays on a
/// stock change, and the status line says so instead of nothing.
#[test]
fn an_origin_off_its_point_stays_and_the_status_says_so() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 2;
    let corner = cell(&st, SW);
    place_cell(&mut st, SW, corner);
    settle(&mut st);
    let e = model::find_by_name(&st.world, "G54").expect("G54");
    let loc = camcraft_app::schema::Location { pos: camcraft_app::geometry::Point3::new(3.0, 4.0, 5.0), ..Default::default() };
    model::set_transform(&st.world, &e, loc);
    grow(&mut st, bigger());
    assert_eq!(origin(&st), [3.0, 4.0, 5.0], "the moved origin stays");
    assert!(st.status.contains("G54 stayed: moved off its point"), "{}", st.status);
    assert_eq!(live_cell(&st), None, "the page shows no cell for an origin off its point");
}

/// NIT 9: a corner anchor on a new cylinder goes to the corner of its
/// bounds, and the status line says so.
#[test]
fn a_corner_on_a_cylinder_is_named_as_its_bounds() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 2;
    let corner = cell(&st, SW);
    place_cell(&mut st, SW, corner);
    settle(&mut st);
    grow(&mut st, camcraft_app::stock::StockShape::Cylinder { diameter: 60.0, height: 30.0 });
    assert!(st.status.contains("the corner of the cylinder's bounds"), "{}", st.status);
}

/// NIT 8 (mutation O6): a cell placed on the model bounds is not live
/// when a stock anchor placed the origin elsewhere since.
#[test]
fn a_model_bounds_cell_is_not_live_on_a_stock_anchor() {
    let mut st = with_stock();
    let part = camcraft_app::geometry::cube(
        camcraft_app::geometry::Point3::new(-10.0, -10.0, 2.0),
        camcraft_app::geometry::Point3::new(10.0, 10.0, 8.0),
    );
    st.history.execute(&st.world, camcraft_app::commands::ImportModel::from_mesh("Part", part));
    st.wcs_ui.anchor_source = 1;
    settle(&mut st);
    let on_part = cell(&st, SW);
    place_cell(&mut st, SW, on_part);
    settle(&mut st);
    assert_eq!(origin(&st), on_part);
    assert_eq!(live_cell(&st), Some(SW), "the model-bounds cell placed it");
    let cmd = camcraft_app::commands::SetWcsOrigin::on_stock_point(&st.world, None, [0, 0, 2], camcraft_app::geometry::IDENTITY_Q)
        .expect("on the stock corner");
    st.history.execute(&st.world, cmd);
    settle(&mut st);
    assert_ne!(origin(&st), on_part);
    assert_eq!(live_cell(&st), None, "the origin is on the stock, not on the model-bounds cell");
}

/// BLOCKER (pre-review probe U1): a cell on the stock box (SW top), then
/// the Stock page's face to size with "Set the stock to this box" ticked
/// and a box 1 mm taller. The command holds the origin for program Z (its
/// anchor dropped), so the page brackets no cell - the origin is 1 mm
/// under the new SW top - and the status line names the held origin.
#[test]
fn face_to_size_holding_the_origin_brackets_no_cell_and_says_so() {
    let mut st = with_stock();
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    st.history.execute(&st.world, camcraft_app::commands::AddTool::new(&st.world, "EM-1000-4FL", t).expect("add tool"));
    st.wcs_ui.anchor_z = 2;
    let corner = cell(&st, SW);
    place_cell(&mut st, SW, corner);
    settle(&mut st);
    assert_eq!(crate::wcs_anchor_z::bracket_cell(&st), Some(SW));
    st.pending.push_back(CommandKind::FaceToSize(camcraft_app::commands::FaceToSizeSpec::new(
        Some("FTS".into()), "EM-1000-4FL".into(), Some([40.0, 30.0, 22.0]), 1.0, -1.0, 0.5, 6.0, true, 900.0, 250.0,
    )));
    settle(&mut st);
    let b = model::stock_world_aabb(&st.world).expect("stock");
    assert!((b.max.z - corner[2] - 1.0).abs() < 1e-9, "new top 1 mm above: {b:?} status {}", st.status);
    assert_eq!(origin(&st), corner, "origin held");
    assert_eq!(crate::wcs_anchor_z::bracket_cell(&st), None, "no bracket: the origin is 1 mm under the new SW top");
    let held = "G54 kept where it is (program Z holds); click a cell to place it on the new stock";
    assert!(st.status.contains(held), "the status line names the held origin: {}", st.status);
    // R4 NIT 2 (mutation X2): a held origin's anchor is gone, so it is
    // not also reported as "stayed: moved off its point".
    assert!(!st.status.contains("stayed"), "held, not stayed: {}", st.status);
}

/// NIT 3 (mutation X2): an edge-midpoint anchor (S top, cell [1, 0, 2])
/// on a new cylinder lies on the cylinder, so it is not called the corner
/// of its bounds.
#[test]
fn an_edge_midpoint_on_a_cylinder_is_not_called_a_corner() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 2;
    let s = 7; // [1, 0]: the middle of the S edge
    let mid = cell(&st, s);
    place_cell(&mut st, s, mid);
    settle(&mut st);
    grow(&mut st, camcraft_app::stock::StockShape::Cylinder { diameter: 60.0, height: 30.0 });
    assert!(st.status.contains("G54 moved with the stock"), "{}", st.status);
    assert!(!st.status.contains("corner of the cylinder's bounds"), "{}", st.status);
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(p, q)| (p - q).abs() < 1e-6)
}

/// A one-part document on the page: a 60 x 40 x 30 block in a
/// 64 x 44 x 34 box, G54 placed on the box's SW top cell.
fn one_part_on_the_page() -> State {
    let mut st = State::new();
    let block = camcraft_app::geometry::cube(camcraft_app::geometry::Point3::ZERO, camcraft_app::geometry::Point3::new(60.0, 40.0, 30.0));
    st.history.execute(&st.world, camcraft_app::commands::ImportModel::from_mesh("Block", block));
    st.pending.push_back(CommandKind::SetStock {
        shape: camcraft_app::stock::StockShape::Box { dx: 64.0, dy: 44.0, dz: 34.0 },
        pos: [30.0, 20.0, -2.0],
        yaw_deg: 0.0,
    });
    settle(&mut st);
    st.wcs_ui.anchor_z = 2;
    let corner = cell(&st, SW);
    place_cell(&mut st, SW, corner);
    settle(&mut st);
    assert!(camcraft_app::wcs_stock_anchor::of_setup(&st.world, None).is_some(), "anchored: {}", st.status);
    st
}

/// SF2: a part move from the Model page's fields and from the viewport
/// drag carries the stock and the anchored origin, and the status line
/// names the origin moved, as the Stock page does.
#[test]
fn a_part_move_names_the_origin_it_carried() {
    let mut st = one_part_on_the_page();
    let was = origin(&st);
    st.pending.push_back(CommandKind::MoveModel { name: "Block".into(), pos: [10.0, 0.0, 0.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    settle(&mut st);
    assert!(near(origin(&st), [was[0] + 10.0, was[1], was[2]]), "{}", st.status);
    assert!(st.status.starts_with("moved Block") && st.status.contains("G54 moved with the stock"), "{}", st.status);
    st.pending.push_back(CommandKind::MoveModelBy { name: "Block".into(), delta: [0.0, 5.0, 0.0] });
    settle(&mut st);
    assert!(near(origin(&st), [was[0] + 10.0, was[1] + 5.0, was[2]]), "{}", st.status);
    assert!(st.status.contains("G54 moved with the stock"), "the drag names it too: {}", st.status);
}

/// SF2: a part alignment that re-fits the setup's stock names the origin
/// it carried.
#[test]
fn a_part_alignment_names_the_origin_it_carried() {
    let mut st = one_part_on_the_page();
    st.history.execute(&st.world, camcraft_app::commands::CreateSetup::new(&st.world, None, None).expect("Setup1"));
    let at = camcraft_app::commands::SetWcsOrigin::on_stock_point(&st.world, Some("Setup1"), [0, 0, 2], camcraft_app::geometry::IDENTITY_Q);
    st.history.execute(&st.world, at.expect("corner"));
    let turn = [0.0, 0.0, 90.0];
    st.pending.push_back(CommandKind::AlignPart { setup: "Setup1".into(), angles: turn, pivot: camcraft_app::setup_turn::TurnPivot::PartCentre });
    settle(&mut st);
    assert!(st.status.starts_with("Setup1 part alignment"), "{}", st.status);
    assert!(st.status.contains("moved with the stock"), "the status names the carried origin: {}", st.status);
}

/// An ASCII STL of the box 0..(dx, dy, dz).
fn box_stl(dx: f64, dy: f64, dz: f64) -> Vec<u8> {
    let mesh = camcraft_app::geometry::cube(camcraft_app::geometry::Point3::ZERO, camcraft_app::geometry::Point3::new(dx, dy, dz));
    let mut text = String::from("solid part\n");
    for t in mesh.facets.iter() {
        text.push_str("facet normal 0 0 0\nouter loop\n");
        for p in [t.a, t.b, t.c] {
            text.push_str(&format!("vertex {} {} {}\n", p.x, p.y, p.z));
        }
        text.push_str("endloop\nendfacet\n");
    }
    text.push_str("endsolid part\n");
    text.into_bytes()
}

/// SF2 + NIT 2 (mutation X6): a re-import that rewrites a from-model
/// stock placed away from the model's frame carries the origin to the new
/// box at that placement, and the status line names it.
#[test]
fn a_reimport_names_the_origin_it_carried_at_the_stock_placement() {
    use crate::file_pick::{self, PickFor, PickedFile};
    let deliver = |bytes| file_pick::deliver(PickedFile { purpose: PickFor::Model, owner: None, name: "part.stl".into(), bytes: Ok(bytes) });
    let mut st = State::new();
    deliver(box_stl(50.0, 30.0, 10.0));
    st.drain_actions();
    let away = camcraft_app::schema::Location { pos: camcraft_app::geometry::Point3::new(100.0, 0.0, 0.0), ..Default::default() };
    let stock = camcraft_app::commands::SetStock::new(&st.world, camcraft_app::stock::StockShape::FromModel { source: "part".into() }, away);
    st.history.execute(&st.world, stock.expect("stock from part"));
    let at = camcraft_app::commands::SetWcsOrigin::on_stock_point(&st.world, None, [2, 2, 2], camcraft_app::geometry::IDENTITY_Q);
    st.history.execute(&st.world, at.expect("max corner"));
    let max = |st: &State| model::stock_world_aabb(&st.world).map(|b| [b.max.x, b.max.y, b.max.z]).expect("stock");
    assert!(near(origin(&st), max(&st)));
    assert!(max(&st)[0] > 100.0, "the stock sits away from the model's frame: {:?}", max(&st));
    deliver(box_stl(80.0, 30.0, 12.0));
    st.drain_actions();
    assert!(st.status.starts_with("updated part"), "{}", st.status);
    assert!(near(origin(&st), max(&st)), "on the new max corner at the stock's placement: {}", st.status);
    assert!(st.status.contains("G54 moved with the stock"), "{}", st.status);
}

/// #8438: a cell on a carried stock's box (the material left) is a fixed origin.
#[test]
fn a_cell_on_a_carried_stock_places_a_fixed_origin_on_the_material() {
    use camcraft_app::commands::{ActivateSetup, CreateSetup, SetSetupStockSource};
    let mut st = with_stock();
    let (w, h) = (&st.world, &mut st.history);
    h.execute(w, CreateSetup::new(w, Some("S1"), None).expect("S1"));
    h.execute(w, CreateSetup::new(w, Some("S2"), Some("S1")).expect("S2"));
    h.execute(w, SetSetupStockSource::new(w, "S2", camcraft_app::setup_stock::StockSource::FromPrevious).expect("carry"));
    h.execute(w, ActivateSetup::new(w, Some("S1")).expect("S1"));
    grow(&mut st, camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 30.0, dz: 12.0 });
    st.history.execute(&st.world, ActivateSetup::new(&st.world, Some("S2")).expect("S2"));
    settle(&mut st);
    st.wcs_ui.anchor_z = 2;
    let top = cell(&st, SW);
    let own = model::stock_world_aabb_for(&st.world, Some("S2")).expect("S2's own block");
    assert!(top[2] < own.max.z - 1.0, "the carried top, below S2's own block: {top:?} {own:?}");
    place_cell(&mut st, SW, top);
    assert!(matches!(st.pending.back(), Some(CommandKind::SetWcs { .. })), "a fixed placement");
    settle(&mut st);
    let at = camcraft_app::setup::wcs_entity(&st.world, Some("S2")).and_then(|e| model::transform_of(&st.world, &e)).expect("placed");
    assert!(near([at.pos.x, at.pos.y, at.pos.z], top), "on the material: {at:?}");
    assert_eq!(camcraft_app::wcs_stock_anchor::of_setup(&st.world, Some("S2")), None);
}
