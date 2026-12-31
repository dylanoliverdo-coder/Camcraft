//! A page with edits that are not applied, and the part turns: each way to
//! turn it, then Apply, Generate and the post. The numbers are read in the NC
//! text and worked out by hand from the plate.
//! Gate map: covers ui::op_draft, ui::state_history, ui::mcp_host.
//! Provenance: our own page law on a plate with two holes; no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, ImportModel, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, feature};
use camcraft_app::machining2d::Lead;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef};
use camcraft_app::path_picks::PathPick;
use camcraft_app::schema::Location;
use camcraft_app::setup_turn::TurnPivot;
use camcraft_app::stock::StockShape;
use camcraft_app::{mcp, model, posting};

use super::{live, open};
use crate::state::{CommandKind, State, UiTarget};

pub(super) type XY = (f64, f64);
const SETUP: &str = "Setup1";

/// The ways to turn the part while the page has edits.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Door {
    /// The user leaves the page for the setup page and turns there.
    SetupPage,
    /// The part was turned before; Undo on the open page takes it back.
    Undo,
    /// A turn that was undone comes back.
    Redo,
    /// An agent turns the part.
    Agent,
    /// An agent takes the turn back.
    AgentUndo,
}
const DOORS: [Door; 5] = [Door::SetupPage, Door::Undo, Door::Redo, Door::Agent, Door::AgentUndo];

/// Two adjoining 30 mm squares, 10 mm thick, with one round 8 mm hole in each.
fn plate(centres: [XY; 2]) -> Mesh {
    let mut faces = Vec::new();
    let mut quad = |a, b, c, d| {
        faces.push(Triangle::new(a, b, c));
        faces.push(Triangle::new(a, c, d));
    };
    for ((x, y), cell) in centres.into_iter().zip([-15.0, 15.0]) {
        let wall = |i: i32, z| {
            let angle = std::f64::consts::PI * (f64::from(i % 12) / 6.0 - 0.25);
            Point3::new(x + 4.0 * angle.cos(), y + 4.0 * angle.sin(), z)
        };
        let rim = |i: i32, z| {
            let t = -15.0 + 10.0 * f64::from(i % 3);
            let (x, y) = match (i % 12) / 3 {
                0 => (15.0, t),
                1 => (-t, 15.0),
                2 => (-15.0, -t),
                _ => (t, -15.0),
            };
            Point3::new(cell + x, y, z)
        };
        for i in 0..12 {
            let j = i + 1;
            quad(wall(i, 5.0), rim(i, 5.0), rim(j, 5.0), wall(j, 5.0));
            quad(wall(i, -5.0), wall(j, -5.0), rim(j, -5.0), rim(i, -5.0));
            quad(wall(i, 5.0), wall(j, 5.0), wall(j, -5.0), wall(i, -5.0));
            if rim(i, 5.0).x != 0.0 || rim(j, 5.0).x != 0.0 {
                quad(rim(i, -5.0), rim(j, -5.0), rim(j, 5.0), rim(i, 5.0));
            }
        }
    }
    Mesh::from_facets(faces)
}

fn job(part: Mesh) -> State {
    let mut st = State::new();
    let w = &st.world;
    let h = &mut st.history;
    h.execute(w, ImportModel::from_mesh("Plate", part));
    h.execute(w, CreateSetup::new(w, None, None).unwrap());
    let stock = StockShape::Box { dx: 60.0, dy: 30.0, dz: 10.0 };
    h.execute(w, SetStock::new(w, stock, Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() }).unwrap());
    for name in ["DR-0600", "EM-0600-4FL"] {
        let tool = camcraft_app::tools::catalog().into_iter().find(|(t, _)| *t == name).unwrap().1;
        h.execute(w, AddTool::new(w, name, tool).unwrap());
    }
    st.run(CommandKind::ActivateSetup(Some(SETUP.into())));
    st
}

