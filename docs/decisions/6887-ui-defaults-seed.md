## #6887 - the UI operation draft starts from the app seed

**Decided.** `OpUi::default()` no longer keeps its own `OpParams::Face`
literal. Its `params` field is `operation::seed_params(OpType::Face.ordinal())`,
the app seed itself, and a test pins the pane's draft to that seed.

**Why.** The literal was a second copy of the seed, kept by hand. Both copies
held the same values on `origin/main` `ff5168692` (stepover 3.0, clearance
TopOfStock 25, cut TopOfStock 0, feed 1200, plunge 300, climb true,
`blend_turns` false), so no pane looked wrong yet. The drift is unavoidable:
a change in `crates/app/src/operation/seed.rs` leaves the UI's copy behind, and
then the pane starts operations from defaults the rest of the system no longer
uses.

One test already compared the two paths, and only for one kind:
`egui_app::fresh_op_tests::a_quick_add_facing_runs_from_the_stock_top_to_the_part_top`
asserts `quick_params(Facing) == seed_params(Facing)` since #1409. That case is
narrower than it looks: `seed_facing` reads only `c.clearance`, `c.feed` and
`c.plunge`, and writes `stepdown`, `top_z` and `bottom_z` as literals, and
`OpParams::Facing` has no `climb`, `stepover`, `retract` or `tilt` field to
carry at all. On `main`, changing the deleted literal's `climb` to false, its
`stepover` to 9.0 or its `stepdown` to 12.0 left that test green. The `Face`
row is the one kind that carries every folded number, which is why the new test
pins the draft itself rather than a walked table.

**What this couples, and what it does not.** The ribbon's quick-add does not
read this draft: since #6882 `quick_params(kind)` is
`camcraft_app::operation::seed_params(kind)`, so quick-add took its own seed
before this change and this change does not touch it. The record says that
plainly rather than claiming a coupling that no longer exists.

The draft still matters, and this is the reader it matters for: the pane's
draft is cloned straight into the operation (`boundary_draft.rs`,
`op.params = state.op_ui.params.clone()`), so a `Face` row that drifted from
the seed would create operations on the old numbers.

A walk over `0..KIND_COUNT` comparing `quick_params(kind)` with
`seed_params(kind)` was written first and dropped on review (2026-12-15,
`flaming-rev-6952`, SHOULD-FIX 1): on this base both sides are the same
function, so the walk could not fail - a seed mutation (base `climb` true ->
false) left it green. No production path retypes the draft either (`retype` is
called from tests only), so walking it through the retype law would pin
nothing real. The remaining assertion is one value that can differ, and it
went red under the reviewer's draft mutation (feed 1200 -> 1300).

**Considered and dropped.** A `const` in `crates/ui` that mirrors the seed
keeps the copy and the drift. A build-time check that the two blocks of
literals match would have to parse source text. Copying the seed into `OpUi`
at startup keeps two lifetimes of the same value.

**What it costs to change later.** Nothing to undo: draft and seed are one
value. A pane that wants a different draft default for one kind gives that kind
its own seed fn in `crates/app/src/operation/kinds.rs`, which is where the
retype law and the `seed_*` rows live - `seed.rs` holds only the base literal
and the one call into them.

**Not exercised.** No window was opened by hand. The change moves the source of
a value that is identical on this base, so rendering is unchanged; the
assertions are on the params, not on pixels.

Ticket: https://github.com/NeoTech/Camcraft/issues/6887
