//! The params patch of an operation (#6883): a JSON merge patch (RFC 7386)
//! over the kind's field object, read back as typed `OpParams`, with every
//! stated key that the typed round trip does not keep refused by name. The
//! operation commands take a patch through this door
//! (`CreateOperation::with_params_patch`, `EditOperationParams::with_params_patch`),
//! so each front end that edits by patch gets the same refusals; MCP only
//! parses its arguments.
//!
//! Provenance: our own patch reader over this project's params encoding
//! (moved from the MCP edit tools); RFC 7386 for the merge rule.

mod bore_defaults;
mod ctor;
mod fields;
mod links_stated;
pub(crate) mod nested_keys;
mod probe_wcs;
mod rest;
mod stepover_unread;

use fields::{fields_of, merged_key_context};
use nested_keys::lost;

use crate::operation::{self, OpParams};
use crate::project;

use serde_json::{json, Map, Value};

/// `patch` over `base`, read back as domain params; a 2D Pocket's `rest`
/// group is a typed edit (#5857). `tool_diameter` (mm) seeds the previous
/// tool of a rest group that is turned on. Refused by name, never dropped.
pub(crate) fn patched_with(base: &OpParams, patch: &Value, tool_diameter: Option<f64>) -> Result<OpParams, String> {
    rest::patched_with(base, patch, tool_diameter)
}

/// The merge patch (JSON merge patch, RFC 7386, over the kind's field
/// object). A key the kind does not have is refused by name - serde
/// would drop it, and a silently dropped edit reads as "done as asked".
fn merged(base: &OpParams, patch: &Value) -> Result<OpParams, String> {
    let Value::Object(patch) = patch else {
        return Err("\"params\" must be an object of fields".into());
    };
    let Value::Object(tagged) = project::params_to_json(base) else {
        return Err("the operation's parameters could not be read".into());
    };
    let Some((key, Value::Object(mut fields))) = tagged.into_iter().next() else {
        return Err("the operation's parameters could not be read".into());
    };
    let mut patch_owned = patch.clone();
    project::migrate_legacy_patch(&key, &mut patch_owned);
    let patch = &patch_owned;
    fields::prepare_links_patch(base, patch, &mut fields)?;
    fields::prepare_infeed_plan_patch(base, patch, &mut fields);
    probe_wcs::check(&key, patch)?;
    if patch.contains_key("pass_start") {
        let reason = match base {
            OpParams::Face { .. } => Some("Face has no pass order: its rows run edge to edge across the face, so there is no inside or outside to start from"),
            OpParams::Slot { .. } => Some("Slot has no pass order. Each depth has one continuous pass. A tool-width cut follows the centerline. A wider cut connects rows."),
            OpParams::TrochoidalSlot { .. } => Some(operation::TROCHOIDAL_SLOT_NO_PASS_ORDER),
            _ => None,
        };
        if let Some(reason) = reason {
            return Err(format!("bad params patch: pass_start - {reason}"));
        }
    }
    for (k, v) in patch {
        merge(fields.entry(k.clone()).or_insert(Value::Null), v);
        if v.is_null() {
            fields.remove(k);
        }
    }
    fields::finalize_links_fields(base, patch, &mut fields)?;
    let mut tagged = Map::new();
    tagged.insert(key.clone(), Value::Object(fields));
    let tagged = Value::Object(tagged);
    let next = project::params_from_json(&tagged).map_err(|e| {
        let mut context = Vec::new();
        if e.contains("expected map with a single key") {
            merged_key_context(&Value::Object(fields_of(base)), &tagged[&key], "", &mut context);
        }
        let detail = if context.is_empty() { String::new() } else {
            format!("; merged object keys: {}; use null to remove unwanted keys before changing shape", context.join("; "))
        };
        format!("bad params patch: {e}{detail}")
    })?;
    let Value::Object(back) = project::params_to_json(&next) else {
        return Err("the patched parameters could not be read back".into());
    };
    let mut back = back.get(&key).and_then(Value::as_object).cloned().unwrap_or_default();
    // The project DTO omits a zero wire taper. Use the typed value when
    // checking the patch so an explicit return to vertical is accepted.
    if let OpParams::WireContour(wire) = &next {
        back.insert("taper_deg".into(), json!(wire.taper_deg));
    }
    // #6144: so is a probe's zero size - the command door names it.
    if let OpParams::Probe { size, .. } = &next {
        back.insert("size".into(), json!(size));
    }
    bore_defaults::check(&next, patch)?; // #9466
    fields::restore_override_defaults(&next, &mut back);
    bore_defaults::restore(&next, &mut back);
    // Opt-in fields (`blend_turns`, `minimum_cone_radius`) are omitted at their false/zero
    // default, but a literal patch of that default is still a known field: it is kept when a
    // true/positive probe would have come back.
    links_stated::keep_contour_defaults(&key, patch, &mut back); // #6548
    for (k, v) in patch {
        let opt_in = (*v == Value::Bool(false) || v.as_f64() == Some(0.0))
            && opt_in_kept(&key, &fields_of(base), k, v.is_boolean());
        let corner_relief =
            k == "corner_relief" && corner_relief_kept(&key, &fields_of(base));
        if !back.contains_key(k) && (opt_in || corner_relief) {
            back.insert(k.clone(), v.clone());
        } else if k == "pass_start" && *v == json!("auto") && !back.contains_key(k) && pass_start_kept(&key, &fields_of(base)) {
            // #3316: `auto` is never written, so it never comes back.
            back.insert(k.clone(), v.clone());
        } else if k == "picks" && base.kind() != operation::OpType::Probe && let Some(req) = v.as_object() {
            // #3339: empty `picks` / empty role lists are skipped on save.
            let mut bp = back.get("picks").and_then(Value::as_object).cloned().unwrap_or_default();
            for role in ["start", "exit"] {
                if req.get(role) == Some(&json!([])) && !bp.contains_key(role) {
                    bp.insert(role.into(), json!([]));
                }
            }
            back.insert("picks".into(), Value::Object(bp));
        }
    }
    // #4783: `lost` does not see into a list; a key there is probed.
    let reads = |probe: &Map<String, Value>| {
        let mut base_fields = fields_of(base);
        fields::prepare_infeed_plan_patch(base, probe, &mut base_fields);
        let mut fields = Value::Object(base_fields);
        merge(&mut fields, &Value::Object(probe.clone()));
        project::params_from_json(&json!({ key.as_str(): fields })).is_ok()
    };
    // #3218: an empty list or text of another known field is not written back either.
    nested_keys::kept_empty(patch, &mut back, &reads);
    if let Some(path) = lost(patch, &back, "") {
        return Err(format!("bad params patch: unknown field {path} - a {key} operation has no field \"{path}\"; see list_operation_types"));
    }
    if let Some(path) = nested_keys::in_lists(patch, &back, &reads) {
        return Err(format!("bad params patch: unknown field {path} - a {key} operation has no field \"{path}\"; see list_operation_types"));
    }
    Ok(next)
}

