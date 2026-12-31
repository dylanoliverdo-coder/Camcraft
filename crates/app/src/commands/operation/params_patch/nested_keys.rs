//! Unknown keys in the nested objects of a tool's arguments (#4783): a
//! key that the reader does not know is refused by name, never dropped.
//! [`lost`] checks the keys of a free patch against its typed round-trip.
//! [`unlisted`] checks each nested object whose keys the tool's schema
//! lists. [`in_lists`] checks the objects in the lists of a free patch
//! that serde reads. [`kept_empty`] puts back an empty value of a known
//! key that the project file does not write (#3218).
//!
//! Provenance: our own argument checks; serde ignores an unknown field of
//! a struct unless the type denies it (serde.rs, "Container attributes").

use serde_json::{json, Map, Value};

/// The first nested key of `value` that its schema does not list, as a
/// refusal. A nested object schema that lists `properties` is closed,
/// unless it states `additionalProperties`: a tool that states it reads
/// that object with its own refusal (vise figures, picks). A schema without
/// `properties` (a free patch) is open: its reader checks it. A list
/// follows `items`. The top-level keys are `tools::call`'s.
pub(crate) fn unlisted(schema: &Value, value: &Value, path: &str) -> Option<String> {
    match value {
        Value::Object(o) => {
            let props = schema.get("properties").and_then(Value::as_object)?;
            let closed = !path.is_empty() && schema.get("additionalProperties").is_none();
            for (k, v) in o {
                let at = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
                match props.get(k) {
                    Some(sub) => {
                        if let Some(found) = unlisted(sub, v, &at) {
                            return Some(found);
                        }
                    }
                    None if closed => {
                        let known: Vec<&str> = props.keys().map(String::as_str).collect();
                        return Some(format!("unknown argument \"{at}\" - \"{path}\" takes: {}", known.join(", ")));
                    }
                    None => {}
                }
            }
            None
        }
        Value::Array(items) => {
            let sub = schema.get("items")?;
            items.iter().enumerate().find_map(|(i, v)| unlisted(sub, v, &format!("{path}[{i}]")))
        }
        _ => None,
    }
}

/// The first key path of `patch` (dotted, e.g. `clearance_z.ofset`) the
/// typed round-trip did not keep, at any depth. A null value is a
/// removal (RFC 7386) and has nothing to keep; an object is checked key
/// by key against what came back; any other value is a leaf that must
/// simply be present.
pub(crate) fn lost(patch: &Map<String, Value>, back: &Map<String, Value>, prefix: &str) -> Option<String> {
    for (k, v) in patch {
        if v.is_null() {
            continue;
        }
        let path = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
        match (v, back.get(k)) {
            (_, None) => return Some(path),
            (Value::Object(p), Some(Value::Object(b))) => {
                if let Some(deeper) = lost(p, b, &path) {
                    return Some(deeper);
                }
            }
            // An object patch whose field came back as a scalar or null
            // lost every key it carried.
            (Value::Object(p), Some(_)) => {
                if let Some(first) = p.iter().find(|(_, x)| !x.is_null()).map(|(n, _)| n) {
                    return Some(format!("{path}.{first}"));
                }
            }
            _ => {}
        }
    }
    None
}

enum Seg {
    Key(String),
    Index(usize),
}

fn shown(path: &[Seg]) -> String {
    let mut out = String::new();
    for seg in path {
        match seg {
            Seg::Key(k) if out.is_empty() => out.push_str(k),
            Seg::Key(k) => {
                out.push('.');
                out.push_str(k);
            }
            Seg::Index(i) => out.push_str(&format!("[{i}]")),
        }
    }
    out
}

fn slot<'a>(root: &'a mut Value, path: &[Seg]) -> Option<&'a mut Value> {
    path.iter().try_fold(root, |v, seg| match seg {
        Seg::Key(k) => v.get_mut(k.as_str()),
        Seg::Index(i) => v.get_mut(*i),
    })
}

/// True when the typed reader takes any value at `path`: an unknown key.
/// A known field has one type, so one of the probes of five JSON types is
/// refused. This also tells an unknown key from a known key that is not
/// written back at its default.
fn takes_any(patch: &Map<String, Value>, path: &[Seg], reads: &dyn Fn(&Map<String, Value>) -> bool) -> bool {
    [json!("\u{1}"), json!(-0.5), json!(true), json!([]), json!({})].into_iter().all(|probe| {
        let mut tried = Value::Object(patch.clone());
        match slot(&mut tried, path) {
            Some(at) => *at = probe,
            None => return false,
        }
        tried.as_object().is_some_and(reads)
    })
}

/// #3218: the project file does not write an empty list or text
/// (`skip_serializing_if = "Vec::is_empty"`, `"String::is_empty"`), so an
/// empty value of a free patch (`[]`, `""`, `{}`) does not come back. Each
/// such key, at any object depth outside a list, is put back into `back`
/// when the typed reader knows it: one probe of [`takes_any`] is refused
/// there. An unknown key takes each probe, stays missing, and [`lost`]
/// names it. The `picks` object keeps its own rule (#3339) in `merged`.
pub(super) fn kept_empty(patch: &Map<String, Value>, back: &mut Map<String, Value>, reads: &dyn Fn(&Map<String, Value>) -> bool) {
    kept_empty_at(patch, patch, back, &mut Vec::new(), reads);
}

