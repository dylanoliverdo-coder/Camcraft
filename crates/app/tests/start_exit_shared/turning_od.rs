//! Start and exit points of the outer-diameter nose rides (#3331, slice 2:
//! Chamfering, Taper Turning, Multi-Pass Turning). The law is slice 1's
//! (`turning::with_picks`): a pick is a point in the lathe (Z, X) plane,
//! the first pass starts at the start pick, the last pass leaves at the
//! exit pick, and a pick that the laws cannot hold is refused by name and
//! never moved. A program without a pick is not changed.
//!
//! Gate map (#3331 slice 2): covers camcraft_app::operation (the
//! Chamfering, TaperTurning and MultiPassTurning arms of generate,
//! pick_kinds), camcraft_app::commands (EditOperationParams undo / redo).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;
use serde_json::json;

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3};
use camcraft_app::machine::Machine;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::path_picks::{PathPick, PickRole};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;

use super::turning::{at, first_feed, last_feed, near, picked, revolve, zx, INSERT};

/// r 10 wall with a true 45-degree chamfer across the bottom corner,
/// (r 8, z -16) to (r 10, z -14): the contour suite's promised face.
fn chamfered() -> Mesh {
    revolve(&[(0.0, -16.0), (8.0, -16.0), (10.0, -14.0), (10.0, 40.0), (0.0, 40.0)])
}

/// A full taper, dia 20 at z -16 to dia 16 at z 40.
fn tapered() -> Mesh {
    revolve(&[(0.0, -16.0), (10.0, -16.0), (8.0, 40.0), (0.0, 40.0)])
}

/// The stepped bar: wall r 6 to z 2, neck r 5 to z 16.
fn stepped() -> Mesh {
    revolve(&[(0.0, -16.0), (6.0, -16.0), (6.0, 2.0), (5.0, 2.0), (5.0, 16.0), (0.0, 16.0)])
}

/// The part `mesh` as "bar" in `stock`, the insert, a lathe.
fn world_of(mesh: Mesh, stock: Option<StockShape>) -> (World, History) {
    world_way(mesh, stock, true)
}

/// [`world_of`] with an insert that rides away from the chuck (`away`)
/// or the catalog's default, which rides toward it.
fn world_way(mesh: Mesh, stock: Option<StockShape>, away: bool) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == INSERT).map(|(_, t)| t).expect("catalog entry");
    // #8351: the cases below are written for an insert that leads with
    // +Z (orientation 1) and rides away from the chuck; the default way
    // has its own test at the end of this file.
    let tool = Tool { orientation: if away { Some(1) } else { tool.orientation }, ..tool };
    history.execute(&world, AddTool::new(&world, INSERT, tool).expect("catalog tool"));
    history.execute(&world, ImportModel::from_mesh("bar", mesh));
    let (shape, pos) = match stock {
        Some(s) => (s, Location { pos: Point3::new(0.0, 0.0, -16.0), ..Location::default() }),
        None => (StockShape::FromModel { source: "bar".into() }, Location::default()),
    };
    history.execute(&world, SetStock::new(&world, shape, pos).expect("stock"));
    let machine = Machine { model: "TestBench lathe".into(), kind: Some("lathe".into()), ..Default::default() };
    history.execute(&world, LoadMachine::new(&world, "lathe.mch".into(), Some(machine)).expect("a lathe"));
    (world, history)
}

fn chamfering() -> OpParams {
    OpParams::Chamfering {
        tolerance: 0.05,
        clearance_z: Height::fixed(24.0),
        top_z: Height::fixed(-14.0),
        bottom_z: Height::fixed(-16.0),
        angle_deg: 45.0,
        feed: 200.0,
        plunge_feed: 50.0,
        picks: Default::default(),
    }
}

fn taper() -> OpParams {
    OpParams::TaperTurning {
        tolerance: 0.05,
        clearance_z: Height::fixed(48.0),
        top_z: Height::fixed(40.0),
        bottom_z: Height::fixed(-16.0),
        bottom_dia: 20.0,
        top_dia: 16.0,
        feed: 200.0,
        plunge_feed: 50.0,
        picks: Default::default(),
    }
}

fn multi_pass() -> OpParams {
    OpParams::MultiPassTurning {
        tolerance: 0.05,
        clearance_z: Height::fixed(30.0),
        top_z: Height::fixed(16.0),
        bottom_z: Height::fixed(-16.0),
        stepdown: 0.5,
        stock_to_leave: 0.25,
        passes: 3,
        feed: 200.0,
        plunge_feed: 50.0,
        picks: Default::default(),
    }
}

