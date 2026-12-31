//! #10046: the tool library's Apply of a row for another material leaves
//! the general feed the user lowered, and the Drill stays refused.
//! Gate map: covers ui::state (apply_tool_numbers), ui::state_tool_ui.
//! Provenance: the issue's sequence on a synthetic plate; no vendor material.

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, ImportModel, LoadMachine, SelectPost, SetStock, SetWorkMaterial,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::model;

use crate::state::{CommandKind, State, ToolUi};

const H: f64 = 20.0;
const TOP: f64 = 10.0;
const N: usize = 96;
const R: f64 = 3.3235;

fn plate() -> Mesh {
    let mut tris = Vec::new();
    let mut quad = |a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3], want: [f64; 3]| {
        for t in [[a, b, c], [a, c, d]] {
            let u = [t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]];
            let v = [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]];
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let dot = n[0] * want[0] + n[1] * want[1] + n[2] * want[2];
            let p = |i: usize| Point3::new(t[i][0], t[i][1], t[i][2]);
            tris.push(if dot >= 0.0 { Triangle::new(p(0), p(1), p(2)) } else { Triangle::new(p(0), p(2), p(1)) });
        }
    };
    let ang = |i: usize| std::f64::consts::TAU * (i % N) as f64 / N as f64;
    let bp = |i: usize, z: f64| [R * ang(i).cos(), R * ang(i).sin(), z];
    let sq = |i: usize, z: f64| {
        let (x, y) = (ang(i).cos(), ang(i).sin());
        let s = x.abs().max(y.abs());
        [x * H / s, y * H / s, z]
    };
    for i in 0..N {
        let j = i + 1;
        quad(bp(i, TOP), bp(j, TOP), sq(j, TOP), sq(i, TOP), [0.0, 0.0, 1.0]);
        quad(bp(i, 0.0), bp(j, 0.0), sq(j, 0.0), sq(i, 0.0), [0.0, 0.0, -1.0]);
        let mid = ang(i) + std::f64::consts::PI / N as f64;
        quad(bp(i, TOP), bp(j, TOP), bp(j, 0.0), bp(i, 0.0), [-mid.cos(), -mid.sin(), 0.0]);
        let (a, b) = (sq(i, TOP), sq(j, TOP));
        let out = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, 0.0];
        quad(a, b, sq(j, 0.0), sq(i, 0.0), out);
    }
    Mesh::from_facets(tris)
}

fn drill() -> Tool {
    let t = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    let row = CuttingRow::plain(Some(WorkMaterial::MildSteel), 2000.0, 115.0);
    Tool { rpm: 2000.0, feed: 115.0, cutting: vec![row], ..t }
}

fn run(state: &mut State, command: impl camcraft_app::commands::Command + 'static) {
    state.history.execute(&state.world, command);
}

fn tool(state: &State) -> Tool {
    model::find_by_name(&state.world, "DR-0600").and_then(|e| model::tool_of(&state.world, &e)).expect("DR-0600")
}

/// Apply in the tool library: the draft gains a stainless row and the
/// general feed field stays at 80.
#[test]
fn applying_a_stainless_row_keeps_the_lowered_feed_and_the_refusal() {
    let mut state = State::new();
    let machine = LoadMachine::builtin(&state.world, "VMC 3-axis").expect("machine");
    run(&mut state, machine);
    run(&mut state, ImportModel::from_mesh("plate", plate()));
    let stock = SetStock::new(&state.world, StockShape::FromModel { source: "plate".into() }, Location::default()).expect("stock");
    run(&mut state, stock);
    let add = AddTool::new(&state.world, "DR-0600", drill()).expect("add drill");
    run(&mut state, add);
    let material = SetWorkMaterial::new(&state.world, Some(WorkMaterial::MildSteel)).expect("mild steel");
    run(&mut state, material);
    let params = OpParams::Drill {
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 115.0,
        plunge_feed: 115.0,
        holes: vec![Hole {
            xy: Point2::new(0.0, 0.0),
            radius: R,
            entry_z: TOP,
            floor_z: 0.0,
            through: true,
            stepped: false,
        }],
        cross: Vec::new(),
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    };
    let op = CreateOperation::new(&state.world, "D", "DR-0600", SrcRef::Entity("plate".into()), params).expect("drill op");
    run(&mut state, op);
    let generate = GenerateOperation::new(&state.world, "D").expect("generate");
    run(&mut state, generate);
    let mut low = tool(&state);
    low.feed = 80.0;
    state.pending.push_back(CommandKind::ChangeTool { name: "DR-0600".into(), tool: low });
    state.drain_actions();
    assert_eq!(tool(&state).feed, 80.0, "the general feed edit lands: {}", state.status);
    let post = SelectPost::new(&state.world, PostRef::Named("Fanuc".into())).expect("Fanuc");
    run(&mut state, post);
    let nc = std::env::temp_dir().join(format!("camcraft-ui-10046-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&nc);
    state.pending.push_back(CommandKind::PostProgramFile(nc.clone()));
    state.drain_actions();
    assert!(
        state.post_refusal.as_ref().is_some_and(|r| r.reason.contains("D: feeds 115 mm/min, above the 80 mm/min")),
        "the lowered feed already refuses the drill: {:?} {}",
        state.post_refusal,
        state.status
    );

    let mut draft = ToolUi::from_tool("DR-0600", &tool(&state), true);
    draft.cutting.push(CuttingRow::plain(Some(WorkMaterial::Stainless304), 584.0, 29.0));
    assert_eq!(draft.feed, 80.0, "Apply sends the general feed the user left");
    state.tool_ui = draft;
    let apply = state.apply_tool_numbers("DR-0600");
    assert!(matches!(apply, CommandKind::ChangeTool { .. }), "a row edit Applies as ChangeTool");
    state.pending.push_back(apply);
    state.drain_actions();
    let now = tool(&state);
    assert!(
        state.status.contains("tool DR-0600 updated") && now.feed == 80.0 && now.rpm == 2000.0,
        "Apply put the general feed back: S{} F{} ({})",
        now.rpm,
        now.feed,
        state.status
    );
    state.pending.push_back(CommandKind::PostProgramFile(nc.clone()));
    state.drain_actions();
    let posted = if nc.exists() { std::fs::read_to_string(&nc).unwrap_or_default() } else { String::new() };
    assert!(
        state.post_refusal.as_ref().is_some_and(|r| r.reason.contains("above the 80 mm/min")) && !nc.exists(),
        "the Drill posted after Apply: {:?} {}\n{posted}",
        state.post_refusal,
        state.status
    );
    let _ = std::fs::remove_file(&nc);
}