fn heights(params: &mut OpParams, bottom: f64) {
    match params {
        OpParams::Contour { top_z, bottom_z, clearance_z, .. } | OpParams::Pocket { top_z, bottom_z, clearance_z, .. }
        | OpParams::Slot { top_z, bottom_z, clearance_z, .. } => {
            (*top_z, *bottom_z, *clearance_z) = (Height::fixed(5.0), Height::fixed(bottom), Height::fixed(25.0));
        }
        OpParams::Drill { top_z, bottom_z, clearance_z, .. } => {
            (*top_z, *bottom_z, *clearance_z) = (Height::fixed(5.0), None, Height::fixed(25.0));
        }
        other => panic!("{other:?}"),
    }
}

pub(super) fn drill(centres: [XY; 2]) -> State {
    let mut st = job(plate(centres));
    let src = SrcRef::Entity("Plate".into());
    let mut params = operation::seed_params(OpType::Drill.ordinal());
    heights(&mut params, 0.0);
    let OpParams::Drill { holes, .. } = &mut params else { panic!("a drill") };
    *holes = operation::holes_of(&st.world, Some(SETUP), &src).unwrap();
    holes.sort_by(|a, b| a.xy.x.total_cmp(&b.xy.x));
    st.execute_edit(CreateOperation::new(&st.world, "Cut", "DR-0600", src, params).unwrap());
    st
}

/// A milling operation on the four top edges of a solid plate, 3 mm under the
/// top of the stock: it cuts the stock over the part.
pub(crate) fn milled(kind: OpType) -> State {
    let mut st = job(Mesh::from_facets(cube(Point3::new(-30.0, -15.0, -5.0), Point3::new(30.0, 15.0, 2.0)).facets.to_vec()));
    let e = model::find_by_name(&st.world, "Plate").unwrap();
    let f = model::features_of(&st.world, &e).unwrap();
    let top: Vec<_> = feature::chains(&f).into_iter()
        .filter(|c| feature::chain_points(&f, c).iter().all(|p| (p[2] - 2.0).abs() < 1e-9))
        .map(|c| GeoSel { entity: "Plate".into(), feature: FeatureSel::Chain(c.id) }).collect();
    assert!(!top.is_empty());
    let src = if kind == OpType::Slot { SrcRef::Stock } else { SrcRef::Selection(top) };
    let mut params = operation::seed_params(kind.ordinal());
    let tool = model::find_by_name(&st.world, "EM-0600-4FL").and_then(|e| model::tool_of(&st.world, &e)).unwrap();
    operation::seed_for_tool(&st.world, &mut params, &tool);
    heights(&mut params, 3.0);
    match &mut params {
        OpParams::Contour { lead, .. } => *lead = Lead::None,
        OpParams::Slot { a, b, width, .. } => (*a, *b, *width) = (Point2::new(-10.0, 6.0), Point2::new(10.0, 6.0), 10.0),
        _ => {}
    }
    st.execute_edit(CreateOperation::new(&st.world, "Cut", "EM-0600-4FL", src, params).unwrap());
    st
}

/// A call of an agent that the next frame takes; the answer comes on the line.
pub(crate) fn ask(st: &mut State, name: &str, args: serde_json::Value) -> std::sync::mpsc::Receiver<Option<String>> {
    let line = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
    let (tx, inbox) = mcp::Inbox::channel();
    st.mcp = Some(inbox);
    let (req, rx) = mcp::Request::pair(line);
    tx.send(req).unwrap();
    rx
}

pub(crate) fn agent(st: &mut State, name: &str, args: serde_json::Value) {
    let rx = ask(st, name, args);
    st.drain_actions();
    let v: serde_json::Value = serde_json::from_str(&rx.try_recv().expect("answered").expect("line")).unwrap();
    assert_eq!(v["result"]["isError"], serde_json::json!(false), "{name}: {v}");
}

fn held(st: &State) -> Option<Location> {
    camcraft_app::setup_align::stored(&st.world, SETUP)
}

