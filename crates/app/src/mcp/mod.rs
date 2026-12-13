//! `camcraft-cli mcp` (#128): a Model Context Protocol server on stdio,
//! so an AI agent can drive a headless CamCraft document a step at a
//! time - import, set up, add and tune operations, generate, verify,
//! post - and read every answer back as JSON.
//!
//! Provenance: the wire is JSON-RPC 2.0 (jsonrpc.org/specification) as
//! the public MCP specification (modelcontextprotocol.io, revision
//! 2025-06-18) frames it: newline-delimited messages on stdin/stdout,
//! the `initialize` handshake, `tools/list` and `tools/call`. Our own
//! code over serde_json; no MCP SDK. Clean-room, public sources only.
//!
//! The seam laws hold here exactly as in the script host (script/mod.rs):
//! the server owns one document and one command History, every world
//! write a tool makes rides a real command (so `undo` / `redo` walk it),
//! and every failure is an MCP tool error (`isError: true`) naming the
//! reason - never a panic, never a silent success.

pub mod provider;
// #1947: the tool reference and local prompt, generated from the tool table.
pub mod catalog;
pub mod tips;
mod provider_calls;
mod fallback;
// #3425: the system prompt of a Native chat turn.
mod native_system;
mod nested_keys;
mod schema_validation;

mod align_tools;
mod area;
// #3035: the stdio server generates on a worker thread.
mod background;
mod body_tools;
mod bridge;
// #1944: compact read modes for a model's context window.
mod compact;
mod coolant_tools;
// #93 slice 2: a milling tool's drawn cutter outline.
mod cutter_tools;
mod cutting_tools;
mod do_not_touch;
mod edit;
// #5619: a stated stepover under a strategy that spaces by load.
mod stepover_unread;
// #3812: external stdio MCP servers - their tools' names, and the client.
pub mod external_tools;
#[cfg(not(target_arch = "wasm32"))]
mod external_child;
#[cfg(not(target_arch = "wasm32"))]
pub mod external_client;
mod features;
mod fixture_profile_tools;
mod fixture_tools;
mod fixture_turn_tools;
mod holders;
mod holder_dxf_tools;
mod job;
mod kind_fields;
mod kind_ranges;
mod listen;
pub mod link;
pub(crate) mod link_client;
pub mod link_owner;
mod port_flag;
mod wire;
mod live;
mod model_align_tools;
mod model_tools;
// #4596: persistent Browser groups over ordinary part models.
mod model_group_tools;
// #1862: DXF profiles placed on a setup's stock.
mod sketch_tools;
mod sketch_recipe_tools;
mod svg_tools;
// #3072: typed text in an outline font as a profile of closed shapes.
mod outline_text_tools;
// #45: an operation's display name and its place in its setup.
mod machine_tools;
mod order_tools;
mod program_entry_tools;
// #3012: pattern folders (linear and grid copies at the post).
mod pattern_tools;
// #3195: Drill, Bore and Thread holes from numbers (line, grid, bolt circle).
mod hole_pattern_tools;
// #6098: one picked hole in or out of a hole list.
mod hole_pick_tools;
// #6131: grouped hole detection and one-action operation creation.
mod hole_groups;
mod axial;
mod plan;
mod pick;
// #979: the box pick, the viewport's Ctrl+drag box select headless.
mod box_pick;
mod pockets;
// #1534: document and per-setup post options (`SetPostOptions` / `SetSetupPostOptions`).
mod agie_inspection;
mod post_options_tools;
mod output_schemas;
mod post_tools;
mod post_offer_view;
// #3915: what a re-import moved, in the `import_model` answer.
mod reimport_changes;
mod render;
mod selection;
mod setup_tools;
// #3915: SolidCraft face names on features and picks.
mod source_names;
mod tool_delete;
mod tool_duplicate;
mod tool_rename;
mod tool_edit;
mod tools;
mod wcs_circle;
mod measure_tools;
mod vise_tools;
mod accessory_tools;
mod plate_tools;
mod modvise_tools;
// #547: a sinker electrode generated from a cavity's picked faces.
mod sinker_tools;
mod units_tools;
// #1538: Fit to Models over the parts, never the fixtures.
mod stock_fit_tools;
// #2576: set_stock, upright or turned.
mod stock_tools;
mod tool_number_tools;
mod wcs_tools;
// #1720: a setup's WCS flipped axes.
mod wcs_flip_tools;
// #2463: link a model to its source file, or unlink it.
mod model_link_tools;
// #1339: vouch for a mesh of unknown fidelity.
mod vouch_tools;
mod rotary_tools;
// #3592: a setup's trunnion pivot and work datum.
mod trunnion_tools;
mod thread_infeed_tools;
mod workholding_tools;
// #3070: the guided sheet job.
mod sheet_job_tools;
// #3543: list_tool_catalog with a kind, diameter and text filter.
mod tool_catalog_tools;
// #4590: the sheet job report.
mod sheet_report_tools;
// #4608: the New setup guide's Finish as one undo step.
mod setup_guide_tools;
mod setup_sheet_pdf_tools;
// #5772: pick a setup's stock source (own vs from_previous).
mod setup_stock_tools;
// #3406: part-in-spindle mode and table tool stations.
mod part_in_spindle_tools;
// #3196: face a block to height from numbers.
mod face_to_size_tools;
// #3073: saved cut recipes.
mod recipe_tools;
// #3647: tool components, assemblies and the component library.
mod assembly_tools;
mod component_library_tools;
mod component_tools;
mod component_mesh_tools;
// #4391: edit a user holder by its shape fields (the holder form's door).
mod holder_shape_tools;
// #4389: holder files.
mod holder_file_tools;
mod convert_tools;

