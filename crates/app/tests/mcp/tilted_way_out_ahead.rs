//! #9847: the stock that a cut ahead takes away clears the way up only while that
//! cut is in the program. A suppressed, a deleted, a moved and a not generated
//! operation clears nothing.
//!
//! The job is the one of the review of PR #9885: a slot at B120 under the +X side of
//! a block, and an upright slot ahead of it that takes that side of the block away.
//! Provenance: our own numbers, from that review.
//!
//! Gate map (M4.4): covers app::operation (tilted_retract), app::rest (posted_plan,
//! suppressed_cuts_ahead), app::posting.

use super::*;

const AHEAD: &str = "W1";
const SLOT: &str = "P1";

fn at(z: f64) -> Value {
    json!({ "reference": "fixed", "offset": z })
}

impl Job {
    /// The wide block with the two tools and no operation.
    fn block(tag: &str) -> Self {
        let mut job = Self { dir: tmp_dir(&format!("tilted_way_out_{tag}")), c: Client::new() };
        job.c.ok("load_machine", json!({ "builtin": HEAD }));
        job.c.ok("set_stock", json!({ "box": { "dx": 120.0, "dy": 60.0, "dz": 70.0 }, "origin": [0.0, 0.0, 0.0] }));
        job.tool_with("T1", 72.0);
        job.tool_with("T9", 90.0);
        job
    }

    /// The upright slot that takes the +X side of the block away.
    fn side_cut(&mut self) {
        let params = json!({
            "a": [42.3, -34.0], "b": [42.3, 34.0], "width": 43.4, "stepdown": 10.0, "stepover": 6.0,
            "top_z": at(71.0), "bottom_z": at(0.0), "clearance_z": at(100.0), "retract_z": at(90.0)
        });
        self.c.ok("add_operation", json!({ "kind": "slot", "tool": "T9", "name": AHEAD, "source": "stock", "params": params }));
    }

    /// The slot at B120. Its clearance is out of the block that the side cut leaves.
    fn leaning_slot(&mut self) {
        let params = json!({
            "tilt": { "basis_version": 1, "a_deg": 0.0, "b_deg": 120.0, "origin": [-1.939, 0.0, 12.0] },
            "a": [-12.0, 0.0], "b": [12.0, 0.0], "width": 17.0, "stepdown": 2.0,
            "top_z": at(72.0), "bottom_z": at(8.0), "clearance_z": at(76.0), "retract_z": at(75.0)
        });
        self.c.ok("add_operation", json!({ "kind": "slot", "tool": "T1", "name": SLOT, "source": "stock", "params": params }));
        self.make(SLOT);
    }

    fn make(&mut self, name: &str) {
        self.c.ok("generate", json!({ "name": name }));
    }

    fn cut_ahead(tag: &str) -> Self {
        let mut job = Self::block(tag);
        job.side_cut();
        job.make(AHEAD);
        job.leaning_slot();
        job
    }

    fn suppress(&mut self, on: bool) {
        self.c.ok("set_operation_suppressed", json!({ "name": AHEAD, "suppressed": on }));
    }

    /// The way up is clear. The law of the first rapids (#9727) reads the stock at the
    /// start of the setup and not the cut ahead, so it holds this clearance and names a
    /// higher one. With that one the slot posts.
    fn assert_way_up_clear(&mut self) -> String {
        assert_eq!(self.found(), Vec::new());
        assert_eq!(holds(&mut self.c), ["head_turn_hit"]);
        let why = self.post("Fanuc").expect_err("the turn is held");
        assert!(why.contains(SLOT) && why.contains("93"), "names a clear height: {why}");
        let raise = |z: f64| json!({ "name": SLOT, "params": { "clearance_z": at(z) } });
        self.c.ok("edit_operation", raise(93.0));
        self.make(SLOT);
        let nc = self.assert_posts("Fanuc");
        self.c.ok("edit_operation", raise(76.0));
        self.make(SLOT);
        nc
    }

    /// The law holds the slot for the stock, and nothing is posted.
    fn assert_in_the_stock(&mut self, what: &str) {
        let found = self.found();
        assert!(found.len() == 1 && found[0].0.contains(SLOT) && found[0].1.contains("through the stock that stands"), "{what}: {found:?}");
        let why = self.post("Fanuc").expect_err(what);
        assert!(why.contains(SLOT), "{what}: {why}");
    }
}

