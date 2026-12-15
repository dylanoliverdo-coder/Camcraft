//! The MCP `list_tool_catalog` tool (#3543): the built-in tool catalog,
//! filtered. The whole catalog is about 30 KB, more than the AI chat
//! panel's cap on one tool reply, so a model can narrow it by tool kind,
//! a diameter range and a text query, and ask for a compact row of each
//! tool. With no arguments the reply is the whole catalog, as before.
//!
//! Provenance: our own tool surface over this repo's tool catalog; no
//! vendor material consulted.

use serde_json::{json, Map, Value};

use super::tools::opt_str;
use crate::project;
use crate::script::Env;

pub(super) fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": { "type": "string", "description": "Only tools of this kind, the \"kind\" word of a definition (for example \"drill\", \"end_mill\", \"ball_nose\", \"tap\")." },
            "min_diameter": { "type": "number", "description": "Only tools of at least this diameter, in mm." },
            "max_diameter": { "type": "number", "description": "Only tools of at most this diameter, in mm." },
            "query": { "type": "string", "description": "Only tools whose name holds this text (case is ignored)." },
            "compact": { "type": "boolean", "description": "Each tool as name, kind, diameter, corner radius and flutes only (no full definition)." }
        },
        "required": [],
        "additionalProperties": false
    })
}

fn opt_mm(a: &Map<String, Value>, key: &str) -> Result<Option<f64>, String> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_f64() {
            Some(d) if d.is_finite() && d >= 0.0 => Ok(Some(d)),
            _ => Err(format!("\"{key}\" must be a diameter in mm, zero or more, got {v}")),
        },
    }
}

/// The filter of one call, read and checked before the catalog is.
struct Filter {
    kind: Option<String>,
    min: Option<f64>,
    max: Option<f64>,
    query: Option<String>,
}

impl Filter {
    fn read(a: &Map<String, Value>) -> Result<Self, String> {
        let (min, max) = (opt_mm(a, "min_diameter")?, opt_mm(a, "max_diameter")?);
        if let (Some(lo), Some(hi)) = (min, max)
            && lo > hi
        {
            return Err(format!("\"min_diameter\" {lo} is more than \"max_diameter\" {hi}"));
        }
        Ok(Filter {
            kind: opt_str(a, "kind")?.map(str::to_owned),
            min,
            max,
            query: opt_str(a, "query")?.map(str::to_lowercase),
        })
    }

    fn keeps(&self, name: &str, def: &Value) -> bool {
        let d = def["diameter"].as_f64().unwrap_or(0.0);
        self.kind.as_deref().is_none_or(|k| def["kind"] == json!(k))
            && self.min.is_none_or(|lo| d >= lo - 1e-9)
            && self.max.is_none_or(|hi| d <= hi + 1e-9)
            && self.query.as_deref().is_none_or(|q| name.to_lowercase().contains(q))
    }
}

/// The compact row of one tool: what a pick needs, not the whole shape.
/// Each row has the five keys that the docs name (`corner_r` and `flutes`
/// too, `null` when the definition has none), so a reader can rely on them.
fn compact_row(name: &str, def: &Value) -> Value {
    json!({ "name": name, "kind": def["kind"], "diameter": def["diameter"], "corner_r": def["corner_r"], "flutes": def["flutes"] })
}

pub(super) fn list_tool_catalog(_env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let filter = Filter::read(a)?;
    let compact = super::compact::flag(a, "compact")?;
    let catalog: Vec<(&str, Value)> = crate::tools::catalog().iter().map(|(n, t)| (*n, project::tool_to_json(t))).collect();
    if let Some(k) = &filter.kind
        && !catalog.iter().any(|(_, d)| d["kind"] == json!(k))
    {
        let mut kinds: Vec<String> = catalog.iter().filter_map(|(_, d)| d["kind"].as_str().map(str::to_owned)).collect();
        kinds.sort();
        kinds.dedup();
        return Err(format!("the catalog has no tool of kind \"{k}\"; its kinds are: {}", kinds.join(", ")));
    }
    let total = catalog.len();
    let tools: Vec<Value> = catalog
        .into_iter()
        .filter(|(n, d)| filter.keeps(n, d))
        .map(|(n, d)| if compact { compact_row(n, &d) } else { json!({ "name": n, "definition": d }) })
        .collect();
    Ok(json!({ "count": tools.len(), "of": total, "tools": tools }))
}
