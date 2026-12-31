//! Start and exit points of the blade kinds (#3331, slice 3: Groove Rough,
//! Groove Finish). The pick is a point in the lathe (Z, X) plane, as for
//! the nose kinds. The law is the blade's (`turning::with_blade_picks`):
//! the first plunge starts at the start pick, the last plunge leaves at
//! the exit pick, and a pick whose move takes a side of the blade through
//! the part is refused by name and never moved. A program without a pick
//! is not changed.
//!
//! Gate map (#3331 slice 3): covers camcraft_app::operation (the
//! GrooveRough and GrooveFinish arms of generate, pick_kinds),
//! camcraft_app::commands (EditOperationParams undo / redo).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;
use serde_json::json;

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::machine::Machine;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::path_picks::{PathPick, PickRole};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

use super::turning::{at, first_feed, last_feed, near, picked, revolve, zx};

const BLADE: &str = "GT-0200";
/// The groove of the fixture: z -6.8 to z -3.6, 3.2 long.
const GROOVE: (f64, f64) = (-6.8, -3.6);

/// The catalog blade's width (mm).
fn width() -> f64 {
    catalog().into_iter().find(|(n, _)| *n == BLADE).map(|(_, t)| t.width).expect("catalog entry")
}

/// The stage-C grooved bar (wall r 6, a groove to r 4, z -16..28) in r 7
/// stock, the grooving blade, a lathe.
fn groove_world() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == BLADE).map(|(_, t)| t).expect("catalog entry");
    history.execute(&world, AddTool::new(&world, BLADE, tool).expect("catalog tool"));
    let bar = revolve(&[(0.0, -16.0), (6.0, -16.0), (6.0, GROOVE.0), (4.0, GROOVE.0), (4.0, GROOVE.1), (6.0, GROOVE.1), (6.0, 28.0), (0.0, 28.0)]);
    history.execute(&world, ImportModel::from_mesh("bar", bar));
    let stock = StockShape::Cylinder { diameter: 14.0, height: 44.0 };
    let pos = Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() };
    history.execute(&world, SetStock::new(&world, stock, pos).expect("stock"));
    let machine = Machine { model: "TestBench lathe".into(), kind: Some("lathe".into()), ..Default::default() };
    history.execute(&world, LoadMachine::new(&world, "lathe.mch".into(), Some(machine)).expect("a lathe"));
    (world, history)
}

fn groove_rough() -> OpParams {
    OpParams::GrooveRough {
        tolerance: 0.05,
        clearance_z: Height::fixed(34.0),
        top_z: Height::fixed(GROOVE.1),
        bottom_z: Height::fixed(GROOVE.0),
        stepdown: 1.0,
        stock_to_leave: 0.25,
        feed: 150.0,
        plunge_feed: 60.0,
        picks: Default::default(),
    }
}

fn groove_finish() -> OpParams {
    OpParams::GrooveFinish {
        tolerance: 0.05,
        clearance_z: Height::fixed(34.0),
        top_z: Height::fixed(GROOVE.1),
        bottom_z: Height::fixed(GROOVE.0),
        feed: 150.0,
        plunge_feed: 60.0,
        picks: Default::default(),
    }
}

fn run(params: OpParams) -> Result<Vec<Move>, String> {
    let (world, mut history) = groove_world();
    let create = CreateOperation::new(&world, "Op", BLADE, SrcRef::Entity("bar".into()), params).map_err(|e| e.to_string())?;
    history.execute(&world, create);
    moves(&world, &mut history)
}

fn moves(world: &World, history: &mut History) -> Result<Vec<Move>, String> {
    let generate = GenerateOperation::new(world, "Op").map_err(|e| e.to_string())?;
    history.execute(world, generate);
    let e = model::find_by_name(world, "Op").expect("the op");
    let status = camcraft_app::operation::status_of(world, &e);
    assert_eq!(status, OpStatus::Ok, "the picked path stands before the same verdict");
    Ok(model::toolpath_of(world, &e).expect("cached").path.moves)
}

/// A kind's label and parameters; a start and an exit in line with its
/// first and last plunge; a start and an exit whose move takes a side of
/// the blade through a groove wall. Each as lathe (Z, X).
struct Case {
    label: &'static str,
    params: OpParams,
    start: (f64, f64),
    exit: (f64, f64),
    bad_start: (f64, f64),
    bad_exit: (f64, f64),
}

