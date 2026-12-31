//! The scoped salt of #9391: the arcs into and out of a milled thread have a
//! feed of their own now. A cache made before moves the tooth up to several
//! times faster than the stated feed there, so it reads Stale once.
//!
//! Scope: each Thread has these arcs, in a hole and on a boss, so each Thread
//! is salted, and no other operation.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #9391 salt into `h` for a Thread.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Thread { .. }) && !skip_salt() {
        h.write(b"camcraft-thread-arc-feed-9391");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9391): digest as a project saved before the salt did.
    static SKIP_9391: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9391.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::{Value, json};

    use super::*;
    use crate::commands::{History, ImportModel};
    use crate::model;
    use crate::operation::{OpStatus, op_stamp, status_of};

    /// The plate's plain 6.8 mm hole, drilled and threaded: the saved path of
    /// the Thread reads Stale once and does not post until it is generated
    /// again, and the Drill stays current.
    #[test]
    fn a_thread_cached_before_9391_never_posts_and_the_drill_keeps_its_stamp() {
        let (world, mut h) = (crate::world::new_world(), History::default());
        let plate = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/thread_plate.step");
        h.execute(&world, ImportModel::new(&plate).expect("the plate reads").renamed("part"));
        let mut call = |name: &str, args: Value| {
            let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
            let reply: Value = serde_json::from_str(&crate::mcp::answer_live(&world, &mut h, None, &line).reply.expect("a reply")).expect("json");
            assert_eq!(reply["result"]["isError"].as_bool(), Some(false), "{name}: {reply}");
        };
        call("set_stock", json!({ "from_model": "part" }));
        for (kind, tool, name) in [("Drill", "DR-0680", "Open"), ("Thread", "TM-0600-P125", "Mill")] {
            call("add_tool", json!({ "catalog": tool }));
            call("add_operation", json!({ "kind": kind, "tool": tool, "source": "part", "name": name }));
            call("add_picked_hole", json!({ "name": name, "at": [45.4, 12.0, 2.5] }));
        }
        call("generate", json!({}));
        for (name, status) in [("Open", OpStatus::Ok), ("Mill", OpStatus::Stale)] {
            let e = model::find_by_name(&world, name).expect("the op");
            assert_eq!(status_of(&world, &e), OpStatus::Ok, "{name}: a fresh path is current");
            let mut op = model::operation_of(&world, &e).expect("op");
            SKIP_9391.set(true);
            op.stamp = op_stamp(&world, &op, name);
            SKIP_9391.set(false);
            assert!(op.stamp.is_some(), "{name}: the old law digests");
            e.entity_view(&world).set(op);
            assert_eq!(status_of(&world, &e), status, "{name}: the cache from before");
        }
        let err = crate::posting::post_setup_unwritten(&world).map(|_| ()).expect_err("a stale cache never posts");
        assert!(err.contains("Mill: inputs moved since generation"), "{err}");
        call("generate", json!({}));
        assert_eq!(crate::posting::post_setup_unwritten(&world).map(|_| ()), Ok(()), "generated again, it posts");
    }
}
