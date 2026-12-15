//! Typed parameter-patch fields and omitted defaults of the params-patch door (#6883).
//! Provenance: existing CamCraft JSON merge-patch handling; explicit override clearing for #4717;
//! the listed word of a default that the file skips, #5642.

use crate::links::Link;
use crate::machining2d::RestSource;
use crate::machining3d::Entry3D;
use crate::operation::{ChainSide, OpParams};
use crate::project;
use serde_json::{Map, Value, json};

fn same_number(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x.to_bits() == y.to_bits(),
        _ => a == b,
    }
}

/// Validate overlapping `Contour` legacy/modern keys in `patch` and expand
/// `base.links` into `fields["links"]` before merging a `links` patch (#6822).
pub(super) fn prepare_links_patch(base: &OpParams, patch: &Map<String, Value>, fields: &mut Map<String, Value>) -> Result<(), String> {
    let OpParams::Contour { links, .. } = base else {
        return Ok(());
    };
    let lp = patch.get("links").and_then(Value::as_object);
    if let (Some(top), Some(nested)) = (
        patch.get("ramp_angle").filter(|v| !v.is_null()),
        lp.and_then(|o| o.get("ramp_angle")).filter(|v| !v.is_null()),
    ) && !same_number(top, nested)
    {
        return Err("bad params patch: conflicting ramp_angle and links.ramp_angle - set only one".into());
    }
    if let (Some(ll), Some(lp)) = (patch.get("level_link").and_then(Value::as_str), lp) {
        let bad_transition = match ll {
            "stay_down_ramp" => lp.get("transition").is_some_and(|v| !v.is_null() && v.as_str() != Some("ramp")),
            "retract_reenter" => lp.get("transition").is_some_and(|v| !v.is_null()),
            _ => false,
        };
        if bad_transition {
            return Err(format!("bad params patch: conflicting level_link \"{ll}\" and links.transition - set only one"));
        }
        let bad_level = match ll {
            "stay_down_ramp" => lp.get("level").is_some_and(|v| !v.is_null() && v.as_str() != Some("keep_down")),
            "retract_reenter" => lp.get("level").is_some_and(|v| !v.is_null() && v.as_str() != Some("clearance")),
            _ => false,
        };
        if bad_level {
            return Err(format!("bad params patch: conflicting level_link \"{ll}\" and links.level - set only one"));
        }
    }
    if !patch.contains_key("links") || patch.contains_key("level_link") {
        return Ok(());
    }
    if let Ok(full_links) = serde_json::to_value(project::links_full_dto(links)) {
        fields.insert("links".into(), full_links);
    }
    fields.remove("level_link");
    if !patch.contains_key("ramp_angle") {
        fields.remove("ramp_angle");
    }
    Ok(())
}

/// Clear shadowed `Contour` `links` fields after merge and refuse mutually
/// exclusive `links.approach` compensation flags across all `links`-bearing ops.
pub(super) fn finalize_links_fields(base: &OpParams, patch: &Map<String, Value>, fields: &mut Map<String, Value>) -> Result<(), String> {
    if matches!(base, OpParams::Contour { .. })
        && let Some(Value::Object(fl)) = fields.get_mut("links")
    {
        let lp = patch.get("links").and_then(Value::as_object);
        let has_non_null = |key: &str| lp.is_some_and(|o| o.get(key).is_some_and(|v| !v.is_null()));
        if patch.get("ramp_angle").is_some_and(|v| !v.is_null()) && !has_non_null("ramp_angle") {
            fl.remove("ramp_angle");
        }
        if patch.get("level_link").is_some_and(|v| !v.is_null()) {
            if !has_non_null("transition") {
                fl.remove("transition");
            }
            if !has_non_null("level") {
                fl.remove("level");
            }
        }
    }
    if base.links().is_some()
        && let Some(approach) = fields.get("links").and_then(|l| l.get("approach")).and_then(Value::as_object)
        && approach.get("control_comp") == Some(&Value::Bool(true))
        && approach.get("wear_comp") == Some(&Value::Bool(true))
    {
        return Err("bad params patch: conflicting links.approach.control_comp and links.approach.wear_comp - both cannot be true; clear one with false or null".into());
    }
    Ok(())
}

