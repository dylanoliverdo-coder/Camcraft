//! #8281: a headless run has no status line, so its log (the CLI's stdout)
//! names each WCS origin anchored on a stock point that a `cam` verb
//! carried, with from and to: `cam.call("set_stock"): G54 moved with the
//! stock from X.. to X..`. The verb's answer lists the posted words in
//! `origins_moved` (a `cam.call` has them from `tools::call` already; a
//! `cam.import` gets them here).
//! Provenance: our own code over our own WCS watch.

use serde_json::{Value, json};

use super::Env;
use crate::wcs_origin_watch::OriginWatch;

/// The anchored origins before one verb, and how the log names the verb.
pub(super) struct VerbWatch {
    label: String,
    watch: OriginWatch,
}

impl VerbWatch {
    /// `cam.call("set_stock")` for a tool call, else `cam.import`.
    pub(super) fn take(env: &Env, name: &str, list: &[Value]) -> Self {
        let label = match (name, list.first().and_then(Value::as_str)) {
            ("call", Some(tool)) => format!("cam.call(\"{tool}\")"),
            _ => format!("cam.{name}"),
        };
        Self { label, watch: OriginWatch::take(env.session.world()) }
    }

    /// One log line per origin the verb carried (also when it then refused),
    /// and `origins_moved` in an answer that lacks it.
    pub(super) fn told(self, env: &mut Env, result: Result<Value, String>) -> Result<Value, String> {
        let world = env.session.world();
        let notes = self.watch.notes(world);
        let moved = self.watch.moved_words(world);
        env.logs.extend(notes.into_iter().map(|note| format!("{}: {note}", self.label)));
        result.map(|mut v| {
            if let (false, Some(out)) = (moved.is_empty(), v.as_object_mut()) {
                out.entry("origins_moved").or_insert_with(|| json!(moved));
            }
            v
        })
    }
}
