//! #4444 S2: a refusal on the stdio lane is recorded only on the operation
//! entity that its run staged. A Delete and its Undo while the worker is
//! held put the same values back on a new entity: the old refusal is not
//! recorded there.
//!
//! Provenance: our own tests over our own server; no HSMWorks material.
//!
//! Gate map: covers app::mcp (background).

use super::*;

#[test]
fn a_refusal_for_an_undone_delete_is_not_recorded() {
    let s = Session::start();
    wide_pocket(&s);
    s.call(10, "generate", json!({ "name": "Wide" }));
    s.ok(11, "delete_operation", json!({ "name": "Wide" }));
    s.ok(12, "undo", json!({}));
    s.release();
    error_text(&s.next());
    let job = s.ok(13, "get_job", json!({}));
    assert_eq!(job["operations"][0]["status"], json!("never"), "{job}");
    s.finish();
}
