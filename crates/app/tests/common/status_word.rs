//! #6123: the exact status word of a current operation row, judged
//! against the `verify` reply of the same document. A row reads "ok"
//! unless verify names the operation under `held_by`; a held operation
//! reads "unsafe" when its verify row counts a blocking warning, else
//! "needs_review". No test may accept two words.
//! Provenance: the MCP tools of this repo.

use serde_json::{Value, json};

/// The one word that `row` (a generate, verify or get_job row) must carry.
pub fn expected(row: &Value, ver: &Value) -> &'static str {
    let name = row["name"].as_str().unwrap_or_default();
    let held = ver["held_by"].as_array().is_some_and(|h| h.iter().any(|n| n == name));
    let blocking = ver["operations"]
        .as_array()
        .and_then(|ops| ops.iter().find(|o| o["name"] == json!(name)))
        .and_then(|o| o["blocking"].as_u64())
        .unwrap_or(0);
    match (held, blocking) {
        (false, _) => "ok",
        (true, 0) => "needs_review",
        (true, _) => "unsafe",
    }
}

/// Assert the exact word of a current operation row.
pub fn assert_word(row: &Value, ver: &Value) {
    assert_eq!(row["status"], json!(expected(row, ver)), "status of {row}\nverify: {ver}");
}
