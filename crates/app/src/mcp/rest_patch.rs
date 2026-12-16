//! #5857: the 2D Pocket's `rest` row of `list_operation_types`. The patch
//! itself is read by the params-patch door of the operation commands
//! (`commands::operation::params_patch`, #6883): an omitted key keeps its
//! value, a stated value sets it, `null` resets it, `"rest": null` turns
//! the group off, and a key the group does not have is refused by name.
//!
//! Provenance: our own MCP surface over this project's rest group.

use crate::operation::rest_op::edit::FIELDS;
use serde_json::{Map, Value, json};

/// How the group is edited, as `list_operation_types` says it.
const REST_EDIT_RULE: &str = "an omitted key keeps its value; a stated value sets it; null resets the key to its default (\"defaults\"); \"rest\": null turns rest machining off; a group that is off starts from the defaults";

/// #5857: the Pocket's `rest` row of `list_operation_types` states how
/// the group is edited and the default of each key, from the table the
/// editor reads.
pub(in crate::mcp) fn annotate(key: &str, fields: &mut [Value]) {
    if key != "pocket" {
        return;
    }
    if let Some(row) = fields.iter_mut().find(|r| r["name"] == "rest") {
        let defaults: Map<String, Value> = FIELDS.iter().map(|(n, d)| ((*n).to_owned(), d.parse::<f64>().map_or_else(|_| json!(d), |v| json!(v)))).collect();
        row["defaults"] = Value::Object(defaults);
        row["edit"] = json!(REST_EDIT_RULE);
    }
}
