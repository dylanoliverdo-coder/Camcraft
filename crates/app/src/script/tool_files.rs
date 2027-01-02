//! The tool library verbs `cam.exportTools` and `cam.importTools`, and the
//! helpers that MCP shares with them. Callers keep `api::`.

use super::{arg_opt, arg_str, Env};
use crate::commands::{ImportMode, ImportTools};
use crate::model;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// `cam.exportTools(path, format?, units?)` - write the document's tools
/// as a CamCraft `.camtools` library, a Tormach PathPilot `.csv` tool
/// table, or a Hurco WinMax `.TCM` tool library (#300, #2566).
pub(crate) fn v_export_tools(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    if args.is_empty() || args.len() > 3 {
        return Err(format!("exportTools takes 1 to 3 arguments, got {}", args.len()));
    }
    let path = PathBuf::from(arg_str(&args, 0, "a tool library path")?);
    let explicit_format = match arg_opt(&args, 1, "format")? {
        None => None,
        Some(f) => crate::tool_table::ToolTableFormat::parse_opt(&f)?,
    };
    let explicit_unit = match arg_opt(&args, 2, "units")? {
        None => None,
        Some(u) => Some(crate::tool_table::parse_unit(&u)?),
    };
    export_tools(env, &path, explicit_format, explicit_unit)
}

/// Shared export helper behind `cam.exportTools` and MCP `export_tool_library`.
pub(crate) fn export_tools(
    env: &Env,
    path: &Path,
    explicit_format: Option<crate::tool_table::ToolTableFormat>,
    explicit_unit: Option<crate::units::Unit>,
) -> Result<Value, String> {
    let out = crate::tool_table::export_for_path(env.session.world(), path, explicit_format, explicit_unit)?;
    let count = model::named_entities(env.session.world())
        .iter()
        .filter(|(_, e)| model::tool_of(env.session.world(), e).is_some())
        .count();
    crate::data_dir::check_written_size(path, out.text.len(), crate::data_dir::MAX_LIBRARY_BYTES)
        .and_then(|()| std::fs::write(path, out.text))
        .map_err(|e| format!("tool library not written to {}: {e}", path.display()))?;
    let mut answer = json!({ "path": path.display().to_string(), "tools": count, "format": out.format.label() });
    if !out.notes.is_empty() {
        answer["notes"] = json!(out.notes);
    }
    Ok(answer)
}

/// `cam.importTools(path, mode?, holders?, format?, units?)` - read a
/// tool library or machine tool table into the document through
/// `ImportTools`, one undo step (#300, #889, #899, #2566).
pub(crate) fn v_import_tools(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    if args.is_empty() || args.len() > 5 {
        return Err(format!("importTools takes 1 to 5 arguments, got {}", args.len()));
    }
    let path = PathBuf::from(arg_str(&args, 0, "a tool library path")?);
    let mode = match args.get(1) {
        None | Some(Value::Null) => ImportMode::Add,
        Some(v) => ImportMode::parse(v.as_str().ok_or("import mode must be a string")?)?,
    };
    let holders = match args.get(2) {
        None | Some(Value::Null) => true,
        Some(Value::Bool(b)) => *b,
        Some(other) => return Err(format!("holders must be true or false, got {other}")),
    };
    let explicit_format = match arg_opt(&args, 3, "format")? {
        None => None,
        Some(f) => crate::tool_table::ToolTableFormat::parse_opt(&f)?,
    };
    let explicit_unit = match arg_opt(&args, 4, "units")? {
        None => None,
        Some(u) => Some(crate::tool_table::parse_unit(&u)?),
    };
    import_tools(env, &path, mode, holders, explicit_format, explicit_unit)
}

/// The import behind `cam.importTools` and MCP's `import_tool_library`.
pub(crate) fn import_tools(
    env: &mut Env,
    path: &Path,
    mode: ImportMode,
    holders: bool,
    explicit_format: Option<crate::tool_table::ToolTableFormat>,
    explicit_unit: Option<crate::units::Unit>,
) -> Result<Value, String> {
    let text = crate::data_dir::read_bounded_text(path, crate::data_dir::MAX_LIBRARY_BYTES)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let (format, library) = crate::tool_table::parse_import_for(
        env.session.world(),
        &text,
        path,
        explicit_format,
        explicit_unit,
    )?;
    let notes = crate::tool_table::import_notes(format, &library);
    let cmd = ImportTools::with_options(env.session.world(), library, mode, holders)
        .map_err(|e| e.to_string())?
        .with_notes(notes);
    let report = cmd.report().clone();
    env.session.execute(cmd);
    let renamed: Vec<Value> = report
        .renamed
        .iter()
        .map(|(from, to)| json!({ "from": from, "to": to }))
        .collect();
    Ok(json!({
        "path": path.display().to_string(),
        "format": format.label(),
        "added": report.added,
        "renamed": renamed,
        "skipped": report.skipped,
        "updated": report.updated,
        "replaced": report.replaced,
        "removed": report.removed,
        "mode": mode.label(),
        "holders": report.holders,
        "holders_left_out": report.holders_left_out,
        "notes": report.notes,
        "summary": report.summary(),
    }))
}
