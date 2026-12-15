//! The tool library doors of the MCP tool table (#128): export the
//! document's tools to a library or a controller tool table, and import
//! one as one undo step. The rows stay in `tools.rs`, in their place.
//!
//! Provenance: our own tool surface over `script::api`'s tool table
//! import and export; schemas are JSON Schema as the MCP spec carries them.

use super::tools::{obj, opt_str, req_str};
use crate::commands::ImportMode;
use crate::script::{api, Env};

use serde_json::{json, Map, Value};

pub(super) fn export_tool_library(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let path = std::path::PathBuf::from(req_str(a, "path")?);
    let format = match opt_str(a, "format")? {
        None => None,
        Some(f) => crate::tool_table::ToolTableFormat::parse_opt(f)?,
    };
    let unit = match opt_str(a, "units")? {
        None => None,
        Some(u) => Some(crate::tool_table::parse_unit(u)?),
    };
    api::export_tools(env, &path, format, unit)
}

pub(super) fn import_tool_library(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let path = std::path::PathBuf::from(req_str(a, "path")?);
    let mode = match opt_str(a, "mode")? {
        None => ImportMode::Add,
        Some(m) => ImportMode::parse(m)?,
    };
    let holders = match a.get("holders") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(b)) => *b,
        Some(other) => return Err(format!("\"holders\" must be true or false, got {other}")),
    };
    let format = match opt_str(a, "format")? {
        None => None,
        Some(f) => crate::tool_table::ToolTableFormat::parse_opt(f)?,
    };
    let unit = match opt_str(a, "units")? {
        None => None,
        Some(u) => Some(crate::tool_table::parse_unit(u)?),
    };
    api::import_tools(env, &path, mode, holders, format, unit)
}

pub(super) fn s_library() -> Value {
    obj(
        json!({
            "path": { "type": "string", "description": "Output path (.camtools, PathPilot .csv, or Hurco WinMax .TCM)." },
            "format": { "type": "string", "enum": ["auto", "camtools", "pathpilot", "hurco"], "description": "File format; default auto (from extension)." },
            "units": { "type": "string", "enum": ["mm", "inch"], "description": "Length units for PathPilot .csv and Hurco .TCM; default document units." }
        }),
        &["path"],
    )
}

pub(super) fn s_import_library() -> Value {
    obj(
        json!({
            "path": { "type": "string", "description": "A tool library or controller tool table file (.camtools, .json, PathPilot .csv, or Hurco .TCM)." },
            "mode": { "type": "string", "enum": ["add", "update", "replace"], "description": "What to do with a tool whose name the document has; default add." },
            "holders": { "type": "boolean", "description": "Take each tool's holder body from the file (default true); false keeps only the holder cylinder for new tools and leaves existing tools' bodies as they are." },
            "format": { "type": "string", "enum": ["auto", "camtools", "pathpilot", "hurco"], "description": "File format; default auto (from extension or file header)." },
            "units": { "type": "string", "enum": ["mm", "inch"], "description": "Length units for PathPilot .csv and Hurco .TCM; default document units." }
        }),
        &["path"],
    )
}
