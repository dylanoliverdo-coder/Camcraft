//! Marking-head fields and field-keyed validation for 2D sheet machines (#5102).
//! Provenance: our own grid and validation glue over `camcraft_post::machine::marking_head`.

use serde_json::Value;

use super::fields::{Field, FieldGroup, FieldKind};
use super::validate::Refusal;
use super::Kind;

fn field(label: &str, key: &str, pointer: &str, refusal_keys: &[&str]) -> Field {
    Field {
        label: label.to_owned(),
        key: key.to_owned(),
        pointer: pointer.to_owned(),
        kind: FieldKind::Number,
        refusal_keys: refusal_keys.iter().map(|s| (*s).to_owned()).collect(),
        value: String::new(),
        choices: Vec::new(),
    }
}

fn text_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.as_f64().map_or_else(|| n.to_string(), |x| format!("{x}")),
        Some(other) => other.to_string(),
    }
}

/// The `"Marking head"` group for sheet machines (`Plasma`, `Waterjet`, `Laser`) only.
pub(super) fn field_group(raw: &Value) -> Option<FieldGroup> {
    let declared = raw.pointer("/general/kind").and_then(Value::as_str).and_then(Kind::from_word);
    let kind = declared.or_else(|| super::parse_mch(&raw.to_string()).ok().map(|m| super::kind(Some(&m))));
    if !kind.is_some_and(camcraft_post::machine::marking_head::sheet_kind) {
        return None;
    }
    let mut fields = vec![
        field("Marking head X offset", "tooling.marking_head.dx", "/tooling/marking_head/dx", &["tooling.marking_head", "tooling.marking_head.dx"]),
        field("Marking head Y offset", "tooling.marking_head.dy", "/tooling/marking_head/dy", &["tooling.marking_head", "tooling.marking_head.dy"]),
        field("Marking head on M-code", "tooling.marking_head.on_code", "/tooling/marking_head/on_code", &["tooling.marking_head", "tooling.marking_head.on_code"]),
        field("Marking head off M-code", "tooling.marking_head.off_code", "/tooling/marking_head/off_code", &["tooling.marking_head", "tooling.marking_head.off_code"]),
    ];
    for f in &mut fields {
        f.value = text_of(raw.pointer(&f.pointer));
    }
    Some(FieldGroup { title: "Marking head".to_owned(), fields })
}

/// Validate `/tooling/marking_head` and emit each refusal by field key.
pub(super) fn validate(v: &Value, out: &mut Vec<Refusal>) {
    use camcraft_post::machine::marking_head::{sheet_kind, MarkingHead, KEY};
    let Some(block) = v.pointer("/tooling/marking_head").filter(|b| !b.is_null()) else {
        return;
    };
    let declared = v.pointer("/general/kind").and_then(Value::as_str).and_then(Kind::from_word);
    if declared.is_some_and(|k| !sheet_kind(k)) {
        out.push(Refusal {
            key: KEY.to_owned(),
            rule: "only a plasma, waterjet or laser machine states a marking head".to_owned(),
        });
        return;
    }
    match serde_json::from_value::<MarkingHead>(block.clone()) {
        Ok(head) => {
            if let Some(msg) = head.refusal() {
                let (key, rule) = msg.split_once(": ").unwrap_or((KEY, &msg));
                out.push(Refusal { key: key.to_owned(), rule: rule.to_owned() });
            }
        }
        Err(why) => out.push(Refusal { key: KEY.to_owned(), rule: why.to_string() }),
    }
}

#[cfg(test)]
mod tests {
    use super::super::validate::validate_text;

    #[test]
    fn validate_text_emits_field_keys_for_marking_head_refusals() {
        let mch = serde_json::json!({
            "general": { "model": "Test", "kind": "plasma" },
            "kinematics": { "default": { "units": { "length": "mm", "angle": "degrees" }, "parts": [
                { "id": "x", "name": "X", "type": "linear" },
                { "id": "y", "name": "Y", "type": "linear" },
                { "id": "z", "name": "Z", "type": "linear" },
                { "id": "h", "name": "torch", "type": "head" }
            ] } },
            "tooling": { "marking_head": { "dx": 10, "dy": 0, "on_code": 30, "off_code": 111 } }
        });
        let rs = validate_text(&mch.to_string());
        assert!(
            rs.iter().any(|r| r.key == "tooling.marking_head.on_code"),
            "expected field-keyed refusal for on_code, got {rs:?}"
        );
    }
}
