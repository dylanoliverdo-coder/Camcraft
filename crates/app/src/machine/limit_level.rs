//! #9818: a limit of a machine file that stands one level too high.
//!
//! The reader looks for a limit inside its block (`spindle.max_speed`,
//! `parts.X.max_normal_speed`). Where the block itself is a number, a word
//! or a list, or where the limit stands beside its block, the reader finds
//! nothing, and the machine has no limit. Each such place is refused here by
//! name, with the value. An absent block and a `null` stay legal: they state
//! nothing.
//!
//! Provenance: our own rules, from the `.mch` layout in
//! `assets/machines/AGENTS.md`; no vendor validator or file was consulted.

use serde_json::{Map, Value};

use super::validate::{head_parts, Refusal};

const SPEEDS: &str = "/controller/synced_configuration/parts";
const SPINDLE_FORM: &str = "{ \"min_speed\": .., \"max_speed\": .. }";
const AXIS_FORM: &str = "{ \"max_normal_speed\": .., \"max_rapid_speed\": .. }";

/// Each limit that the reader cannot see because of its level. `axes` has
/// the names of the axes of the kinematics tree.
pub(super) fn validate(v: &Value, axes: &[&str], out: &mut Vec<Refusal>) {
    block("kinematics.default.units", v.pointer("/kinematics/default/units"), "{ \"length\": \"mm\" }", out);
    block("tooling", v.get("tooling"), "{ \"number_of_tools\": .. }", out);
    for head in head_parts(v) {
        block("spindle", head.get("spindle"), SPINDLE_FORM, out);
        block("tool_station", head.get("tool_station"), "{ \"max_tool_length\": .. }", out);
        for k in ["min_speed", "max_speed", "power"] {
            if let Some(x) = head.get(k).filter(|x| !x.is_null()) {
                out.push(refusal(format!("spindle {k}"), format!("{x} stands on the head, it must stand in its \"spindle\" object")));
            }
        }
    }
    let controller = v.get("controller");
    let synced = v.pointer("/controller/synced_configuration");
    block("controller", controller, "{ \"synced_configuration\": { .. } }", out);
    block("controller.synced_configuration", synced, "{ \"parts\": { \"X\": { .. } } }", out);
    for (at, map) in [("controller", controller), ("controller.synced_configuration", synced)] {
        if let Some(map) = map.and_then(Value::as_object) {
            beside_the_parts(at, map, axes, out);
        }
    }
    if let Some(parts) = v.pointer(SPEEDS).and_then(Value::as_object) {
        for (letter, x) in parts {
            block(&format!("controller.synced_configuration.parts.{letter}"), Some(x), AXIS_FORM, out);
        }
    }
}

fn refusal(key: impl Into<String>, rule: String) -> Refusal {
    Refusal { key: key.into(), rule }
}

/// A stated block must be an object.
fn block(key: &str, x: Option<&Value>, form: &str, out: &mut Vec<Refusal>) {
    if let Some(x) = x.filter(|x| !x.is_null() && !x.is_object()) {
        out.push(refusal(key, format!("{x} must be an object like {form}")));
    }
}

/// An axis entry, or a speed, that stands in `map` and not in
/// `controller.synced_configuration.parts`.
fn beside_the_parts(at: &str, map: &Map<String, Value>, axes: &[&str], out: &mut Vec<Refusal>) {
    let speed = |k: &str| matches!(k, "max_normal_speed" | "max_rapid_speed");
    for (k, x) in map.iter().filter(|(_, x)| !x.is_null()) {
        let states_a_speed = x.as_object().is_some_and(|o| o.keys().any(|k| speed(k)));
        if speed(k) || states_a_speed || axes.iter().any(|a| a.eq_ignore_ascii_case(k)) {
            out.push(refusal(
                format!("{at}.{k}"),
                format!("{x} must stand in controller.synced_configuration.parts, by axis letter"),
            ));
        }
    }
}