/// The two kinds of this slice. The picks stand outside the r 7 stock, over
/// the kind's own first and last plunge. The bad picks stand 0.6 mm further
/// along Z than the groove has room for the blade: the middle of the tip
/// stays in the groove, and a side of the blade crosses a wall.
fn cases() -> [Case; 2] {
    [("Groove Rough", groove_rough()), ("Groove Finish", groove_finish())].map(|(label, params)| {
        let plain = run(params.clone()).unwrap_or_else(|e| panic!("{label}: {e}"));
        let (first, last) = (zx(plain[first_feed(&plain)].to).0, zx(plain[last_feed(&plain)].to).0);
        let off = (GROOVE.1 - GROOVE.0) - width() + 0.6;
        Case { label, params, start: (first, 9.0), exit: (last, 10.0), bad_start: (first + off, 9.0), bad_exit: (last - off, 10.0) }
    })
}

#[test]
fn the_first_plunge_of_a_groove_starts_at_the_start_pick() {
    for Case { label, params, start, .. } in cases() {
        let plain = run(params.clone()).unwrap_or_else(|e| panic!("{label}: {e}"));
        let path = run(picked(params, Some(at(start.0, start.1)), None)).unwrap_or_else(|e| panic!("{label}: {e}"));
        let (i, j) = (first_feed(&path), first_feed(&plain));
        assert!(near(path[i].from, start), "{label}: the first feed leaves the pick: {:?}", zx(path[i].from));
        assert!(i > 0 && path[i - 1].kind == MoveKind::Rapid && near(path[i - 1].to, start), "{label}: a rapid brings the blade to the pick");
        assert!(near(path[i].to, zx(plain[j].to)), "{label}: the first feed ends where the automatic first feed ends");
        assert_eq!(path[i].feed, plain[j].feed, "{label}: at the same feed");
        assert_eq!(&path[i + 1..], &plain[j + 1..], "{label}: only the entry changed");
    }
}

#[test]
fn the_last_plunge_of_a_groove_leaves_at_the_exit_pick() {
    for Case { label, params, exit, .. } in cases() {
        let plain = run(params.clone()).unwrap_or_else(|e| panic!("{label}: {e}"));
        let path = run(picked(params, None, Some(at(exit.0, exit.1)))).unwrap_or_else(|e| panic!("{label}: {e}"));
        let (i, j) = (last_feed(&path), last_feed(&plain));
        assert!(near(path[i].to, exit), "{label}: the last feed ends at the pick: {:?}", zx(path[i].to));
        assert!(near(path[i].from, zx(plain[j].to)), "{label}: it leaves from the end of the last plunge");
        assert_eq!(&path[..i], &plain[..=j], "{label}: only the exit changed");
        assert_eq!(path.len(), i + 2, "{label}: one move home after the pick");
        let (home, was) = (path[i + 1], plain[plain.len() - 1]);
        assert!(home.kind == MoveKind::Rapid && near(home.to, zx(was.to)), "{label}: the program ends home as before");
    }
}

#[test]
fn a_start_and_an_exit_pick_hold_together_on_a_groove() {
    for Case { label, params, start, exit, .. } in cases() {
        let path = run(picked(params, Some(at(start.0, start.1)), Some(at(exit.0, exit.1)))).unwrap_or_else(|e| panic!("{label}: {e}"));
        assert!(near(path[first_feed(&path)].from, start), "{label}: the start");
        assert!(near(path[last_feed(&path)].to, exit), "{label}: the exit");
    }
}

/// The refusal of `params`, which must name the kind and each of `words`.
fn refused(label: &str, params: OpParams, words: &[&str]) {
    let Err(why) = run(params) else { panic!("{label}: the pick must be refused ({words:?})") };
    for w in std::iter::once(&label).chain(words) {
        assert!(why.contains(w), "{label}: the refusal says \"{w}\": {why}");
    }
}

