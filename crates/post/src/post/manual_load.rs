//! The manual-load tool law (#7127): a tool that the operator loads by hand
//! (a wired touch probe) must never reach the tool changer. The stream marks
//! it with `PARAM ToolManualLoad 1` right before its `TOOL` record. A script
//! that writes a load stop and an unload stop for such a tool declares
//! `manualLoadTools = true` and reads the mark as the third argument of
//! `onToolChange`. Each other script would write a changer call (`Tn M6`),
//! so the section is refused by name.
//!
//! Provenance: this engine's manifest-flag refusal pattern
//! (`continuousThreading`, `millSpindleReverse`) and issue #7127. No vendor
//! material.

use super::js::{is_true, Script};
use super::PostError;
use serde_json::Value;
use std::collections::BTreeMap;

/// The stream parameter that marks the next `TOOL` as loaded by hand.
pub const PARAM: &str = "ToolManualLoad";

/// True when the script declares `manualLoadTools = true`.
pub(super) fn voiced(s: &mut Script) -> Result<bool, PostError> {
    Ok(is_true(&s.eval_src("typeof manualLoadTools !== 'undefined' && manualLoadTools === true")?))
}

/// Take the mark off the properties at its `TOOL` record, so that it never
/// reaches a later tool. True when the mark said "loaded by hand".
pub(super) fn take(base: &mut BTreeMap<String, Value>) -> bool {
    base.remove(PARAM).is_some_and(|v| says_by_hand(&v))
}

/// True when the value of the mark says "loaded by hand".
pub(super) fn says_by_hand(v: &Value) -> bool {
    v.as_f64().is_some_and(|x| x != 0.0) || v.as_bool() == Some(true)
}

/// The refusal for a script that does not declare `manualLoadTools`.
pub(super) fn unvoiced(base: &BTreeMap<String, Value>) -> String {
    let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
    format!(
        "{who}its tool is loaded by hand (manual load), but this post script does not declare manualLoadTools - it would call the tool changer for it; use a post that writes a manual load stop, or clear the tool's manual load mark"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_mark_is_taken_once() {
        let mut base = BTreeMap::new();
        base.insert(PARAM.to_owned(), json!(1.0));
        assert!(take(&mut base));
        assert!(!take(&mut base), "a later tool does not inherit the mark");
        base.insert(PARAM.to_owned(), json!(0.0));
        assert!(!take(&mut base));
    }

    #[test]
    fn the_refusal_names_the_operation_and_the_flag() {
        let mut base = BTreeMap::new();
        base.insert("OperationName".to_owned(), json!("Probe1"));
        let why = unvoiced(&base);
        assert!(why.starts_with("operation Probe1: ") && why.contains("manualLoadTools"), "{why}");
    }
}
