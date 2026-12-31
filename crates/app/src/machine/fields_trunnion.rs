//! The machine editor's trunnion fields (#1970): each rotary's `pivot`,
//! child `offset`, `zero_offset` and `rollover` (the keys of #1962), and
//! the machine's `controller.rtcp`.
//!
//! Provenance: our own layout; the keys and their rules are the `.mch`
//! grammar in `assets/machines/AGENTS.md` (`post::machine::trunnion`).

use serde_json::Value;

use super::{FieldKind, Grid};

/// The words of a true/false dropdown.
fn bool_choices() -> Vec<String> {
    vec!["true".to_owned(), "false".to_owned()]
}

/// The trunnion fields of the rotary `name` at `at`. `offset` is measured
/// from a parent rotary, so it is a field only under one - or wherever
/// the file states it, so that it can be cleared.
pub(super) fn rotary_fields(g: &mut Grid<'_>, name: &str, at: &str, under_rotary: bool, part: &Value) {
    let rk = |key: &str| [format!("{name} {key}")];
    g.add(format!("{name} pivot"), format!("{name}.pivot (x, y, z)"), format!("{at}/pivot"), FieldKind::Vector3, &rk("pivot"));
    if under_rotary || part.get("offset").is_some() {
        let key = format!("{name}.offset (x, y, z from the parent rotary)");
        g.add(format!("{name} offset"), key, format!("{at}/offset"), FieldKind::Vector3, &rk("offset"));
    }
    let key = format!("{name}.zero_offset (degrees)");
    g.add(format!("{name} zero offset"), key, format!("{at}/zero_offset"), FieldKind::Number, &rk("zero_offset"));
    let key = format!("{name}.rollover (true or false)");
    g.add(format!("{name} rollover"), key, format!("{at}/rollover"), FieldKind::Bool, &rk("rollover"));
    if let Some(f) = g.group.fields.last_mut() {
        f.choices = bool_choices();
    }
}

/// The control's tool-tip control, on a machine with a rotary (or
/// wherever the file states it, so that it can be cleared).
pub(super) fn rtcp_field(g: &mut Grid<'_>, any_rotary: bool) {
    if !any_rotary && g.raw.pointer("/controller/rtcp").is_none() {
        return;
    }
    let key = ["controller.rtcp".to_owned()];
    g.add("Tool-tip control (RTCP)".to_owned(), "controller.rtcp (true or false)".to_owned(), "/controller/rtcp".to_owned(), FieldKind::Bool, &key);
    if let Some(f) = g.group.fields.last_mut() {
        f.choices = bool_choices();
    }
}

/// A trunnion field's text as JSON (#1970): three numbers (commas or
/// spaces) as a list, `true` / `false` as a boolean. `None` = the text is
/// not that kind; the caller writes it as text, so the validator names it.
pub(super) fn typed(kind: FieldKind, t: &str) -> Option<Value> {
    match kind {
        FieldKind::Vector3 => {
            let words: Vec<&str> = t.split([',', ' ']).filter(|w| !w.is_empty()).collect();
            let parts: Vec<Value> = words.iter().filter_map(|w| super::number(w)).collect();
            (words.len() == 3 && parts.len() == 3).then_some(Value::Array(parts))
        }
        FieldKind::Bool => match t {
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            _ => None,
        },
        FieldKind::Number | FieldKind::Text => None,
    }
}
