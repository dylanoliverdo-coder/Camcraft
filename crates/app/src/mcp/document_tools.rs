//! The MCP blank document (#6880): `new_document` replaces the session's
//! document with the app's one blank (`world::blank_document`), the same
//! function the window's File > New calls, and clears undo history the way
//! `open_project` does.
//!
//! Provenance: our own tool surface over this repo's world construction.

use super::tools::Tool;
use crate::commands::History;
use crate::script::Env;

use serde_json::{Map, Value, json};

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "new_document",
    description: "Start a new blank document, replacing the current one and clearing undo history, like open_project: no models, setups, tools or operations; millimetres; no machine; the built-in post; default post options and program info; no component table, work offset, material or ribbon pins. Unsaved changes are not kept: save_project first to keep them. The session then has no file: save_project needs a path.",
    schema: s_new_document,
    run: new_document,
}];

fn s_new_document() -> Value {
    json!({ "type": "object", "properties": {}, "required": [], "additionalProperties": false })
}

fn new_document(env: &mut Env, _a: &Map<String, Value>) -> Result<Value, String> {
    env.world = crate::world::blank_document(&env.world);
    env.history = History::default();
    // #6629: the old world and history are gone; no kept answer names their meshes.
    crate::world::forget_closed_document();
    env.posted = None;
    env.doc_path = None;
    env.doc_read_only = false;
    env.doc_stamp = None;
    Ok(json!({ "new_document": true, "operations": [] }))
}