/// The world of a kind: its model in its stock.
fn world_for(params: &OpParams) -> (World, History) {
    match params {
        OpParams::Chamfering { .. } => world_of(chamfered(), Some(StockShape::Cylinder { diameter: 20.0, height: 56.0 })),
        // A blank already turned to the cone: a taper ride is a finish.
        OpParams::TaperTurning { .. } => world_of(tapered(), None),
        _ => world_of(stepped(), Some(StockShape::Cylinder { diameter: 12.0, height: 32.0 })),
    }
}

fn run(params: OpParams) -> Result<Vec<Move>, String> {
    let (world, mut history) = world_for(&params);
    let create = CreateOperation::new(&world, "Op", INSERT, SrcRef::Entity("bar".into()), params).map_err(|e| e.to_string())?;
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

/// A kind's label and parameters; a start and an exit that each holds; a
/// start and an exit whose feed crosses the part. Each as lathe (Z, X).
struct Case {
    label: &'static str,
    params: OpParams,
    start: (f64, f64),
    exit: (f64, f64),
    bad_start: (f64, f64),
    bad_exit: (f64, f64),
}

/// The three kinds of this slice. Each path opens at its clearance plane,
/// rapids down outside the bar to Z -16 and cuts toward the free end
/// (orientation 1, [`world_of`]).
fn cases() -> [Case; 3] {
    [
        // The bar is r 10 (r 10.8 with the nose), its free end at z 40.
        // The bad start feeds down through the wall to the chamfer; the bad
        // exit feeds from the chamfer's top through the wall to the face.
        Case { label: "Chamfering", params: chamfering(), start: (-15.0, 12.0), exit: (-10.0, 13.0), bad_start: (30.0, 11.0), bad_exit: (41.0, 3.0) },
        // The cone, dia 20 at z -16 to dia 16 at z 40. The bad start feeds
        // from past the free end through the top face; the bad exit drops
        // across that face.
        Case { label: "Taper Turning", params: taper(), start: (-14.0, 12.0), exit: (44.0, 10.0), bad_start: (44.0, 5.0), bad_exit: (41.0, 3.0) },
        // The stepped bar in r 6 stock. The bad start feeds from past the
        // free end through the neck; the bad exit grazes the wall's corner.
        Case { label: "Multi-Pass Turning", params: multi_pass(), start: (-14.0, 9.0), exit: (19.0, 8.0), bad_start: (20.0, 3.0), bad_exit: (-10.0, 6.9) },
    ]
}

#[test]
fn the_first_pass_of_the_od_rides_starts_at_the_start_pick() {
    for Case { label, params, start, .. } in cases() {
        let plain = run(params.clone()).unwrap_or_else(|e| panic!("{label}: {e}"));
        let path = run(picked(params, Some(at(start.0, start.1)), None)).unwrap_or_else(|e| panic!("{label}: {e}"));
        let (i, j) = (first_feed(&path), first_feed(&plain));
        assert!(near(path[i].from, start), "{label}: the first feed leaves the pick: {:?}", zx(path[i].from));
        assert!(i > 0 && path[i - 1].kind == MoveKind::Rapid && near(path[i - 1].to, start), "{label}: a rapid brings the tool to the pick");
        assert!(near(path[i].to, zx(plain[j].to)), "{label}: the first feed ends where the automatic first feed ends");
        assert_eq!(path[i].feed, plain[j].feed, "{label}: at the same feed");
        assert_eq!(&path[i + 1..], &plain[j + 1..], "{label}: only the entry changed");
    }
}

#[test]
fn the_last_pass_of_the_od_rides_leaves_at_the_exit_pick() {
    for Case { label, params, exit, .. } in cases() {
        let plain = run(params.clone()).unwrap_or_else(|e| panic!("{label}: {e}"));
        let path = run(picked(params, None, Some(at(exit.0, exit.1)))).unwrap_or_else(|e| panic!("{label}: {e}"));
        let (i, j) = (last_feed(&path), last_feed(&plain));
        assert!(near(path[i].to, exit), "{label}: the last feed ends at the pick: {:?}", zx(path[i].to));
        assert!(near(path[i].from, zx(plain[j].to)), "{label}: it leaves from the end of the last pass");
        assert_eq!(&path[..i], &plain[..=j], "{label}: only the exit changed");
        assert_eq!(path.len(), i + 2, "{label}: one move home after the pick");
        let (home, was) = (path[i + 1], plain[plain.len() - 1]);
        assert!(home.kind == MoveKind::Rapid && near(home.to, zx(was.to)), "{label}: the program ends home as before");
    }
}

#[test]
fn a_start_and_an_exit_pick_hold_together_on_the_od_rides() {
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
fn an_impossible_pick_on_the_od_rides_is_refused_by_name() {
    for Case { label, params, start, bad_start, bad_exit, .. } in cases() {
        let start = at(start.0, start.1);
        // In the bar: not in air.
        refused(label, picked(params.clone(), Some(at(0.0, 3.0)), None), &["start point", "inside the stock"]);
        refused(label, picked(params.clone(), Some(start), Some(at(0.0, 3.0))), &["exit point", "inside the stock"]);
        // Behind the bar, inside its radius: the chuck side.
        refused(label, picked(params.clone(), Some(at(-20.0, 3.0)), None), &["start point", "chuck side"]);
        refused(label, picked(params.clone(), None, Some(at(-20.0, 3.0))), &["exit point", "chuck side"]);
        // In air, but the feed to or from the cut crosses the part.
        refused(label, picked(params.clone(), Some(at(bad_start.0, bad_start.1)), None), &["start point", "to the first pass", "crosses the part"]);
        refused(label, picked(params.clone(), None, Some(at(bad_exit.0, bad_exit.1))), &["exit point", "from the last pass", "crosses the part"]);
        // No Z: not a point of the (Z, X) plane. The create door refuses it.
        let flat = PathPick::xy(Point2::new(12.0, 0.0));
        refused(label, picked(params.clone(), Some(flat), None), &["start point", "needs a Z"]);
        refused(label, picked(params, Some(start), Some(flat)), &["exit point", "needs a Z"]);
    }
}

/// Multi-Pass Turning leaves `stock_to_leave` (0.25) on the wall. A pick at
/// r 6.9 is 0.9 mm off the r 6 wall: clear of the nose (0.8) but inside
/// the nose plus the stock to leave (1.05). Its feed must be refused.
#[test]
fn a_multi_pass_pick_inside_the_stock_to_leave_is_refused() {
    let label = "Multi-Pass Turning";
    let near_wall = at(-14.0, 6.9);
    refused(label, picked(multi_pass(), Some(near_wall), None), &["start point", "stock to leave"]);
    refused(label, picked(multi_pass(), None, Some(near_wall)), &["exit point", "stock to leave"]);
}

#[test]
fn undo_and_redo_restore_the_od_ride_path() {
    let Case { params, start, exit, .. } = cases().into_iter().last().expect("Multi-Pass Turning");
    let (world, mut history) = world_for(&params);
    let create = CreateOperation::new(&world, "Op", INSERT, SrcRef::Entity("bar".into()), params.clone()).expect("create");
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
fn mcp_names_the_lathe_plane_for_the_od_rides() {
    let mut s = camcraft_app::mcp::Server::new();
    for kind in ["Chamfering", "Taper Turning", "Multi-Pass Turning"] {
        let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "list_operation_types", "arguments": { "kind": kind } } });
        let reply = s.handle(&msg).expect("an answer");
        let r = reply["result"].to_string();
        assert!(reply["result"]["isError"] != json!(true), "{kind}: {r}");
        assert!(r.contains("lathe (Z, X)"), "{kind} takes a pick in the lathe plane: {r}");
        assert!(!r.contains("why_not"), "{kind} is not refused: {r}");
    }
}

