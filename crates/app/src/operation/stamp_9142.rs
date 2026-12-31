//! The scoped salt of #9142: the default break-through of a Thread with
//! more than 4 starts is longer now. A cache made before stops above the
//! exit of its through hole, with no note, so it reads Stale once.
//!
//! Scope: an internal Thread with more than 4 starts, in a through hole,
//! with no stated break-through and no stated bottom. Each other Thread has
//! the moves that it had.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;

/// Does the default run of this operation differ from one pitch?
fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Thread { external: false, break_through: None, bottom_z: None, passes, holes, .. }
        if crate::machining2d::thread_exit_run(1.0, passes.starts) > 1.0 && holes.iter().any(|h| h.through))
}

/// Write the #9142 salt into `h` for a Thread that runs deeper now.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"camcraft-thread-exit-run-9142");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9142): digest as a project saved before the salt did.
    static SKIP_9142: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9142.with(std::cell::Cell::get)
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
    use crate::drilling::Hole;
    use crate::model;
    use crate::operation::{Height, OpStatus, OpType, op_stamp, seed_params, status_of};

    /// A Thread of `starts` starts in one through hole.
    fn thread(starts: u8) -> OpParams {
        let mut p = seed_params(OpType::Thread.ordinal());
        if let OpParams::Thread { holes, passes, .. } = &mut p {
            passes.starts = starts;
            holes.push(Hole { xy: crate::geo2d::Point2::new(0.0, 0.0), radius: 3.4, entry_z: 5.0, floor_z: 0.0, through: true, stepped: false });
        }
        p
    }

    /// The digest of the salt alone.
    fn salted(p: &OpParams) -> bool {
        let (mut with, none) = (std::hash::DefaultHasher::new(), std::hash::DefaultHasher::new());
        write(p, &mut with);
        with.finish() != none.finish()
    }

    #[test]
    fn only_a_default_through_thread_of_more_than_four_starts_is_salted() {
        assert!(!salted(&thread(1)) && !salted(&thread(4)), "the run is one pitch, as before");
        assert!(salted(&thread(5)) && salted(&thread(8)));
        let edits: [fn(&mut OpParams); 4] = [
            |p| if let OpParams::Thread { break_through, .. } = p { *break_through = Some(1.0) },
            |p| if let OpParams::Thread { bottom_z, .. } = p { *bottom_z = Some(Height::fixed(1.0)) },
            |p| if let OpParams::Thread { external, .. } = p { *external = true },
            |p| if let OpParams::Thread { holes, .. } = p { holes[0].through = false },
        ];
        for (i, edit) in edits.iter().enumerate() {
            let mut p = thread(8);
            edit(&mut p);
            assert!(!salted(&p), "edit {i}: its moves are the same");
        }
    }

    /// The plate's plain 6.8 mm through hole, drilled and threaded: the
    /// saved path of 5 starts reads Stale once and does not post, the one
    /// of 4 starts stays current.
    #[test]
    fn a_five_start_through_thread_cached_before_9142_never_posts() {
        for (starts, stale) in [(5, true), (4, false)] {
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
            // A long lead needs room over the top to run out.
            call("edit_operation", json!({ "name": "Mill", "params": { "thread_starts": starts, "clearance_z": 65.0 } }));
            call("generate", json!({}));
            let e = model::find_by_name(&world, "Mill").expect("the op");
            assert_eq!(status_of(&world, &e), OpStatus::Ok, "{starts} starts: a fresh path is current");
            let mut mill = model::operation_of(&world, &e).expect("op");
            SKIP_9142.set(true);
            mill.stamp = op_stamp(&world, &mill, "Mill");
            SKIP_9142.set(false);
            assert!(mill.stamp.is_some(), "the old law digests");
            e.entity_view(&world).set(mill);
            assert_eq!(status_of(&world, &e) == OpStatus::Stale, stale, "{starts} starts");
            let posted = crate::posting::post_setup_unwritten(&world).map(|_| ());
            if stale {
                let err = posted.expect_err("a stale cache never posts");
                assert!(err.contains("Mill: inputs moved since generation"), "{err}");
            } else {
                assert_eq!(posted, Ok(()), "{starts} starts: nothing changed");
            }
        }
    }
}