fn kept_empty_at(
    root: &Map<String, Value>,
    at: &Map<String, Value>,
    back: &mut Map<String, Value>,
    path: &mut Vec<Seg>,
    reads: &dyn Fn(&Map<String, Value>) -> bool,
) {
    for (k, v) in at {
        path.push(Seg::Key(k.clone()));
        let empty = matches!(v, Value::Array(a) if a.is_empty())
            || matches!(v, Value::String(s) if s.is_empty())
            || matches!(v, Value::Object(o) if o.is_empty());
        match (v, back.get_mut(k)) {
            (_, None) if empty => {
                if !takes_any(root, path, reads) {
                    back.insert(k.clone(), v.clone());
                }
            }
            (Value::Object(o), Some(Value::Object(b))) => kept_empty_at(root, o, b, path, reads),
            (Value::Object(o), None) => {
                let mut b = Map::new();
                kept_empty_at(root, o, &mut b, path, reads);
                if !b.is_empty() {
                    back.insert(k.clone(), Value::Object(b));
                }
            }
            _ => {}
        }
        path.pop();
    }
}

struct Walk<'a> {
    patch: &'a Map<String, Value>,
    reads: &'a dyn Fn(&Map<String, Value>) -> bool,
    path: Vec<Seg>,
}

impl Walk<'_> {
    /// `back` is what the typed round-trip kept at this place, when it is
    /// known. `listed` is true inside a list.
    fn value(&mut self, v: &Value, back: Option<&Value>, listed: bool) -> Option<String> {
        match v {
            Value::Object(o) => {
                for (k, child) in o {
                    if child.is_null() && !listed {
                        continue;
                    }
                    self.path.push(Seg::Key(k.clone()));
                    let kept = back.and_then(|b| b.get(k.as_str()));
                    if listed && kept.is_none() && takes_any(self.patch, &self.path, self.reads) {
                        return Some(shown(&self.path));
                    }
                    if let Some(found) = self.value(child, kept, listed) {
                        return Some(found);
                    }
                    self.path.pop();
                }
                None
            }
            Value::Array(items) => {
                // A list of another length was rewritten: no item of it
                // is known to belong to an item of the patch.
                let same = back.and_then(Value::as_array).filter(|b| b.len() == items.len());
                for (i, item) in items.iter().enumerate() {
                    self.path.push(Seg::Index(i));
                    if let Some(found) = self.value(item, same.and_then(|b| b.get(i)), true) {
                        return Some(found);
                    }
                    self.path.pop();
                }
                None
            }
            _ => None,
        }
    }
}

/// The first key path (e.g. `chain_overrides[0].sid`) of an object in a
/// list of `patch` that the typed reader does not know. `back` is the
/// typed round-trip of the patched value. `reads` says if the reader
/// takes the base value with a changed patch merged in. The keys outside
/// a list are `lost`'s.
pub(crate) fn in_lists(patch: &Map<String, Value>, back: &Map<String, Value>, reads: &dyn Fn(&Map<String, Value>) -> bool) -> Option<String> {
    let mut walk = Walk { patch, reads, path: Vec::new() };
    for (k, v) in patch {
        walk.path.clear();
        walk.path.push(Seg::Key(k.clone()));
        if let Some(found) = walk.value(v, back.get(k), false) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reader that knows `rows[].a` (a number) and `rows[].flag` (a
    /// boolean that it does not write back when false).
    fn reads(p: &Map<String, Value>) -> bool {
        p.get("rows").and_then(Value::as_array).is_none_or(|rows| {
            rows.iter().all(|r| {
                r.get("a").is_none_or(Value::is_number) && r.get("flag").is_none_or(Value::is_boolean)
            })
        })
    }

    fn map(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn an_unknown_key_in_a_list_is_named_and_an_unwritten_default_is_not() {
        let back = map(json!({ "rows": [{ "a": 1.0 }, { "a": 2.0 }] }));
        let patch = map(json!({ "rows": [{ "a": 1.0, "flag": false }, { "a": 2.0, "b": 3.0 }] }));
        assert_eq!(in_lists(&patch, &back, &reads).as_deref(), Some("rows[1].b"));
        let patch = map(json!({ "rows": [{ "a": 1.0, "flag": false }, { "a": 2.0 }] }));
        assert_eq!(in_lists(&patch, &back, &reads), None);
        // A rewritten list (another length) is still checked, by probe.
        let back = map(json!({ "rows": [{ "a": 1.0 }] }));
        let patch = map(json!({ "rows": [{ "a": 1.0 }, { "a": 1.0, "c": {} }] }));
        assert_eq!(in_lists(&patch, &back, &reads).as_deref(), Some("rows[1].c"));
    }

    #[test]
    fn a_nested_key_that_the_schema_does_not_list_is_named() {
        let schema = json!({ "type": "object", "properties": {
            "turn": { "type": "object", "properties": { "yaw": {}, "roll": {} } },
            "rows": { "type": "array", "items": { "type": "object", "properties": { "a": {} } } },
            "open": { "type": "object", "properties": { "a": {} }, "additionalProperties": true },
            "params": { "type": "object" }
        } });
        let why = unlisted(&schema, &json!({ "turn": { "yaw": 1.0, "yaw_deg": 2.0 } }), "");
        assert_eq!(why.as_deref(), Some("unknown argument \"turn.yaw_deg\" - \"turn\" takes: roll, yaw"));
        let why = unlisted(&schema, &json!({ "rows": [{ "a": 1 }, { "b": 1 }] }), "");
        assert_eq!(why.as_deref(), Some("unknown argument \"rows[1].b\" - \"rows[1]\" takes: a"));
        // An open object, a free patch and the top level are not this check's.
        assert_eq!(unlisted(&schema, &json!({ "open": { "z": 1 }, "params": { "z": 1 }, "top": 1 }), ""), None);
    }
}
