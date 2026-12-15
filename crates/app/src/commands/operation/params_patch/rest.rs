//! #5857: the 2D Pocket's `rest` group in an MCP params patch is read as a
//! typed edit (`operation::rest_op::edit`), not merged into the project
//! encoding. The file skips a default (`source` at `entered_tool`), so a
//! merge patch checked against the written keys could not tell a stated
//! default from an unknown key (#5642). Here each key of the group is
//! read by name:
//!
//! - an omitted key keeps its value; a stated value sets it;
//! - `null` resets the key to its default (`list_operation_types` lists
//!   the defaults); `"rest": null` turns the group off;
//! - a group that is off starts from the defaults, as the page's switch;
//! - a key the group does not have is refused by name.
//!
//! Other kinds, and the other keys of a Pocket patch, keep the merge patch.
//!
//! Provenance: our own params-patch door over this project's rest group
//! (moved from the MCP surface, #6883).

use crate::machining2d::RestSource;
use crate::operation::OpParams;
use crate::operation::rest_op::edit::{FIELDS, Field, RestEdit, RestFields};
use serde_json::Value;

/// The words of `source`, as the project file spells them.
const SOURCES: [(&str, RestSource); 2] =
    [("entered_tool", RestSource::EnteredTool), ("previous_operations", RestSource::PreviousOperations)];

/// `patch` over `base`: a 2D Pocket's `rest` key as a typed edit, every
/// other key through the merge patch (`super::merged`). `tool_diameter`
/// (mm) seeds the previous tool of a group that is turned on.
pub(super) fn patched_with(base: &OpParams, patch: &Value, tool_diameter: Option<f64>) -> Result<OpParams, String> {
    let (OpParams::Pocket { .. }, Value::Object(p)) = (base, patch) else {
        return super::merged(base, patch);
    };
    let Some(rest) = p.get("rest") else {
        return super::merged(base, patch);
    };
    let edit = parse(rest)?;
    let mut others = p.clone();
    others.remove("rest");
    let mut next = super::merged(base, &Value::Object(others))?;
    if let OpParams::Pocket { rest, .. } = &mut next {
        *rest = edit.apply(*rest, tool_diameter);
    }
    Ok(next)
}

/// The `rest` value of a patch as an edit; a key or a value that the
/// group does not take is refused by name.
fn parse(v: &Value) -> Result<RestEdit, String> {
    let keys = match v {
        Value::Null => return Ok(RestEdit::Off),
        Value::Object(o) => o,
        other => {
            return Err(format!(
                "bad params patch: rest - {other} is not a rest group: give an object of its fields, or null to turn rest machining off"
            ));
        }
    };
    let mut f = RestFields::default();
    for (k, x) in keys {
        match k.as_str() {
            "source" => f.source = word(x)?,
            "previous_tool_diameter" => f.previous_tool_diameter = number(k, x)?,
            "previous_corner_radius" => f.previous_corner_radius = number(k, x)?,
            "previous_stock_to_leave" => f.previous_stock_to_leave = number(k, x)?,
            "allowance" => f.allowance = number(k, x)?,
            _ => {
                let names: Vec<&str> = FIELDS.iter().map(|(n, _)| *n).collect();
                return Err(format!(
                    "bad params patch: unknown field rest.{k} - a pocket operation has no field \"rest.{k}\"; the rest group takes: {}",
                    names.join(", ")
                ));
            }
        }
    }
    Ok(RestEdit::On(f))
}

fn word(x: &Value) -> Result<Field<RestSource>, String> {
    if x.is_null() {
        return Ok(Field::Reset);
    }
    SOURCES.iter().find(|(w, _)| x.as_str() == Some(*w)).map(|(_, s)| Field::Set(*s)).ok_or_else(|| {
        let words: Vec<&str> = SOURCES.iter().map(|(w, _)| *w).collect();
        format!("bad params patch: rest.source - {x} is not one of {}; null resets it to entered_tool", words.join("|"))
    })
}

fn number(k: &str, x: &Value) -> Result<Field<f64>, String> {
    if x.is_null() {
        return Ok(Field::Reset);
    }
    x.as_f64()
        .map(Field::Set)
        .ok_or_else(|| format!("bad params patch: rest.{k} - {x} is not a number (mm); null resets it to its default"))
}
