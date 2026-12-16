//! #6548: the file omits a stated Clearance link and a default ramp angle on a 2D Contour.
//! Keep these known values when checking that the typed round trip honored a patch.
//! Provenance: our own params-patch check (`params_patch`); no vendor material.

use serde_json::{Map, Value};

pub(super) fn keep_contour_defaults(key: &str, patch: &Map<String, Value>, back: &mut Map<String, Value>) {
    if key != "contour" {
        return;
    }
    let Some(stated) = patch.get("links").and_then(Value::as_object) else {
        return;
    };
    let clearance = stated.get("level").filter(|level| level.as_str() == Some("clearance"));
    let angle = stated.get("ramp_angle").filter(|angle| {
        angle.as_f64() == Some(crate::links::Links::PLANAR.ramp_angle)
    });
    for (field, value) in [("level", clearance), ("ramp_angle", angle)] {
        let Some(value) = value else { continue };
        let links = back.entry("links").or_insert_with(|| Value::Object(Map::new()));
        if let Some(links) = links.as_object_mut() {
            links.entry(field).or_insert_with(|| value.clone());
        }
    }
}