// #183: the same tool table served live from inside the GUI, over a
// loopback socket, against the app's own document and History.
pub use bridge::bridge;
pub use link_client::{bridge as link_bridge, call as link_call, connect as link_connect, LinkError, Select};
pub use listen::{Inbox, Request, Wake, HELLO_TIMEOUT, IDLE_TIMEOUT};
pub use port_flag::{idle_timeout_from, port_from};
pub use live::{
    answer_live, answer_live_with, requires_approval, ApprovedCall, GateKind, LiveAnswer,
    LiveGate, LiveOptions,
};
pub use selection::{PickMode, SelectionContext};
pub(crate) use tools::call;

use crate::script::Env;

use serde_json::{json, Value};
use std::io::{BufRead, Write};

/// The protocol revisions this server speaks, newest first. A client
/// asking for one of them gets it echoed; anything else gets the newest
/// (the spec's negotiation rule - the client decides whether to stay).
pub const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

// JSON-RPC 2.0's reserved error codes.
const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// One MCP session: one headless document and its history. In-process
/// testable - `handle` is the whole protocol, `serve` only moves lines.
pub struct Server {
    env: Env,
    /// #3035: the background generate lane; only [`serve`] sets it.
    bg: Option<background::Background>,
    gate: Option<background::Gate>,
}

impl Default for Server {
    fn default() -> Self {
        Self::new()
    }
}

impl Server {
    #[must_use]
    pub fn new() -> Self {
        Self { env: Env::fresh(), bg: None, gate: None }
    }

    /// Test hook (#3035): each generate worker that [`serve_with`] starts
    /// waits for one message on the returned sender before it runs, so a
    /// test can hold a generate open. Dropping the sender frees them all.
    #[doc(hidden)]
    pub fn hold_generations(&mut self) -> std::sync::mpsc::Sender<()> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.gate = Some(std::sync::Arc::new(std::sync::Mutex::new(rx)));
        tx
    }

    /// Test hook (#2074): the post tools read and write `.cps` files in
    /// `dir` instead of the process's user posts folder.
    #[doc(hidden)]
    pub fn set_user_posts_dir(&mut self, dir: std::path::PathBuf) {
        self.env.user_posts = Some(dir);
    }

    /// #4688: let `save_post_script` write post files. The person who
    /// starts the headless server opts in (`mcp --allow-post-save`): a
    /// post script decides the G-code, and no gate reads its text.
    pub fn allow_post_save(&mut self) {
        self.env.post_save = true;
    }

    /// One wire line in, at most one wire line out (notifications get
    /// no answer). Unparseable text is a JSON-RPC parse error, not a
    /// crash: the session goes on reading.
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let text = line.trim();
        if text.is_empty() {
            return None;
        }
        let reply = match serde_json::from_str::<Value>(text) {
            Ok(msg) => self.handle(&msg),
            Err(e) => Some(rpc_error(Value::Null, PARSE_ERROR, &format!("parse error: {e}"))),
        };
        reply.map(|v| v.to_string())
    }

    /// One JSON-RPC message. Requests (with an `id`) get a response;
    /// notifications (no `id`) get none, as the spec requires.
    pub fn handle(&mut self, msg: &Value) -> Option<Value> {
        let Value::Object(obj) = msg else {
            // Batches left the protocol at 2025-06-18; a bare array or
            // scalar is an invalid request, answered once.
            return Some(rpc_error(Value::Null, INVALID_REQUEST, "a single JSON-RPC object was expected"));
        };
        let id = obj.get("id").cloned();
        if id == Some(Value::Null) {
            // MCP: a request id is a string or a number, never null.
            return Some(rpc_error(Value::Null, INVALID_REQUEST, "\"id\" must be a string or a number, not null"));
        }
        if obj.get("jsonrpc") != Some(&json!("2.0")) {
            return id.map(|id| rpc_error(id, INVALID_REQUEST, "\"jsonrpc\" must be \"2.0\""));
        }
        let Some(method) = obj.get("method").and_then(Value::as_str) else {
            // A response from the client (we send no requests) or junk.
            return id.map(|id| rpc_error(id, INVALID_REQUEST, "a \"method\" string is required"));
        };
        let params = obj.get("params").cloned().unwrap_or(Value::Null);
        let Some(id) = id else {
            // Notifications: `notifications/initialized`, cancellations.
            // Nothing to answer, nothing to do for a synchronous server.
            return None;
        };
        let answer = match method {
            "initialize" => Ok(initialize(&params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools::list() })),
            "tools/call" => self.call(&params),
            other => Err((METHOD_NOT_FOUND, format!("method not found: {other}"))),
        };
        Some(match answer {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err((code, msg)) => rpc_error(id, code, &msg),
        })
    }

    /// `tools/call`: malformed call params are a protocol error; anything
    /// the tool itself refuses - unknown tool name included - is a tool
    /// result with `isError`, which is what an agent can read and act on.
    fn call(&mut self, params: &Value) -> Result<Value, (i64, String)> {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return Err((INVALID_PARAMS, "tools/call needs a \"name\" string".into()));
        };
        let args = match params.get("arguments") {
            None | Some(Value::Null) => json!({}),
            Some(v @ Value::Object(_)) => v.clone(),
            Some(_) => return Err((INVALID_PARAMS, "\"arguments\" must be an object".into())),
        };
        // Backstop only: no tool path panics by law, but a bug in a
        // generator must still come back as a refusal, not kill the
        // session the agent is driving.
        let env = &mut self.env;
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tools::call(env, name, &args)));
        let outcome = match run {
            Ok(r) => r,
            Err(_) => Err(format!("{name}: internal error - the tool stopped unexpectedly (a bug; please report it)")),
        };
        Ok(match outcome {
            Ok(value) => tool_ok(value),
            Err(msg) => tool_err(&msg),
        })
    }
}

