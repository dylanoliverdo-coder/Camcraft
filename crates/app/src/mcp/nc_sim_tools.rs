//! External NC simulation over headless MCP (#2220).
//! Provenance: our own MCP tool conventions and document NC simulator.

use std::path::{Component, Path};

use camcraft_gcode::{Dialect, MAX_ABS_MM, ParseOptions};
use camcraft_post::data_dir::{RegularFileReadError, read_bounded_regular_file};
use serde_json::{Map, Value, json};

use super::setup_tools::{obj, opt_nums, point, setup_or_active};
use super::tools::{Tool, opt_str, req_str};
use crate::geometry::Point3;
use crate::nc_sim::{self, NcFindingKind, NcSimError, NcSimOptions, NcSimReport};
use crate::script::Env;

pub(super) const HEADLESS_ONLY: &str = "simulate_gcode is available only in headless MCP";
const MAX_NC_BYTES: u64 = 16 * 1024 * 1024;
const MAX_NC_MOVES: usize = 100_000;

pub(super) const TOOL: Tool = Tool {
    name: "simulate_gcode",
    description: "Simulate a trusted local milling NC file against the document's stock. Available through headless MCP over local stdio. Supply a regular UTF-8 file under the server's working directory, up to 16 MiB, with a 100,000-move parser budget that includes estimated cycle expansion. Give the actual initial tool tip position as initial_position_mm [X, Y, Z] in the work frame of the first motion. dialect defaults to rs274. tool_map binds decimal T numbers to document tool names, and setup defaults to the active setup. Returns section and move counts, a sampled stock summary, deviation when a target is available, line-numbered findings where available, and program-wide problems and notes.",
    schema,
    run,
};

fn schema() -> Value {
    obj(
        json!({
                "path": { "type": "string", "description": "Trusted local NC file under the headless server's working directory." },
                "dialect": {
                    "type": ["string", "null"],
                    "enum": ["rs274", "fanuc", "haas", "linuxcnc", "tormach", "grblhal", "tinyg", "carvera", null],
                    "default": "rs274"
                },
                "tool_map": {
                    "type": ["object", "null"],
                    "description": "Decimal tool-number keys, e.g. {\"7\": \"End Mill\"}. Other T numbers use document tool numbers.",
                    "additionalProperties": { "type": "string" }
                },
                "setup": { "type": ["string", "null"], "description": "Document setup name. Defaults to the active setup." },
                "initial_position_mm": {
                    "type": "array", "minItems": 3, "maxItems": 3,
                    "items": { "type": "number", "minimum": -MAX_ABS_MM, "maximum": MAX_ABS_MM },
                    "description": "Actual initial tool tip [X, Y, Z] in millimetres, in the work frame of the first motion."
                }
        }),
        &["path", "initial_position_mm"],
    )
}

fn dialect(name: Option<&str>) -> Result<Dialect, String> {
    Ok(match name.unwrap_or("rs274") {
        "rs274" => Dialect::rs274(),
        "fanuc" => Dialect::fanuc(),
        "haas" => Dialect::haas(),
        "linuxcnc" => Dialect::linuxcnc(),
        "tormach" => Dialect::tormach(),
        "grblhal" => Dialect::grblhal(),
        "tinyg" => Dialect::tinyg(),
        "carvera" => Dialect::carvera(),
        other => return Err(format!("unsupported dialect '{other}'")),
    })
}

fn initial_position(args: &Map<String, Value>) -> Result<Point3, String> {
    let coords = opt_nums::<3>(args, "initial_position_mm")?
        .ok_or("initial_position_mm is required: give the actual initial tool position")?;
    if coords.iter().any(|n| n.abs() > MAX_ABS_MM) {
        return Err(format!(
            "initial_position_mm must be within +/-{MAX_ABS_MM} mm"
        ));
    }
    Ok(point(coords))
}

fn tool_map(args: &Map<String, Value>) -> Result<Vec<(u32, String)>, String> {
    match args.get("tool_map") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Object(map)) => map
            .iter()
            .map(|(key, value)| {
                let number = key
                    .parse::<u32>()
                    .ok()
                    .filter(|n| n.to_string() == *key)
                    .ok_or_else(|| format!("tool_map key '{key}' must be a decimal T number"))?;
                let name = value
                    .as_str()
                    .filter(|name| !name.trim().is_empty())
                    .ok_or_else(|| format!("tool_map T{number} must name a document tool"))?;
                Ok((number, name.to_owned()))
            })
            .collect(),
        Some(_) => Err(
            "tool_map must be an object mapping decimal T numbers to document tool names".into(),
        ),
    }
}

