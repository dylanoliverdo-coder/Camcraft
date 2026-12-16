## #6882 - One app seed and one free-name rule for a new operation

**Decided.**

1. `operation::seed_for_tool(world, params, tool)` is the one seed chain
   for a new operation made for its tool (`crates/app/src/operation/seed.rs`):
   the helix radius (M11.3), the slot width (#3475), the 3D Finish pattern
   (#1531) and the cutting feed (#890), in this order. All seven seed sites
   call it: the ribbon quick-add, MCP `add_operation`, the hole-pattern door
   (`hole_pattern_op::build`), the recognizer (`recognize::create`), the hole
   group batch, and the two sketch quick-ops (MCP `add_quick_op` and the
   page's `add_quick_op`). The sites that chained a subset
   before land on the numbers they had: every seed is a no-op for a kind it
   does not speak to, so the full chain is site-invariant. A retype is not a
   creation: `ChangeOperationKind` keeps its own rule, as the seed docs say.
2. `operation::free_name(world, label) -> Option<String>` (new
   `crates/app/src/operation/naming.rs`) is the one free-name rule: serials
   `1..=u32::MAX`, the door is `model::name_is_free` (entities, model groups
   and shared geometry), and `None` means the site refuses with the label
   named. `free_name_avoiding` adds a reserved list for the hole-group batch,
   which reserves each name it plans inside one undo step. The issue counted
   four copies; at HEAD there were eight, and all eight now delegate: MCP
   `add_operation`, the hole-pattern door's copy (used by MCP
   `add_hole_pattern` and the Stock page run), MCP `add_quick_op`, MCP
   `apply_cut_recipe`, the recognizer, the hole group batch, the UI sketch
   quick-op and the UI `next_operation_name`. The weaker copies are gone with
   it: six ran an unbounded `(1..)` and fell back to the bare label on
   exhaustion (a fully taken range looped forever), one more checked with
   `find_by_name().is_none()` only (it ignored group labels), and one - the
   UI's `next_operation_name` - was already bounded and refused. The
   bare-label fallback is dropped everywhere: a refusal by name is the safe
   rule (Prime Directive), and the command door would have refused a taken
   name anyway. The unbounded copies becoming bounded is a hang fix.
3. `hole_pattern_op::free_name` had two callers, not one as the pack found:
   MCP `add_hole_pattern` and the Stock page's hole-pattern run
   (`stock_quick_op/hole_pattern_run.rs`). The local copy is deleted; both
   callers go through `operation::free_name`, and the Stock page refuses by
   name when no serial is free.
4. The wire condition seed moves to the app: `operation::seed_condition`
   is the ribbon's block (#535 / #2011), one door for the quick-add and MCP
   `add_operation`. This is a real parity fix: MCP previously got the seed's
   own condition and only the page named the machine's first compatible one.
5. Quick-add defaulting: `quick_params` (UI) now delegates to
   `operation::seed_params` (#511). The values were already field-for-field
   identical to the seed's draft; the code path is now one. `crate::operations::retype`
   is test-only since this change - `quick_params` was its last production
   caller, and the production doors reach the retype law inside the app -
   so it carries `#[cfg(test)]`. The tool pick is
   stated in both front ends, as the issue allows: the page picks the newest
   tool that fits the kind (the M10.1 table, documented at `actions.rs`), and
   MCP requires the caller's stated tool (the agent surface's contract,
   stated at `mcp/edit.rs`).
6. A test compares the two doors: `operation_seed_parity.rs` in the UI suite.
   `the_page_and_mcp_give_the_same_operation_for_a_new_tool` quick-adds five
   kinds (2D Pocket, Slot, 2D Contour, 3D Finish, Wire Contour) on the page,
   asks MCP `add_operation` for the tool the page picked, and asserts equal
   params. `the_two_doors_name_a_new_operation_by_one_rule` asserts both
   doors give `2D Pocket1` when no name is stated.
7. `commands/program_entry.rs` keeps its own name loop. It names program
   entries (Stop / Go home rows), not operations, and it already runs the
   bounded `name_is_free` + refusal law; folding it into `operation::naming`
   would couple the entry command to the operation domain for no behaviour
   change.

**Why.**

Seven hand-chained copies of the seed drifted: three subsets of the chain,
each correct where it stood but free to drift apart. The same request gave
different results at the two doors - MCP made a Wire Contour with the seed's
own condition, and the name copies disagreed on the door (`name_is_free` vs
`find_by_name`) and on exhaustion (bare label vs loop). The issue's Done
means: all seed sites call one app function, one free-name rule, and a test
that compares the UI and MCP results for the same request.

**Considered and dropped.**

- Keeping the per-site subsets and sharing only the leaf seeds: dropped. The
  Done means names one function, and the subsets are behaviourally redundant
  (kind gating), so unifying changes no generated params.
- Auto-picking a tool in MCP `add_operation` when none is stated: dropped.
  The explicit tool is the agent surface's contract; the issue allows stating
  the default in both front ends instead.
- A bare-label fallback in `free_name`: dropped. It would hand the caller a
  name that is taken or wrong; refusal is the safe rule.
- Reusing `OpUi::default().params` as the one draft: dropped in favour of the
  app's `seed_params` - the app owns the seed (#511), and the UI literal was
  already identical field for field.

**What it would cost to change later.**

A new tool seed is one line in `seed_for_tool` plus its own kind gate; no
site changes. A change to the free-name rule is one function; every site
consumes the `Option` and refuses. The wire condition seed is app-side; the
front ends only call it.
**Review fix (PR #6953): the helix seed and a tiny tool.**

Chosen: `seed_helix_for_tool` matches the helix kinds first and bounds the
radius with `max(0.01).min(r)`, so a tool radius under the 0.01 mm snap
seeds the tool radius itself; the old `clamp(0.01, r)` panicked for a tool
under 0.02 mm, and the one seed chain now reaches Contour, Drill, Tap and
Thread sites. Why: no panic on a user path, and the roughing ladders' law
radius <= tool radius still holds. The other seeds of the chain (slot
width, 3D Finish pattern, feed rows) have no bound that a tool dimension can
cross; a pin seeds every kind with tiny, zero, negative and non-finite
diameters. Dropped: refusing a tiny tool in the seed (the seed returns no
error, and the tool door already names insane tools); leaving the seed's
default helix for a radius under the snap (it is wider than the tool).
