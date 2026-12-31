//! The scoped salt of #9122: a Thread whose helix does not go below the top
//! of its hole or boss is refused now. A cache made before can hold such a
//! path, which posts a program with no turn of the thread, so it reads
//! Stale once.
//!
//! Scope: the depth of a thread is resolved at generation (a stated bottom,
//! a step of the hole, the break-through, the pitch of the mill), so each
//! Thread is salted, and no other operation.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #9122 salt into `h` for a Thread.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(params, OpParams::Thread { .. }) && !skip_salt() {
        h.write(b"camcraft-thread-turn-below-top-9122");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9122): digest as a project saved before the salt did.
    static SKIP_9122: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9122.with(std::cell::Cell::get)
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
    use crate::commands::{GenerateOperation, History, ImportModel};
    use crate::model;
    use crate::operation::{Height, OpStatus, op_stamp, status_of};
    use crate::schema::Operation;
    use flecs_ecs::prelude::World;

    /// The plate with its plain 6.8 mm hole drilled and threaded, 1.25 mm
    /// pitch, both paths current.
    fn threaded_plate() -> (World, History) {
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
        (world, h)
    }

    fn op(world: &World, name: &str) -> Operation {
        model::operation_of(world, &model::find_by_name(world, name).expect("the op")).expect("op")
    }

    /// The stamp of `op` as it was before #9122.
    fn old_stamp(world: &World, op: &Operation, name: &str) -> Option<crate::operation::GenStamp> {
        SKIP_9122.set(true);
        let old = op_stamp(world, op, name);
        SKIP_9122.set(false);
        old
    }

    #[test]
    fn only_a_thread_takes_the_9122_salt() {
        let (world, _) = threaded_plate();
        for (name, salted) in [("Mill", true), ("Open", false)] {
            let op = op(&world, name);
            let (old, now) = (old_stamp(&world, &op, name), op_stamp(&world, &op, name));
            assert!(old.is_some() && now.is_some(), "both laws digest");
            assert_eq!(old != now, salted, "{name}");
        }
    }

    #[test]
    fn a_shallow_thread_cached_before_9122_never_posts_and_is_refused_by_name() {
        let (world, h) = threaded_plate();
        let e = model::find_by_name(&world, "Mill").expect("the op");
        assert_eq!(status_of(&world, &e), OpStatus::Ok, "a fresh path is current");
        // The project as saved before: 0.25 mm deep, its path stamped current.
        let mut mill = op(&world, "Mill");
        if let OpParams::Thread { bottom_z, .. } = &mut mill.params {
            *bottom_z = Some(Height::fixed(4.75));
        }
        mill.stamp = old_stamp(&world, &mill, "Mill");
        e.entity_view(&world).set(mill);
        // #10070: the drill of the pair reads the depth of the thread. Its own
        // path is current here, so that only the thread holds the post.
        let (drill, mut open) = (model::find_by_name(&world, "Open").expect("the op"), op(&world, "Open"));
        assert_eq!(status_of(&world, &drill), OpStatus::Stale, "the thread of the pair got shorter");
        open.stamp = op_stamp(&world, &open, "Open");
        drill.entity_view(&world).set(open);
        assert_eq!(status_of(&world, &drill), OpStatus::Ok);
        assert_eq!(status_of(&world, &e), OpStatus::Stale, "the old cache reads stale");
        let err = crate::posting::post_setup_unwritten(&world).map(|_| ()).expect_err("a stale cache never posts");
        assert!(err.contains("Mill: inputs moved since generation"), "{err}");
        let why = GenerateOperation::new(&world, "Mill").map(|_| ()).expect_err("no turn in the hole");
        assert!(format!("{why:?}").contains("is 0.250 mm deep"), "{why:?}");
        drop(h);
    }
}