fn read_nc(path: &Path) -> Result<String, String> {
    // This path check is a convention for trusted local inputs. A directory
    // component can still be replaced between canonicalization and open.
    let root_error = |e| format!("cannot resolve the headless server's working directory: {e}");
    let cwd = std::env::current_dir().map_err(root_error)?;
    let root = cwd.canonicalize().map_err(root_error)?;
    let out_of_scope = "NC path must resolve inside the headless server's working directory";
    let relative = if path.is_absolute() {
        path.strip_prefix(&cwd)
            .or_else(|_| path.strip_prefix(&root))
            .map_err(|_| out_of_scope)?
    } else {
        path
    };
    if relative
        .components()
        .any(|c| !matches!(c, Component::CurDir | Component::Normal(_)))
    {
        return Err(out_of_scope.into());
    }
    let unreadable = |e| format!("cannot read NC path '{}': {e}", path.display());
    let resolved = root.join(relative).canonicalize().map_err(unreadable)?;
    if !resolved.starts_with(&root) {
        return Err(out_of_scope.into());
    }
    let bytes = read_bounded_regular_file(&resolved, MAX_NC_BYTES).map_err(|e| match e {
        RegularFileReadError::Io(e) => unreadable(e),
        RegularFileReadError::NotRegular => "NC path must name a regular file".into(),
        RegularFileReadError::TooLarge => "NC file exceeds the 16 MiB limit".into(),
    })?;
    String::from_utf8(bytes).map_err(|_| "NC file must be valid UTF-8".into())
}

fn run(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let path = req_str(args, "path")?;
    let mut dialect = dialect(opt_str(args, "dialect")?)?;
    dialect.initial_position = initial_position(args)?;
    let parse = ParseOptions {
        dialect,
        ..Default::default()
    };
    let opts = NcSimOptions {
        setup: setup_or_active(env, args)?,
        initial_position_known: true,
        tool_map: tool_map(args)?,
        ..Default::default()
    };
    let text = read_nc(Path::new(path))?;
    let program = camcraft_gcode::parse_with_move_limit(&text, &parse, MAX_NC_MOVES)
        .map_err(|e| NcSimError::Parse(e.to_string()).to_string())?;
    let report = nc_sim::simulate_nc(&env.world, &program, &opts).map_err(|err| {
        if let NcSimError::UnmappedTools { numbers, .. } = &err
            // The simulator lists unmapped numbers in first-use order.
            && let Some(&tool) = numbers.first()
            && let Some(line) = program.sections.iter()
                .filter(|section| section.tool_number == Some(tool))
                .find_map(|section| section.move_lines.first())
        {
            return format!("line {line}: {err}");
        }
        err.to_string()
    })?;
    Ok(report_json(&report))
}

fn kind_name(kind: NcFindingKind) -> &'static str {
    match kind {
        NcFindingKind::Gouge => "gouge",
        NcFindingKind::RapidInPart => "rapid_in_part",
        NcFindingKind::RapidInStock => "rapid_in_stock",
        NcFindingKind::RapidNotJudged => "rapid_not_judged",
        NcFindingKind::Body => "body",
        NcFindingKind::Fixture => "fixture",
        NcFindingKind::Machine => "machine",
        NcFindingKind::Path => "path",
    }
}

fn report_json(report: &NcSimReport) -> Value {
    let xyz = |p: Point3| [p.x, p.y, p.z];
    let deviation = report.deviation.as_ref().map(|d| {
        json!({
            "rest_cells": d.rest_cells, "gouge_cells": d.gouge_cells,
            "rest_volume_mm3": d.rest_volume, "gouge_volume_mm3": d.gouge_volume,
            "max_rest_mm": d.max_rest, "max_gouge_mm": d.max_gouge,
            "max_rest_at_mm": d.max_rest_at.map(xyz), "max_gouge_at_mm": d.max_gouge_at.map(xyz)
        })
    });
    let sections: Vec<_> = report
        .sections
        .iter()
        .map(|s| {
            json!({
                "index": s.index, "tool_number": s.tool_number, "tool": s.tool,
                "move_count": s.moves, "first_line": (s.first_line > 0).then_some(s.first_line)
            })
        })
        .collect();
    let findings: Vec<_> = report
        .findings
        .iter()
        .map(|f| {
            json!({
                "line": (f.line > 0).then_some(f.line), "section": f.section,
                "kind": kind_name(f.kind), "message": f.message
            })
        })
        .collect();
    json!({
        "section_count": sections.len(),
        "move_count": report.sections.iter().map(|s| s.moves).sum::<usize>(),
        "sections": sections,
        "stock": {
            "cells_x": report.stock.cells_x, "cells_y": report.stock.cells_y,
            "cell_mm": report.stock.cell_mm, "max_top_z_mm": report.stock.max_top_z_mm
        },
        "tolerance_mm": report.tol,
        "deviation": deviation,
        "findings": findings,
        "program_problems": report.program_problems,
        "notes": report.notes
    })
}
