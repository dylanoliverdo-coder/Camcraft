//! #9465: `verify` and `post` sent while a `generate` runs name that
//! generate and say to wait; they never tell the client to generate again.
//! `get_job` still answers (#3035). Calls that main answered correctly are
//! still answered: after a cancel or a delete of the generating operation
//! (no answer to wait for), during a regenerate of a current path, and
//! during a generate of a suppressed operation (not in the program).
//!
//! Provenance: our own tests over our own server; no HSMWorks material.
//!
//! Gate map: covers app::mcp (background, background::wait).

use super::*;

const REFUSAL: &str = "refused while generate runs";

/// The answer of a call, which must be the next line: not the wait refusal.
fn answered(s: &Session, id: i64, tool: &str, args: Value) -> String {
    s.call(id, tool, args);
    let reply = s.next();
    assert_eq!(reply["id"], json!(id), "{reply}");
    let text = reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string();
    assert!(!text.contains(REFUSAL), "{tool} must answer as on main: {reply}");
    text
}

/// The answer text of a refused call, which must be the next line.
fn refusal(s: &Session, id: i64, tool: &str, args: Value) -> String {
    s.call(id, tool, args);
    let reply = s.next();
    assert_eq!(reply["id"], json!(id), "{reply}");
    assert_eq!(reply["result"]["isError"], json!(true), "{tool}: {reply}");
    reply["result"]["content"][0]["text"].as_str().expect("text").to_string()
}

#[test]
fn verify_and_post_during_a_generate_name_it_and_say_to_wait() {
    let s = one_face();
    s.call(10, "generate", json!({ "name": "First" }));
    for (id, tool, args) in [(11, "verify", json!({})), (12, "post", json!({ "output": "never-written.nc" }))] {
        let text = refusal(&s, id, tool, args);
        assert!(text.contains("refused while generate runs (First)") && text.contains("wait"), "{tool}: {text}");
        assert!(!text.contains("generate it first"), "{tool}: {text}");
    }
    s.ok(13, "get_job", json!({ "summary": true }));
    s.release();
    let done = s.next();
    assert_eq!(done["id"], json!(10), "{done}");
    s.finish();
}

/// The generate was cancelled: no answer comes for it, so nothing is refused.
#[test]
fn verify_and_post_after_a_cancel_answer_at_once() {
    let s = one_face();
    s.call(10, "generate", json!({ "name": "First" }));
    s.send(&json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 10, "reason": "timeout" } }));
    answered(&s, 11, "verify", json!({}));
    let post = answered(&s, 12, "post", json!({ "output": "never-written.nc" }));
    assert!(post.contains("no toolpath yet"), "the real state of the program: {post}");
    s.release();
    s.finish();
}

/// The generating operation is deleted: its generate has had its answer.
#[test]
fn verify_and_post_after_the_generating_operation_is_deleted_answer_at_once() {
    let s = one_face();
    s.call(10, "generate", json!({ "name": "First" }));
    s.ok(11, "delete_operation", json!({ "name": "First" }));
    let stopped = s.next();
    assert_eq!(stopped["id"], json!(10), "{stopped}");
    answered(&s, 12, "verify", json!({}));
    answered(&s, 13, "post", json!({ "output": "never-written.nc" }));
    s.release();
    s.finish();
}

/// A regenerate of an operation with a current path leaves the program
/// judgeable: verify answers as on main.
#[test]
fn verify_during_a_regenerate_of_a_current_operation_answers() {
    let s = one_face();
    s.call(10, "generate", json!({ "name": "First" }));
    s.release();
    assert_eq!(s.next()["id"], json!(10));
    s.call(11, "generate", json!({ "name": "First" }));
    answered(&s, 12, "verify", json!({}));
    answered(&s, 13, "verify", json!({ "name": "First" }));
    s.release();
    s.finish();
}

/// A suppressed operation is not in the program: nothing waits on it.
#[test]
fn verify_and_post_during_a_generate_of_a_suppressed_operation_answer() {
    let s = one_face();
    s.ok(9, "set_operation_suppressed", json!({ "name": "First", "suppressed": true }));
    s.call(10, "generate", json!({ "name": "First" }));
    answered(&s, 11, "verify", json!({}));
    answered(&s, 12, "post", json!({ "output": "never-written.nc" }));
    s.release();
    s.finish();
}
