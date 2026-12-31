//! #7121: a `generate` whose operation is deleted while its worker runs
//! ends at once, by name, and its worker is told to stop. Before, the call
//! got no answer until the worker ended by itself, and a worker that did
//! not end blocked each later `generate` for the life of the server.
//!
//! Provenance: our own tests over our own server; no HSMWorks material.
//!
//! Gate map: covers app::mcp (background, background::deleted), app::jobs.

use super::*;

/// The answer of the next line, or `None` when the session writes nothing
/// within 5 s.
fn soon(s: &Session) -> Option<Value> {
    let line = s.output.recv_timeout(Duration::from_secs(5)).ok()?;
    Some(serde_json::from_str(&line).expect("one JSON object per line"))
}

fn text_of(reply: &Value) -> &str {
    reply["result"]["content"][0]["text"].as_str().expect("text")
}

/// The issue's case. The held worker is a generation that runs on. The
/// delete answers first; then the waiting call ends with a refusal that
/// names the operation, while the worker is still held.
#[test]
fn a_generate_whose_operation_is_deleted_ends_at_once_by_name() {
    let s = one_face();
    s.call(10, "generate", json!({ "name": "First" }));
    s.ok(11, "delete_operation", json!({ "name": "First" }));
    let stopped = soon(&s).expect("the call of the deleted operation ends while its worker still runs");
    assert_eq!(stopped["id"], json!(10), "{stopped}");
    assert_eq!(stopped["result"]["isError"], json!(true), "{stopped}");
    assert_eq!(text_of(&stopped), "generate: First - stopped: the operation was deleted or renamed while it generated");
    // The worker is told to stop: at its release it reads the flag and
    // lands nothing, and the lane takes the next generate.
    s.ok(12, "add_operation", json!({ "kind": "Face", "name": "Second", "tool": "EM-0400-2FL" }));
    s.release();
    s.release();
    let deadline = std::time::Instant::now() + Duration::from_secs(120);
    let again = loop {
        s.call(13, "generate", json!({ "name": "Second" }));
        let reply = s.next();
        assert_eq!(reply["id"], json!(13), "{reply}");
        if reply["result"]["isError"] == json!(false) {
            break reply["result"]["structuredContent"].clone();
        }
        assert!(text_of(&reply).contains("another generate is running (First)"), "{reply}");
        assert!(std::time::Instant::now() < deadline, "the stopped worker did not release its slot");
        std::thread::yield_now();
    };
    assert_eq!(again["generated"][0]["key"], json!("Second"));
    let rest = s.finish();
    assert!(rest.iter().all(|r| r["id"] != json!(10)), "one answer for the stopped call: {rest:?}");
}

/// The queued operations of the stopped call are named: they did not
/// generate, and the answer must not hide that.
#[test]
fn the_answer_of_a_stopped_call_names_the_operations_that_it_left() {
    let s = one_face();
    s.ok(4, "add_operation", json!({ "kind": "Face", "name": "Second", "tool": "EM-0400-2FL" }));
    s.call(10, "generate", json!({}));
    s.ok(11, "delete_operation", json!({ "name": "First" }));
    let stopped = soon(&s).expect("the call ends while its worker still runs");
    assert_eq!(stopped["id"], json!(10), "{stopped}");
    assert_eq!(
        text_of(&stopped),
        "generate: First - stopped: the operation was deleted or renamed while it generated\nnot generated: Second"
    );
    let job = s.ok(12, "get_job", json!({}));
    assert_eq!(job["operations"][0]["status"], json!("never"), "{job}");
    s.finish();
}

/// A delete of an operation that is only queued, or an edit, stops nothing.
#[test]
fn a_delete_of_another_operation_keeps_the_running_generate() {
    let s = one_face();
    s.ok(4, "add_operation", json!({ "kind": "Face", "name": "Second", "tool": "EM-0400-2FL" }));
    s.call(10, "generate", json!({ "name": "First" }));
    s.ok(11, "delete_operation", json!({ "name": "Second" }));
    s.release();
    let done = s.next();
    assert_eq!(done["id"], json!(10), "{done}");
    assert_eq!(done["result"]["isError"], json!(false), "{done}");
    assert_eq!(status_of_first(&s, 12), "ok");
    s.finish();
}
