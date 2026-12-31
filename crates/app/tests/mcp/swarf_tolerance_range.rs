//! #4855: `list_operation_types` states the Swarf and Advanced Swarf
//! `tolerance` range, the bound their command doors refuse past
//! (`operation::SWARF_TOLERANCE_MAX`), so a caller reads it instead of
//! finding it by trial.
//! Provenance: our own tests over the MCP surface (#5639's `kind_ranges`).
//!
//! Gate map: covers app::mcp (kind_ranges).

use super::Client;
use camcraft_app::operation::SWARF_TOLERANCE_MAX;
use serde_json::json;

#[test]
fn list_operation_types_states_the_swarf_tolerance_range() {
    let mut c = Client::new();
    let listed = c.ok("list_operation_types", json!({}));
    for key in ["swarf", "advanced_swarf"] {
        let kind = listed["kinds"]
            .as_array()
            .and_then(|k| k.iter().find(|k| k["key"] == key))
            .cloned()
            .unwrap_or_else(|| panic!("{key} is listed"));
        let field = kind["fields"]
            .as_array()
            .and_then(|f| f.iter().find(|f| f["name"] == "tolerance"))
            .cloned()
            .unwrap_or_else(|| panic!("{key}: tolerance listed: {}", kind["fields"]));
        assert_eq!(field["range"], json!({ "min": 0.0, "max": SWARF_TOLERANCE_MAX, "unit": "mm" }), "{key}: {field}");
        assert_eq!(SWARF_TOLERANCE_MAX, 1.0);
    }
}