/// Edit the page before the turn of `door`, then turn, Apply, Generate and
/// post. `edit` gets the quarter turns that the part has when the user edits.
/// The NC text, and the quarter turns at the end.
fn posted(mut st: State, door: Door, quarters: i32, edit: impl Fn(&mut OpParams, i32)) -> (Result<String, String>, i32) {
    let deg = [0.0, 0.0, 90.0 * f64::from(quarters)];
    let turn = || CommandKind::TurnPart { setup: SETUP.into(), angles: deg, pivot: TurnPivot::WcsOrigin };
    let start = match door {
        Door::Undo | Door::AgentUndo => {
            st.run(turn());
            quarters
        }
        Door::Redo => {
            st.run(turn());
            st.run(CommandKind::Undo);
            0
        }
        _ => 0,
    };
    let before = held(&st);
    open(&mut st, "Cut");
    edit(&mut st.op_ui.params, start);
    st.sync_ops_ui();
    assert!(st.has_page_edits());
    match door {
        Door::SetupPage => {
            crate::actions::target(&mut st, UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Settings));
            st.pending.push_back(turn());
        }
        Door::Undo => st.pending.push_back(CommandKind::Undo),
        Door::Redo => st.pending.push_back(CommandKind::Redo),
        Door::Agent => agent(&mut st, "turn_part", serde_json::json!({ "setup": SETUP, "deg": deg })),
        Door::AgentUndo => agent(&mut st, "undo", serde_json::json!({})),
    }
    st.settle();
    st.sync_ops_ui();
    assert_ne!(held(&st), before, "{door:?}: the part turned: {}", *st.status);
    open(&mut st, "Cut");
    st.apply_operation_params("Cut");
    st.settle();
    st.generate_operation("Cut");
    st.settle();
    assert_eq!(st.op_page.late, 0, "{door:?}: the part moves inside the commands only");
    let end = if start == 0 { quarters } else { 0 };
    (posting::post_setup_unwritten(&st.world).map(|p| p.program).map_err(|e| format!("{e} [{}] {:?}", *st.status, live(&st, "Cut").params.path_picks())), end)
}

/// Each block that puts the tool at a stated XY: the place, the height, and
/// whether a drill cycle is on there (it is modal until G80).
fn blocks(nc: &str) -> Vec<(XY, f64, bool)> {
    let (mut x, mut y, mut z, mut cycle) = (None, None, 99.0, false);
    let mut out = Vec::new();
    for line in nc.lines().filter(|l| !l.starts_with('(') && !l.contains("G28") && !l.contains("G53")) {
        for word in line.split_whitespace() {
            match (word.split_at(1), word) {
                (_, "G73" | "G81" | "G82" | "G83") => cycle = true,
                (_, "G80") => (cycle, z) = (false, 99.0),
                (("X", v), _) => x = v.parse().ok(),
                (("Y", v), _) => y = v.parse().ok(),
                (("Z", v), _) => z = v.parse().unwrap_or(z),
                _ => {}
            }
        }
        if let (Some(x), Some(y)) = (x, y) {
            out.push(((x, y), z, cycle));
        }
    }
    out
}

/// Where the tool goes down: at each hole of a cycle, and at each first block
/// under the top of the plate after one above it.
pub(super) fn plunges(nc: &str) -> Vec<XY> {
    let mut above = true;
    let mut out = Vec::new();
    for (at, z, cycle) in blocks(nc) {
        if cycle || (above && z < 4.999) {
            out.push(at);
        }
        above = z > 4.999;
    }
    out.dedup();
    out
}

fn turned((x, y): XY, quarters: i32) -> XY {
    (0..quarters).fold((x, y), |(x, y), _| (-y, x))
}

/// The door, the quarter turns, the NC text and the places by hand.
type Row = (Door, i32, Result<String, String>, Vec<XY>);

