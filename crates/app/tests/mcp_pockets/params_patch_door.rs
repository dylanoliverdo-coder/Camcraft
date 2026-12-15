//! #6883: the params patch is read and checked by the operation commands'
//! own doors (`CreateOperation::with_params_patch`,
//! `EditOperationParams::with_params_patch`), not by MCP. Each door refuses
//! a stepover that the strategy never reads (#5619) and a key that the
//! typed round trip drops, and MCP gives the very same words.
//!
//! Provenance: our own fixtures over this project's params patch.

use camcraft_app::commands::{
    AddTool, CommandError, CreateOperation, EditOperationParams, History, SetStock,
};
use camcraft_app::mcp::Server;
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use super::Client;

const TOOL: &str = "EM-0400-2FL";

fn world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let stock = StockShape::Box {
        dx: 12.0,
        dy: 12.0,
        dz: 20.0,
    };
    h.execute(
        &world,
        SetStock::new(&world, stock, Location::default()).expect("box stock"),
    );
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    (world, h)
}

fn pocket_seed() -> OpParams {
    (0..KindInfo::ALL.len())
        .map(seed_params)
        .find(|p| matches!(p, OpParams::Pocket { .. }))
        .expect("a 2D Pocket kind")
}

fn create(world: &World, patch: &Value) -> Result<CreateOperation, CommandError> {
    CreateOperation::with_params_patch(world, "P1", TOOL, SrcRef::Stock, pocket_seed(), Some(patch))
}

/// The same calls over MCP, on a document built the same way.
fn mcp() -> Client {
    let mut c = Client {
        server: Server::new(),
        next: 1,
    };
    assert!(
        !c.call(
            "set_stock",
            json!({ "box": { "dx": 12.0, "dy": 12.0, "dz": 20.0 } })
        )
        .0
    );
    assert!(!c.call("add_tool", json!({ "catalog": TOOL })).0);
    c
}

fn refusal(c: &mut Client, name: &str, args: Value) -> String {
    let (err, body) = c.call(name, args);
    assert!(err, "{name} is refused: {body}");
    body.as_str().unwrap_or_default().to_owned()
}

#[test]
fn the_create_door_refuses_an_unread_stepover_and_an_unknown_key() {
    let (world, _h) = world();
    let mut c = mcp();
    for patch in [
        json!({ "strategy": "offset_rings", "stepover": 1.0 }),
        json!({ "stepovr": 1.0 }),
    ] {
        let err = create(&world, &patch).err().expect("refused").to_string();
        assert!(
            !err.starts_with("invalid parameters"),
            "the patch's own words: {err}"
        );
        let over_mcp = refusal(
            &mut c,
            "add_operation",
            json!({ "kind": "pocket", "tool": TOOL, "name": "P1", "params": patch }),
        );
        assert_eq!(
            over_mcp,
            format!("add_operation: {err}"),
            "MCP gives the door's words for {patch}"
        );
    }
    let err = create(
        &world,
        &json!({ "strategy": "offset_rings", "stepover": 1.0 }),
    )
    .err()
    .expect("refused")
    .to_string();
    assert!(
        err.starts_with("stepover is not read by") && err.contains("optimal_load"),
        "{err}"
    );
    let err = create(&world, &json!({ "stepovr": 1.0 }))
        .err()
        .expect("refused")
        .to_string();
    assert!(
        err.starts_with("bad params patch: unknown field stepovr"),
        "{err}"
    );
    assert!(
        create(
            &world,
            &json!({ "strategy": "offset_rings", "optimal_load": 0.3 })
        )
        .is_ok(),
        "the load is the door that works"
    );
}

#[test]
fn the_edit_door_reads_the_patch_over_the_current_parameters() {
    let (world, mut h) = world();
    h.execute(
        &world,
        create(
            &world,
            &json!({ "strategy": "offset_rings", "optimal_load": 0.3 }),
        )
        .expect("created"),
    );
    let mut c = mcp();
    let add = json!({ "kind": "pocket", "tool": TOOL, "name": "P1", "params": { "strategy": "offset_rings", "optimal_load": 0.3 } });
    assert!(!c.call("add_operation", add).0);
    for patch in [
        json!({ "stepover": 1.0 }),
        json!({ "clearance_z": { "ofset": 1.0 } }),
    ] {
        let err = EditOperationParams::with_params_patch(&world, "P1", &patch)
            .err()
            .expect("refused")
            .to_string();
        let over_mcp = refusal(
            &mut c,
            "edit_operation",
            json!({ "name": "P1", "params": patch }),
        );
        assert_eq!(
            over_mcp,
            format!("edit_operation: {err}"),
            "MCP gives the door's words for {patch}"
        );
    }
    let err = EditOperationParams::with_params_patch(&world, "P1", &json!({ "stepover": 1.0 }))
        .err()
        .expect("refused");
    assert!(
        err.to_string().starts_with("stepover is not read by"),
        "{err}"
    );
    // A strategy that reads the stepover takes it; the edit lands as one step.
    let edit = EditOperationParams::with_params_patch(
        &world,
        "P1",
        &json!({ "strategy": "zigzag", "stepover": 1.0 }),
    );
    h.execute(&world, edit.expect("taken"));
    let missing = EditOperationParams::with_params_patch(&world, "P9", &json!({}));
    assert!(
        matches!(missing, Err(CommandError::NotFound(_))),
        "no such operation"
    );
}
