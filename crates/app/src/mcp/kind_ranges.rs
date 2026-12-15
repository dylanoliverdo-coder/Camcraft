//! The bounded fields of an operation kind for `list_operation_types`
//! (#5639): a field whose command door takes only a closed range states
//! that range (`"range": { "min", "max", "unit" }`), so a caller reads
//! the limit instead of finding it by trial.
//!
//! Provenance: our own view over this repo's operation parameter rules.

use serde_json::{json, Value};

/// A field with a closed range: (name, min, max, unit).
type Bounded = (&'static str, f64, f64, &'static str);

/// The bounded fields of the kind `key`, the same numbers that
/// `OpParams::named_refusal` refuses by.
fn bounded(key: &str) -> Vec<Bounded> {
    match key {
        "multi_axis_deburr" => {
            let cap = crate::multiaxis::MAX_TILT_CAP_DEG;
            vec![("max_tilt_deg", 0.0, cap, "deg"), ("lead_deg", 0.0, cap, "deg"), ("lag_deg", 0.0, cap, "deg")]
        }
        // #4855: the swarf finish budget (above 0, by `is_sane`).
        "swarf" | "advanced_swarf" => vec![("tolerance", 0.0, crate::operation::SWARF_TOLERANCE_MAX, "mm")],
        _ => Vec::new(),
    }
}

/// Adds `"range"` to each listed field of the kind `key` that has one.
pub(super) fn annotate(key: &str, fields: &mut [Value]) {
    for (name, min, max, unit) in bounded(key) {
        if let Some(field) = fields.iter_mut().find(|f| f["name"] == name) {
            field["range"] = json!({ "min": min, "max": max, "unit": unit });
        }
    }
}
