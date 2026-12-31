//! #7132: a Probe operation's `set_wcs` in a params patch is 0..=5 (write
//! G54..G59 from the found position) or `null` (measure only). Any other
//! value - `-1`, the post protocol's word for "none", or a slot past G59 -
//! is refused by name with the spelling to use, not by serde's type text.
//!
//! Provenance: our own patch rule over this project's probe parameters.

use serde_json::{Map, Value};

/// The refusal for a stated `set_wcs` outside 0..=5 and not null.
pub(super) fn check(key: &str, patch: &Map<String, Value>) -> Result<(), String> {
    if key != "probe" {
        return Ok(());
    }
    let Some(v) = patch.get("set_wcs") else {
        return Ok(());
    };
    if v.is_null() || v.as_u64().is_some_and(|s| s <= 5) {
        return Ok(());
    }
    Err(format!(
        "bad params patch: set_wcs {v} - give 0..5 to write G54..G59 from the found position (0 = G54), or null to measure only (no work offset is written; the program reports the deviation and stops for the operator)"
    ))
}
