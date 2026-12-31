//! #9636 with #7569: the tool editor of the window hands back the rows that it shows, the derived
//! `Unknown` row too. An edit whose speed the machine holds is judged on the tool that lands.
//! Structural only: no golden PNG.
//! Provenance: our own shell harness tests over the app's feed rule.

use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial};
use camcraft_app::tool_cutting_rows::{CuttingRow, rows_with_unknown};
use serde_json::json;

use super::feeds_another_kind::mcp;
use super::*;
use crate::state::State;

/// A face to size without given feeds in aluminium, on a 3 mm mill and a machine that holds 10000
/// rpm: F560 is 0.028 mm a tooth there, and the table has 0.025.
fn document(rpm: f64) -> (State, Tool) {
    let mut st = State::new();
    mcp(&mut st, "load_machine", json!({ "builtin": "Tormach 770MX (ML)" }));
    mcp(&mut st, "set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    mcp(&mut st, "set_stock_material", json!({ "material": "aluminium_6061" }));
    let mill = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0300-2FL").map(|(_, t)| t).expect("catalog");
    let steel = CuttingRow::plain(Some(WorkMaterial::MildSteel), 2000.0, 150.0);
    let tool = Tool { rpm, feed: 400.0, flutes: Some(2), tool_material: Some(ToolMaterial::Carbide), cutting: vec![steel], ..mill };
    st.run(CommandKind::AddTool { name: "T".into(), tool: tool.clone() });
    mcp(&mut st, "face_to_size", json!({ "name": "F", "tool": "T", "top_z": 20.0, "final_z": 19.0, "stepdown": 0.5, "stepover": 2.0, "plunge_feed": 10.0 }));
    (st, tool)
}

fn feed(st: &State) -> f64 {
    let e = model::find_by_name(&st.world, "F").expect("F");
    camcraft_app::open_feeds::pair(&model::operation_of(&st.world, &e).expect("F").params).expect("a Face").0
}

#[test]
fn the_tool_editor_does_not_take_a_feed_over_the_limit_at_the_held_speed() {
    for rpm in [12_000.0, 8000.0] {
        let (mut st, tool) = document(rpm);
        let shown = rows_with_unknown(&tool);
        assert_eq!(shown.len(), 2, "the derived row is shown");
        for (typed, lands, runs) in [(560.0, false, 400.0), (450.0, true, 450.0)] {
            st.run(CommandKind::ChangeTool { name: "T".into(), tool: Tool { rpm: 12_000.0, feed: typed, cutting: shown.clone(), ..tool.clone() } });
            assert_eq!(st.status.contains("F runs 560 at the held 10000 rpm"), !lands, "{rpm} F{typed}: {}", *st.status);
            assert_eq!(feed(&st), runs, "{rpm} F{typed}");
        }
    }
}

/// The door of a drawn cutter holds no speed: the tool lands as it is stated, and the post refuses
/// its speed. A cutter outline alone moves no feed.
#[test]
fn a_reshaped_tool_over_the_machine_has_no_program() {
    let (mut st, tool) = document(8000.0);
    st.run(CommandKind::SetToolCutter { name: "T".into(), points: None });
    assert_eq!(feed(&st), 400.0);
    st.run(CommandKind::ReshapeTool { name: "T".into(), tool: Tool { rpm: 12_000.0, feed: 560.0, cutting: rows_with_unknown(&tool), ..tool }, points: None });
    assert_eq!(feed(&st), 560.0, "{}", *st.status);
    st.generate_operation("F");
    st.settle();
    let why = camcraft_app::posting::post_setup_unwritten(&st.world).map(|p| p.program).expect_err("over the spindle").to_string();
    assert!(why.contains("12000") && why.contains("10000"), "{why}");
}