#[test]
fn an_impossible_pick_on_a_groove_is_refused_by_name() {
    for Case { label, params, start, .. } in cases() {
        let start = at(start.0, start.1);
        // In the bar: not in air.
        refused(label, picked(params.clone(), Some(at(0.0, 3.0)), None), &["start point", "inside the stock"]);
        refused(label, picked(params.clone(), Some(start), Some(at(0.0, 3.0))), &["exit point", "inside the stock"]);
        // Behind the bar, inside its radius: the chuck side.
        refused(label, picked(params.clone(), Some(at(-20.0, 3.0)), None), &["start point", "chuck side"]);
        refused(label, picked(params.clone(), None, Some(at(-20.0, 3.0))), &["exit point", "chuck side"]);
        // No Z: not a point of the (Z, X) plane. The create door refuses it.
        let flat = PathPick::xy(Point2::new(12.0, 0.0));
        refused(label, picked(params.clone(), Some(flat), None), &["start point", "needs a Z"]);
        refused(label, picked(params, Some(start), Some(flat)), &["exit point", "needs a Z"]);
    }
}

/// The blade law: the middle of the tip stays inside the groove on these
/// moves, and a side of the blade goes through a groove wall.
#[test]
fn a_pick_whose_move_takes_the_blade_side_through_a_groove_wall_is_refused_by_name() {
    for Case { label, params, bad_start, bad_exit, .. } in cases() {
        assert!(GROOVE.0 < bad_start.0 && bad_start.0 < GROOVE.1, "{label}: the bad start stands over the groove");
        assert!(GROOVE.0 < bad_exit.0 && bad_exit.0 < GROOVE.1, "{label}: the bad exit stands over the groove");
        refused(label, picked(params.clone(), Some(at(bad_start.0, bad_start.1)), None), &["start point", "to the first pass", "crosses the part", "blade"]);
        refused(label, picked(params, None, Some(at(bad_exit.0, bad_exit.1))), &["exit point", "from the last pass", "crosses the part", "blade"]);
    }
    // Groove Rough leaves stock on the floor: its refusal names that stock.
    let Case { label, params, bad_exit, .. } = cases().into_iter().next().expect("Groove Rough");
    refused(label, picked(params, None, Some(at(bad_exit.0, bad_exit.1))), &["stock to leave"]);
}

#[test]
fn undo_and_redo_restore_the_groove_path() {
    let Case { params, start, exit, .. } = cases().into_iter().last().expect("Groove Finish");
    let (world, mut history) = groove_world();
    let create = CreateOperation::new(&world, "Op", BLADE, SrcRef::Entity("bar".into()), params.clone()).expect("create");
    history.execute(&world, create);
    let plain = moves(&world, &mut history).expect("the automatic path");
    let edit = EditOperationParams::new(&world, "Op", picked(params, Some(at(start.0, start.1)), Some(at(exit.0, exit.1))));
    history.execute(&world, edit.expect("the picks are taken"));
    let live = |world: &World| {
        let e = model::find_by_name(world, "Op").expect("the op");
        model::operation_of(world, &e).expect("an operation").params.path_picks()
    };
    assert_eq!(live(&world).first(PickRole::Start), Some(at(start.0, start.1)));
    assert!(history.undo(&world), "undo the edit");
    assert!(live(&world).is_empty(), "undo clears the picks");
    assert!(history.redo(&world), "redo the edit");
    assert_eq!(live(&world).first(PickRole::Exit), Some(at(exit.0, exit.1)));
    let with = moves(&world, &mut history).expect("the picked path");
    assert!(near(with[first_feed(&with)].from, start) && near(with[last_feed(&with)].to, exit));
    assert_ne!(with, plain);
    assert!(history.undo(&world) && history.undo(&world));
    assert_eq!(moves(&world, &mut history).expect("after undo"), plain, "undo restores the automatic path");
}

#[test]
fn mcp_names_the_lathe_plane_for_the_groove_kinds() {
    let mut s = camcraft_app::mcp::Server::new();
    for kind in ["Groove Rough", "Groove Finish"] {
        let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "list_operation_types", "arguments": { "kind": kind } } });
        let reply = s.handle(&msg).expect("an answer");
        let r = reply["result"].to_string();
        assert!(reply["result"]["isError"] != json!(true), "{kind}: {r}");
        assert!(r.contains("lathe (Z, X)"), "{kind} takes a pick in the lathe plane: {r}");
        assert!(!r.contains("why_not"), "{kind} is not refused: {r}");
    }
}
