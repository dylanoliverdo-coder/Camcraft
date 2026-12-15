//! `add_picked_hole` / `remove_picked_hole` (#6098): the viewport's hole
//! pick over MCP. A point on a hole's round wall or its round edge names
//! one recognised hole of the operation's source (`operation::pick_hole`,
//! the click's own rule), and the new list is stored as one undoable
//! `EditOperationParams`.
//!
//! Provenance: our own tool surface over this repo's commands; no vendor
//! material.

use super::edit::find_op;
use super::setup_tools::cmd_err;
use super::tools::{opt_str, req_str, Tool};
use crate::commands::EditOperationParams;
use crate::model;
use crate::operation::{self, HolePick, HolePickAction, OpParams};
use crate::script::Env;

use serde_json::{json, Map, Value};

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "add_picked_hole",
        description: "Add ONE hole to a Drill, Bore or Thread operation's hole list by a point on it, as a viewport click does. at [x, y, z] (mm, the operation's setup frame) is a point on the hole's round wall or on its round edge; the hole's centre, axis (Z) and diameter come from the hole that recognition finds in the operation's source there, never from the point. An external Thread picks an upright boss the same way. model, when given, must be the operation's source. A point on no recognised hole, on two walls at once, or on a hole already in the list is refused by name and changes nothing; a Bore refuses a hole its tool cannot make. One undo step.",
        schema: s_pick,
        run: add_picked_hole,
    },
    Tool {
        name: "remove_picked_hole",
        description: "Remove ONE hole from a Drill, Bore or Thread operation's hole list by a point on its round wall or its round edge (at [x, y, z], mm, the operation's setup frame) - also after Detect holes listed them all. A point on no listed hole is refused by name; so is the removal of a hole that the start or exit point of the cut order is on. One undo step.",
        schema: s_pick,
        run: remove_picked_hole,
    },
];

fn s_pick() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": { "type": "string", "description": "Operation name (key or label)." },
            "at": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3, "description": "A point on the hole's wall or round edge, [x, y, z] in mm." },
            "model": { "type": "string", "description": "The model the point is on (optional; must be the operation's source)." }
        },
        "required": ["name", "at"]
    })
}

fn point(a: &Map<String, Value>) -> Result<[f64; 3], String> {
    let v = a.get("at").and_then(Value::as_array).filter(|v| v.len() == 3);
    let n = |i: usize| v.and_then(|v| v.get(i)).and_then(Value::as_f64).filter(|f| f.is_finite());
    match (n(0), n(1), n(2)) {
        (Some(x), Some(y), Some(z)) => Ok([x, y, z]),
        _ => Err("\"at\" must be [x, y, z], three finite numbers in mm".into()),
    }
}

fn add_picked_hole(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    run(env, a, HolePickAction::Add)
}

fn remove_picked_hole(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    run(env, a, HolePickAction::Remove)
}

fn run(env: &mut Env, a: &Map<String, Value>, action: HolePickAction) -> Result<Value, String> {
    let key = find_op(env, req_str(a, "name")?)?;
    let at = point(a)?;
    let picked = opt_str(a, "model")?;
    let e = model::find_by_name(&env.world, &key).ok_or_else(|| format!("no operation named '{key}'"))?;
    let op = model::operation_of(&env.world, &e).ok_or_else(|| format!("'{key}' is not an operation"))?;
    let pick = HolePick { picked, at, action };
    let done = operation::pick_hole(&env.world, &key, &op.params, op.setup.as_deref(), &op.src, pick)?;
    let count = match &done.params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => holes.len(),
        _ => 0,
    };
    let h = done.hole;
    let cmd = EditOperationParams::new(&env.world, &key, done.params).map_err(cmd_err)?;
    env.history.execute(&env.world, cmd);
    Ok(json!({
        "operation": key,
        "added": done.added,
        "hole": {
            "number": done.number, "xy": [h.xy.x, h.xy.y], "diameter": 2.0 * h.radius,
            "entry_z": h.entry_z, "floor_z": h.floor_z, "through": h.through, "axis": [0.0, 0.0, 1.0]
        },
        "holes": count,
        "notes": done.notes,
        "status": "stale"
    }))
}