pub(super) fn restore_override_defaults(next: &OpParams, back: &mut Map<String, Value>) {
    // Typed rows keep explicit clearing patches known without hiding unknown keys.
    if matches!(next, OpParams::Contour { .. } | OpParams::PlasmaProfile(_)) {
        back.insert("chain_overrides".into(), json!(next.chain_overrides().iter().map(|row| json!({
            "entity": row.entity, "chain": row.chain.to_string(),
            "side": row.side.map(ChainSide::word), "reverse": row.reverse,
        })).collect::<Vec<_>>()));
    }
    // #6822: Contour's `contour_links_dto` encodes a stay-down ramp under the
    // legacy `level_link`/`ramp_angle` keys and skips `links`, and `links_to_dto`
    // skips default fields across all links-bearing operations. Restore all
    // listed fields from `next` only when `next` actually reflects them.
    if let OpParams::Contour { links, .. } = next {
        back.entry("ramp_angle".to_owned()).or_insert_with(|| json!(links.ramp_angle));
        if links.transition.is_none() && links.level == Link::Clearance {
            back.entry("level_link".to_owned()).or_insert_with(|| json!("retract_reenter"));
        } else if links.transition == Some(Entry3D::Ramp) && links.level == Link::KeepDown {
            back.entry("level_link".to_owned()).or_insert_with(|| json!("stay_down_ramp"));
        }
    }
    if let Some(links) = next.links()
        && let Ok(full_links) = serde_json::to_value(project::links_full_dto(links))
    {
        back.insert("links".into(), full_links);
    }
    // #5169: an empty `tabs.suppress` / `tabs.overrides` is skipped on save,
    // so a patch that clears the list with `[]` stays a known field.
    let tabs = match next {
        OpParams::PlasmaProfile(op) => op.tabs.as_ref(),
        OpParams::WaterjetProfile(op) => op.tabs.as_ref(),
        OpParams::LaserProfile(op) => op.tabs.as_ref(),
        _ => None,
    };
    if let (Some(t), Some(Value::Object(bt))) = (tabs, back.get_mut("tabs")) {
        for (k, empty) in [("suppress", t.suppress.is_empty()), ("overrides", t.overrides.is_empty())] {
            if empty && !bt.contains_key(k) {
                bt.insert(k.into(), json!([]));
            }
        }
    }
    // #5642: `rest.source` is skipped on save at `entered_tool`, its default
    // (#2033), so a patch that states that listed word stays a known field.
    // The 2D Pocket's group is a typed edit (#5857, `rest_patch`).
    let rest = match next {
        OpParams::Adaptive2D { rest, .. } => rest.as_ref(),
        _ => None,
    };
    if let (Some(r), Some(Value::Object(br))) = (rest, back.get_mut("rest"))
        && r.source == RestSource::EnteredTool
        && !br.contains_key("source")
    {
        br.insert("source".into(), json!("entered_tool"));
    }
}

/// Context for a failed enum parse: merge patch can retain a former tag.
/// These are merged keys, not a claim that every singleton object is an enum.
pub(super) fn merged_key_context(base: &Value, merged: &Value, path: &str, out: &mut Vec<String>) {
    let (Some(base), Some(merged)) = (base.as_object(), merged.as_object()) else {
        return;
    };
    for (key, value) in merged {
        if let Some(old) = base.get(key) {
            let child = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
            merged_key_context(old, value, &child, out);
        }
    }
    if !path.is_empty() && base.len() == 1 && merged.len() > 1 && base.keys().all(|k| merged.contains_key(k)) {
        out.push(format!("{path}: {}", merged.keys().cloned().collect::<Vec<_>>().join(", ")));
    }
}

/// The kind's field object of `p`, without its tag.
pub(super) fn fields_of(p: &OpParams) -> Map<String, Value> {
    match project::params_to_json(p) {
        Value::Object(tagged) => tagged.into_iter().next().and_then(|(_, v)| match v {
            Value::Object(m) => Some(m),
            _ => None,
        }),
        _ => None,
    }
    .unwrap_or_default()
}

/// Extract an optional `spindle_rpm` override from a JSON `params` patch (#5172),
/// returning `(Some(Option<f64>) if present, remaining patch without `spindle_rpm`)`.
pub(super) fn split_spindle_rpm(patch: &Value) -> Result<(Option<Option<f64>>, Value), String> {
    let Value::Object(map) = patch else {
        return Err("\"params\" must be an object of fields".into());
    };
    let mut rest = map.clone();
    let rpm = match rest.remove("spindle_rpm") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(v) => {
            let r = v.as_f64().ok_or_else(|| {
                "bad params patch: spindle_rpm must be a positive number or null".to_owned()
            })?;
            Some(Some(r))
        }
    };
    Ok((rpm, Value::Object(rest)))
}