fn table(what: &str, rows: Vec<Row>) {
    let mut wrong = Vec::new();
    for (door, quarters, nc, want) in rows {
        let got = nc.as_deref().map(plunges).map_err(|e| (*e).to_owned());
        let ok = got.as_ref().is_ok_and(|got| got.len() == want.len() && got.iter().zip(&want).all(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1) < 0.002));
        let row = format!("{what} {door:?} {}deg: want {want:?}, got {got:?}", 90 * quarters);
        if !ok {
            wrong.push(row);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn holes_left(what: &str, centres: [XY; 2]) {
    let mut rows = Vec::new();
    for quarters in [2, 1] {
        for door in DOORS {
            let (nc, end) = posted(drill(centres), door, quarters, |p, _| {
                let OpParams::Drill { holes, .. } = p else { panic!("a drill") };
                holes.remove(0);
            });
            rows.push((door, quarters, nc, vec![turned(centres[1], end)]));
        }
    }
    table(what, rows);
}

/// The user takes the left hole off the list; the right one is drilled.
#[test]
fn the_hole_that_stays_in_the_list_is_the_one_that_is_drilled() {
    holes_left("drill, two like holes", [(-15.0, -3.0), (15.0, 3.0)]);
}

#[test]
fn the_same_on_a_plate_that_is_not_symmetric() {
    holes_left("drill, unlike holes", [(-17.0, 3.0), (14.0, 1.0)]);
}

/// A start point that is picked on the page.
fn started(kind: OpType, at: XY, down: XY) {
    let mut rows = Vec::new();
    for quarters in [2, 1] {
        for door in DOORS {
            let (nc, end) = posted(milled(kind), door, quarters, |p, now| {
                let (x, y) = turned(at, now);
                p.path_picks_mut().unwrap().start = vec![PathPick::xy(Point2::new(x, y))];
            });
            rows.push((door, quarters, nc, vec![turned(down, end)]));
        }
    }
    table(&format!("{kind:?} start"), rows);
}

/// The start is on the middle of the right side; the tool of 6 mm goes down
/// 3 mm beside it.
#[test]
fn a_contour_starts_at_the_picked_place_of_the_part() {
    started(OpType::Contour, (30.0, 0.0), (33.0, 0.0));
}

/// The picked edges are features of the part: with a pending number on the page
/// the tool of 6 mm stays 3 mm inside the 60 x 30 plate as it lies now.
#[test]
fn a_pocket_stays_in_its_picked_edges() {
    for quarters in [2, 1] {
        for door in DOORS {
            let (nc, end) = posted(milled(OpType::Pocket), door, quarters, |p, _| {
                let OpParams::Pocket { plunge_feed, .. } = p else { panic!("a pocket") };
                *plunge_feed = 137.0;
            });
            let (w, h) = if end % 2 == 0 { (27.0, 12.0) } else { (12.0, 27.0) };
            let nc = nc.unwrap();
            assert!(nc.contains("F137"), "{door:?}: the typed feed");
            let far = nc_points(&nc).into_iter().fold((0.0_f64, 0.0_f64), |m, p| (m.0.max(p.0.abs()), m.1.max(p.1.abs())));
            assert!((far.0 - w).abs() < 0.01 && (far.1 - h).abs() < 0.01, "{door:?} {quarters}: must reach {w} {h}, reaches {far:?}");
        }
    }
}

/// The user types another end of a slot: both ends stay on the part.
#[test]
fn a_slot_keeps_its_typed_end_on_the_part() {
    let mut wrong = Vec::new();
    for door in DOORS {
        let (nc, end) = posted(milled(OpType::Slot), door, 2, |p, now| {
            let OpParams::Slot { b, .. } = p else { panic!("a slot") };
            let (x, y) = turned((20.0, 6.0), now);
            *b = Point2::new(x, y);
        });
        // All cutting is in the 10 mm wide slot from (-10, 6) to (20, 6): the
        // tool centre stays within 2 mm of its line.
        let sign = if end == 0 { 1.0 } else { -1.0 };
        let far = nc.as_deref().map(|nc| nc_points(nc).into_iter().map(|(x, y)| (x * sign, y * sign))
            .filter(|&(x, y)| !(-12.01..=22.01).contains(&x) || !(3.99..=8.01).contains(&y)).collect::<Vec<_>>());
        let reach = nc.as_deref().map(|nc| nc_points(nc).into_iter().map(|p| p.0 * sign).fold(f64::MIN, f64::max));
        let ok = far.as_ref().is_ok_and(Vec::is_empty) && reach.as_ref().is_ok_and(|r| (r - 22.0).abs() < 0.01);
        let row = format!("slot {door:?}: outside the slot {far:?}, reach {reach:?}, want 22");
        if !ok {
            wrong.push(row);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The XY of each move under the top of the plate.
pub(super) fn nc_points(nc: &str) -> Vec<XY> {
    blocks(nc).into_iter().filter(|(_, z, _)| *z < 4.999).map(|(at, ..)| at).collect()
}