fn probe_kept(key: &str, fields: &Map<String, Value>, k: &str, val: Value) -> bool {
    let mut probe = fields.clone();
    probe.insert(k.to_owned(), val);
    project::params_from_json(&json!({ key: probe }))
        .map(|p| fields_of(&p).contains_key(k))
        .unwrap_or(false)
}

/// True when `key` has an opt-in field `k`: a true (boolean) or positive
/// (number) probe survives the typed round-trip. A boolean flag must come
/// back `true`. A misspelled key never does.
fn opt_in_kept(key: &str, fields: &Map<String, Value>, k: &str, boolean: bool) -> bool {
    let mut probe = fields.clone();
    probe.insert(
        k.to_owned(),
        if boolean { Value::Bool(true) } else { Value::from(1.0) },
    );
    project::params_from_json(&json!({ key: probe }))
        .map(|p| {
            let back = fields_of(&p);
            if boolean {
                back.get(k) == Some(&Value::Bool(true))
            } else {
                back.contains_key(k)
            }
        })
        .unwrap_or(false)
}

fn corner_relief_kept(key: &str, fields: &Map<String, Value>) -> bool {
    probe_kept(key, fields, "corner_relief", json!({ "kind": "dogbone" }))
}

/// True when the kind `key` has the `pass_start` field (#3316): a value
/// off `auto` survives the typed round-trip.
fn pass_start_kept(key: &str, fields: &Map<String, Value>) -> bool {
    probe_kept(key, fields, "pass_start", json!("outside"))
}

pub(crate) fn merge(target: &mut Value, patch: &Value) {
    match (target, patch) {
        (Value::Object(t), Value::Object(p)) => {
            for (k, v) in p {
                if v.is_null() {
                    t.remove(k);
                } else {
                    merge(t.entry(k.clone()).or_insert(Value::Null), v);
                }
            }
        }
        (t, p) => *t = p.clone(),
    }
}

