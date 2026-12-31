//! The Probe operation's fields with a special value, for
//! `list_operation_types` (#7132): `set_wcs` writes G54..G59 and takes
//! `null` for measure only; `size` skips an axis at 0. The schema states
//! both, so a caller does not find the meaning in the source.
//!
//! Provenance: our own words over this project's probe parameters and
//! general touch-probe practice (work offset set vs. measure and report).

use serde_json::{json, Value};

/// What `set_wcs` does, its default and how to measure only.
const SET_WCS: &str = "The work offset that the found position writes: 0..5 = G54..G59 (0 = G54), written by the post as a G10 work-offset set. A new Probe operation defaults to 0, so it moves G54 unless told otherwise. null = measure only: no work offset is written; the program reports the deviation and stops for the operator. Send \"set_wcs\": null in add_operation or edit_operation params to measure only. -1 is not a value here.";

/// What `size` means, and its 0.
const SIZE: &str = "Rectangular boss / pocket modes only: the nominal size [X, Y] in mm. 0 skips that axis (a web or a slot); both 0 is refused. The other modes do not read it.";

/// Adds the description (and for `set_wcs` the null and slot range) to
/// the Probe kind's special-value fields.
pub(super) fn annotate(key: &str, fields: &mut [Value]) {
    if key != "probe" {
        return;
    }
    for field in fields.iter_mut() {
        if field["name"] == "set_wcs" {
            field["description"] = json!(SET_WCS);
            field["nullable"] = json!(true);
            field["range"] = json!({ "min": 0, "max": 5, "unit": "slot" });
        } else if field["name"] == "size" {
            field["description"] = json!(SIZE);
        }
    }
}