/// #8351: the default insert rides Multi-Pass toward the chuck. A start
/// in front of the free end and an exit outside the bar at the chuck end
/// hold; the exit of the other way, past the free end, would drag the
/// nose back along the cut surface and is refused by name.
#[test]
fn the_od_ride_toward_the_chuck_starts_in_front_and_leaves_at_the_chuck_end() {
    let pick_run = |start: Option<(f64, f64)>, exit: Option<(f64, f64)>| {
        let (world, mut history) = world_way(stepped(), Some(StockShape::Cylinder { diameter: 12.0, height: 32.0 }), false);
        let params = picked(multi_pass(), start.map(|p| at(p.0, p.1)), exit.map(|p| at(p.0, p.1)));
        let create = CreateOperation::new(&world, "Op", INSERT, SrcRef::Entity("bar".into()), params).map_err(|e| e.to_string())?;
        history.execute(&world, create);
        moves(&world, &mut history)
    };
    let plain = pick_run(None, None).expect("the automatic path");
    let (up, down) = plain.iter().filter(|m| m.kind != MoveKind::Rapid).fold((0.0, 0.0), |(u, d), m| {
        let dz = m.to.z - m.from.z;
        (u + dz.max(0.0), d + (-dz).max(0.0))
    });
    assert!(up < 1e-6 && down > 100.0, "the default insert rides toward the chuck: up {up}, down {down}");
    let (start, exit) = ((19.0, 8.0), (-14.0, 9.0));
    let path = pick_run(Some(start), Some(exit)).expect("the picked path");
    assert!(near(path[first_feed(&path)].from, start), "the first feed leaves the start pick");
    assert!(near(path[last_feed(&path)].to, exit), "the last feed ends at the exit pick");
    let Err(why) = pick_run(None, Some(start)) else { panic!("an exit past the free end must be refused") };
    assert!(why.contains("Multi-Pass Turning") && why.contains("exit point") && why.contains("surface"), "{why}");
}