/// The control: a job past upright posts, because the program takes the stock over the tool away first.
#[test]
fn a_cut_in_the_program_clears_the_stock_over_the_tool() {
    let nc = Job::cut_ahead("ahead").assert_way_up_clear();
    assert!(nc.contains("B120."), "{nc}");
}

/// The blocker of the review: the program posted with the tool 7.2 mm in the stock.
#[test]
fn a_suppressed_cut_ahead_clears_nothing() {
    let mut job = Job::cut_ahead("suppressed");
    job.suppress(true);
    job.assert_in_the_stock("suppressed after Generate");
    job.make(SLOT);
    job.assert_in_the_stock("generated again");
    job.reopened(|_| {});
    job.assert_in_the_stock("saved and opened");
    job.suppress(false);
    job.assert_way_up_clear();
}

#[test]
fn a_deleted_a_moved_and_a_not_generated_cut_clear_nothing() {
    let mut job = Job::cut_ahead("moved");
    job.c.ok("reorder_operation", json!({ "name": AHEAD, "target": SLOT, "place": "after" }));
    // The post refuses a moved operation that is not generated again, before it reads this law.
    job.make(AHEAD);
    job.assert_in_the_stock("moved after the slot");
    job.c.ok("reorder_operation", json!({ "name": AHEAD, "target": SLOT, "place": "before" }));
    job.make(AHEAD);
    job.assert_way_up_clear();
    job.c.ok("delete_operation", json!({ "name": AHEAD }));
    job.assert_in_the_stock("deleted");

    let mut job = Job::block("not_generated");
    job.side_cut();
    job.leaning_slot();
    let found = job.found();
    assert!(found.iter().any(|(op, text)| op.contains(SLOT) && text.contains("through the stock that stands")), "{found:?}");
    job.post("Fanuc").expect_err("an operation of the program has no path");
}

/// Two operations ahead, one of them suppressed. A suppressed cut stops the credit of
/// the other one too, which is a limit of the decision file and on the safe side. A
/// suppressed operation that never cut stops nothing.
#[test]
fn a_second_suppressed_operation_stops_the_credit_only_with_a_cut() {
    let mut job = Job::block("second");
    job.side_cut();
    job.make(AHEAD);
    let small = json!({
        "a": [-50.0, -10.0], "b": [-50.0, 10.0], "width": 17.0, "stepdown": 2.0,
        "top_z": at(70.0), "bottom_z": at(68.0), "clearance_z": at(100.0), "retract_z": at(90.0)
    });
    job.c.ok("add_operation", json!({ "kind": "slot", "tool": "T9", "name": "W2", "source": "stock", "params": small }));
    job.c.ok("set_operation_suppressed", json!({ "name": "W2", "suppressed": true }));
    job.leaning_slot();
    job.assert_way_up_clear();
    job.c.ok("set_operation_suppressed", json!({ "name": "W2", "suppressed": false }));
    job.make("W2");
    job.make(SLOT);
    job.assert_way_up_clear();
    job.c.ok("set_operation_suppressed", json!({ "name": "W2", "suppressed": true }));
    job.assert_in_the_stock("the cut of W2 is not in the program");
}

/// A head at 60 degrees whose last position is in the space that the suppressed cut took
/// away. This law leaves a tool that stands in the uncut stock to the laws of the path,
/// so they must hold the job. They do, with the cut ahead and without it.
#[test]
fn a_tool_that_stands_in_the_space_of_a_suppressed_cut_is_held_by_the_laws_of_the_path() {
    let mut job = Job::block("stands");
    job.side_cut();
    job.make(AHEAD);
    let params = json!({
        "tilt": { "basis_version": 1, "a_deg": 0.0, "b_deg": 60.0, "origin": [20.6, 0.0, 50.0] },
        "a": [0.0, -8.0], "b": [0.0, 8.0], "width": 17.0, "stepdown": 2.0,
        "top_z": at(12.0), "bottom_z": at(-2.0), "clearance_z": at(20.0), "retract_z": at(18.0)
    });
    job.c.ok("add_operation", json!({ "kind": "slot", "tool": "T1", "name": SLOT, "source": "stock", "params": params }));
    for suppressed in [false, true] {
        job.suppress(suppressed);
        job.make(SLOT);
        let held = holds(&mut job.c);
        for law in ["first_traverse_low", "rapid_in_stock"] {
            assert!(held.iter().any(|kind| kind == law), "suppressed {suppressed}, {law}: {held:?}");
        }
        let why = job.post("Fanuc").expect_err("the way up goes through the stock over the tool");
        assert!(why.contains(SLOT), "{why}");
    }
}