fn initialize(params: &Value) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = asked
        .and_then(|a| PROTOCOL_VERSIONS.iter().find(|v| **v == a))
        .copied()
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "camcraft", "version": env!("CARGO_PKG_VERSION") },
        "instructions": "CamCraft headless CAM document. Typical flow: import_model, set_stock, \
add_tool, add_operation, generate, verify, post. Every change is undoable (undo / redo); \
get_job shows the whole document; list_operation_types shows each kind's parameters.",
    })
}

/// A tool answer: the JSON as text (every client reads that) and as
/// `structuredContent` (clients that read data take it from there).
/// A picture (#182) rides the answer under `render::PNG_KEY` and is
/// lifted out into an image content block after the text, so the JSON
/// copies never carry the base64 twice.
fn tool_ok(value: Value) -> Value {
    let mut structured = match value {
        Value::Object(_) => value,
        other => json!({ "result": other }),
    };
    let png = structured.as_object_mut().and_then(|m| m.remove(render::PNG_KEY));
    let text = serde_json::to_string_pretty(&structured).unwrap_or_default();
    let mut content = vec![json!({ "type": "text", "text": text })];
    if let Some(Value::String(data)) = png {
        content.push(json!({ "type": "image", "data": data, "mimeType": "image/png" }));
    }
    json!({
        "content": content,
        "structuredContent": structured,
        "isError": false,
    })
}

fn tool_err(msg: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": msg }], "isError": true })
}

fn rpc_error(id: Value, code: i64, msg: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } })
}

/// The longest wire line the server reads, in bytes (16 MiB). A longer
/// line is answered with a parse error and skipped to its newline
/// without being held in memory - one runaway message must not take
/// the session (or the machine) down with it.
pub const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;

/// The stdio loop: one message per line in, one per line out, flushed
/// at once (the client waits on it). Ends cleanly at end of input.
/// A line that is not UTF-8, or longer than [`MAX_LINE_BYTES`], is a
/// JSON-RPC parse error for that line; the loop reads on. Only an I/O
/// failure of the streams themselves ends it early.
/// Diagnostics never go to stdout - that stream is the protocol's.
/// #3035: a `generate` runs on a worker thread; the loop answers the
/// other calls meanwhile, and its answer goes out when it lands (so
/// answers can come out of request order, as JSON-RPC permits). A
/// `notifications/cancelled` for it drops it with no answer.
pub fn serve(input: impl BufRead + Send + 'static, output: impl Write) -> std::io::Result<()> {
    serve_with(Server::new(), input, output)
}

/// [`serve`] over a given session (tests set [`Server::hold_generations`]).
#[doc(hidden)]
pub fn serve_with(server: Server, input: impl BufRead + Send + 'static, output: impl Write) -> std::io::Result<()> {
    background::serve_with(server, input, output)
}

fn parse_error(msg: &str) -> String {
    rpc_error(Value::Null, PARSE_ERROR, &format!("parse error: {msg}")).to_string()
}

/// Drop input up to and including the next newline (or to the end),
/// one buffer at a time - nothing of the skipped line is kept.
fn skip_line(input: &mut impl BufRead) -> std::io::Result<()> {
    loop {
        let chunk = input.fill_buf()?;
        if chunk.is_empty() {
            return Ok(());
        }
        if let Some(i) = chunk.iter().position(|&b| b == b'\n') {
            input.consume(i.saturating_add(1));
            return Ok(());
        }
        let len = chunk.len();
        input.consume(len);
    }
}
